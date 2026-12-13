use std::collections::HashMap;

use crate::assets::MeshAsset;
use crate::assets::asset_store::{AssetIdAllocator, MeshId};

/// Concrete CPU storage for mesh assets.
///
/// Reference counting and cross-store dependencies remain coordinated by AssetStore.
#[derive(Default)]
pub struct MeshStore {
    ids: AssetIdAllocator<MeshId>,
    meshes: HashMap<MeshId, MeshAsset>,
    keys: HashMap<crate::assets::mesh_asset::MeshSource, MeshId>,
}

impl MeshStore {
    pub(super) fn insert(&mut self, asset: MeshAsset) -> (MeshId, bool) {
        let key = asset.mesh_source.clone();
        if let Some(id) = self.keys.get(&key).copied() {
            return (id, false);
        }

        let id = self.ids.allocate();
        self.meshes.insert(id, asset);
        self.keys.insert(key, id);
        (id, true)
    }

    /// Returns the mesh associated with `id`, if it is registered.
    pub fn get(&self, id: MeshId) -> Option<&MeshAsset> {
        self.meshes.get(&id)
    }

    /// Returns the number of registered mesh assets.
    pub fn len(&self) -> usize {
        self.meshes.len()
    }

    /// Returns whether the store contains no mesh assets.
    pub fn is_empty(&self) -> bool {
        self.meshes.is_empty()
    }

    pub(super) fn remove(&mut self, id: MeshId) -> Option<MeshAsset> {
        let asset = self.meshes.remove(&id)?;
        self.keys.remove(&asset.mesh_source);
        Some(asset)
    }
    /// Iterates over registered mesh assets and their typed IDs.
    pub fn iter(&self) -> impl Iterator<Item = (MeshId, &MeshAsset)> {
        self.meshes.iter().map(|(id, asset)| (*id, asset))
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
        let (first, inserted) = store.insert(mesh("scene.gltf", 0));
        assert!(inserted);

        let (duplicate, inserted) = store.insert(mesh("scene.gltf", 0));
        assert!(!inserted);
        assert_eq!(duplicate, first);
        assert_eq!(store.iter().count(), 1);

        assert!(store.remove(first).is_some());
        assert!(store.get(first).is_none());

        let (reinserted, inserted) = store.insert(mesh("scene.gltf", 0));
        assert!(inserted);
        assert_ne!(reinserted, first);
    }

    #[test]
    fn mesh_store_keeps_distinct_submeshes_separate() {
        let mut store = MeshStore::default();
        let (first, _) = store.insert(mesh("scene.gltf", 0));
        let (second, inserted) = store.insert(mesh("scene.gltf", 1));

        assert!(inserted);
        assert_ne!(first, second);
        assert_eq!(store.iter().count(), 2);
    }
}
