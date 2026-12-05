use crate::ResourceId;
use crate::assets::asset_manager::{Asset, TypedAsset, MaterialAssetId};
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
    fn dependencies(&self) -> Vec<ResourceId> {
        self.desc.get_textures()
    }
    fn estimated_size(&self) -> usize {
        MaterialDesc::estimated_size()
    }
}

impl TypedAsset for MaterialAsset {
    type Id = MaterialAssetId;
}
