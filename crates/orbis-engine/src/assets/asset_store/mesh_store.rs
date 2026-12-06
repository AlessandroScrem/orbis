use std::collections::HashMap;

use crate::assets::MeshAsset;
use crate::assets::asset_store::{AssetIdAllocator, MeshId};

/// Concrete CPU storage for mesh assets.
///
/// Reference counting and cross-store dependencies remain coordinated by AssetStore.
#[derive(Default)]
pub(crate) struct MeshStore {
    ids: AssetIdAllocator<MeshId>,
    meshes: HashMap<MeshId, MeshAsset>,
    keys: HashMap<crate::assets::mesh_asset::MeshSource, MeshId>,
}

impl MeshStore {
    pub(super) fn insert(&mut self, asset: MeshAsset) -> Option<(MeshId, bool)> {
        let key = asset.mesh_source.clone();
        if let Some(id) = self.keys.get(&key).copied() {
            return Some((id, false));
        }

        let id = self.ids.allocate()?;
        self.meshes.insert(id, asset);
        self.keys.insert(key, id);
        Some((id, true))
    }

    pub(crate) fn get(&self, id: MeshId) -> Option<&MeshAsset> {
        self.meshes.get(&id)
    }

    pub(super) fn remove(&mut self, id: MeshId) -> Option<MeshAsset> {
        let asset = self.meshes.remove(&id)?;
        self.keys.remove(&asset.mesh_source);
        Some(asset)
    }
    #[cfg(test)]
    pub(crate) fn iter(&self) -> impl Iterator<Item = (MeshId, &MeshAsset)> {
        self.meshes.iter().map(|(id, asset)| (*id, asset))
    }

    pub(super) fn into_assets(self) -> Vec<(MeshId, MeshAsset)> {
        self.meshes.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::MeshStore;
    use crate::assets::mesh_asset::{MeshAsset, MeshDesc, MeshSource};
    use std::path::PathBuf;

    fn mesh(path: &str, submesh_index: usize) -> MeshAsset {
        MeshAsset {
            desc: MeshDesc::default(),
            mesh_source: MeshSource::File {
                path: PathBuf::from(path),
                submesh_index,
            },
        }
    }

    #[test]
    fn mesh_store_deduplicates_by_source_and_removes_key() {
        let mut store = MeshStore::default();
        let (first, inserted) = store.insert(mesh("scene.gltf", 0)).unwrap();
        assert!(inserted);

        let (duplicate, inserted) = store.insert(mesh("scene.gltf", 0)).unwrap();
        assert!(!inserted);
        assert_eq!(duplicate, first);
        assert_eq!(store.iter().count(), 1);

        assert!(store.remove(first).is_some());
        assert!(store.get(first).is_none());

        let (reinserted, inserted) = store.insert(mesh("scene.gltf", 0)).unwrap();
        assert!(inserted);
        assert_ne!(reinserted, first);
    }

    #[test]
    fn mesh_store_keeps_distinct_submeshes_separate() {
        let mut store = MeshStore::default();
        let (first, _) = store.insert(mesh("scene.gltf", 0)).unwrap();
        let (second, inserted) = store.insert(mesh("scene.gltf", 1)).unwrap();

        assert!(inserted);
        assert_ne!(first, second);
        assert_eq!(store.iter().count(), 2);
    }
}
