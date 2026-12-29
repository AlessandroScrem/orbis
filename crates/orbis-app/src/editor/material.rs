#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MaterialId(u32);

impl MaterialId {
    pub const fn from_raw(value: u32) -> Self {
        Self(value)
    }
    pub const fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextureId(u32);

impl TextureId {
    pub const fn from_raw(value: u32) -> Self {
        Self(value)
    }
    pub const fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IblId(u32);

impl IblId {
    pub const fn from_raw(value: u32) -> Self {
        Self(value)
    }
    pub const fn raw(self) -> u32 {
        self.0
    }
}

pub const MATERIAL_TEXTURE_COUNT: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialTextureSlot {
    BaseColor = 0,
    Normal = 1,
    MetallicRoughness = 2,
    Emissive = 3,
    Occlusion = 4,
    Transmission = 5,
    Volume = 6,
}

impl MaterialTextureSlot {
    pub const ALL: [Self; MATERIAL_TEXTURE_COUNT] = [
        Self::BaseColor,
        Self::Normal,
        Self::MetallicRoughness,
        Self::Emissive,
        Self::Occlusion,
        Self::Transmission,
        Self::Volume,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BaseColor => "Base Color",
            Self::Normal => "Normal",
            Self::MetallicRoughness => "Metallic Roughness",
            Self::Emissive => "Emissive",
            Self::Occlusion => "Occlusion",
            Self::Transmission => "Transmission",
            Self::Volume => "Volume",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureTransform {
    pub offset: [f32; 2],
    pub rotation: f32,
    pub scale: [f32; 2],
}

impl Default for TextureTransform {
    fn default() -> Self {
        Self {
            offset: [0.0; 2],
            rotation: 0.0,
            scale: [1.0; 2],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MaterialTexture {
    pub texture: Option<TextureId>,
    pub coord: u32,
    pub transform: Option<TextureTransform>,
    pub enabled: bool,
}

impl Default for MaterialTexture {
    fn default() -> Self {
        MaterialTexture::new()
    }
}
impl MaterialTexture {
    fn new() -> Self {
        Self {
            texture: None,
            coord: 0,
            transform: None,
            enabled: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextureSet {
    slots: [MaterialTexture; MATERIAL_TEXTURE_COUNT],
}

impl TextureSet {
    pub fn get(&self, slot: MaterialTextureSlot) -> &MaterialTexture {
        &self.slots[slot as usize]
    }

    pub fn get_mut(&mut self, slot: MaterialTextureSlot) -> &mut MaterialTexture {
        &mut self.slots[slot as usize]
    }
}

#[derive(Default, Copy, Clone, Debug, PartialEq)]
pub enum AlphaMode {
    #[default]
    Opaque,
    Mask {
        alpha_cutoff: f32,
    },
    Blend,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Volume {
    pub thickness_factor: f32,
    pub attenuation_distance: f32,
    pub attenuation_color: [f32; 3],
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Transmission {
    pub factor: f32,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Sheen {
    pub color_factor: [f32; 3],
    pub roughness_factor: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MaterialDesc {
    pub name: String,
    pub texture_set: TextureSet,
    pub alpha_mode: AlphaMode,
    pub base_color_factor: [f32; 4],
    pub emissive_factor: [f32; 4],
    pub roughness_factor: f32,
    pub metallic_factor: f32,
    pub normal_scale: f32,
    pub occlusion_strength: f32,
    pub transmission: Option<Transmission>,
    pub volume: Option<Volume>,
    pub ior: f32,
    pub sheen: Option<Sheen>,
}

impl Default for MaterialDesc {
    fn default() -> Self {
        Self {
            name: String::new(),
            texture_set: TextureSet::default(),
            alpha_mode: AlphaMode::default(),
            base_color_factor: [1.0; 4],
            emissive_factor: [0.0; 4],
            roughness_factor: 1.0,
            metallic_factor: 1.0,
            normal_scale: 1.0,
            occlusion_strength: 1.0,
            transmission: None,
            volume: None,
            ior: 1.5,
            sheen: None,
        }
    }
}

impl MaterialDesc {
    pub fn texture(&self, slot: MaterialTextureSlot) -> Option<TextureId> {
        self.texture_set.get(slot).texture
    }

    pub fn uvtransform(&self, slot: MaterialTextureSlot) -> Option<TextureTransform> {
        self.texture_set.get(slot).transform
    }

    pub fn uvtransform_mut(&mut self, slot: MaterialTextureSlot) -> Option<&mut TextureTransform> {
        self.texture_set.get_mut(slot).transform.as_mut()
    }

    pub fn texture_coord(&self, slot: MaterialTextureSlot) -> u32 {
        self.texture_set.get(slot).coord
    }

    pub fn slot_get(&self, slot: MaterialTextureSlot) -> bool {
        self.texture_set.get(slot).enabled
    }

    pub fn slot_set(&mut self, slot: MaterialTextureSlot, enabled: bool) {
        self.texture_set.get_mut(slot).enabled = enabled;
    }

    pub fn set_texture(
        &mut self,
        id: Option<TextureId>,
        slot: MaterialTextureSlot,
        coord: u32,
        transform: Option<TextureTransform>,
    ) {
        let target = self.texture_set.get_mut(slot);
        target.texture = id;
        target.coord = coord;
        target.transform = transform;
        target.enabled = id.is_some();
    }

    pub fn clear_texture(&mut self, slot: MaterialTextureSlot) {
        let target = self.texture_set.get_mut(slot);
        target.texture = None;
        target.enabled = false;
    }

    pub fn get_textures(&self) -> Vec<TextureId> {
        self.texture_set
            .slots
            .iter()
            .filter_map(|slot| slot.texture)
            .collect()
    }
}
