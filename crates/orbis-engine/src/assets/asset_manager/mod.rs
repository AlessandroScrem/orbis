mod asset_id;
mod asset_mgr_impl;
mod asset_storage;
mod dependency_graph;
mod resource_stats;

pub(crate) use asset_mgr_impl::{AssetEventKind, AssetManager};
pub(crate) use asset_storage::{Asset, TypedAsset, TypedAssetStorage};
pub(crate) use resource_stats::ResourceStats;

pub(crate) use asset_id::{
    AssetId, AssetIdAllocator, AssetIdValue, MaterialAssetId, MaterialAssetIdAllocator,
    MeshAssetId, MeshAssetIdAllocator, TextureAssetId, TextureAssetIdAllocator,
};
