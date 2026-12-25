use super::file;
use crate::assets::texture_asset::{ColorSpace, TextureDesc};
use crate::prelude::*;

use super::image_decoder::{
    decode_image_rgbaf32, decode_stb_image_rgaba8, decode_stb_image_rgbaf16,
};

#[derive(Clone)]
pub struct TextureData {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub format: ColorSpace,
}

pub fn load_and_decode(
    desc: TextureDesc,
    cpu_data: Option<Vec<u8>>,
) -> Result<TextureData, Option<Vec<u8>>> {
    match desc {
        TextureDesc::Data { size, format, .. } => {
            let Some(pixels) = cpu_data else {
                return Err(None);
            };
            let Some(expected) = size
                .0
                .checked_mul(size.1)
                .and_then(|pixels| pixels.checked_mul(format.pixel_size()))
                .map(|size| size as usize)
            else {
                return Err(Some(pixels));
            };
            if pixels.len() != expected {
                return Err(Some(pixels));
            }
            Ok(TextureData {
                width: size.0,
                height: size.1,
                pixels,
                format,
            })
        }
        TextureDesc::File { path, usage, .. } => {
            let color_space = usage.color_space();
            trace!("read texture {:?}", path.as_path());
            let buffer = match file::read_bytes(&path) {
                Ok(buffer) => buffer,
                Err(error) => {
                    warn!("Failed to load texture '{}': {}", path.display(), error);
                    return Err(None);
                }
            };

            let decoded = match color_space {
                ColorSpace::Rgba8 | ColorSpace::Srgba8 => decode_stb_image_rgaba8(&buffer),
                ColorSpace::Rgbaf16 => decode_stb_image_rgbaf16(&buffer),
                ColorSpace::Rgbaf32 => decode_image_rgbaf32(&buffer),
                ColorSpace::Rg32ui => unimplemented!(),
                ColorSpace::Depth32f => unimplemented!(),
            };
            let (pixels, width, height) = match decoded {
                Ok(decoded) => decoded,
                Err(error) => {
                    warn!("Failed to decode texture '{}': {}", path.display(), error);
                    return Err(None);
                }
            };

            Ok(TextureData {
                format: color_space,
                width,
                height,
                pixels,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::load_and_decode;
    use crate::assets::texture_asset::{ColorSpace, SamplerDesc, TextureAsset, TextureUsage};

    #[test]
    fn in_memory_texture_data_is_returned_without_file_io() {
        let mut asset = TextureAsset::from_data(
            vec![1_u8, 2, 3, 4],
            (1, 1),
            ColorSpace::Srgba8,
            TextureUsage::Albedo,
            SamplerDesc::default(),
            true,
        );
        let cpu_data = asset.cpu_data.take();
        let data =
            load_and_decode(asset.desc.clone(), cpu_data).expect("in-memory texture should decode");

        assert_eq!((data.width, data.height), (1, 1));
        assert_eq!(data.pixels, vec![1, 2, 3, 4]);
        assert_eq!(data.format, ColorSpace::Srgba8);
    }

    #[test]
    fn in_memory_texture_without_cpu_payload_cannot_be_uploaded() {
        let asset = TextureAsset::from_data(
            vec![1_u8, 2, 3, 4],
            (1, 1),
            ColorSpace::Srgba8,
            TextureUsage::Albedo,
            SamplerDesc::default(),
            true,
        );
        assert!(matches!(
            load_and_decode(asset.desc.clone(), None),
            Err(None)
        ));
    }
}
