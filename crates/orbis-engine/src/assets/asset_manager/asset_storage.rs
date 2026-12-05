use std::collections::HashMap;
use std::hash::Hash;

use crate::ResourceId;

pub trait Asset: Sized + 'static {
    type Key: Eq + Hash + Clone;

    fn key(&self) -> &Self::Key;

    fn dependencies(&self) -> Vec<ResourceId> {
        Vec::new()
    }

    fn estimated_size(&self) -> usize {
        0
    }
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
