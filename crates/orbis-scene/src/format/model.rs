use serde::{Deserialize, Serialize};

use super::{MaterialData, MeshData, TextureData};

const BINARY_MAGIC: &[u8; 8] = b"ORBMODL\0";
const BINARY_VERSION: u32 = 2;
const BINARY_HEADER_SIZE: usize = BINARY_MAGIC.len() + std::mem::size_of::<u32>();

#[derive(Serialize, Deserialize)]
struct ModelDataV1 {
    meshes: Vec<MeshData>,
    materials: Vec<MaterialDataV1>,
    textures: Vec<TextureData>,
}

#[derive(Serialize, Deserialize)]
struct MaterialDataV1 {
    name: String,
    base_color_factor: [f32; 4],
    alpha_mode: super::MaterialAlphaMode,
    roughness_factor: f32,
    metallic_factor: f32,
    emissive_factor: [f32; 3],
    base_color_texture: Option<super::TextureReference>,
    normal_texture: Option<super::NormalTextureData>,
    metallic_roughness_texture: Option<super::TextureReference>,
    occlusion_texture: Option<super::OcclusionTextureData>,
    emissive_texture: Option<super::TextureReference>,
}

impl From<MaterialDataV1> for MaterialData {
    fn from(material: MaterialDataV1) -> Self {
        Self {
            name: material.name,
            base_color_factor: material.base_color_factor,
            alpha_mode: material.alpha_mode,
            roughness_factor: material.roughness_factor,
            metallic_factor: material.metallic_factor,
            emissive_factor: material.emissive_factor,
            base_color_texture: material.base_color_texture,
            normal_texture: material.normal_texture,
            metallic_roughness_texture: material.metallic_roughness_texture,
            occlusion_texture: material.occlusion_texture,
            emissive_texture: material.emissive_texture,
            ior: None,
            sheen: None,
            transmission: None,
            volume: None,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ModelData {
    pub meshes: Vec<MeshData>,
    pub materials: Vec<MaterialData>,
    pub textures: Vec<TextureData>,
}

impl ModelData {
    pub fn is_binary(bytes: &[u8]) -> bool {
        bytes.starts_with(BINARY_MAGIC)
    }

    pub fn to_binary(&self) -> Result<Vec<u8>, bincode::Error> {
        let payload = bincode::serialize(self)?;
        let mut bytes = Vec::with_capacity(BINARY_HEADER_SIZE + payload.len());
        bytes.extend_from_slice(BINARY_MAGIC);
        bytes.extend_from_slice(&BINARY_VERSION.to_le_bytes());
        bytes.extend_from_slice(&payload);
        Ok(bytes)
    }

    pub fn from_binary(bytes: &[u8]) -> Result<Self, String> {
        if !Self::is_binary(bytes) {
            return Err("Invalid binary model magic".into());
        }
        if bytes.len() < BINARY_HEADER_SIZE {
            return Err("Truncated binary model header".into());
        }

        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let payload = &bytes[BINARY_HEADER_SIZE..];
        match version {
            1 => {
                let legacy: ModelDataV1 = bincode::deserialize(payload)
                    .map_err(|error| format!("Binary model v1 deserialization failed: {error}"))?;
                Ok(Self {
                    meshes: legacy.meshes,
                    materials: legacy.materials.into_iter().map(Into::into).collect(),
                    textures: legacy.textures,
                })
            }
            BINARY_VERSION => bincode::deserialize(payload)
                .map_err(|error| format!("Binary model deserialization failed: {error}")),
            _ => Err(format!("Unsupported binary model version: {version}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BoundingBox, MaterialAlphaMode, MeshGeometry, MeshSubmesh, MeshVertexData, TextureReference,
    };

    #[test]
    fn model_data_preserves_mesh_material_and_texture_data_in_binary_roundtrip() {
        let model = ModelData {
            meshes: vec![super::MeshData {
                geometry: MeshGeometry {
                    vertices: vec![MeshVertexData {
                        position: [1.0, 2.0, 3.0],
                        normal: [0.0, 1.0, 0.0],
                        tangent: [1.0, 0.0, 0.0, 1.0],
                        uv: [0.25, 0.75, 0.0, 0.0],
                    }],
                    indices: vec![0, 1, 2],
                    bounds: BoundingBox {
                        min: [0.0; 3],
                        max: [1.0; 3],
                    },
                },
                submeshes: vec![MeshSubmesh {
                    index_range: [0, 3],
                    material_index: 0,
                }],
            }],
            materials: vec![super::MaterialData {
                name: "Binary material".into(),
                base_color_factor: [0.8, 0.7, 0.6, 1.0],
                alpha_mode: MaterialAlphaMode::Opaque,
                roughness_factor: 0.4,
                metallic_factor: 0.2,
                emissive_factor: [0.1, 0.2, 0.3],
                base_color_texture: Some(TextureReference {
                    texture_index: 0,
                    tex_coord: 0,
                    transform: None,
                }),
                normal_texture: None,
                metallic_roughness_texture: None,
                occlusion_texture: None,
                emissive_texture: None,
                ior: Some(1.33),
                sheen: Some(super::super::SheenData {
                    color_factor: Some([0.1, 0.2, 0.3]),
                    roughness_factor: Some(0.4),
                }),
                transmission: Some(super::super::TransmissionData {
                    factor: 0.75,
                    texture: Some(TextureReference {
                        texture_index: 0,
                        tex_coord: 1,
                        transform: None,
                    }),
                }),
                volume: Some(super::super::VolumeData {
                    thickness_factor: 0.5,
                    attenuation_distance: 3.0,
                    attenuation_color: [0.8, 0.7, 0.6],
                    thickness_texture: Some(TextureReference {
                        texture_index: 0,
                        tex_coord: 0,
                        transform: None,
                    }),
                }),
            }],
            textures: vec![TextureData {
                pixels: (0..=255).cycle().take(1024 * 1024).collect(),
                size: (512, 512),
            }],
        };

        let serialized = model.to_binary().unwrap();
        let deserialized = ModelData::from_binary(&serialized).unwrap();

        assert!(ModelData::is_binary(&serialized));
        assert_eq!(
            deserialized.meshes[0].geometry.vertices[0].position,
            [1.0, 2.0, 3.0]
        );
        assert_eq!(deserialized.meshes[0].geometry.indices, vec![0, 1, 2]);
        assert_eq!(deserialized.meshes[0].submeshes[0].material_index, 0);
        assert_eq!(deserialized.materials[0].name, "Binary material");
        assert_eq!(deserialized.materials[0].ior, Some(1.33));
        assert_eq!(
            deserialized.materials[0]
                .sheen
                .as_ref()
                .unwrap()
                .color_factor,
            Some([0.1, 0.2, 0.3])
        );
        assert_eq!(
            deserialized.materials[0]
                .transmission
                .as_ref()
                .unwrap()
                .factor,
            0.75
        );
        assert_eq!(
            deserialized.materials[0]
                .volume
                .as_ref()
                .unwrap()
                .thickness_factor,
            0.5
        );
        assert_eq!(
            deserialized.materials[0].base_color_factor,
            [0.8, 0.7, 0.6, 1.0]
        );
        assert_eq!(
            deserialized.materials[0]
                .base_color_texture
                .as_ref()
                .unwrap()
                .texture_index,
            0
        );
        assert_eq!(deserialized.textures[0].pixels, model.textures[0].pixels);
        assert_eq!(deserialized.textures[0].size, model.textures[0].size);
        assert!(serialized.len() < model.textures[0].pixels.len() + 512);
    }

    #[test]
    fn binary_model_v1_loads_with_default_material_extensions() {
        let legacy = ModelDataV1 {
            meshes: Vec::new(),
            materials: vec![MaterialDataV1 {
                name: "Legacy material".into(),
                base_color_factor: [1.0; 4],
                alpha_mode: MaterialAlphaMode::Opaque,
                roughness_factor: 0.5,
                metallic_factor: 0.0,
                emissive_factor: [0.0; 3],
                base_color_texture: None,
                normal_texture: None,
                metallic_roughness_texture: None,
                occlusion_texture: None,
                emissive_texture: None,
            }],
            textures: Vec::new(),
        };
        let payload = bincode::serialize(&legacy).unwrap();
        let mut bytes = Vec::with_capacity(BINARY_HEADER_SIZE + payload.len());
        bytes.extend_from_slice(BINARY_MAGIC);
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&payload);

        let model = ModelData::from_binary(&bytes).unwrap();

        assert_eq!(model.materials[0].name, "Legacy material");
        assert!(model.materials[0].ior.is_none());
        assert!(model.materials[0].sheen.is_none());
        assert!(model.materials[0].transmission.is_none());
        assert!(model.materials[0].volume.is_none());
    }

    #[test]
    fn binary_model_rejects_unsupported_versions() {
        let mut serialized = ModelData {
            meshes: Vec::new(),
            materials: Vec::new(),
            textures: Vec::new(),
        }
        .to_binary()
        .unwrap();
        serialized[8..12].copy_from_slice(&3_u32.to_le_bytes());

        assert!(
            ModelData::from_binary(&serialized)
                .unwrap_err()
                .contains("Unsupported binary model version")
        );
    }
}
