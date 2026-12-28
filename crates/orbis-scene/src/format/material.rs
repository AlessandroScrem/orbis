use serde::{Deserialize, Serialize};

use super::{TextureReference, NormalTextureData};

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum MaterialAlphaMode {
    Opaque,
    Blend
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MaterialData {
    pub name: String,
    pub base_color_factor: [f32; 4],
    pub alpha_mode: MaterialAlphaMode,
    pub roughness_factor: f32,
    pub metallic_factor: f32,
    pub emissive_factor: [f32; 3],
    pub base_color_texture: Option<TextureReference>,
    pub normal_texture: Option<NormalTextureData>,
}
