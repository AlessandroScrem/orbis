use std::marker::PhantomData;

pub trait AssetIdValue: Copy {
    fn from_raw(value: u32) -> Self;
    fn into_asset_id(self) -> AssetId;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshId(u32);

impl MeshId {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl AssetIdValue for MeshId {
    fn from_raw(value: u32) -> Self { Self(value) }
    fn into_asset_id(self) -> AssetId { AssetId::Mesh(self) }
}

impl From<MeshId> for AssetId {
    fn from(id: MeshId) -> Self { Self::Mesh(id) }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaterialId(u32);

impl MaterialId {
    #[cfg(test)]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl AssetIdValue for MaterialId {
    fn from_raw(value: u32) -> Self { Self(value) }
    fn into_asset_id(self) -> AssetId { AssetId::Material(self) }
}

impl From<MaterialId> for AssetId {
    fn from(id: MaterialId) -> Self { Self::Material(id) }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureId(u32);

impl TextureId {
    #[cfg(test)]
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn raw(self) -> u32 {
        self.0
    }
}

impl AssetIdValue for TextureId {
    fn from_raw(value: u32) -> Self { Self(value) }
    fn into_asset_id(self) -> AssetId { AssetId::Texture(self) }
}

impl From<TextureId> for AssetId {
    fn from(id: TextureId) -> Self { Self::Texture(id) }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IblId(u32);

impl IblId {
    #[cfg(test)]
    pub const fn new(value: u32) -> Self { Self(value) }
    #[cfg(test)]
    pub const fn raw(self) -> u32 { self.0 }
}

impl AssetIdValue for IblId {
    fn from_raw(value: u32) -> Self { Self(value) }
    fn into_asset_id(self) -> AssetId { AssetId::Ibl(self) }
}

impl From<IblId> for AssetId {
    fn from(id: IblId) -> Self { Self::Ibl(id) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetId {
    Mesh(MeshId),
    Material(MaterialId),
    Texture(TextureId),
    Ibl(IblId),
}



#[derive(Debug)]
pub struct AssetIdAllocator<I> {
    next: Option<u32>,
    marker: PhantomData<fn() -> I>,
}

impl<I> Default for AssetIdAllocator<I> {
    fn default() -> Self {
        Self {
            next: Some(0),
            marker: PhantomData,
        }
    }
}

impl<I: AssetIdValue> AssetIdAllocator<I> {
    pub fn allocate(&mut self) -> Option<I> {
        let value = self.next?;
        self.next = value.checked_add(1);
        Some(I::from_raw(value))
    }
}

#[cfg(test)]
mod tests {
    use super::{AssetId, AssetIdAllocator, IblId, MaterialId, MeshId, TextureId};
    use std::marker::PhantomData;

    #[test]
    fn asset_ids_are_type_distinct() {
        let mesh = AssetId::Mesh(MeshId::new(0));
        let material = AssetId::Material(MaterialId::new(0));
        let texture = AssetId::Texture(TextureId::new(0));
        let ibl = AssetId::Ibl(IblId::new(0));

        assert_ne!(mesh, material);
        assert_ne!(material, texture);
        assert_ne!(mesh, texture);
        assert_ne!(ibl, texture);
    }

    #[test]
    fn asset_ids_preserve_raw_value() {
        assert_eq!(MeshId::new(42).raw(), 42);
        assert_eq!(MaterialId::new(7).raw(), 7);
        assert_eq!(TextureId::new(11).raw(), 11);
        assert_eq!(IblId::new(13).raw(), 13);
    }

    #[test]
    fn allocators_are_independent_and_start_at_zero() {
        let mut meshes = AssetIdAllocator::<MeshId>::default();
        let mut materials = AssetIdAllocator::<MaterialId>::default();
        let mut textures = AssetIdAllocator::<TextureId>::default();
        let mut ibls = AssetIdAllocator::<IblId>::default();

        assert_eq!(meshes.allocate().unwrap().raw(), 0);
        assert_eq!(meshes.allocate().unwrap().raw(), 1);
        assert_eq!(materials.allocate().unwrap().raw(), 0);
        assert_eq!(textures.allocate().unwrap().raw(), 0);
        assert_eq!(ibls.allocate().unwrap().raw(), 0);
    }

    #[test]
    fn allocator_reports_exhaustion_without_reusing_ids() {
        let mut allocator = AssetIdAllocator::<TextureId> {
            next: Some(u32::MAX),
            marker: PhantomData,
        };

        assert_eq!(allocator.allocate().unwrap().raw(), u32::MAX);
        assert!(allocator.allocate().is_none());
        assert!(allocator.allocate().is_none());
    }
}
