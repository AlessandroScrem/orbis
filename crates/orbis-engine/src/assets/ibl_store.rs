use std::collections::HashMap;
use std::path::PathBuf;

use crate::assets::asset_store::IblId;
use crate::assets::IblAsset;

#[derive(Default)]
pub(crate) struct IblStore {
    ids: crate::assets::asset_store::AssetIdAllocator<IblId>,
    ibls: HashMap<IblId, IblAsset>,
    keys: HashMap<PathBuf, IblId>,
}

impl IblStore {
    pub(crate) fn insert(&mut self, asset: IblAsset) -> Option<(IblId, bool)> {
        if let Some(id) = self.keys.get(&asset.path).copied() {
            return Some((id, false));
        }
        let id = self.ids.allocate()?;
        self.keys.insert(asset.path.clone(), id);
        self.ibls.insert(id, asset);
        Some((id, true))
    }

    pub(crate) fn get(&self, id: IblId) -> Option<&IblAsset> {
        self.ibls.get(&id)
    }

    pub(crate) fn get_mut(&mut self, id: IblId) -> Option<&mut IblAsset> {
        self.ibls.get_mut(&id)
    }

    pub(super) fn remove(&mut self, id: IblId) -> Option<IblAsset> {
        let asset = self.ibls.remove(&id)?;
        self.keys.remove(&asset.path);
        Some(asset)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (IblId, &IblAsset)> {
        self.ibls.iter().map(|(id, asset)| (*id, asset))
    }
}
