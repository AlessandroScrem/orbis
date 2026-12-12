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
    BindgroupLayoutKind, GpuCache, GpuContext, GpuManager, GpuMaterial, GpuMesh,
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
    pending_materials: HashSet<crate::assets::MaterialId>,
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
            pending_materials: HashSet::new(),
        }
    }

    fn request(&mut self, jobs: Vec<(TextureId, TextureDesc, Option<Vec<u8>>)>) {
        let jobs = jobs
            .into_iter()
            .map(|(id, desc, cpu_data)| {
                self.next_generation = self.next_generation.checked_add(1).expect("texture load generation space exhausted");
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

/// Changes collected from the CPU asset store for one synchronization cycle.
#[derive(Default)]
struct AssetChanges {
    textures: TextureAssetChanges,
    materials: MaterialAssetChanges,
    meshes: MeshAssetChanges,
    ibls_removed: Vec<IblId>,
}

#[derive(Default)]
struct TextureAssetChanges {
    created_or_updated: Vec<TextureId>,
    removed: Vec<TextureId>,
}

#[derive(Default)]
struct MaterialAssetChanges {
    created_or_updated: Vec<crate::assets::MaterialId>,
    removed: Vec<crate::assets::MaterialId>,
}

#[derive(Default)]
struct MeshAssetChanges {
    created_or_updated: Vec<crate::assets::MeshId>,
    removed: Vec<crate::assets::MeshId>,
}

#[derive(Default)]
struct TextureChanges {
    resolved: HashSet<TextureId>,
}

/// Mirrors live CPU assets into GPU resources. The phases are deliberately
/// ordered: textures resolve first, then dependent materials, meshes and IBLs.
#[allow(clippy::too_many_arguments)]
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
    let changes = collect_asset_changes(asset_store);

    let texture_changes = sync_textures(
        asset_store,
        gpu_context,
        &mut gpu_cache.textures,
        texture_loader,
        imgui_render,
        changes.textures,
    );

    sync_materials(
        asset_store,
        gpu_context,
        &gpu_cache.textures,
        &mut gpu_cache.material,
        texture_loader,
        gpu_manager,
        changes.materials,
        &texture_changes,
    );

    sync_meshes(
        asset_store,
        gpu_context,
        &mut gpu_cache.mesh,
        changes.meshes,
    );

    sync_environments(
        asset_store,
        bus,
        gpu_context,
        &gpu_cache.textures,
        ibl_manager,
        hdr_vec,
        material_preview_renderer,
        changes.ibls_removed,
        &texture_changes,
    );
}

/// Drains the event queue and groups changes by asset type.
fn collect_asset_changes(asset_store: &mut AssetStore) -> AssetChanges {
    let mut changes = AssetChanges::default();

    for event in asset_store.drain_events() {
        match (event.id, event.kind) {
            (AssetId::Texture(id), AssetEventKind::Created | AssetEventKind::Updated) => {
                changes.textures.created_or_updated.push(id);
            }
            (AssetId::Texture(id), AssetEventKind::Removed) => {
                changes.textures.removed.push(id);
            }
            (AssetId::Material(id), AssetEventKind::Created | AssetEventKind::Updated) => {
                changes.materials.created_or_updated.push(id);
            }
            (AssetId::Material(id), AssetEventKind::Removed) => {
                changes.materials.removed.push(id);
            }
            (AssetId::Mesh(id), AssetEventKind::Created | AssetEventKind::Updated) => {
                changes.meshes.created_or_updated.push(id);
            }
            (AssetId::Mesh(id), AssetEventKind::Removed) => {
                changes.meshes.removed.push(id);
            }
            (AssetId::Ibl(id), AssetEventKind::Removed) => {
                changes.ibls_removed.push(id);
            }
            (AssetId::Ibl(_), AssetEventKind::Created | AssetEventKind::Updated) => {}
        }
    }

    changes
}

/// Starts pending texture decodes, uploads completed results and reports which
/// textures reached a terminal state during this cycle.
fn sync_textures(
    asset_store: &mut AssetStore,
    gpu_context: &GpuContext,
    texture_cache: &mut GpuTextureCache,
    texture_loader: &mut TextureLoadService,
    imgui_render: &mut ImguiRender,
    changes: TextureAssetChanges,
) -> TextureChanges {
    let mut jobs = Vec::new();

    for id in changes.created_or_updated {
        let Some(desc) = asset_store.textures.get(id).map(|asset| asset.desc.clone()) else {
            continue;
        };

        let cpu_data = asset_store.take_texture_data(id);
        remove_gpu_texture(texture_cache, imgui_render, id);
        jobs.push((id, desc, cpu_data));
    }

    for id in changes.removed {
        texture_loader.invalidate(id);
        remove_gpu_texture(texture_cache, imgui_render, id);
    }

    texture_loader.request(jobs);

    let mut resolved = HashSet::new();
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
        resolved.insert(id);
    }

    TextureChanges { resolved }
}

/// Builds each affected material at most once. Materials remain pending until
/// every referenced texture has either uploaded successfully or failed.
fn sync_materials(
    asset_store: &AssetStore,
    gpu_context: &GpuContext,
    texture_cache: &GpuTextureCache,
    material_cache: &mut crate::gpu::GpuMaterialCache,
    texture_loader: &mut TextureLoadService,
    gpu_manager: &GpuManager,
    changes: MaterialAssetChanges,
    texture_changes: &TextureChanges,
) {
    let mut candidates = std::mem::take(&mut texture_loader.pending_materials);

    for id in changes.removed {
        material_cache.remove(id);
        candidates.remove(&id);
    }

    candidates.extend(changes.created_or_updated);

    for texture_id in &texture_changes.resolved {
        candidates.extend(asset_store.materials_using_texture(*texture_id));
    }

    let layout = gpu_manager.get_bindgroup_layout(BindgroupLayoutKind::Material);
    for material_id in candidates {
        let Some(material) = asset_store.materials.get(material_id) else {
            continue;
        };

        if !texture_loader.is_material_ready(&material.desc) {
            texture_loader.pending_materials.insert(material_id);
            continue;
        }

        material_cache.insert(
            material_id,
            GpuMaterial::new(texture_cache, &material.desc, &gpu_context.device, layout),
        );
    }
}

/// Mirrors mesh descriptors into the GPU mesh cache.
fn sync_meshes(
    asset_store: &AssetStore,
    gpu_context: &GpuContext,
    mesh_cache: &mut crate::gpu::GpuMeshCache,
    changes: MeshAssetChanges,
) {
    for id in changes.created_or_updated {
        if let Some(mesh) = asset_store.meshes.get(id) {
            mesh_cache.insert(
                id,
                GpuMesh::new(&gpu_context.device, &mesh.desc.vertices, &mesh.desc.indices),
            );
        }
    }

    for id in changes.removed {
        mesh_cache.remove(id);
    }
}

/// Reconciles IBL GPU resources against the live CPU assets and HDR textures.
fn sync_environments(
    asset_store: &AssetStore,
    bus: &mut EventBus,
    gpu_context: &GpuContext,
    texture_cache: &GpuTextureCache,
    ibl_manager: &mut IblManager,
    hdr_vec: &mut Vec<(TextureId, IblId)>,
    material_preview_renderer: &mut MaterialPreviewRenderer,
    removed_ibls: Vec<IblId>,
    texture_changes: &TextureChanges,
) {
    if !removed_ibls.is_empty() {
        for id in removed_ibls {
            ibl_manager.remove(id);
            hdr_vec.retain(|(_, existing_id)| *existing_id != id);
        }
        select_fallback_ibl(hdr_vec, bus);
    }

    for (id, asset) in asset_store.ibls.iter() {
        let current_hdr = hdr_vec
            .iter()
            .find(|(_, ibl_id)| *ibl_id == id)
            .map(|(hdr_id, _)| *hdr_id);
        let needs_refresh =
            current_hdr != Some(asset.hrd_id) || texture_changes.resolved.contains(&asset.hrd_id);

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
