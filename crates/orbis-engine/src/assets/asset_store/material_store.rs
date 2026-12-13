use std::collections::HashMap;

use crate::assets::MaterialAsset;
use crate::assets::asset_store::MaterialId;

/// Read-only lookup and iteration over registered material assets.
///
/// Asset creation, mutation and removal are coordinated by `AssetStore`.
#[derive(Default)]
pub struct MaterialStore {
    ids: crate::assets::asset_store::AssetIdAllocator<MaterialId>,
    materials: HashMap<MaterialId, MaterialAsset>,
    keys: HashMap<String, MaterialId>,
}

impl MaterialStore {
    pub(super) fn insert(&mut self, asset: MaterialAsset) -> (MaterialId, bool) {
        if let Some(id) = self.keys.get(&asset.key).copied() {
            return (id, false);
        }
        let id = self.ids.allocate();
        self.keys.insert(asset.key.clone(), id);
        self.materials.insert(id, asset);
        (id, true)
    }

    /// Returns the material associated with `id`, if it is registered.
    pub fn get(&self, id: MaterialId) -> Option<&MaterialAsset> {
        self.materials.get(&id)
    }

    /// Returns the number of registered material assets.
    pub fn len(&self) -> usize {
        self.materials.len()
    }

    /// Returns whether the store contains no material assets.
    pub fn is_empty(&self) -> bool {
        self.materials.is_empty()
    }

    pub(super) fn get_mut(&mut self, id: MaterialId) -> Option<&mut MaterialAsset> {
        self.materials.get_mut(&id)
    }

    pub(super) fn remove(&mut self, id: MaterialId) -> Option<MaterialAsset> {
        let asset = self.materials.remove(&id)?;
        self.keys.remove(&asset.key);
        Some(asset)
    }

    /// Iterates over registered material assets and their typed IDs.
    pub fn iter(&self) -> impl Iterator<Item = (MaterialId, &MaterialAsset)> {
        self.materials.iter().map(|(id, asset)| (*id, asset))
    }
}
