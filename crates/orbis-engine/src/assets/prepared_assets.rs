use std::ops::{Deref, DerefMut};

use crate::assets::asset_store::AssetStore;

/// CPU-side assets prepared by an importer and waiting for global registration.
///
/// The contained store is isolated from the runtime AssetStore. Importers can
/// use the same creation APIs regardless of the source file format.
#[derive(Default)]
pub(crate) struct PreparedAssets {
    store: AssetStore,
}

impl PreparedAssets {
    pub(crate) fn into_store(self) -> AssetStore {
        self.store
    }
}

impl Deref for PreparedAssets {
    type Target = AssetStore;

    fn deref(&self) -> &Self::Target {
        &self.store
    }
}

impl DerefMut for PreparedAssets {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.store
    }
}
