use std::marker::PhantomData;

use crate::ResourceId;

pub trait AssetIdValue: Copy {
    fn from_raw(value: u32) -> Self;
    fn into_asset_id(self) -> AssetId;
}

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

impl AssetIdValue for MeshAssetId {
    fn from_raw(value: u32) -> Self { Self(value) }
    fn into_asset_id(self) -> AssetId { AssetId::Mesh(self) }
}

impl From<MeshAssetId> for AssetId {
    fn from(id: MeshAssetId) -> Self { Self::Mesh(id) }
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

impl AssetIdValue for MaterialAssetId {
    fn from_raw(value: u32) -> Self { Self(value) }
    fn into_asset_id(self) -> AssetId { AssetId::Material(self) }
}

impl From<MaterialAssetId> for AssetId {
    fn from(id: MaterialAssetId) -> Self { Self::Material(id) }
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

impl AssetIdValue for TextureAssetId {
    fn from_raw(value: u32) -> Self { Self(value) }
    fn into_asset_id(self) -> AssetId { AssetId::Texture(self) }
}

impl From<TextureAssetId> for AssetId {
    fn from(id: TextureAssetId) -> Self { Self::Texture(id) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct IblAssetId(u32);

impl IblAssetId {
    pub const fn new(value: u32) -> Self { Self(value) }
    pub const fn raw(self) -> u32 { self.0 }
}

impl AssetIdValue for IblAssetId {
    fn from_raw(value: u32) -> Self { Self(value) }
    fn into_asset_id(self) -> AssetId { AssetId::Ibl(self) }
}

impl From<IblAssetId> for AssetId {
    fn from(id: IblAssetId) -> Self { Self::Ibl(id) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetId {
    Mesh(MeshAssetId),
    Material(MaterialAssetId),
    Texture(TextureAssetId),
    Ibl(IblAssetId),
    /// Transitional wrapper for assets still managed through ResourceId.
    Resource(ResourceId),
}

impl From<ResourceId> for AssetId {
    fn from(id: ResourceId) -> Self {
        Self::Resource(id)
    }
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

pub type MeshAssetIdAllocator = AssetIdAllocator<MeshAssetId>;
pub type MaterialAssetIdAllocator = AssetIdAllocator<MaterialAssetId>;
pub type TextureAssetIdAllocator = AssetIdAllocator<TextureAssetId>;
pub type IblAssetIdAllocator = AssetIdAllocator<IblAssetId>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_ids_are_type_distinct() {
        let mesh = AssetId::Mesh(MeshAssetId::new(0));
        let material = AssetId::Material(MaterialAssetId::new(0));
        let texture = AssetId::Texture(TextureAssetId::new(0));
        let ibl = AssetId::Ibl(IblAssetId::new(0));

        assert_ne!(mesh, material);
        assert_ne!(material, texture);
        assert_ne!(mesh, texture);
        assert_ne!(ibl, texture);
    }

    #[test]
    fn asset_ids_preserve_raw_value() {
        assert_eq!(MeshAssetId::new(42).raw(), 42);
        assert_eq!(MaterialAssetId::new(7).raw(), 7);
        assert_eq!(TextureAssetId::new(11).raw(), 11);
    }

    #[test]
    fn allocators_are_independent_and_start_at_zero() {
        let mut meshes = MeshAssetIdAllocator::default();
        let mut materials = MaterialAssetIdAllocator::default();
        let mut textures = TextureAssetIdAllocator::default();
        let mut ibls = IblAssetIdAllocator::default();

        assert_eq!(meshes.allocate().unwrap().raw(), 0);
        assert_eq!(meshes.allocate().unwrap().raw(), 1);
        assert_eq!(materials.allocate().unwrap().raw(), 0);
        assert_eq!(textures.allocate().unwrap().raw(), 0);
        assert_eq!(ibls.allocate().unwrap().raw(), 0);
    }

    #[test]
    fn allocator_reports_exhaustion_without_reusing_ids() {
        let mut allocator = AssetIdAllocator::<TextureAssetId> {
            next: Some(u32::MAX),
            marker: PhantomData,
        };

        assert_eq!(allocator.allocate().unwrap().raw(), u32::MAX);
        assert!(allocator.allocate().is_none());
        assert!(allocator.allocate().is_none());
    }
}
