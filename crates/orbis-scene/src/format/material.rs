use serde::{Deserialize, Serialize};

use super::{TextureReference, NormalTextureData, OcclusionTextureData};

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
    pub metallic_roughness_texture: Option<TextureReference>,
    pub occlusion_texture: Option<OcclusionTextureData>,
    pub emissive_texture: Option<TextureReference>,
}


#[cfg(test)]
mod tests {
    use super::*;
    use super::OcclusionTextureData;
    use crate::{NormalTextureData, TextureReference, TextureTransformData};

    #[test]
    fn material_data_preserves_values_and_texture_references_after_roundtrip() {
        let material = MaterialData {
            name: "NormalMapped".to_string(),
            base_color_factor: [0.8, 0.7, 0.6, 1.0],
            alpha_mode: MaterialAlphaMode::Blend,
            roughness_factor: 0.4,
            metallic_factor: 0.2,
            emissive_factor: [0.1, 0.2, 0.3],
            base_color_texture: Some(TextureReference {
                texture_index: 2,
                tex_coord: 1,
                transform: Some(TextureTransformData {
                    offset: [0.25, 0.5],
                    rotation: 1.0,
                    scale: [2.0, 3.0],
                }),
            }),
            normal_texture: Some(NormalTextureData {
                reference: TextureReference {
                    texture_index: 3,
                    tex_coord: 0,
                    transform: None,
                },
                scale: 0.75,
            }),
            metallic_roughness_texture: Some(TextureReference {
                texture_index: 4,
                tex_coord: 0,
                transform: None,
            }),
            occlusion_texture: Some(OcclusionTextureData {
                reference: TextureReference {
                    texture_index: 5,
                    tex_coord: 1,
                    transform: None,
                },
                strength: 0.6,
            }),
            emissive_texture: Some(TextureReference {
                texture_index: 6,
                tex_coord: 0,
                transform: None,
            }),
        };

        let serialized = ron::to_string(&material).unwrap();
        let deserialized: MaterialData = ron::from_str(&serialized).unwrap();

        assert_eq!(deserialized.name, material.name);
        assert_eq!(deserialized.base_color_factor, material.base_color_factor);
        assert_eq!(deserialized.alpha_mode, MaterialAlphaMode::Blend);
        assert_eq!(deserialized.roughness_factor, material.roughness_factor);
        assert_eq!(deserialized.metallic_factor, material.metallic_factor);
        assert_eq!(deserialized.emissive_factor, material.emissive_factor);

        let base_color = deserialized.base_color_texture.as_ref().unwrap();
        assert_eq!(base_color.texture_index, 2);
        assert_eq!(base_color.tex_coord, 1);
        let transform = base_color.transform.as_ref().unwrap();
        assert_eq!(transform.offset, [0.25, 0.5]);
        assert_eq!(transform.rotation, 1.0);
        assert_eq!(transform.scale, [2.0, 3.0]);

        let normal = deserialized.normal_texture.as_ref().unwrap();
        assert_eq!(normal.reference.texture_index, 3);
        assert_eq!(normal.reference.tex_coord, 0);
        assert!(normal.reference.transform.is_none());
        assert_eq!(normal.scale, 0.75);

        let metallic_roughness = deserialized.metallic_roughness_texture.as_ref().unwrap();
        assert_eq!(metallic_roughness.texture_index, 4);
        assert_eq!(metallic_roughness.tex_coord, 0);

        let occlusion = deserialized.occlusion_texture.as_ref().unwrap();
        assert_eq!(occlusion.reference.texture_index, 5);
        assert_eq!(occlusion.reference.tex_coord, 1);
        assert_eq!(occlusion.strength, 0.6);

        let emissive = deserialized.emissive_texture.as_ref().unwrap();
        assert_eq!(emissive.texture_index, 6);
        assert_eq!(emissive.tex_coord, 0);
    }
}
