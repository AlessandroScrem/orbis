use image::DynamicImage;

use crate::assets::loaded_scene::{Format, LoadedTexture};

pub fn read_textures(images: &[gltf::image::Data]) -> Vec<Option<LoadedTexture>> {
    images
        .iter()
        .enumerate()
        .map(|(index, data)| image_bytes(data, index))
        .collect()
}

fn image_bytes(data: &gltf::image::Data, index: usize) -> Option<LoadedTexture> {
    log::debug!(
        "image_bytes: index={} format={:?} {}x{}",
        index,
        data.format,
        data.width,
        data.height
    );

    // Normalize every supported glTF image layout to RGBA8. LoadedScene and
    // the current GPU texture upload path deliberately use one CPU format.
    let image = match data.format {
        gltf::image::Format::R8 => {
            image::GrayImage::from_raw(data.width, data.height, data.pixels.clone())
                .map(DynamicImage::ImageLuma8)
        }
        gltf::image::Format::R8G8 => {
            image::GrayAlphaImage::from_raw(data.width, data.height, data.pixels.clone())
                .map(DynamicImage::ImageLumaA8)
        }
        gltf::image::Format::R8G8B8 => {
            image::RgbImage::from_raw(data.width, data.height, data.pixels.clone())
                .map(DynamicImage::ImageRgb8)
        }
        gltf::image::Format::R8G8B8A8 => {
            image::RgbaImage::from_raw(data.width, data.height, data.pixels.clone())
                .map(DynamicImage::ImageRgba8)
        }
        format => {
            log::warn!("Unsupported glTF image format at index {}: {:?}", index, format);
            return None;
        }
    }?;

    let rgba = image.into_rgba8();
    let size = (rgba.width(), rgba.height());

    Some(LoadedTexture {
        pixels: rgba.into_raw(),
        size,
        format: Format::R8G8B8A8,
    })
}

#[cfg(test)]
mod tests {
    use super::image_bytes;

    #[test]
    fn grayscale_r8_image_is_expanded_to_rgba8() {
        let data = gltf::image::Data {
            pixels: vec![0, 255],
            format: gltf::image::Format::R8,
            width: 2,
            height: 1,
        };

        let texture = image_bytes(&data, 0).expect("R8 image should load");

        assert_eq!(texture.size, (2, 1));
        assert_eq!(texture.pixels, vec![
            0, 0, 0, 255,
            255, 255, 255, 255,
        ]);
    }

    #[test]
    fn grayscale_alpha_r8g8_image_is_expanded_to_rgba8() {
        let data = gltf::image::Data {
            pixels: vec![64, 128],
            format: gltf::image::Format::R8G8,
            width: 1,
            height: 1,
        };

        let texture = image_bytes(&data, 0).expect("R8G8 image should load");

        assert_eq!(texture.pixels, vec![64, 64, 64, 128]);
    }

    #[test]
    fn rgb_image_is_expanded_to_rgba8() {
        let data = gltf::image::Data {
            pixels: vec![10, 20, 30],
            format: gltf::image::Format::R8G8B8,
            width: 1,
            height: 1,
        };

        let texture = image_bytes(&data, 0).expect("RGB image should load");

        assert_eq!(texture.pixels, vec![10, 20, 30, 255]);
    }
}
