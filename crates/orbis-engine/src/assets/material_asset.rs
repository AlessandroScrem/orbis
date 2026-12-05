use crate::assets::asset_manager::{Asset, AssetId, TypedAsset, MaterialAssetId};
use crate::assets::material_desc::MaterialDesc;

#[derive(Clone)]
pub struct MaterialAsset {
    pub desc: MaterialDesc,
    pub key: String,
}

impl Asset for MaterialAsset {
    type Key = String;

    fn key(&self) -> &Self::Key {
        &self.key
    }
    fn asset_dependencies(&self) -> Vec<AssetId> {
        self.desc.get_textures().into_iter().map(Into::into).collect()
    }
    fn estimated_size(&self) -> usize {
        MaterialDesc::estimated_size()
    }
}

impl TypedAsset for MaterialAsset {
    type Id = MaterialAssetId;
}
