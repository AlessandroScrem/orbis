use crate::assets::asset_store::AssetId;
use crate::assets::material_desc::MaterialDesc;

#[derive(Clone)]
pub struct MaterialAsset {
    pub desc: MaterialDesc,
    pub key: String,
}

impl MaterialAsset {
    pub(crate) fn dependencies(&self) -> Vec<AssetId> {
        self.desc
            .get_textures()
            .into_iter()
            .map(Into::into)
            .collect()
    }

    pub(crate) fn estimated_size(&self) -> usize {
        MaterialDesc::estimated_size()
    }
}
