use crate::assets::AssetStore;
use crate::assets::asset_store::{AssetEventKind, AssetId};
use crate::assets::texture_asset::TextureDesc;
use crate::assets::texture_upload::{TextureData, load_and_decode};
use crate::assets::{IblId, TextureId};
use crate::engine::RuntimeRequest;
use crate::gpu::texture::GpuTextureBuilder;
use crate::gpu::{
    BindgroupLayoutKind, GpuCache, GpuContext, GpuManager, GpuMaterial, GpuMesh, GpuTextureCache,
    IblManager,
};
use crate::renderer::MaterialPreviewRenderer;
use rayon::iter::{IntoParallelIterator, ParallelIterator};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, Sender};

type DecodedTexture = (TextureId, u64, Result<TextureData, Option<Vec<u8>>>);
type ReadyTexture = (TextureId, Result<TextureData, Option<Vec<u8>>>);

pub(crate) struct TextureLoadService {
    sender: Sender<Vec<DecodedTexture>>,
    receiver: Receiver<Vec<DecodedTexture>>,
    generations: HashMap<TextureId, u64>,
    next_generation: u64,
}

impl TextureLoadService {
    pub(crate) fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            sender,
            receiver,
            generations: HashMap::new(),
            next_generation: 0,
        }
    }

    fn request(&mut self, jobs: Vec<(TextureId, TextureDesc, Option<Vec<u8>>)>) {
        let jobs = jobs
            .into_iter()
            .map(|(id, desc, cpu_data)| {
                self.next_generation = self
                    .next_generation
                    .checked_add(1)
                    .expect("texture load generation space exhausted");
                let generation = self.next_generation;
                self.generations.insert(id, generation);
                (id, generation, desc, cpu_data)
            })
            .collect::<Vec<_>>();

        if jobs.is_empty() {
            return;
        }

        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let started = std::time::Instant::now();
            let job_count = jobs.len();
            let decoded = jobs
                .into_par_iter()
                .map(|(id, generation, desc, cpu_data)| {
                    (id, generation, load_and_decode(desc, cpu_data))
                })
                .collect();
            log::debug!(
                "GPU asset sync [async texture decode]: {:.3} ms ({} textures)",
                started.elapsed().as_secs_f64() * 1000.0,
                job_count
            );
            let _ = sender.send(decoded);
        });
    }

    fn invalidate(&mut self, id: TextureId) {
        self.generations.remove(&id);
    }

    fn is_current(&self, id: TextureId, generation: u64) -> bool {
        self.generations.get(&id) == Some(&generation)
    }

    fn poll(&mut self) -> Vec<ReadyTexture> {
        let mut ready = Vec::new();
        while let Ok(batch) = self.receiver.try_recv() {
            for (id, generation, result) in batch {
                if !self.is_current(id, generation) {
                    continue;
                }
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
    changed: HashSet<TextureId>,
}

/// Mirrors live CPU assets into GPU resources. The phases are deliberately
/// ordered: textures resolve first, then dependent materials, meshes and IBLs.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_gpu_assets(
    asset_store: &mut AssetStore,
    requests: &mut Vec<RuntimeRequest>,
    gpu_context: &GpuContext,
    gpu_cache: &mut GpuCache,
    texture_loader: &mut TextureLoadService,
    gpu_manager: &mut GpuManager,
    ibl_manager: &mut IblManager,
    hdr_vec: &mut Vec<(TextureId, IblId)>,
    material_preview_renderer: &mut MaterialPreviewRenderer,
) {
    let sync_started = std::time::Instant::now();
    let changes = collect_asset_changes(asset_store);
    let has_changes = !changes.textures.created_or_updated.is_empty()
        || !changes.textures.removed.is_empty()
        || !changes.materials.created_or_updated.is_empty()
        || !changes.materials.removed.is_empty()
        || !changes.meshes.created_or_updated.is_empty()
        || !changes.meshes.removed.is_empty()
        || !changes.ibls_removed.is_empty();

    let phase_started = std::time::Instant::now();
    let texture_changes = sync_textures(
        asset_store,
        &gpu_context.as_ref(),
        &mut gpu_cache.textures,
        texture_loader,
        changes.textures,
    );
    let texture_sync_time = phase_started.elapsed();

    let phase_started = std::time::Instant::now();
    sync_materials(
        asset_store,
        gpu_context,
        &gpu_cache.textures,
        &mut gpu_cache.material,
        gpu_manager,
        changes.materials,
        &texture_changes,
    );
    let material_sync_time = phase_started.elapsed();

    let phase_started = std::time::Instant::now();
    sync_meshes(
        asset_store,
        gpu_context,
        &mut gpu_cache.mesh,
        changes.meshes,
    );
    let mesh_sync_time = phase_started.elapsed();

    let phase_started = std::time::Instant::now();
    sync_environments(
        asset_store,
        EnvironmentSyncContext {
            requests,
            gpu_context,
            texture_cache: &gpu_cache.textures,
            ibl_manager,
            hdr_vec,
            material_preview_renderer,
        },
        changes.ibls_removed,
        &texture_changes,
    );
    let environment_sync_time = phase_started.elapsed();

    let total_time = sync_started.elapsed();
    if has_changes || total_time.as_millis() >= 1 {
        log::debug!(
            "GPU asset sync: total {:.3} ms | textures {:.3} ms | materials {:.3} ms | meshes {:.3} ms | environments {:.3} ms",
            total_time.as_secs_f64() * 1000.0,
            texture_sync_time.as_secs_f64() * 1000.0,
            material_sync_time.as_secs_f64() * 1000.0,
            mesh_sync_time.as_secs_f64() * 1000.0,
            environment_sync_time.as_secs_f64() * 1000.0
        );
    }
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

/// Starts pending texture decodes, uploads completed results and tracks
/// texture IDs whose GPU bindings may have changed during this cycle.
fn sync_textures(
    asset_store: &mut AssetStore,
    gpu_context: &crate::gpu::GpuContextRef<'_>,
    texture_cache: &mut GpuTextureCache,
    texture_loader: &mut TextureLoadService,
    changes: TextureAssetChanges,
) -> TextureChanges {
    let mut jobs = Vec::new();
    let mut changed = HashSet::new();

    for id in changes.created_or_updated {
        changed.insert(id);
        let Some(desc) = asset_store.textures.get(id).map(|asset| asset.desc.clone()) else {
            continue;
        };

        let cpu_data = asset_store.copy_texture_data(id);
        texture_cache.remove(id);
        jobs.push((id, desc, cpu_data));
    }

    for id in changes.removed {
        changed.insert(id);
        texture_loader.invalidate(id);
        texture_cache.remove(id);
    }

    texture_loader.request(jobs);

    for (id, result) in texture_loader.poll() {
        match result {
            Ok(data) => {
                asset_store.restore_texture_data(id, data.pixels.clone());
                let texture = GpuTextureBuilder::from_cpu(data).build(gpu_context);
                texture_cache.insert(id, texture);
            }
            Err(Some(cpu_data)) => asset_store.restore_texture_data(id, cpu_data),
            Err(None) => {}
        }
        changed.insert(id);
    }

    TextureChanges { changed }
}

/// Builds each affected material at most once. Missing or pending textures
/// resolve to the built-in fallback when the material bind group is created.
fn sync_materials(
    asset_store: &AssetStore,
    gpu_context: &GpuContext,
    texture_cache: &GpuTextureCache,
    material_cache: &mut crate::gpu::GpuMaterialCache,
    gpu_manager: &GpuManager,
    changes: MaterialAssetChanges,
    texture_changes: &TextureChanges,
) {
    let mut candidates = HashSet::new();

    for id in changes.removed {
        material_cache.remove(id);
    }

    candidates.extend(changes.created_or_updated);

    for texture_id in &texture_changes.changed {
        candidates.extend(asset_store.materials_using_texture(*texture_id));
    }

    let layout = gpu_manager.get_bindgroup_layout(BindgroupLayoutKind::Material);
    for material_id in candidates {
        let Some(material) = asset_store.materials.get(material_id) else {
            continue;
        };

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

/// Resources used to synchronize environment maps with GPU assets.
struct EnvironmentSyncContext<'a> {
    requests: &'a mut Vec<RuntimeRequest>,
    gpu_context: &'a GpuContext,
    texture_cache: &'a GpuTextureCache,
    ibl_manager: &'a mut IblManager,
    hdr_vec: &'a mut Vec<(TextureId, IblId)>,
    material_preview_renderer: &'a mut MaterialPreviewRenderer,
}

/// Reconciles IBL GPU resources against the live CPU assets and HDR textures.
fn sync_environments(
    asset_store: &AssetStore,
    context: EnvironmentSyncContext<'_>,
    removed_ibls: Vec<IblId>,
    texture_changes: &TextureChanges,
) {
    let EnvironmentSyncContext {
        requests,
        gpu_context,
        texture_cache,
        ibl_manager,
        hdr_vec,
        material_preview_renderer,
    } = context;
    let mut ibl_removed = !removed_ibls.is_empty();

    for id in removed_ibls {
        ibl_manager.remove(id);
        hdr_vec.retain(|(_, existing_id)| *existing_id != id);
    }

    // A changed HDR texture may have been removed or may still be decoding.
    // Do not keep an IBL bound to a GPU texture that no longer exists.
    let unavailable_ibls = hdr_vec
        .iter()
        .filter_map(|(hdr_id, ibl_id)| {
            (texture_changes.changed.contains(hdr_id) && texture_cache.get(*hdr_id).is_none())
                .then_some(*ibl_id)
        })
        .collect::<Vec<_>>();

    for id in unavailable_ibls {
        ibl_manager.remove(id);
        hdr_vec.retain(|(_, existing_id)| *existing_id != id);
        ibl_removed = true;
    }

    if ibl_removed {
        select_fallback_ibl(hdr_vec, requests);
        material_preview_renderer.invalidate_environment();
    }

    for (id, asset) in asset_store.ibls.iter() {
        let current_hdr = hdr_vec
            .iter()
            .find(|(_, ibl_id)| *ibl_id == id)
            .map(|(hdr_id, _)| *hdr_id);
        let needs_refresh =
            current_hdr != Some(asset.hrd_id) || texture_changes.changed.contains(&asset.hrd_id);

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
        requests.push(RuntimeRequest::UpdateIblMaps(id));
    }
}

fn select_fallback_ibl(hdr_vec: &[(TextureId, IblId)], requests: &mut Vec<RuntimeRequest>) {
    if let Some((_, id)) = hdr_vec.first() {
        requests.push(RuntimeRequest::UpdateIblMaps(*id));
    } else {
        requests.push(RuntimeRequest::ClearIblMaps);
    }
}

#[cfg(test)]
mod tests {
    use super::{DecodedTexture, TextureLoadService, collect_asset_changes, sync_textures};
    use crate::assets::TextureId;
    use crate::assets::texture_asset::ColorSpace;

    #[test]
    fn invalidated_texture_load_results_are_discarded() {
        let mut loader = TextureLoadService::new();
        let id = TextureId::new(0);
        loader.generations.insert(id, 7);

        let data = crate::assets::texture_upload::TextureData {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
            format: ColorSpace::Rgba8,
        };
        loader.sender.send(vec![(id, 7, Ok(data))]).unwrap();

        loader.invalidate(id);

        assert!(loader.poll().is_empty());
        assert!(!loader.generations.contains_key(&id));
    }

    #[test]
    fn recreated_texture_accepts_only_the_new_generation_result() {
        let mut loader = TextureLoadService::new();
        let id = TextureId::new(0);
        let texture_data = || crate::assets::texture_upload::TextureData {
            width: 1,
            height: 1,
            pixels: vec![0; 4],
            format: ColorSpace::Rgba8,
        };

        loader.generations.insert(id, 10);
        loader
            .sender
            .send(vec![(id, 10, Ok(texture_data()))])
            .unwrap();

        loader.invalidate(id);
        loader.generations.insert(id, 11);
        loader
            .sender
            .send(vec![(id, 11, Ok(texture_data()))])
            .unwrap();

        let results = loader.poll();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, id);
        assert!(loader.is_current(id, 11));
    }

    #[test]
    fn sync_textures_uploads_and_removes_asset_store_textures() {
        use crate::assets::AssetStore;
        use crate::assets::texture_asset::{SamplerDesc, TextureAsset, TextureUsage};
        use crate::gpu::GpuTextureCache;
        use std::time::{Duration, Instant};

        let gpu = crate::test_utils::get_gpu_context_test();
        let mut texture_cache = GpuTextureCache::new(&gpu);
        let mut asset_store = AssetStore::default();
        let texture_id = asset_store.create_texture(TextureAsset::from_data(
            vec![10, 20, 30, 255],
            (1, 1),
            ColorSpace::Rgba8,
            TextureUsage::Normal,
            SamplerDesc::default(),
            false,
        ));
        let mut loader = TextureLoadService::new();

        let changes = collect_asset_changes(&mut asset_store);
        assert!(changes.textures.created_or_updated.contains(&texture_id));
        sync_textures(
            &mut asset_store,
            &gpu,
            &mut texture_cache,
            &mut loader,
            changes.textures,
        );

        let deadline = Instant::now() + Duration::from_secs(5);
        while texture_cache.get(texture_id).is_none() {
            assert!(
                Instant::now() < deadline,
                "GPU texture upload did not complete"
            );
            sync_textures(
                &mut asset_store,
                &gpu,
                &mut texture_cache,
                &mut loader,
                super::TextureAssetChanges::default(),
            );
            std::thread::yield_now();
        }

        assert!(texture_cache.get(texture_id).is_some());
        assert_eq!(
            asset_store
                .textures
                .get(texture_id)
                .unwrap()
                .cpu_data
                .as_deref(),
            Some(&[10, 20, 30, 255][..])
        );
        assert_eq!(asset_store.stats.textures.estimated_bytes, 4);

        asset_store.release(texture_id.into());
        let changes = collect_asset_changes(&mut asset_store);
        assert_eq!(changes.textures.removed, vec![texture_id]);
        sync_textures(
            &mut asset_store,
            &gpu,
            &mut texture_cache,
            &mut loader,
            changes.textures,
        );

        assert!(texture_cache.get(texture_id).is_none());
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

        loader.sender.send(vec![(id, 2, Err(None))]).unwrap();
        assert_eq!(loader.poll().len(), 1);
    }
}
