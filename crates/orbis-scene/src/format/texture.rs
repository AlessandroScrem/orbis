use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct TextureData {
    pub pixels: Vec<u8>,
    pub size: (u32, u32),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TextureReference {
    pub texture_index: u32,
    pub tex_coord: u32,
    pub transform: Option<TextureTransformData>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TextureTransformData {
    pub offset: [f32; 2],
    pub rotation: f32,
    pub scale: [f32; 2],
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NormalTextureData {
    pub reference: TextureReference,
    pub scale: f32,
}