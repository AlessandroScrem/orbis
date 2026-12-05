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
