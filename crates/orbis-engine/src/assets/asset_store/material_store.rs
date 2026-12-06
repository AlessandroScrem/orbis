use std::collections::HashMap;

use crate::assets::asset_store::MaterialId;
use crate::assets::MaterialAsset;

#[derive(Default)]
pub(crate) struct MaterialStore {
    ids: crate::assets::asset_store::AssetIdAllocator<MaterialId>,
    materials: HashMap<MaterialId, MaterialAsset>,
    keys: HashMap<String, MaterialId>,
}

impl MaterialStore {
    pub(super) fn insert(&mut self, asset: MaterialAsset) -> Option<(MaterialId, bool)> {
        if let Some(id) = self.keys.get(&asset.key).copied() {
            return Some((id, false));
        }
        let id = self.ids.allocate()?;
        self.keys.insert(asset.key.clone(), id);
        self.materials.insert(id, asset);
        Some((id, true))
    }

    pub(crate) fn get(&self, id: MaterialId) -> Option<&MaterialAsset> {
        self.materials.get(&id)
    }

    pub(super) fn get_mut(&mut self, id: MaterialId) -> Option<&mut MaterialAsset> {
        self.materials.get_mut(&id)
    }

    pub(super) fn remove(&mut self, id: MaterialId) -> Option<MaterialAsset> {
        let asset = self.materials.remove(&id)?;
        self.keys.remove(&asset.key);
        Some(asset)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (MaterialId, &MaterialAsset)> {
        self.materials.iter().map(|(id, asset)| (*id, asset))
    }

    pub(super) fn into_assets(self) -> Vec<(MaterialId, MaterialAsset)> {
        self.materials.into_iter().collect()
    }
}
