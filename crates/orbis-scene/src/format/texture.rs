use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct TextureData {
    pub pixels: Vec<u8>,
    pub size: (u32, u32),
}
