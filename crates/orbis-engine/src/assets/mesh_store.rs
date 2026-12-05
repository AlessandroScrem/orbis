use std::collections::HashMap;

use crate::assets::asset_manager::{AssetIdAllocator, MeshId};
use crate::assets::MeshAsset;

/// Concrete CPU storage for mesh assets.
///
/// Reference counting and cross-store dependencies remain coordinated by AssetStore.
#[derive(Default)]
pub(crate) struct MeshStore {
    ids: AssetIdAllocator<MeshId>,
    meshes: HashMap<MeshId, MeshAsset>,
    keys: HashMap<super::mesh_asset::MeshSource, MeshId>,
}

impl MeshStore {
    pub(crate) fn insert(&mut self, asset: MeshAsset) -> Option<(MeshId, bool)> {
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

    pub(crate) fn get_mut(&mut self, id: MeshId) -> Option<&mut MeshAsset> {
        self.meshes.get_mut(&id)
    }

    pub(crate) fn remove(&mut self, id: MeshId) -> Option<MeshAsset> {
        let asset = self.meshes.remove(&id)?;
        self.keys.remove(&asset.mesh_source);
        Some(asset)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (MeshId, &MeshAsset)> {
        self.meshes.iter().map(|(id, asset)| (*id, asset))
    }
}
