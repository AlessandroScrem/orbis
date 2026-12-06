use crate::assets::{MeshId, PreparedAssets};
use crate::ecs::components::TransformComponent;

/// Format-independent CPU payload produced by an importer and consumed by scene spawning.
pub(crate) struct LoadedScene {
    pub(crate) assets: PreparedAssets,
    pub(crate) meshes: Vec<(LoadedMeshId, MeshId)>,
    pub(crate) nodes: Vec<LoadedNode>,
    pub(crate) name: String,
}

/// Identifies a mesh inside one loaded scene, before global AssetStore registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LoadedMeshId(pub(crate) u32);

/// Format-independent node in the imported scene hierarchy.
#[derive(Debug, Clone)]
pub(crate) struct LoadedNode {
    pub(crate) name: String,
    pub(crate) local_transform: TransformComponent,
    pub(crate) mesh: Option<LoadedMeshId>,
    pub(crate) children: Vec<usize>,
}
