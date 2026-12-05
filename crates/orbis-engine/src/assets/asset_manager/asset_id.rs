use std::{
    hash::{Hash, Hasher},
    marker::PhantomData,
};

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

use crate::ResourceId;

#[derive(Debug)]
pub struct AssetHandle<T> {
    id: ResourceId,
    marker: PhantomData<T>,
}

impl<T> AssetHandle<T> {
    pub fn new(id: ResourceId) -> Self {
        Self {
            id,
            marker: PhantomData,
        }
    }

    pub fn id(&self) -> ResourceId {
        self.id
    }
}

impl<T> Copy for AssetHandle<T> {}

impl<T> Clone for AssetHandle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> PartialEq for AssetHandle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for AssetHandle<T> {}

impl<T> Hash for AssetHandle<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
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
