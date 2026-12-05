mod asset_id;
mod asset_mgr_impl;
mod asset_storage;
mod dependency_graph;
mod resource_stats;

pub(crate) use asset_mgr_impl::{AssetEventKind, AssetManager, GroupedEvents, TypedAssetEvent};
pub(crate) use asset_storage::{Asset, TypedAsset};
pub(crate) use resource_stats::ResourceStats;

pub(crate) use asset_id::{AssetId, IblAssetId, MaterialAssetId, MeshAssetId, TextureAssetId};
