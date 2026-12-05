use std::collections::HashMap;

use crate::assets::asset_manager::{AssetIdAllocator, TextureId};
use crate::assets::TextureAsset;

/// Concrete CPU storage for texture assets.
///
/// Reference counting and cross-store dependencies remain coordinated by AssetStore.
#[derive(Default)]
pub(crate) struct TextureStore {
    ids: AssetIdAllocator<TextureId>,
    textures: HashMap<TextureId, TextureAsset>,
    keys: HashMap<super::texture_asset::TextureDesc, TextureId>,
}

impl TextureStore {
    pub(crate) fn insert(&mut self, asset: TextureAsset) -> Option<(TextureId, bool)> {
        let key = asset.desc.clone();
        if let Some(id) = self.keys.get(&key).copied() {
            return Some((id, false));
        }

        let id = self.ids.allocate()?;
        self.textures.insert(id, asset);
        self.keys.insert(key, id);
        Some((id, true))
    }

    pub(crate) fn get(&self, id: TextureId) -> Option<&TextureAsset> {
        self.textures.get(&id)
    }

    pub(crate) fn get_mut(&mut self, id: TextureId) -> Option<&mut TextureAsset> {
        self.textures.get_mut(&id)
    }

    pub(crate) fn remove(&mut self, id: TextureId) -> Option<TextureAsset> {
        let asset = self.textures.remove(&id)?;
        self.keys.remove(&asset.desc);
        Some(asset)
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (TextureId, &TextureAsset)> {
        self.textures.iter().map(|(id, asset)| (*id, asset))
    }
}
