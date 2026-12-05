use std::collections::HashMap;
use std::hash::Hash;

use crate::ResourceId;

use super::asset_id::{AssetId, AssetIdAllocator, AssetIdValue};

pub trait Asset: Sized + 'static {
    type Key: Eq + Hash + Clone;

    fn key(&self) -> &Self::Key;

    fn dependencies(&self) -> Vec<ResourceId> {
        Vec::new()
    }

    /// Returns dependencies in the shared typed ID space.
    /// The default implementation preserves the legacy ResourceId API.
    fn asset_dependencies(&self) -> Vec<AssetId> {
        self.dependencies().into_iter().map(AssetId::from).collect()
    }

    fn estimated_size(&self) -> usize {
        0
    }
}

/// Asset type whose storage uses a dedicated, strongly typed ID.
pub trait TypedAsset: Asset {
    type Id: AssetIdValue + Eq + Hash;
}

#[derive(Debug)]
struct Slot<T> {
    version: u32,
    value: T,
}

pub struct AssetStorage<T: Asset, I = ResourceId> {
    slots: HashMap<I, Slot<T>>,
}

impl<T: Asset, I> Default for AssetStorage<T, I> {
    fn default() -> Self {
        Self {
            slots: HashMap::new(),
        }
    }
}

impl<T: Asset, I: Copy + Eq + Hash> AssetStorage<T, I> {
    pub fn insert(&mut self, id: I, asset: T) {
        debug_assert!(!self.slots.contains_key(&id));

        self.slots.insert(
            id,
            Slot {
                version: 0,
                value: asset,
            },
        );
    }

    pub fn get_mut(&mut self, id: I) -> Option<&mut T> {
        let slot = self.slots.get_mut(&id)?;
        slot.version = slot.version.wrapping_add(1);
        Some(&mut slot.value)
    }

    pub fn remove_by_id(&mut self, id: I) -> usize {
        self.slots
            .remove(&id)
            .map_or(0, |slot| slot.value.estimated_size())
    }

    pub fn iter(&self) -> impl Iterator<Item = (I, &T)> {
        self.slots.iter().map(|(id, slot)| (*id, &slot.value))
    }

    pub fn get_by_id(&self, id: I) -> Option<&T> {
        self.slots.get(&id).map(|slot| &slot.value)
    }
}

/// Standalone typed storage. The existing AssetManager remains ResourceId-based
/// until its dependency graph and event API are migrated together.
pub struct TypedAssetStorage<T: TypedAsset> {
    ids: AssetIdAllocator<T::Id>,
    storage: AssetStorage<T, T::Id>,
}

impl<T: TypedAsset> Default for TypedAssetStorage<T> {
    fn default() -> Self {
        Self {
            ids: AssetIdAllocator::default(),
            storage: AssetStorage::default(),
        }
    }
}

impl<T: TypedAsset> TypedAssetStorage<T> {
    pub fn insert(&mut self, asset: T) -> Option<T::Id> {
        let id = self.ids.allocate()?;
        self.storage.insert(id, asset);
        Some(id)
    }

    pub fn get(&self, id: T::Id) -> Option<&T> {
        self.storage.get_by_id(id)
    }

    pub fn get_mut(&mut self, id: T::Id) -> Option<&mut T> {
        self.storage.get_mut(id)
    }

    pub fn remove(&mut self, id: T::Id) -> usize {
        self.storage.remove_by_id(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (T::Id, &T)> {
        self.storage.iter()
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::asset_manager::TextureAssetId;

    struct TestTexture {
        key: String,
    }

    impl Asset for TestTexture {
        type Key = String;

        fn key(&self) -> &Self::Key {
            &self.key
        }
    }

    impl TypedAsset for TestTexture {
        type Id = TextureAssetId;
    }

    #[test]
    fn typed_storage_allocates_and_uses_typed_ids() {
        let mut storage = TypedAssetStorage::<TestTexture>::default();

        let first = storage.insert(TestTexture { key: "first".into() }).unwrap();
        let second = storage.insert(TestTexture { key: "second".into() }).unwrap();

        assert_eq!(first.raw(), 0);
        assert_eq!(second.raw(), 1);
        assert_eq!(storage.get(first).unwrap().key, "first");
        assert_eq!(storage.get(second).unwrap().key, "second");

        assert_eq!(storage.remove(first), 0);
        assert!(storage.get(first).is_none());
        assert!(storage.get(second).is_some());
    }
}
