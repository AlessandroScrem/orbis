use std::any::{Any, TypeId};
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

use super::asset_id::{AssetId, AssetIdValue};
use super::asset_storage::{Asset, TypedAsset, TypedAssetStorage};
use super::dependency_graph::DependencyGraph;
use super::resource_stats::ResourceStats;
use crate::assets::mesh_asset::MeshAsset;
use crate::assets::texture_asset::TextureAsset;
use crate::assets::mesh_store::MeshStore;
use crate::assets::texture_store::TextureStore;

#[derive(Debug, Hash, Clone, Copy, PartialEq, Eq)]
pub enum AssetEventKind {
    Created,
    Updated,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TypedAssetEvent {
    pub id: AssetId,
    pub type_id: TypeId,
    pub kind: AssetEventKind,
}

trait ErasedTypedStorage {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn contains_id(&self, id: AssetId) -> bool;
    fn remove_by_asset_id(&mut self, id: AssetId) -> Option<(usize, Vec<AssetId>)>;
}

struct ManagedTypedStorage<T: TypedAsset> {
    inner: TypedAssetStorage<T>,
    keys: HashMap<T::Key, T::Id>,
}

impl<T: TypedAsset> Default for ManagedTypedStorage<T> {
    fn default() -> Self {
        Self {
            inner: TypedAssetStorage::default(),
            keys: HashMap::new(),
        }
    }
}

impl<T: TypedAsset> ErasedTypedStorage for ManagedTypedStorage<T> {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn contains_id(&self, id: AssetId) -> bool {
        self.inner.iter().any(|(typed_id, _)| typed_id.into_asset_id() == id)
    }

    fn remove_by_asset_id(&mut self, id: AssetId) -> Option<(usize, Vec<AssetId>)> {
        let typed_id = self.inner.iter()
            .find_map(|(typed_id, _)| (typed_id.into_asset_id() == id).then_some(typed_id))?;
        let asset = self.inner.get(typed_id)?;
        let key = asset.key().clone();
        let size = asset.estimated_size();
        let dependencies = asset.asset_dependencies();
        self.inner.remove(typed_id);
        self.keys.remove(&key);
        Some((size, dependencies))
    }
}

#[derive(Default)]
pub struct AssetManager {
    pub(crate) meshes: MeshStore,
    pub(crate) textures: TextureStore,
    typed_storages: HashMap<TypeId, Box<dyn ErasedTypedStorage>>,
    stats: HashMap<TypeId, ResourceStats>,
    ref_count: HashMap<AssetId, u32>,
    graph: DependencyGraph,
    typed_events: VecDeque<TypedAssetEvent>,
}

impl AssetManager {
    /// Registers a mesh inserted directly into the concrete MeshStore.
    /// The AssetManager remains responsible for its lifetime and material dependencies.
    pub(crate) fn register_mesh(&mut self, id: super::asset_id::MeshId, created: bool) {
        if !created {
            self.retain_asset(id.into_asset_id());
            return;
        }
        let Some((size, dependencies)) = self.meshes.get(id).map(|asset| {
            (asset.estimated_size(), asset.asset_dependencies())
        }) else {
            return;
        };
        self.register_external_asset(id.into_asset_id(), TypeId::of::<MeshAsset>(), size, dependencies);
    }

    /// Registers a texture inserted directly into the concrete TextureStore.
    pub(crate) fn register_texture(&mut self, id: super::asset_id::TextureId, created: bool) {
        if !created {
            self.retain_asset(id.into_asset_id());
            return;
        }
        let Some((size, dependencies)) = self.textures.get(id).map(|asset| {
            (asset.estimated_size(), asset.asset_dependencies())
        }) else {
            return;
        };
        self.register_external_asset(id.into_asset_id(), TypeId::of::<TextureAsset>(), size, dependencies);
    }

    fn register_external_asset(
        &mut self,
        id: AssetId,
        type_id: TypeId,
        size: usize,
        dependencies: Vec<AssetId>,
    ) {
        self.ref_count.insert(id, 1);
        self.stats.entry(type_id).or_default().add(size);
        for dependency in dependencies {
            self.graph.add(id, dependency);
            self.retain_asset(dependency);
        }
        self.typed_events.push_back(TypedAssetEvent {
            id,
            type_id,
            kind: AssetEventKind::Created,
        });
    }

    fn typed_storage_mut<T: TypedAsset>(&mut self) -> &mut ManagedTypedStorage<T> {
        let type_id = TypeId::of::<T>();
        self.typed_storages.entry(type_id)
            .or_insert_with(|| Box::new(ManagedTypedStorage::<T>::default()));
        self.typed_storages.get_mut(&type_id).unwrap()
            .as_any_mut().downcast_mut::<ManagedTypedStorage<T>>().unwrap()
    }

    pub fn add_typed<T: TypedAsset>(&mut self, asset: T) -> Option<T::Id> {
        let key = asset.key().clone();
        let dependencies = asset.asset_dependencies();

        let existing = self.typed_storages.get(&TypeId::of::<T>())
            .and_then(|storage| storage.as_any().downcast_ref::<ManagedTypedStorage<T>>())
            .and_then(|storage| storage.keys.get(&key).copied());
        if let Some(id) = existing {
            self.retain_asset(id.into_asset_id());
            return Some(id);
        }

        let size = asset.estimated_size();
        let id = self.typed_storage_mut::<T>().inner.insert(asset)?;
        self.typed_storage_mut::<T>().keys.insert(key, id);
        let asset_id = id.into_asset_id();
        self.ref_count.insert(asset_id, 1);
        self.stats.entry(TypeId::of::<T>()).or_default().add(size);

        for dependency in dependencies {
            self.graph.add(asset_id, dependency);
            self.retain_asset(dependency);
        }

        self.typed_events.push_back(TypedAssetEvent {
            id: asset_id,
            type_id: TypeId::of::<T>(),
            kind: AssetEventKind::Created,
        });

        Some(id)
    }

    pub fn get_typed<T: TypedAsset>(&self, id: T::Id) -> Option<&T> {
        self.typed_storages.get(&TypeId::of::<T>())?
            .as_any().downcast_ref::<ManagedTypedStorage<T>>()?
            .inner.get(id)
    }

    pub fn update_typed<T: TypedAsset>(&mut self, id: T::Id, f: impl FnOnce(&mut T)) {
        let Some((previous_size, previous_dependencies, previous_key)) =
            self.get_typed::<T>(id).map(|asset| {
                (asset.estimated_size(), asset.asset_dependencies(), asset.key().clone())
            })
        else {
            return;
        };

        let (updated_size, updated_dependencies, updated_key) = {
            let Some(existing) = self.typed_storage_mut::<T>().inner.get_mut(id) else {
                return;
            };
            f(existing);
            (existing.estimated_size(), existing.asset_dependencies(), existing.key().clone())
        };

        if previous_key != updated_key {
            let storage = self.typed_storage_mut::<T>();
            storage.keys.remove(&previous_key);
            match storage.keys.get(&updated_key) {
                Some(existing_id) if *existing_id != id => {
                    log::warn!("Typed asset update produced a duplicate key; key remains indexed to the existing asset");
                }
                _ => {
                    storage.keys.insert(updated_key, id);
                }
            }
        }

        if previous_size != updated_size {
            let stats = self.stats.entry(TypeId::of::<T>()).or_default();
            stats.estimated_bytes = stats.estimated_bytes
                .saturating_sub(previous_size)
                .saturating_add(updated_size);
        }

        if previous_dependencies != updated_dependencies {
            let asset_id = id.into_asset_id();
            self.graph.replace_dependencies(asset_id, &updated_dependencies);
            for dependency in &updated_dependencies {
                self.retain_asset(*dependency);
            }
            for dependency in previous_dependencies {
                self.release_asset(dependency);
            }
        }

        self.typed_events.push_back(TypedAssetEvent {
            id: id.into_asset_id(),
            type_id: TypeId::of::<T>(),
            kind: AssetEventKind::Updated,
        });
    }

    pub fn iter_typed<T: TypedAsset>(&self) -> impl Iterator<Item = (T::Id, &T)> + '_ {
        self.typed_storages.get(&TypeId::of::<T>())
            .and_then(|storage| storage.as_any().downcast_ref::<ManagedTypedStorage<T>>())
            .into_iter()
            .flat_map(|storage| storage.inner.iter())
    }

    pub fn get_stats<T: Asset>(&self) -> ResourceStats {
        self.stats.get(&TypeId::of::<T>())
            .map_or_else(ResourceStats::default, Clone::clone)
    }

    pub fn retain_typed<T: TypedAsset>(&mut self, id: T::Id) {
        self.retain_asset(id.into_asset_id());
    }

    pub fn release_typed<T: TypedAsset>(&mut self, id: T::Id) {
        self.release_asset(id.into_asset_id());
    }

    pub fn remove_typed<T: TypedAsset>(&mut self, id: T::Id) {
        self.release_typed::<T>(id);
    }

    fn retain_asset(&mut self, id: AssetId) {
        *self.ref_count.entry(id).or_insert(0) += 1;
    }

    fn release_asset(&mut self, id: AssetId) {
        let should_destroy = match self.ref_count.get_mut(&id) {
            Some(count) => {
                *count = count.saturating_sub(1);
                *count == 0
            }
            None => false,
        };

        if should_destroy {
            self.remove_typed_recursive(id);
        }
    }

    fn remove_typed_recursive(&mut self, id: AssetId) {
        let external = match id {
            AssetId::Mesh(mesh_id) => self.meshes.remove(mesh_id).map(|asset| {
                (TypeId::of::<MeshAsset>(), asset.estimated_size(), asset.asset_dependencies())
            }),
            AssetId::Texture(texture_id) => self.textures.remove(texture_id).map(|asset| {
                (TypeId::of::<TextureAsset>(), asset.estimated_size(), asset.asset_dependencies())
            }),
            _ => None,
        };
        if let Some((type_id, size, dependencies)) = external {
            self.graph.remove_asset(id);
            self.ref_count.remove(&id);
            if let Some(stats) = self.stats.get_mut(&type_id) {
                stats.remove(size);
            }
            self.typed_events.push_back(TypedAssetEvent {
                id,
                type_id,
                kind: AssetEventKind::Removed,
            });
            for dependency in dependencies {
                self.release_asset(dependency);
            }
            return;
        }

        let Some(type_id) = self.typed_storages.iter()
            .find_map(|(type_id, storage)| storage.contains_id(id).then_some(*type_id))
        else {
            self.ref_count.remove(&id);
            self.graph.remove_asset(id);
            return;
        };

        let removed = self.typed_storages.get_mut(&type_id)
            .and_then(|storage| storage.remove_by_asset_id(id));
        let Some((size, dependencies)) = removed else {
            self.ref_count.remove(&id);
            self.graph.remove_asset(id);
            return;
        };

        self.graph.remove_asset(id);
        self.ref_count.remove(&id);
        if let Some(stats) = self.stats.get_mut(&type_id) {
            stats.remove(size);
        }
        self.typed_events.push_back(TypedAssetEvent {
            id,
            type_id,
            kind: AssetEventKind::Removed,
        });

        for dependency in dependencies {
            self.release_asset(dependency);
        }
    }

    pub fn drain_grouped_events(&mut self) -> GroupedEvents {
        let mut grouped: HashMap<(TypeId, AssetEventKind), Vec<TypedAssetEvent>> = HashMap::new();
        for event in self.typed_events.drain(..) {
            grouped.entry((event.type_id, event.kind)).or_default().push(event);
        }
        GroupedEvents { inner: grouped }
    }
}

#[derive(Default)]
pub struct GroupedEvents {
    inner: HashMap<(TypeId, AssetEventKind), Vec<TypedAssetEvent>>,
}

impl GroupedEvents {
    pub fn process_typed_type<T: TypedAsset, F>(&self, mut f: F)
    where
        F: FnMut(AssetEventKind, &Vec<TypedAssetEvent>),
    {
        const ORDER: [AssetEventKind; 3] = [
            AssetEventKind::Created,
            AssetEventKind::Updated,
            AssetEventKind::Removed,
        ];
        let type_id = TypeId::of::<T>();
        for kind in ORDER {
            if let Some(events) = self.inner.get(&(type_id, kind)) {
                f(kind, events);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::asset_manager::{
        IblId, MaterialId, MeshId, TextureId,
    };

    #[derive(Clone)]
    struct Texture {
        key: String,
        size: usize,
    }

    impl Asset for Texture {
        type Key = String;
        fn key(&self) -> &Self::Key { &self.key }
        fn estimated_size(&self) -> usize { self.size }
    }

    impl TypedAsset for Texture {
        type Id = TextureId;
    }

    struct Material {
        key: String,
        texture: TextureId,
        size: usize,
    }

    impl Asset for Material {
        type Key = String;
        fn key(&self) -> &Self::Key { &self.key }
        fn asset_dependencies(&self) -> Vec<AssetId> {
            vec![AssetId::from(self.texture)]
        }
        fn estimated_size(&self) -> usize { self.size }
    }

    impl TypedAsset for Material {
        type Id = MaterialId;
    }

    struct Mesh {
        key: String,
        material: MaterialId,
    }

    impl Asset for Mesh {
        type Key = String;
        fn key(&self) -> &Self::Key { &self.key }
        fn asset_dependencies(&self) -> Vec<AssetId> {
            vec![AssetId::from(self.material)]
        }
    }

    impl TypedAsset for Mesh {
        type Id = MeshId;
    }

    struct Ibl {
        key: String,
        texture: TextureId,
    }

    impl Asset for Ibl {
        type Key = String;
        fn key(&self) -> &Self::Key { &self.key }
        fn asset_dependencies(&self) -> Vec<AssetId> {
            vec![AssetId::from(self.texture)]
        }
    }

    impl TypedAsset for Ibl {
        type Id = IblId;
    }

    #[test]
    fn typed_assets_are_deduplicated_and_removed_recursively() {
        let mut manager = AssetManager::default();
        let texture = manager.add_typed(Texture { key: "texture".into(), size: 8 }).unwrap();
        let duplicate = manager.add_typed(Texture { key: "texture".into(), size: 8 }).unwrap();
        assert_eq!(duplicate, texture);
        let material = manager.add_typed(Material {
            key: "material".into(), texture, size: 4,
        }).unwrap();
        let mesh = manager.add_typed(Mesh { key: "mesh".into(), material }).unwrap();

        assert_eq!(manager.ref_count.get(&AssetId::from(material)), Some(&2));
        assert_eq!(manager.ref_count.get(&AssetId::from(texture)), Some(&3));

        // Release temporary loader ownership; the mesh -> material -> texture
        // dependency chain now owns the resources.
        manager.release_typed::<Texture>(texture);
        manager.release_typed::<Texture>(duplicate);
        manager.release_typed::<Material>(material);
        assert_eq!(manager.ref_count.get(&AssetId::from(material)), Some(&1));
        assert_eq!(manager.ref_count.get(&AssetId::from(texture)), Some(&1));

        manager.remove_typed::<Mesh>(mesh);

        assert!(manager.get_typed::<Mesh>(mesh).is_none());
        assert!(manager.get_typed::<Material>(material).is_none());
        assert!(manager.get_typed::<Texture>(texture).is_none());
        assert_eq!(manager.get_stats::<Mesh>().count, 0);
        assert_eq!(manager.get_stats::<Material>().estimated_bytes, 0);
        assert_eq!(manager.get_stats::<Texture>().estimated_bytes, 0);

        let grouped = manager.drain_grouped_events();
        let mut removed = Vec::new();
        grouped.process_typed_type::<Mesh, _>(|kind, events| {
            if kind == AssetEventKind::Removed {
                removed.extend(events.iter().map(|event| event.id));
            }
        });
        grouped.process_typed_type::<Material, _>(|kind, events| {
            if kind == AssetEventKind::Removed {
                removed.extend(events.iter().map(|event| event.id));
            }
        });
        grouped.process_typed_type::<Texture, _>(|kind, events| {
            if kind == AssetEventKind::Removed {
                removed.extend(events.iter().map(|event| event.id));
            }
        });
        assert!(removed.contains(&AssetId::from(mesh)));
        assert!(removed.contains(&AssetId::from(material)));
        assert!(removed.contains(&AssetId::from(texture)));
    }

    #[test]
    fn updating_typed_asset_reconciles_dependencies_size_and_events() {
        let mut manager = AssetManager::default();
        let first = manager.add_typed(Texture { key: "first".into(), size: 1 }).unwrap();
        let second = manager.add_typed(Texture { key: "second".into(), size: 1 }).unwrap();
        let material = manager.add_typed(Material {
            key: "material".into(), texture: first, size: 4,
        }).unwrap();

        manager.update_typed::<Material>(material, |asset| {
            asset.texture = second;
            asset.size = 12;
        });
        manager.release_typed::<Texture>(first);
        manager.release_typed::<Texture>(second);

        assert_eq!(manager.graph.dependencies_of(material.into_asset_id()), vec![AssetId::from(second)]);
        assert!(!manager.ref_count.contains_key(&AssetId::from(first)));
        assert_eq!(manager.ref_count.get(&AssetId::from(second)), Some(&1));
        assert_eq!(manager.get_stats::<Material>().estimated_bytes, 12);

        let grouped = manager.drain_grouped_events();
        let mut kinds = Vec::new();
        grouped.process_typed_type::<Material, _>(|kind, _| kinds.push(kind));
        assert_eq!(kinds, vec![AssetEventKind::Created, AssetEventKind::Updated]);
    }

    #[test]
    fn ibl_ids_are_typed_and_keep_hdr_textures_alive() {
        let mut manager = AssetManager::default();
        let texture = manager.add_typed(Texture { key: "hdr".into(), size: 16 }).unwrap();
        let ibl = manager.add_typed(Ibl { key: "environment".into(), texture }).unwrap();
        manager.release_typed::<Texture>(texture);

        assert!(manager.get_typed::<Ibl>(ibl).is_some());
        assert_eq!(manager.ref_count.get(&AssetId::from(texture)), Some(&1));

        manager.remove_typed::<Ibl>(ibl);
        assert!(manager.get_typed::<Texture>(texture).is_none());
    }
    #[test]
    fn concrete_texture_store_uses_asset_store_lifetime_tracking() {
        use crate::assets::asset_manager::AssetId;
        use crate::assets::texture_asset::{SamplerDesc, TextureAsset, TextureDesc, TextureUsage};
        use std::path::PathBuf;

        let mut store = AssetManager::default();
        let asset = TextureAsset {
            desc: TextureDesc::File {
                path: PathBuf::from("albedo.png"),
                usage: TextureUsage::Albedo,
                sampler: SamplerDesc::default(),
                mipmaps: true,
            },
        };

        let (id, created) = store.textures.insert(asset).unwrap();
        assert!(created);
        store.register_texture(id, created);
        assert_eq!(store.ref_count.get(&AssetId::from(id)), Some(&1));
        assert!(store.textures.get(id).is_some());

        store.release_typed::<TextureAsset>(id);

        assert!(store.textures.get(id).is_none());
        assert!(!store.ref_count.contains_key(&AssetId::from(id)));

        let events = store.drain_grouped_events();
        let mut created = 0;
        let mut removed = 0;
        events.process_typed_type::<TextureAsset, _>(|kind, _| match kind {
            AssetEventKind::Created => created += 1,
            AssetEventKind::Removed => removed += 1,
            AssetEventKind::Updated => {}
        });
        assert_eq!(created, 1);
        assert_eq!(removed, 1);
    }

    #[test]
    fn concrete_mesh_store_keeps_material_dependencies_alive() {
        use crate::assets::asset_manager::AssetId;
        use crate::assets::material_asset::MaterialAsset;
        use crate::assets::material_desc::MaterialDesc;
        use crate::assets::mesh_asset::{MeshAsset, MeshDesc, MeshSource, SubMesh};
        use std::path::PathBuf;

        let mut store = AssetManager::default();
        let material = store.add_typed(MaterialAsset {
            desc: MaterialDesc::default(),
            key: "material".into(),
        }).unwrap();
        let mesh = MeshAsset {
            desc: MeshDesc {
                submeshes: vec![SubMesh {
                    index_range: 0..0,
                    material,
                }],
                ..MeshDesc::default()
            },
            mesh_source: MeshSource::File {
                path: PathBuf::from("scene.gltf"),
                submesh_index: 0,
            },
        };

        let (mesh_id, created) = store.meshes.insert(mesh).unwrap();
        assert!(created);
        store.register_mesh(mesh_id, created);
        assert_eq!(store.ref_count.get(&AssetId::from(material)), Some(&2));

        store.release_typed::<MaterialAsset>(material);
        assert!(store.get_typed::<MaterialAsset>(material).is_some());

        store.release_typed::<MeshAsset>(mesh_id);

        assert!(store.meshes.get(mesh_id).is_none());
        assert!(store.get_typed::<MaterialAsset>(material).is_none());
    }

}
