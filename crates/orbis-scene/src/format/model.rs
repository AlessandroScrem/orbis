use serde::{Deserialize, Serialize};

use super::{MaterialData, MeshData, TextureData};

const BINARY_MAGIC: &[u8; 8] = b"ORBMODL\\0";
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

    #[test]
    fn model_data_preserves_mesh_material_and_texture_data_in_binary_roundtrip() {
        let model = ModelData {
            meshes: Vec::new(),
            materials: Vec::new(),
            textures: vec![TextureData {
                pixels: (0..=255).cycle().take(1024 * 1024).collect(),
                size: (512, 512),
            }],
        };

        let serialized = model.to_binary().unwrap();
        let deserialized = ModelData::from_binary(&serialized).unwrap();

        assert!(ModelData::is_binary(&serialized));
        assert_eq!(deserialized.textures[0].pixels, model.textures[0].pixels);
        assert_eq!(deserialized.textures[0].size, model.textures[0].size);
        assert!(serialized.len() < model.textures[0].pixels.len() + 64);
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

        assert!(ModelData::from_binary(&serialized)
            .unwrap_err()
            .contains("Unsupported binary model version"));
    }
}
