use std::{
    hash::{Hash, Hasher},
    marker::PhantomData,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MaterialId(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureId(u32);


#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetId {
    Mesh(MeshId),
    Material(MaterialId),
    Texture(TextureId),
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
    let mesh = AssetId::Mesh(MeshId(0));
    let material = AssetId::Material(MaterialId(0));
    let texture = AssetId::Texture(TextureId(0));

    assert_ne!(mesh, material);
    assert_ne!(material, texture);
    assert_ne!(mesh, texture);
}
}
