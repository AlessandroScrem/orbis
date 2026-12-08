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

pub fn load_and_decode(desc: TextureDesc) -> Option<TextureData> {
    match desc {
        TextureDesc::Data { pixels, size, format, .. } => {
            let expected = size.0.checked_mul(size.1)?
                .checked_mul(format.pixel_size())? as usize;
            if pixels.len() != expected {
                return None;
            }
            Some(TextureData {
                width: size.0,
                height: size.1,
                pixels: pixels.to_vec(),
                format,
            })
        },
        TextureDesc::File { path, usage, .. } => {
            let color_space = usage.color_space();
            trace!("read texture {:?}", path.as_path());
            let buffer = file::read_bytes(path).ok()?;

            let (pixels, width, height) = match color_space {
                ColorSpace::Rgba8 | ColorSpace::Srgba8 => decode_stb_image_rgaba8(&buffer).ok()?,
                ColorSpace::Rgbaf16 => decode_stb_image_rgbaf16(&buffer).ok()?,
                ColorSpace::Rgbaf32 => decode_image_rgbaf32(&buffer).ok()?,
                ColorSpace::Rg32ui => unimplemented!(),
                ColorSpace::Depth32f => unimplemented!(),
            };

            Some(TextureData { format: color_space, width, height, pixels })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::load_and_decode;
    use crate::assets::texture_asset::{ColorSpace, SamplerDesc, TextureDesc, TextureUsage};

    #[test]
    fn in_memory_texture_data_is_returned_without_file_io() {
        let data = load_and_decode(TextureDesc::Data {
            pixels: std::sync::Arc::<[u8]>::from(vec![1_u8, 2, 3, 4]),
            size: (1, 1),
            format: ColorSpace::Srgba8,
            usage: TextureUsage::Albedo,
            sampler: SamplerDesc::default(),
            mipmaps: true,
        }).expect("in-memory texture should decode");

        assert_eq!((data.width, data.height), (1, 1));
        assert_eq!(data.pixels, vec![1, 2, 3, 4]);
        assert_eq!(data.format, ColorSpace::Srgba8);
    }
}
