#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshAssetId(u32);

impl MeshAssetId {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaterialAssetId(u32);

impl MaterialAssetId {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureAssetId(u32);

impl TextureAssetId {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetId {
    Mesh(MeshAssetId),
    Material(MaterialAssetId),
    Texture(TextureAssetId),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_ids_are_type_distinct() {
        let mesh = AssetId::Mesh(MeshAssetId::new(0));
        let material = AssetId::Material(MaterialAssetId::new(0));
        let texture = AssetId::Texture(TextureAssetId::new(0));

        assert_ne!(mesh, material);
        assert_ne!(material, texture);
        assert_ne!(mesh, texture);
    }

    #[test]
    fn asset_ids_preserve_raw_value() {
        assert_eq!(MeshAssetId::new(42).raw(), 42);
        assert_eq!(MaterialAssetId::new(7).raw(), 7);
        assert_eq!(TextureAssetId::new(11).raw(), 11);
    }
}
