use crate::{BoundingBox, assets::vertexdata::MeshVertexData};

/// Raw CPU data produced by an importer. References are vector indices local to this scene.
#[derive(Default)]
pub struct LoadedScene {
    pub meshes: Vec<LoadedMesh>,
    pub materials: Vec<LoadedMaterial>,
    pub textures: Vec<Option<LoadedTexture>>,
    pub nodes: Vec<LoadedNode>,
    pub name: String,
}

pub struct LoadedMesh {
    pub vertices: Vec<MeshVertexData>,
    pub indices: Vec<u32>,
    pub submeshes: Vec<LoadedSubMesh>,
    pub bounds: BoundingBox,
    pub name: String,
}

pub struct LoadedSubMesh {
    pub index_range: std::ops::Range<u32>,
    pub material: usize,
}


/// Engine-neutral transform data produced by an asset importer.
#[derive(Debug, Clone)]
pub struct LoadedTransform {
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
}

impl Default for LoadedTransform {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            rotation: [0.0; 3],
            scale: [1.0; 3],
        }
    }
}

impl LoadedTransform {
    pub fn from_gltf(node: &gltf::Node<'_>) -> Self {
        let (position, rotation, scale) = node.transform().decomposed();
        let quaternion = cgmath::Quaternion::new(
            rotation[3],
            rotation[0],
            rotation[1],
            rotation[2],
        );
        let euler = cgmath::Euler::from(quaternion);
        Self {
            position,
            rotation: [euler.x.0, euler.y.0, euler.z.0],
            scale,
        }
    }
}

/// Format-independent node in the imported scene hierarchy.
#[derive(Debug, Clone)]
pub struct LoadedNode {
    pub name: String,
    pub local_transform: LoadedTransform,
    pub mesh: Option<usize>,
    pub children: Vec<usize>,
}

pub struct LoadedTexture {
    pub pixels: Vec<u8>,
    pub size: (u32, u32),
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
    /// Index into LoadedScene::textures (glTF image index).
    pub image_index: usize,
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
