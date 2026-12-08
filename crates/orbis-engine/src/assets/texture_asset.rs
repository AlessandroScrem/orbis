use std::{path::PathBuf, sync::Arc};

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
            Self::Albedo | Self::Emissive | Self::Transmission => ColorSpace::Srgba8,
            Self::Normal | Self::Occlusion | Self::MetallicRoughness | Self::Volume => ColorSpace::Rgba8,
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
    /// Decoded image data. Arc equality/hash compares the full pixel payload,
    /// so the store deduplicates by exact content rather than by a lossy hash.
    Data {
        pixels: Arc<[u8]>,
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
}

impl TextureAsset {
    pub(crate) fn estimated_size(&self) -> usize {
        match &self.desc {
            TextureDesc::File { .. } => 0,
            TextureDesc::Data { pixels, .. } => pixels.len(),
        }
    }
}

pub fn create_texture(path: PathBuf, usage: TextureUsage) -> TextureAsset {
    TextureAsset {
        desc: TextureDesc::File {
            path,
            usage,
            sampler: SamplerDesc::default(),
            mipmaps: true,
        },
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
        }
    }
}
