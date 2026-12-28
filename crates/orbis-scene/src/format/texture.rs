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

#[derive(Debug, Serialize, Deserialize)]
pub struct OcclusionTextureData {
    pub reference: TextureReference,
    pub strength: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_data_preserves_pixels_and_dimensions_after_roundtrip() {
        let texture = TextureData {
            pixels: vec![255, 0, 0, 255, 0, 255, 0, 255],
            size: (2, 1),
        };

        let serialized = ron::to_string(&texture).unwrap();
        let deserialized: TextureData = ron::from_str(&serialized).unwrap();

        assert_eq!(deserialized.pixels, texture.pixels);
        assert_eq!(deserialized.size, texture.size);
    }

    #[test]
    fn texture_reference_preserves_coordinates_and_transform_after_roundtrip() {
        let reference = TextureReference {
            texture_index: 4,
            tex_coord: 1,
            transform: Some(TextureTransformData {
                offset: [0.25, 0.5],
                rotation: 1.0,
                scale: [2.0, 3.0],
            }),
        };

        let serialized = ron::to_string(&reference).unwrap();
        let deserialized: TextureReference = ron::from_str(&serialized).unwrap();

        assert_eq!(deserialized.texture_index, 4);
        assert_eq!(deserialized.tex_coord, 1);
        let transform = deserialized.transform.as_ref().unwrap();
        assert_eq!(transform.offset, [0.25, 0.5]);
        assert_eq!(transform.rotation, 1.0);
        assert_eq!(transform.scale, [2.0, 3.0]);

        let default_reference = TextureReference {
            texture_index: 0,
            tex_coord: 0,
            transform: None,
        };
        let serialized = ron::to_string(&default_reference).unwrap();
        let deserialized: TextureReference = ron::from_str(&serialized).unwrap();
        assert!(deserialized.transform.is_none());
    }

    #[test]
    fn normal_texture_data_preserves_scale_and_reference_after_roundtrip() {
        let normal = NormalTextureData {
            reference: TextureReference {
                texture_index: 2,
                tex_coord: 1,
                transform: None,
            },
            scale: 0.75,
        };

        let serialized = ron::to_string(&normal).unwrap();
        let deserialized: NormalTextureData = ron::from_str(&serialized).unwrap();

        assert_eq!(deserialized.reference.texture_index, 2);
        assert_eq!(deserialized.reference.tex_coord, 1);
        assert_eq!(deserialized.scale, 0.75);
    }
}
