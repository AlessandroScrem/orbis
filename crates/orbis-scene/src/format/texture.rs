use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct TextureData {
    pub pixels: Vec<u8>,
    pub size: (u32, u32),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TextureReference {
    pub texture_index: u32
}