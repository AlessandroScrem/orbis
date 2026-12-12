use crate::app::domain::events::DomainEvent::Selection;
use crate::app::domain::events::SelectionEvent::SelectIbl;
use crate::assets::AssetStore;
use crate::assets::asset_store::{AssetEventKind, AssetId};
use crate::assets::texture_asset::TextureDesc;
use crate::assets::texture_upload::{TextureData, load_and_decode};
use crate::assets::{IblId, TextureId};
use crate::engine::RuntimeEvent;
use crate::engine::core::EventBus;
use crate::gpu::texture::GpuTextureBuilder;
use crate::gpu::{
    BindgroupLayoutKind, GpuCache, GpuContext, GpuManager, GpuMaterial, GpuMaterialCache, GpuMesh,
    GpuTextureCache, IblManager,
};
use crate::renderer::{ImguiRender, MaterialPreviewRenderer};
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};

type DecodedTexture = (TextureId, u64, Result<TextureData, Option<Vec<u8>>>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TextureLoadState {
    Pending,
    Ready,
    Failed,
}

pub(crate) struct TextureLoadService {
    sender: Sender<Vec<DecodedTexture>>,
    receiver: Receiver<Vec<DecodedTexture>>,
    generations: HashMap<TextureId, u64>,
    states: HashMap<TextureId, TextureLoadState>,
    next_generation: u64,
}

impl TextureLoadService {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            sender,
            receiver,
            generations: HashMap::new(),
            states: HashMap::new(),
            next_generation: 0,
        }
    }

    fn request(&mut self, jobs: Vec<(TextureId, TextureDesc, Option<Vec<u8>>)>) {
        let jobs = jobs
            .into_iter()
            .map(|(id, desc, cpu_data)| {
                self.next_generation = self.next_generation.wrapping_add(1);
                let generation = self.next_generation;
                self.generations.insert(id, generation);
                self.states.insert(id, TextureLoadState::Pending);
                (id, generation, desc, cpu_data)
            })
            .collect::<Vec<_>>();

        if jobs.is_empty() {
            return;
        }

        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let decoded = jobs
                .into_par_iter()
                .map(|(id, generation, desc, cpu_data)| {
                    (id, generation, load_and_decode(desc, cpu_data))
                })
                .collect();
            let _ = sender.send(decoded);
        });
    }

    fn invalidate(&mut self, id: TextureId) {
        self.generations.remove(&id);
        self.states.insert(id, TextureLoadState::Failed);
    }

    pub(crate) fn is_material_ready(
        &self,
        desc: &crate::assets::material_desc::MaterialDesc,
    ) -> bool {
        desc.get_textures().iter().all(|id| {
            matches!(
                self.states.get(id),
                Some(TextureLoadState::Ready | TextureLoadState::Failed)
            )
        })
    }

    fn poll(&mut self) -> Vec<(TextureId, Result<TextureData, Option<Vec<u8>>>)> {
        let mut ready = Vec::new();
        while let Ok(batch) = self.receiver.try_recv() {
            for (id, generation, result) in batch {
                if self.generations.get(&id) != Some(&generation) {
                    continue;
                }
                self.states.insert(
                    id,
                    if result.is_ok() {
                        TextureLoadState::Ready
                    } else {
                        TextureLoadState::Failed
                    },
                );
                ready.push((id, result));
            }
        }
        ready
    }
}

#[allow(clippy::too_many_arguments)]
/// Mirrors live CPU assets from AssetStore into the GPU caches.
/// Creation/update/removal events drive GPU resource creation and destruction;
/// texture decoding is asynchronous, while mesh and material GPU objects are
/// built from their CPU descriptors once their corresponding events are handled.
pub(crate) fn sync_gpu_assets(
    asset_store: &mut AssetStore,
    bus: &mut EventBus,
    gpu_context: &GpuContext,
    gpu_cache: &mut GpuCache,
    texture_loader: &mut TextureLoadService,
    gpu_manager: &mut GpuManager,
    ibl_manager: &mut IblManager,
    imgui_render: &mut ImguiRender,
    hdr_vec: &mut Vec<(TextureId, IblId)>,
    material_preview_renderer: &mut MaterialPreviewRenderer,
) {
    let texture_cache = &mut gpu_cache.textures;
    let material_cache = &mut gpu_cache.material;
    let mesh_cache = &mut gpu_cache.mesh;

    let mut texture_created_or_updated = Vec::new();
    let mut texture_removed = Vec::new();
    let mut material_created_or_updated = Vec::new();
    let mut material_removed = Vec::new();
    let mut mesh_created_or_updated = Vec::new();
    let mut mesh_removed = Vec::new();
    let mut ibl_removed = Vec::new();

    // AssetStore owns CPU asset lifetime. This queue is the bridge that keeps
    // GPU caches in sync without making the CPU stores depend on wgpu.
    for event in asset_store.drain_events() {
        match (event.id, event.kind) {
            (AssetId::Texture(id), AssetEventKind::Created | AssetEventKind::Updated) => {
                texture_created_or_updated.push(id)
            }
            (AssetId::Texture(id), AssetEventKind::Removed) => texture_removed.push(id),
            (AssetId::Material(id), AssetEventKind::Created | AssetEventKind::Updated) => {
                material_created_or_updated.push(id)
            }
            (AssetId::Material(id), AssetEventKind::Removed) => material_removed.push(id),
            (AssetId::Mesh(id), AssetEventKind::Created | AssetEventKind::Updated) => {
                mesh_created_or_updated.push(id)
            }
            (AssetId::Mesh(id), AssetEventKind::Removed) => mesh_removed.push(id),
            (AssetId::Ibl(id), AssetEventKind::Removed) => ibl_removed.push(id),
            (AssetId::Ibl(_), AssetEventKind::Created | AssetEventKind::Updated) => {}
        }
    }

    // Texture assets contain file descriptors or decoded CPU image data, never GPU objects.
    // Resolve file-backed textures and forward imported pixels on a worker; upload in poll below.
    // Materials that use a changed texture are rebuilt when its GPU view changes.
    let jobs = texture_created_or_updated
        .into_iter()
        .filter_map(|id| {
            let desc = asset_store.textures.get(id)?.desc.clone();
            let cpu_data = asset_store.take_texture_data(id);
            Some((id, desc, cpu_data))
        })
        .collect::<Vec<_>>();
    for (id, _, _) in &jobs {
        remove_gpu_texture(texture_cache, imgui_render, *id);
        rebuild_materials_using_texture(
            asset_store,
            texture_cache,
            material_cache,
            gpu_context,
            gpu_manager,
            *id,
        );
    }
    texture_loader.request(jobs);

    for texture_id in texture_removed {
        texture_loader.invalidate(texture_id);
        remove_gpu_texture(texture_cache, imgui_render, texture_id);
        rebuild_materials_using_texture(
            asset_store,
            texture_cache,
            material_cache,
            gpu_context,
            gpu_manager,
            texture_id,
        );
    }

    let mut changed_textures = HashSet::new();
    for (id, result) in texture_loader.poll() {
        match result {
            Ok(data) => {
                let texture = GpuTextureBuilder::from_cpu(data).build(&gpu_context.as_ref());
                register_gpu_texture(
                    texture_cache,
                    imgui_render,
                    &gpu_context.device,
                    id,
                    texture,
                );
            }
            Err(Some(cpu_data)) => asset_store.restore_texture_data(id, cpu_data),
            Err(None) => {}
        }
        changed_textures.insert(id);

        let dependent_materials = asset_store.materials_using_texture(id);
        for material_id in dependent_materials {
            if let Some(material) = asset_store.materials.get(material_id) {
                let layout = gpu_manager.get_bindgroup_layout(BindgroupLayoutKind::Material);
                material_cache.insert(
                    material_id,
                    GpuMaterial::new(texture_cache, &material.desc, &gpu_context.device, layout),
                );
            }
        }
    }

    let mut removed_ibl_asset = false;
    for ibl_id in ibl_removed {
        ibl_manager.remove(ibl_id);
        hdr_vec.retain(|(_, existing_id)| *existing_id != ibl_id);
        removed_ibl_asset = true;
    }
    if removed_ibl_asset {
        select_fallback_ibl(hdr_vec, bus);
    }

    // Create or refresh environments once their HDR texture is available.
    for (id, asset) in asset_store.ibls.iter() {
        let current_hdr = hdr_vec
            .iter()
            .find(|(_, ibl_id)| *ibl_id == id)
            .map(|(hdr_id, _)| *hdr_id);
        let needs_refresh =
            current_hdr != Some(asset.hrd_id) || changed_textures.contains(&asset.hrd_id);
        if !needs_refresh {
            continue;
        }

        let Some(hdr) = texture_cache.get(asset.hrd_id) else {
            continue;
        };
        let gpu_ibl = ibl_manager.create(hdr, &gpu_context.as_ref());
        ibl_manager.insert(id, gpu_ibl);
        hdr_vec.retain(|(_, ibl_id)| *ibl_id != id);
        hdr_vec.push((asset.hrd_id, id));
        material_preview_renderer.invalidate_environment();
        bus.send_domain(Selection(SelectIbl(id)));
        bus.send_runtime(RuntimeEvent::UpdateIblMaps(id));
    }

    for material_id in material_created_or_updated {
        if let Some(material) = asset_store.materials.get(material_id) {
            let layout = gpu_manager.get_bindgroup_layout(BindgroupLayoutKind::Material);
            material_cache.insert(
                material_id,
                GpuMaterial::new(texture_cache, &material.desc, &gpu_context.device, layout),
            );
        }
    }
    for material_id in material_removed {
        material_cache.remove(material_id);
    }

    // MeshComponent stores only MeshId. The renderer resolves that ID through
    // this cache, so a live CPU mesh event creates (or refreshes) its GPU mesh.
    for mesh_id in mesh_created_or_updated {
        if let Some(mesh) = asset_store.meshes.get(mesh_id) {
            mesh_cache.insert(
                mesh_id,
                GpuMesh::new(&gpu_context.device, &mesh.desc.vertices, &mesh.desc.indices),
            );
        }
    }
    for mesh_id in mesh_removed {
        mesh_cache.remove(mesh_id);
    }
}

fn select_fallback_ibl(hdr_vec: &[(TextureId, IblId)], bus: &mut EventBus) {
    if let Some((_, id)) = hdr_vec.first() {
        bus.send_domain(Selection(SelectIbl(*id)));
        bus.send_runtime(RuntimeEvent::UpdateIblMaps(*id));
    } else {
        bus.send_runtime(RuntimeEvent::ClearIblMaps);
    }
}

fn rebuild_materials_using_texture(
    asset_store: &AssetStore,
    texture_cache: &GpuTextureCache,
    material_cache: &mut GpuMaterialCache,
    gpu_context: &GpuContext,
    gpu_manager: &GpuManager,
    texture_id: TextureId,
) {
    let dependent_materials = asset_store.materials_using_texture(texture_id);

    let layout = gpu_manager.get_bindgroup_layout(BindgroupLayoutKind::Material);
    for material_id in dependent_materials {
        if let Some(material) = asset_store.materials.get(material_id) {
            material_cache.insert(
                material_id,
                GpuMaterial::new(texture_cache, &material.desc, &gpu_context.device, layout),
            );
        }
    }
}

fn register_gpu_texture(
    cache: &mut GpuTextureCache,
    imgui: &mut ImguiRender,
    device: &wgpu::Device,
    id: TextureId,
    texture: crate::gpu::texture::GpuTexture,
) {
    cache.insert(id, texture);
    let texture = cache
        .get(id)
        .expect("registered GPU texture must be available");
    imgui
        .registry
        .add_asset(&mut imgui.renderer, device, id, texture);
}

fn remove_gpu_texture(cache: &mut GpuTextureCache, imgui: &mut ImguiRender, id: TextureId) {
    cache.remove(id);
    imgui.registry.remove_asset(&mut imgui.renderer, id);
}

#[cfg(test)]
mod tests {
    use super::{DecodedTexture, TextureLoadService};
    use crate::assets::TextureId;
    use crate::assets::material_desc::{MaterialDesc, MaterialTextureSlot};
    use crate::assets::texture_asset::ColorSpace;

    #[test]
    fn material_waits_for_textures_and_accepts_failed_texture_fallback() {
        let mut loader = TextureLoadService::new();
        let id = TextureId::new(0);
        let mut material = MaterialDesc::default();
        material.set_texture(Some(id), MaterialTextureSlot::BaseColor, 0, None);

        assert!(!loader.is_material_ready(&material));

        loader.states.insert(id, super::TextureLoadState::Pending);
        assert!(!loader.is_material_ready(&material));

        loader.states.insert(id, super::TextureLoadState::Ready);
        assert!(loader.is_material_ready(&material));

        loader.states.insert(id, super::TextureLoadState::Failed);
        assert!(loader.is_material_ready(&material));
    }

    #[test]
    fn invalidated_texture_load_results_are_discarded() {
        let mut loader = TextureLoadService::new();
        let id = TextureId::new(0);
        loader.generations.insert(id, 7);
        loader.states.insert(id, super::TextureLoadState::Pending);

        let data = crate::assets::texture_upload::TextureData {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
            format: ColorSpace::Rgba8,
        };
        loader.sender.send(vec![(id, 7, Ok(data))]).unwrap();

        loader.invalidate(id);

        assert!(loader.poll().is_empty());
        assert_eq!(
            loader.states.get(&id),
            Some(&super::TextureLoadState::Failed)
        );
        assert!(!loader.generations.contains_key(&id));
    }

    #[test]
    fn stale_texture_load_results_are_discarded() {
        let mut loader = TextureLoadService::new();
        let id = TextureId::new(0);
        loader.generations.insert(id, 2);
        let data = crate::assets::texture_upload::TextureData {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
            format: ColorSpace::Rgba8,
        };

        let stale: Vec<DecodedTexture> = vec![(id, 1, Ok(data.clone()))];
        loader.sender.send(stale).unwrap();
        assert!(loader.poll().is_empty());

        let current: Vec<DecodedTexture> = vec![(id, 2, Ok(data))];
        loader.sender.send(current).unwrap();
        assert_eq!(loader.poll().len(), 1);
        assert_eq!(
            loader.states.get(&id),
            Some(&super::TextureLoadState::Ready)
        );

        loader.sender.send(vec![(id, 2, Err(None))]).unwrap();
        assert_eq!(loader.poll().len(), 1);
        assert_eq!(
            loader.states.get(&id),
            Some(&super::TextureLoadState::Failed)
        );
    }
}
