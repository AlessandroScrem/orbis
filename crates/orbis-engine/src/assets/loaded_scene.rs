use crate::{
    BoundingBox,
    assets::{
        material_desc::{MaterialDesc, MaterialTextureSlot},
        vertexdata::MeshVertexData,
    },
    ecs::components::TransformComponent,
};

/// Raw CPU data produced by an importer. All references are local to this scene.
#[derive(Default)]
pub(crate) struct LoadedScene {
    pub(crate) meshes: Vec<LoadedMesh>,
    pub(crate) materials: Vec<LoadedMaterial>,
    pub(crate) textures: Vec<Option<LoadedTexture>>,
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
    pub(crate) name: String,
}

pub(crate) struct LoadedSubMesh {
    pub(crate) index_range: std::ops::Range<u32>,
    pub(crate) material: LoadedMaterialId,
}


/// Format-independent node in the imported scene hierarchy.
#[derive(Debug, Clone)]
pub(crate) struct LoadedNode {
    pub(crate) name: String,
    pub(crate) local_transform: TransformComponent,
    pub(crate) mesh: Option<LoadedMeshId>,
    pub(crate) children: Vec<usize>,
}

#[derive(Debug, PartialEq)]
pub enum Format {
    R8G8B8A8,
    R8G8B8,
}

pub(crate) struct LoadedTexture {
    pub pixels: Vec<u8>,
    pub size: (u32, u32),
    pub format: Format,
}


#[derive(Default, Clone, Debug)]
pub enum AlphaMode {
    #[default]
    Opaque,
    Blend,
    Mask {
        alpha_cutoff: f32,
    },
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct SheenExt {
    #[serde(rename = "sheenColorFactor")]
    pub color_factor: Option<[f32; 3]>,

    #[serde(rename = "sheenRoughnessFactor")]
    pub roughness_factor: Option<f32>,
}

#[derive(Default, Debug, Clone)]
pub struct TextureTransform {
    pub offset: [f32; 2],
    pub rotation: f32,
    pub scale: [f32; 2],
}

#[derive(Default, Debug, Clone)]
pub struct TextureInfo {
    pub id: u32,
    pub transform: Option<TextureTransform>,
    pub tex_coord: u32,
}

#[derive(Default, Debug, Clone)]
pub struct TransmissionExt {
    pub factor: f32,
    pub texture: Option<TextureInfo>,
}

#[derive(Default, Debug, Clone)]
pub struct VolumeExt {
    pub thickness_factor: f32,
    pub attenuation_distance: f32,
    pub attenuation_color: [f32; 3],
    pub thickness_texture: Option<TextureInfo>,
}

#[derive(Default, Debug, Clone)]
pub struct LoadedMaterial {
    pub name: String,
    pub base_color_factor: [f32; 4],
    pub alpha_mode: AlphaMode,
    pub roughness_factor: f32,
    pub metallic_factor: f32,
    pub emissive_factor: [f32; 3],
    pub ior: Option<f32>,
    pub sheen: Option<SheenExt>,
    pub transmission: Option<TransmissionExt>,
    pub volume: Option<VolumeExt>,
    pub base_texture: Option<TextureInfo>,
    pub normal_texture: Option<(TextureInfo, f32)>,
    pub metallic_roughness_texture: Option<TextureInfo>,
    pub occlusion_texture: Option<(TextureInfo, f32)>,
    pub emissive_texture: Option<TextureInfo>,
}



