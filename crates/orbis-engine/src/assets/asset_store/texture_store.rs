use std::collections::HashMap;

use crate::assets::TextureAsset;
use crate::assets::asset_store::{AssetIdAllocator, TextureId};

/// Concrete CPU storage for texture assets.
///
/// Reference counting and cross-store dependencies remain coordinated by AssetStore.
#[derive(Default)]
pub(crate) struct TextureStore {
    ids: AssetIdAllocator<TextureId>,
    textures: HashMap<TextureId, TextureAsset>,
    keys: HashMap<crate::assets::texture_asset::TextureDesc, TextureId>,
}

impl TextureStore {
    pub(super) fn insert(&mut self, asset: TextureAsset) -> Option<(TextureId, bool)> {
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

    pub(super) fn remove(&mut self, id: TextureId) -> Option<TextureAsset> {
        let asset = self.textures.remove(&id)?;
        self.keys.remove(&asset.desc);
        Some(asset)
    }
    #[cfg(test)]
    pub(crate) fn iter(&self) -> impl Iterator<Item = (TextureId, &TextureAsset)> {
        self.textures.iter().map(|(id, asset)| (*id, asset))
    }

    pub(super) fn into_assets(self) -> Vec<(TextureId, TextureAsset)> {
        self.textures.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::TextureStore;
    use crate::assets::texture_asset::{SamplerDesc, TextureAsset, TextureDesc, TextureUsage};
    use std::path::PathBuf;

    fn texture(path: &str) -> TextureAsset {
        TextureAsset {
            desc: TextureDesc::File {
                path: PathBuf::from(path),
                usage: TextureUsage::Albedo,
                sampler: SamplerDesc::default(),
                mipmaps: true,
            },
        }
    }

    #[test]
    fn texture_store_deduplicates_by_description_and_removes_key() {
        let mut store = TextureStore::default();
        let (first, inserted) = store.insert(texture("albedo.png")).unwrap();
        assert!(inserted);

        let (duplicate, inserted) = store.insert(texture("albedo.png")).unwrap();
        assert!(!inserted);
        assert_eq!(duplicate, first);
        assert_eq!(store.iter().count(), 1);

        assert!(store.remove(first).is_some());
        assert!(store.get(first).is_none());

        let (reinserted, inserted) = store.insert(texture("albedo.png")).unwrap();
        assert!(inserted);
        assert_ne!(reinserted, first);
    }

    #[test]
    fn texture_store_keeps_usage_variants_separate() {
        let mut store = TextureStore::default();
        let (albedo, _) = store.insert(texture("shared.png")).unwrap();
        let mut normal = texture("shared.png");
        if let TextureDesc::File { usage, .. } = &mut normal.desc {
            *usage = TextureUsage::Normal;
        }

        let (normal, inserted) = store.insert(normal).unwrap();

        assert!(inserted);
        assert_ne!(albedo, normal);
        assert_eq!(store.iter().count(), 2);
    }
}
    fn image_texture(pixels: &[u8], usage: TextureUsage) -> TextureAsset {
        TextureAsset {
            desc: TextureDesc::Data {
                pixels: std::sync::Arc::from(pixels),
                size: (1, 1),
                format: usage.color_space(),
                usage,
                sampler: SamplerDesc::default(),
                mipmaps: true,
            },
        }
    }

    #[test]
    fn texture_store_deduplicates_decoded_images_by_content() {
        let mut store = TextureStore::default();
        let (first, inserted) = store.insert(image_texture(&[1, 2, 3, 4], TextureUsage::Albedo)).unwrap();
        assert!(inserted);

        let (same, inserted) = store.insert(image_texture(&[1, 2, 3, 4], TextureUsage::Albedo)).unwrap();
        assert!(!inserted);
        assert_eq!(same, first);

        let (different, inserted) = store.insert(image_texture(&[4, 3, 2, 1], TextureUsage::Albedo)).unwrap();
        assert!(inserted);
        assert_ne!(different, first);

        let (linear, inserted) = store.insert(image_texture(&[1, 2, 3, 4], TextureUsage::Normal)).unwrap();
        assert!(inserted);
        assert_ne!(linear, first);
        assert_eq!(store.iter().count(), 3);
    }

