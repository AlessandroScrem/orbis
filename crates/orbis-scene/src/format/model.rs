use serde::{Deserialize, Serialize};

use super::{MaterialData, MeshData, TextureData};

const BINARY_MAGIC: &[u8; 8] = b"ORBMODL\0";
const BINARY_VERSION: u32 = 1;
const BINARY_HEADER_SIZE: usize = BINARY_MAGIC.len() + std::mem::size_of::<u32>();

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
        if version != BINARY_VERSION {
            return Err(format!("Unsupported binary model version: {version}"));
        }

        bincode::deserialize(&bytes[BINARY_HEADER_SIZE..])
            .map_err(|error| format!("Binary model deserialization failed: {error}"))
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
    fn binary_model_rejects_unsupported_versions() {
        let mut serialized = ModelData {
            meshes: Vec::new(),
            materials: Vec::new(),
            textures: Vec::new(),
        }
        .to_binary()
        .unwrap();
        serialized[8..12].copy_from_slice(&2_u32.to_le_bytes());

        assert!(
            ModelData::from_binary(&serialized)
                .unwrap_err()
                .contains("Unsupported binary model version")
        );
    }
}
