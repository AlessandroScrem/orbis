use image::DynamicImage;

use crate::assets::loaded_scene::{Format, LoadedTexture};


pub trait ToOrbisFormat {
    fn to_orbis_format(self) -> Format;
}

impl ToOrbisFormat for gltf::image::Format {
    fn to_orbis_format(self) -> Format {
        match self {
            gltf::image::Format::R8G8B8A8 => Format::R8G8B8A8,
            gltf::image::Format::R8G8B8 => Format::R8G8B8A8,
            _ => panic!("Unsupported texture format"),
        }
    }
}

pub fn read_textures(
    images: &[gltf::image::Data],
) -> Vec<Option<LoadedTexture>> {
    let mut textures = Vec::new();

    for (index, data) in images.iter().enumerate() {
        textures.push(image_bytes(data, index));
    }

    textures
}


fn image_bytes(data: &gltf::image::Data, index: usize) -> Option<LoadedTexture> {
    log::debug!(
        "image_bytes: index={} format={:?} {}x{}",
        index,
        data.format,
        data.width,
        data.height
    );

    let img = match data.format {
        gltf::image::Format::R8G8B8A8 => {
            image::RgbaImage::from_raw(data.width, data.height, data.pixels.clone())
                .map(DynamicImage::ImageRgba8)?
        }
        gltf::image::Format::R8G8B8 => {
            image::RgbImage::from_raw(data.width, data.height, data.pixels.clone())
                .map(DynamicImage::ImageRgb8)?
        }
        _ => {
            log::warn!("Unknown glTF image format: {:?}", data.format);
            return None;
        }
    };
    let rgba = img.into_rgba8();
    let (w, h) = (rgba.width(), rgba.height());

    Some(LoadedTexture {
        pixels: rgba.into_raw(),
        size: (w, h),
        format: data.format.to_orbis_format(),
    })
}
