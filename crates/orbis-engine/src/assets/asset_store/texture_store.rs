use std::collections::HashMap;

use crate::assets::TextureAsset;
use crate::assets::asset_store::{AssetIdAllocator, TextureId};
use crate::assets::texture_asset::TextureDesc;

/// Concrete CPU storage for texture assets.
///
/// Reference counting and cross-store dependencies remain coordinated by AssetStore.
#[derive(Default)]
pub struct TextureStore {
    ids: AssetIdAllocator<TextureId>,
    textures: HashMap<TextureId, TextureAsset>,
    keys: HashMap<TextureDesc, TextureId>,
}

impl TextureStore {
    pub(super) fn insert(&mut self, asset: TextureAsset) -> (TextureId, bool) {
        let key = asset.desc.clone();
        if let Some(id) = self.keys.get(&key).copied() {
            return (id, false);
        }

        let id = self.ids.allocate();
        self.textures.insert(id, asset);
        self.keys.insert(key, id);
        (id, true)
    }

    /// Returns the texture associated with `id`, if it is registered.
    pub fn get(&self, id: TextureId) -> Option<&TextureAsset> {
        self.textures.get(&id)
    }

    /// Returns the number of registered texture assets.
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Returns whether the store contains no texture assets.
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }

    pub(super) fn get_mut(&mut self, id: TextureId) -> Option<&mut TextureAsset> {
        self.textures.get_mut(&id)
    }

    pub(super) fn remove(&mut self, id: TextureId) -> Option<TextureAsset> {
        let asset = self.textures.remove(&id)?;
        self.keys.remove(&asset.desc);
        Some(asset)
    }

    /// Iterates over registered texture assets and their typed IDs.
    pub fn iter(&self) -> impl Iterator<Item = (TextureId, &TextureAsset)> {
        self.textures.iter().map(|(id, asset)| (*id, asset))
    }
}

#[cfg(test)]
mod tests {
    use super::TextureStore;
    use crate::assets::texture_asset::{SamplerDesc, TextureAsset, TextureUsage};
    use std::path::PathBuf;

    fn texture(path: &str, usage: TextureUsage) -> TextureAsset {
        TextureAsset {
            desc: crate::assets::texture_asset::TextureDesc::File {
                path: PathBuf::from(path),
                usage,
                sampler: SamplerDesc::default(),
                mipmaps: true,
            },
            cpu_data: None,
        }
    }

    fn image_texture(pixels: &[u8], usage: TextureUsage) -> TextureAsset {
        TextureAsset::from_data(
            pixels.to_vec(),
            (1, 1),
            usage.color_space(),
            usage,
            SamplerDesc::default(),
            true,
        )
    }

    #[test]
    fn texture_store_deduplicates_by_description_and_removes_key() {
        let mut store = TextureStore::default();
        let (first, inserted) = store.insert(texture("albedo.png", TextureUsage::Albedo));
        assert!(inserted);

        let (duplicate, inserted) = store.insert(texture("albedo.png", TextureUsage::Albedo));
        assert!(!inserted);
        assert_eq!(duplicate, first);
        assert_eq!(store.iter().count(), 1);

        assert!(store.remove(first).is_some());
        assert!(store.get(first).is_none());

        let (reinserted, inserted) = store.insert(texture("albedo.png", TextureUsage::Albedo));
        assert!(inserted);
        assert_ne!(reinserted, first);
    }

    #[test]
    fn texture_store_keeps_usage_variants_separate() {
        let mut store = TextureStore::default();
        let (albedo, _) = store.insert(texture("shared.png", TextureUsage::Albedo));
        let (normal, inserted) = store.insert(texture("shared.png", TextureUsage::Normal));

        assert!(inserted);
        assert_ne!(albedo, normal);
        assert_eq!(store.iter().count(), 2);
    }

    #[test]
    fn texture_store_deduplicates_decoded_images_by_content() {
        let mut store = TextureStore::default();
        let (first, inserted) = store.insert(image_texture(&[1, 2, 3, 4], TextureUsage::Albedo));
        assert!(inserted);

        let (same, inserted) = store.insert(image_texture(&[1, 2, 3, 4], TextureUsage::Albedo));
        assert!(!inserted);
        assert_eq!(same, first);

        let (different, inserted) =
            store.insert(image_texture(&[4, 3, 2, 1], TextureUsage::Albedo));
        assert!(inserted);
        assert_ne!(different, first);

        let (linear, inserted) = store.insert(image_texture(&[1, 2, 3, 4], TextureUsage::Normal));
        assert!(inserted);
        assert_ne!(linear, first);
        assert_eq!(store.iter().count(), 3);
    }

    #[test]
    fn clearing_pixels_keeps_the_store_key_removable() {
        let mut store = TextureStore::default();
        let (id, _) = store.insert(image_texture(&[1, 2, 3, 4], TextureUsage::Albedo));
        store.get_mut(id).unwrap().cpu_data = None;

        assert!(store.get(id).unwrap().cpu_data.is_none());
        assert!(store.remove(id).is_some());
    }
}
