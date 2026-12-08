use std::{hash::Hasher, path::PathBuf, sync::Arc};

#[derive(Hash, Eq, PartialEq, Clone, Copy, Debug)]
pub enum TextureUsage {
    Albedo,
    Normal,
    MetallicRoughness,
    Emissive,
    Occlusion,
    Transmission,
    Volume,
    HDR16,
    #[allow(unused)]
    HDR32,
}

impl TextureUsage {
    pub fn color_space(self) -> ColorSpace {
        match self {
            Self::Albedo | Self::Emissive => ColorSpace::Srgba8,
            Self::Normal | Self::Occlusion | Self::MetallicRoughness | Self::Transmission | Self::Volume => ColorSpace::Rgba8,
            Self::HDR16 => ColorSpace::Rgbaf16,
            Self::HDR32 => ColorSpace::Rgbaf32,
        }
    }
}

#[derive(Default, Hash, Eq, PartialEq, Clone, Debug)]
pub enum SamplerDesc {
    #[default]
    LinearRepeat,
    LinearClampMipmap,
    NearestClamp,
    DepthComparison,
}

#[derive(Hash, Eq, PartialEq, Clone, Debug)]
pub enum TextureDesc {
    File {
        path: PathBuf,
        usage: TextureUsage,
        sampler: SamplerDesc,
        mipmaps: bool,
    },
    /// Immutable identity for decoded data. Pixel bytes live in TextureAsset,
    /// not in the store key, so they can be released after GPU upload.
    Data {
        content_hash: u128,
        size: (u32, u32),
        format: ColorSpace,
        usage: TextureUsage,
        sampler: SamplerDesc,
        mipmaps: bool,
    },
}

#[derive(Hash, Eq, PartialEq, Clone, Copy, Debug)]
pub enum ColorSpace {
    Rgbaf32,
    Rgbaf16,
    Srgba8,
    Rgba8,
    Rg32ui,
    Depth32f,
}

impl ColorSpace {
    pub fn pixel_size(&self) -> u32 {
        match self {
            Self::Rgbaf32 => 16,
            Self::Rgbaf16 | Self::Rg32ui => 8,
            Self::Depth32f | Self::Srgba8 | Self::Rgba8 => 4,
        }
    }
}

#[derive(Clone)]
pub struct TextureAsset {
    pub desc: TextureDesc,
    /// CPU pixels are kept only until the corresponding GPU texture is built.
    pub cpu_data: Option<Arc<[u8]>>,
}

impl TextureAsset {
    pub fn from_data(
        pixels: Arc<[u8]>,
        size: (u32, u32),
        format: ColorSpace,
        usage: TextureUsage,
        sampler: SamplerDesc,
        mipmaps: bool,
    ) -> Self {
        let content_hash = content_hash(&pixels);
        Self {
            desc: TextureDesc::Data {
                content_hash,
                size,
                format,
                usage,
                sampler,
                mipmaps,
            },
            cpu_data: Some(pixels),
        }
    }

    pub(crate) fn estimated_size(&self) -> usize {
        self.cpu_data.as_ref().map_or(0, |pixels| pixels.len())
    }
}

/// A 128-bit content fingerprint used as the immutable key for imported images.
/// Two independent FNV-1a streams make accidental collisions exceedingly unlikely
/// without retaining the pixel buffer in the key map.
fn content_hash(bytes: &[u8]) -> u128 {
    fn fnv1a(bytes: impl Iterator<Item = u8>, offset: u64) -> u64 {
        let mut hash = offset;
        for byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
        }
        hash
    }

    let forward = fnv1a(bytes.iter().copied(), 0xCBF2_9CE4_8422_2325);
    let reverse = fnv1a(bytes.iter().rev().copied(), 0x8422_2325_CBF2_9CE4);
    (u128::from(forward) << 64) | u128::from(reverse)
}

pub fn create_texture(path: PathBuf, usage: TextureUsage) -> TextureAsset {
    TextureAsset {
        desc: TextureDesc::File {
            path,
            usage,
            sampler: SamplerDesc::default(),
            mipmaps: true,
        },
        cpu_data: None,
    }
}

impl TextureAsset {
    pub fn from_file(path: impl Into<PathBuf>, usage: TextureUsage) -> Self {
        Self {
            desc: TextureDesc::File {
                path: path.into(),
                usage,
                mipmaps: false,
                sampler: SamplerDesc::default(),
            },
            cpu_data: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ColorSpace, SamplerDesc, TextureAsset, TextureDesc, TextureUsage};
    use std::sync::Arc;

    #[test]
    fn releasing_cpu_data_does_not_change_texture_identity() {
        let mut asset = TextureAsset::from_data(
            Arc::from([1_u8, 2, 3, 4]),
            (1, 1),
            ColorSpace::Srgba8,
            TextureUsage::Albedo,
            SamplerDesc::default(),
            true,
        );
        let key = asset.desc.clone();
        asset.cpu_data = None;

        assert_eq!(asset.desc, key);
        assert!(asset.cpu_data.is_none());
        assert!(matches!(key, TextureDesc::Data { .. }));
    }
}
