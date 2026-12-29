use std::collections::HashMap;
use std::path::PathBuf;

use crate::assets::IblAsset;
use crate::assets::asset_store::IblId;

#[derive(Default)]
pub struct IblStore {
    ids: crate::assets::asset_store::AssetIdAllocator<IblId>,
    ibls: HashMap<IblId, IblAsset>,
    keys: HashMap<PathBuf, IblId>,
}

impl IblStore {
    pub(super) fn insert(&mut self, asset: IblAsset) -> (IblId, bool) {
        if let Some(id) = self.keys.get(&asset.path).copied() {
            return (id, false);
        }
        let id = self.ids.allocate();
        self.keys.insert(asset.path.clone(), id);
        self.ibls.insert(id, asset);
        (id, true)
    }

    /// Returns the IBL associated with `id`, if it is registered.
    pub fn get(&self, id: IblId) -> Option<&IblAsset> {
        self.ibls.get(&id)
    }

    /// Returns the number of registered IBL assets.
    pub fn len(&self) -> usize {
        self.ibls.len()
    }

    /// Returns whether the store contains no IBL assets.
    pub fn is_empty(&self) -> bool {
        self.ibls.is_empty()
    }

    pub(super) fn remove(&mut self, id: IblId) -> Option<IblAsset> {
        let asset = self.ibls.remove(&id)?;
        self.keys.remove(&asset.path);
        Some(asset)
    }

    /// Iterates over registered IBL assets and their typed IDs.
    pub fn iter(&self) -> impl Iterator<Item = (IblId, &IblAsset)> {
        self.ibls.iter().map(|(id, asset)| (*id, asset))
    }
}
