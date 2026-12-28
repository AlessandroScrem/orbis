pub(crate) mod asset_store;
mod file;
mod image_decoder;
pub mod loaded_scene;
pub mod scene_registration;
pub mod vertexdata;

pub mod gltf_loader;
pub mod ibl_asset;
pub mod material_asset;
pub mod material_desc;
pub mod mesh_asset;
pub mod texture_asset;
pub(crate) mod texture_upload;

pub use self::asset_store::IblId;
pub(crate) use self::asset_store::ResourceStats;
pub use self::asset_store::{AssetId, MeshId};
pub use self::asset_store::{AssetStore, IblStore, MaterialStore, MeshStore, TextureStore};
pub use self::asset_store::{MaterialId, TextureId};
pub use self::ibl_asset::IblAsset;
pub use self::loaded_scene::{
    LoadedMaterial, LoadedMesh, LoadedNode, LoadedScene, LoadedSubMesh, LoadedTexture,
    LoadedTransform, TextureInfo,
};
pub use self::material_asset::MaterialAsset;
pub use self::mesh_asset::{MeshAsset, MeshDesc, SubMesh};
pub use self::scene_registration::{RegisteredScene, register_scene};
pub use self::texture_asset::TextureAsset;
pub use self::vertexdata::*;

impl std::fmt::Display for MaterialId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

crate::impl_debug_drop!(TextureAsset);
crate::impl_debug_drop!(MeshAsset);
crate::impl_debug_drop!(MaterialAsset);
