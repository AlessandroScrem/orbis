use std::path::PathBuf;

use crate::assets::asset_store::{AssetId, TextureId};

pub struct IblAsset {
    pub path: PathBuf,
    pub hrd_id: TextureId,
}

impl IblAsset {
    pub fn new(hdr_id: TextureId, path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            hrd_id: hdr_id,
        }
    }
}

impl IblAsset {
    pub(crate) fn dependencies(&self) -> Vec<AssetId> {
        vec![self.hrd_id.into()]
    }

    pub(crate) fn estimated_size(&self) -> usize {
        0
    }
}
