pub mod asset_store;
mod file;
mod image_decoder;
mod loaded_scene;
pub(crate) mod scene_registration;
mod vertexdata;

pub(crate) mod gltf_loader;
pub(crate) mod ibl_asset;
pub(crate) mod material_asset;
pub mod material_desc;
pub(crate) mod mesh_asset;
pub(crate) mod texture_asset;
pub(crate) mod texture_upload;

pub use self::asset_store::AssetStore;
pub use self::asset_store::{MaterialId, TextureId};
pub use self::asset_store::IblId;
pub(crate) use self::asset_store::{MeshId, ResourceStats};
pub(crate) use self::ibl_asset::IblAsset;
pub(crate) use self::loaded_scene::{
    LoadedMaterial, LoadedMesh, LoadedNode, LoadedScene, LoadedSubMesh, LoadedTexture, TextureInfo,
};
pub(crate) use self::material_asset::MaterialAsset;
pub(crate) use self::mesh_asset::MeshAsset;
pub(crate) use self::scene_registration::{RegisteredScene, register_scene};
pub(crate) use self::texture_asset::TextureAsset;
pub(crate) use self::vertexdata::*;

impl std::fmt::Display for MaterialId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

crate::impl_debug_drop!(TextureAsset);
crate::impl_debug_drop!(MeshAsset);
crate::impl_debug_drop!(MaterialAsset);
