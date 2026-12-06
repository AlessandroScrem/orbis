use std::path::PathBuf;

use crate::{
    BoundingBox,
    assets::{
        material_desc::{MaterialDesc, MaterialTextureSlot},
        vertexdata::MeshVertexData,
        texture_asset::TextureDesc,
    },
    ecs::components::TransformComponent,
};

/// Raw CPU data produced by an importer. All references are local to this scene.
#[derive(Default)]
pub(crate) struct LoadedScene {
    pub(crate) meshes: Vec<LoadedMesh>,
    pub(crate) materials: Vec<LoadedMaterial>,
    pub(crate) textures: Vec<LoadedTexture>,
    pub(crate) nodes: Vec<LoadedNode>,
    pub(crate) name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LoadedMeshId(pub(crate) u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LoadedMaterialId(pub(crate) u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct LoadedTextureId(pub(crate) u32);

pub(crate) struct LoadedMesh {
    pub(crate) id: LoadedMeshId,
    pub(crate) vertices: Vec<MeshVertexData>,
    pub(crate) indices: Vec<u32>,
    pub(crate) submeshes: Vec<LoadedSubMesh>,
    pub(crate) bounds: BoundingBox,
    pub(crate) source: PathBuf,
}

pub(crate) struct LoadedSubMesh {
    pub(crate) index_range: std::ops::Range<u32>,
    pub(crate) material: LoadedMaterialId,
}

pub(crate) struct LoadedMaterial {
    pub(crate) id: LoadedMaterialId,
    pub(crate) desc: MaterialDesc,
    pub(crate) key: String,
    pub(crate) textures: Vec<LoadedMaterialTexture>,
}

pub(crate) struct LoadedMaterialTexture {
    pub(crate) slot: MaterialTextureSlot,
    pub(crate) texture: LoadedTextureId,
}

pub(crate) struct LoadedTexture {
    pub(crate) id: LoadedTextureId,
    pub(crate) desc: TextureDesc,
}

/// Format-independent node in the imported scene hierarchy.
#[derive(Debug, Clone)]
pub(crate) struct LoadedNode {
    pub(crate) name: String,
    pub(crate) local_transform: TransformComponent,
    pub(crate) mesh: Option<LoadedMeshId>,
    pub(crate) children: Vec<usize>,
}
