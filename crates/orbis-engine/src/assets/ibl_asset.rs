use std::path::PathBuf;

use crate::assets::asset_manager::{Asset, AssetId, IblAssetId, TextureAssetId, TypedAsset};

#[derive(Default)]
pub struct IblAsset {
    pub path: PathBuf,
    pub hrd_id: TextureAssetId,
}

impl IblAsset {
    pub fn new(hdr_id: TextureAssetId, path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            hrd_id: hdr_id,
        }
    }
}

impl Asset for IblAsset {
    type Key = std::path::PathBuf;
    fn key(&self) -> &Self::Key {
        &self.path
    }

}

impl TypedAsset for IblAsset {
    type Id = IblAssetId;

    fn asset_dependencies(&self) -> Vec<AssetId> {
        vec![self.hrd_id.into_asset_id()]
    }
}
