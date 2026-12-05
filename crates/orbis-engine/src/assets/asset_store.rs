/// Canonical CPU asset-store name during the staged migration away from AssetManager.
///
/// The compatibility implementation remains in `asset_manager` for this first step;
/// concrete MeshStore/TextureStore/MaterialStore/IblStore implementations will replace
/// it in subsequent commits.
pub(crate) type AssetStore = crate::assets::asset_manager::AssetManager;
