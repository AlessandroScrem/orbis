use serde::{Deserialize, Serialize};

use super::{NormalTextureData, OcclusionTextureData, TextureReference};

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub enum MaterialAlphaMode {
    Opaque,
    Mask { alpha_cutoff: f32 },
    Blend,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SheenData {
    #[serde(default)]
    pub color_factor: Option<[f32; 3]>,
    #[serde(default)]
    pub roughness_factor: Option<f32>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TransmissionData {
    pub factor: f32,
    #[serde(default)]
    pub texture: Option<TextureReference>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VolumeData {
    pub thickness_factor: f32,
    pub attenuation_distance: f32,
    pub attenuation_color: [f32; 3],
    #[serde(default)]
    pub thickness_texture: Option<TextureReference>,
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
    #[serde(default)]
    pub ior: Option<f32>,
    #[serde(default)]
    pub sheen: Option<SheenData>,
    #[serde(default)]
    pub transmission: Option<TransmissionData>,
    #[serde(default)]
    pub volume: Option<VolumeData>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TextureTransformData;

    #[test]
    fn legacy_ron_material_defaults_new_extension_fields() {
        let legacy = r#"(
            name: "Legacy",
            base_color_factor: [1.0, 1.0, 1.0, 1.0],
            alpha_mode: Opaque,
            roughness_factor: 0.5,
            metallic_factor: 0.0,
            emissive_factor: [0.0, 0.0, 0.0],
            base_color_texture: None,
            normal_texture: None,
            metallic_roughness_texture: None,
            occlusion_texture: None,
            emissive_texture: None,
        )"#;

        let material: MaterialData = ron::from_str(legacy).unwrap();

        assert!(material.ior.is_none());
        assert!(material.sheen.is_none());
        assert!(material.transmission.is_none());
        assert!(material.volume.is_none());
    }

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
            ior: Some(1.33),
            sheen: Some(SheenData {
                color_factor: Some([0.2, 0.4, 0.6]),
                roughness_factor: Some(0.35),
            }),
            transmission: Some(TransmissionData {
                factor: 0.8,
                texture: Some(TextureReference {
                    texture_index: 7,
                    tex_coord: 1,
                    transform: None,
                }),
            }),
            volume: Some(VolumeData {
                thickness_factor: 0.7,
                attenuation_distance: 2.5,
                attenuation_color: [0.9, 0.8, 0.7],
                thickness_texture: Some(TextureReference {
                    texture_index: 8,
                    tex_coord: 0,
                    transform: None,
                }),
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
        assert_eq!(deserialized.ior, Some(1.33));
        let sheen = deserialized.sheen.as_ref().unwrap();
        assert_eq!(sheen.color_factor, Some([0.2, 0.4, 0.6]));
        assert_eq!(sheen.roughness_factor, Some(0.35));
        let transmission = deserialized.transmission.as_ref().unwrap();
        assert_eq!(transmission.factor, 0.8);
        assert_eq!(transmission.texture.as_ref().unwrap().texture_index, 7);
        let volume = deserialized.volume.as_ref().unwrap();
        assert_eq!(volume.thickness_factor, 0.7);
        assert_eq!(volume.attenuation_distance, 2.5);
        assert_eq!(volume.attenuation_color, [0.9, 0.8, 0.7]);
        assert_eq!(volume.thickness_texture.as_ref().unwrap().texture_index, 8);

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
