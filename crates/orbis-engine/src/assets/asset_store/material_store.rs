use std::collections::HashMap;

use crate::assets::MaterialAsset;
use crate::assets::asset_store::MaterialId;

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

    pub fn get(&self, id: MaterialId) -> Option<&MaterialAsset> {
        self.materials.get(&id)
    }

    pub fn len(&self) -> usize {
        self.materials.len()
    }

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

    #[cfg(test)]
    pub fn iter(&self) -> impl Iterator<Item = (MaterialId, &MaterialAsset)> {
        self.materials.iter().map(|(id, asset)| (*id, asset))
    }
}
