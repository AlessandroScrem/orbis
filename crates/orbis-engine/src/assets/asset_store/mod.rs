mod asset_id;
mod dependency_graph;
mod resource_stats;

mod mesh_store;
mod texture_store;
mod material_store;
mod ibl_store;

pub(crate) use self::ibl_store::IblStore;
pub(crate) use self::material_store::MaterialStore;
pub(crate) use self::mesh_store::MeshStore;
pub(crate) use self::texture_store::TextureStore;

use std::collections::{HashMap, HashSet, VecDeque};

use crate::assets::{material_desc::MaterialDesc, PreparedAssets};
use crate::assets::{ibl_asset::IblAsset, material_asset::MaterialAsset, mesh_asset::MeshAsset, texture_asset::TextureAsset};

use self::dependency_graph::DependencyGraph;
pub(crate) use self::asset_id::{AssetId, AssetIdAllocator, IblId, MaterialId, MeshId, TextureId};
pub(crate) use self::resource_stats::ResourceStats;

#[derive(Debug, Hash, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssetEventKind {
    Created,
    Updated,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AssetEvent {
    pub id: AssetId,
    pub kind: AssetEventKind,
}

#[derive(Default, Debug, Clone)]
pub(crate) struct AssetStats {
    pub meshes: ResourceStats,
    pub textures: ResourceStats,
    pub materials: ResourceStats,
    pub ibls: ResourceStats,
}

#[derive(Default)]
pub(crate) struct AssetStore {
    pub(crate) meshes: MeshStore,
    pub(crate) textures: TextureStore,
    pub(crate) materials: MaterialStore,
    pub(crate) ibls: IblStore,
    pub(crate) stats: AssetStats,
    ref_counts: HashMap<AssetId, u32>,
    graph: DependencyGraph,
    events: VecDeque<AssetEvent>,
}

impl AssetStore {

    /// Creates an asset and returns one owned reference.
    ///
    /// Reusing an existing asset acquires another reference for the caller.
    pub(crate) fn create_mesh(&mut self, asset: MeshAsset) -> Option<MeshId> {
        let (id, created) = self.meshes.insert(asset)?;
        self.track_mesh_asset(id, created);
        Some(id)
    }

    /// Creates a texture and returns one owned reference.
    /// Reusing an existing texture acquires another reference for the caller.
    pub(crate) fn create_texture(&mut self, asset: TextureAsset) -> Option<TextureId> {
        let (id, created) = self.textures.insert(asset)?;
        self.track_texture_asset(id, created);
        Some(id)
    }

    /// Creates a material and returns one owned reference.
    /// Reusing an existing material acquires another reference for the caller.
    pub(crate) fn create_material(&mut self, asset: MaterialAsset) -> Option<MaterialId> {
        let (id, created) = self.materials.insert(asset)?;
        self.track_material_asset(id, created);
        Some(id)
    }

    /// Creates an IBL and returns one owned reference.
    /// Reusing an existing IBL acquires another reference for the caller.
    pub(crate) fn create_ibl(&mut self, asset: IblAsset) -> Option<IblId> {
        let (id, created) = self.ibls.insert(asset)?;
        self.track_ibl_asset(id, created);
        Some(id)
    }

    /// Registers prepared CPU assets and returns global mesh IDs in the supplied order.
    /// Prepared IDs are remapped only when the assets enter the runtime store.
    pub(crate) fn register(
        &mut self,
        prepared: PreparedAssets,
        mesh_ids: &[MeshId],
    ) -> Option<Vec<MeshId>> {
        let prepared = prepared.into_store();
        let mut texture_ids = HashMap::new();
        let mut texture_roots = Vec::new();
        for (local_id, asset) in prepared.textures.into_assets() {
            let Some(id) = self.create_texture(asset) else {
                self.release_many(texture_roots.into_iter().map(Into::into));
                return None;
            };
            texture_ids.insert(local_id, id);
            texture_roots.push(id);
        }

        let mut material_ids = HashMap::new();
        let mut material_roots = Vec::new();
        for (local_id, mut asset) in prepared.materials.into_assets() {
            if !asset.desc.remap_textures(|id| texture_ids.get(&id).copied()) {
                self.release_many(material_roots.into_iter().map(Into::into));
                self.release_many(texture_roots.into_iter().map(Into::into));
                return None;
            }
            let Some(id) = self.create_material(asset) else {
                self.release_many(material_roots.into_iter().map(Into::into));
                self.release_many(texture_roots.into_iter().map(Into::into));
                return None;
            };
            material_ids.insert(local_id, id);
            material_roots.push(id);
        }

        let mut mesh_map = HashMap::new();
        let mut mesh_roots = Vec::new();
        for (local_id, mut asset) in prepared.meshes.into_assets() {
            for submesh in &mut asset.desc.submeshes {
                let Some(material_id) = material_ids.get(&submesh.material).copied() else {
                    self.release_many(mesh_roots.into_iter().map(Into::into));
                    self.release_many(material_roots.into_iter().map(Into::into));
                    self.release_many(texture_roots.into_iter().map(Into::into));
                    return None;
                };
                submesh.material = material_id;
            }
            let Some(id) = self.create_mesh(asset) else {
                self.release_many(mesh_roots.into_iter().map(Into::into));
                self.release_many(material_roots.into_iter().map(Into::into));
                self.release_many(texture_roots.into_iter().map(Into::into));
                return None;
            };
            mesh_map.insert(local_id, id);
            mesh_roots.push(id);
        }

        let mut occurrences = HashSet::new();
        let mut registered_meshes = Vec::with_capacity(mesh_ids.len());
        for local_id in mesh_ids {
            let Some(global_id) = mesh_map.get(local_id).copied() else {
                self.release_many(mesh_roots.into_iter().map(Into::into));
                self.release_many(material_roots.into_iter().map(Into::into));
                self.release_many(texture_roots.into_iter().map(Into::into));
                return None;
            };
            if !occurrences.insert(*local_id) {
                self.retain(global_id.into());
            }
            registered_meshes.push(global_id);
        }

        // Mesh dependencies now own the materials, and material dependencies own the textures.
        self.release_many(material_roots.into_iter().map(Into::into));
        self.release_many(texture_roots.into_iter().map(Into::into));
        Some(registered_meshes)
    }

    fn track_mesh_asset(&mut self, id: MeshId, created: bool) {
        if !created {
            self.retain(id.into());
            return;
        }
        let Some(asset) = self.meshes.get(id) else { return; };
        let size = asset.estimated_size();
        let dependencies = unique_dependencies(asset.dependencies());
        self.register_asset(id.into(), dependencies);
        self.stats.meshes.add(size);
    }

    fn track_texture_asset(&mut self, id: TextureId, created: bool) {
        if !created {
            self.retain(id.into());
            return;
        }
        let Some(asset) = self.textures.get(id) else { return; };
        let size = asset.estimated_size();
        self.register_asset(id.into(), Vec::new());
        self.stats.textures.add(size);
    }

    fn track_material_asset(&mut self, id: MaterialId, created: bool) {
        if !created {
            self.retain(id.into());
            return;
        }
        let Some(asset) = self.materials.get(id) else { return; };
        let size = asset.estimated_size();
        let dependencies = unique_dependencies(asset.dependencies());
        self.register_asset(id.into(), dependencies);
        self.stats.materials.add(size);
    }

    fn track_ibl_asset(&mut self, id: IblId, created: bool) {
        if !created {
            self.retain(id.into());
            return;
        }
        let Some(asset) = self.ibls.get(id) else { return; };
        let size = asset.estimated_size();
        let dependencies = unique_dependencies(asset.dependencies());
        self.register_asset(id.into(), dependencies);
        self.stats.ibls.add(size);
    }

    fn register_asset(&mut self, id: AssetId, dependencies: Vec<AssetId>) {
        self.ref_counts.insert(id, 1);
        for dependency in dependencies {
            self.graph.add(id, dependency);
            self.retain(dependency);
        }
        self.events.push_back(AssetEvent { id, kind: AssetEventKind::Created });
    }

    /// Acquires one additional owned reference to an existing asset.
    /// The caller must later balance this with one `release`.
    pub(crate) fn retain(&mut self, id: AssetId) {
        if self.contains(id) {
            let count = self.ref_counts.entry(id).or_insert(0);
            *count = count.checked_add(1).expect("asset reference count overflow");
        }
    }

    /// Releases one owned reference for each ID in the batch.
    /// Assets with no remaining references are removed with their dependencies.
    pub(crate) fn release_many(&mut self, ids: impl IntoIterator<Item = AssetId>) {
        for id in ids {
            self.release(id);
        }
    }

    /// Relinquishes one owned reference. When the count reaches zero, the asset
    /// is removed and its dependency references are released recursively.
    /// This ID-based API cannot identify which owner is releasing a reference.
    pub(crate) fn release(&mut self, id: AssetId) {
        let should_destroy = match self.ref_counts.get_mut(&id) {
            Some(count) if *count > 0 => {
                *count -= 1;
                *count == 0
            }
            // A second release must never turn an unowned asset into a removal.
            Some(_) | None => false,
        };
        if should_destroy {
            self.remove_recursive(id);
        }
    }

    /// Replaces a material's descriptor, then reconciles its size and texture
    /// dependency references with those required by the new descriptor.
    pub(crate) fn update_material(&mut self, id: MaterialId, desc: MaterialDesc) {
        let Some((previous_size, previous_dependencies)) = self.materials.get(id).map(|asset| {
            (asset.estimated_size(), unique_dependencies(asset.dependencies()))
        }) else {
            return;
        };

        let Some(asset) = self.materials.get_mut(id) else { return; };
        asset.desc = desc;
        let updated_size = asset.estimated_size();
        let updated_dependencies = unique_dependencies(asset.dependencies());

        self.stats.materials.estimated_bytes = self.stats.materials.estimated_bytes
            .saturating_sub(previous_size)
            .saturating_add(updated_size);

        if previous_dependencies != updated_dependencies {
            self.graph.replace_dependencies(id.into(), &updated_dependencies);
            for dependency in &updated_dependencies {
                if !previous_dependencies.contains(dependency) {
                    self.retain(*dependency);
                }
            }
            for dependency in previous_dependencies {
                if !updated_dependencies.contains(&dependency) {
                    self.release(dependency);
                }
            }
        }

        self.events.push_back(AssetEvent { id: id.into(), kind: AssetEventKind::Updated });
    }

    /// Returns the materials that directly depend on the given texture.
    pub(crate) fn materials_using_texture(&self, id: TextureId) -> Vec<MaterialId> {
        self.graph
            .dependents_of(id.into())
            .into_iter()
            .filter_map(|dependent| match dependent {
                AssetId::Material(material_id) => Some(material_id),
                _ => None,
            })
            .collect()
    }

    /// Returns all pending asset events and clears the internal event queue.
    pub(crate) fn drain_events(&mut self) -> Vec<AssetEvent> {
        self.events.drain(..).collect()
    }

    fn contains(&self, id: AssetId) -> bool {
        match id {
            AssetId::Mesh(id) => self.meshes.get(id).is_some(),
            AssetId::Texture(id) => self.textures.get(id).is_some(),
            AssetId::Material(id) => self.materials.get(id).is_some(),
            AssetId::Ibl(id) => self.ibls.get(id).is_some(),
        }
    }

    fn remove_recursive(&mut self, id: AssetId) {
        let removed = match id {
            AssetId::Mesh(id) => self.meshes.remove(id).map(|asset| {
                (asset.estimated_size(), unique_dependencies(asset.dependencies()), 0u8)
            }),
            AssetId::Texture(id) => self.textures.remove(id).map(|asset| {
                (asset.estimated_size(), Vec::new(), 1u8)
            }),
            AssetId::Material(id) => self.materials.remove(id).map(|asset| {
                (asset.estimated_size(), unique_dependencies(asset.dependencies()), 2u8)
            }),
            AssetId::Ibl(id) => self.ibls.remove(id).map(|asset| {
                (asset.estimated_size(), unique_dependencies(asset.dependencies()), 3u8)
            }),
        };

        let Some((size, dependencies, kind)) = removed else {
            self.ref_counts.remove(&id);
            self.graph.remove_asset(id);
            return;
        };

        match kind {
            0 => { self.stats.meshes.remove(size); }
            1 => { self.stats.textures.remove(size); }
            2 => { self.stats.materials.remove(size); }
            _ => { self.stats.ibls.remove(size); }
        }
        self.ref_counts.remove(&id);
        self.graph.remove_asset(id);
        self.events.push_back(AssetEvent { id, kind: AssetEventKind::Removed });

        for dependency in dependencies {
            self.release(dependency);
        }
    }
}

fn unique_dependencies(dependencies: Vec<AssetId>) -> Vec<AssetId> {
    let mut seen = HashSet::new();
    dependencies.into_iter().filter(|id| seen.insert(*id)).collect()
}

#[cfg(test)]
mod tests {
    use crate::assets::PreparedAssets;
    use super::AssetStore;
    use crate::assets::ibl_asset::IblAsset;
    use crate::assets::material_asset::MaterialAsset;
    use crate::assets::material_desc::{MaterialDesc, MaterialTextureSlot};
    use crate::assets::mesh_asset::{MeshAsset, MeshDesc, MeshSource, SubMesh};
    use crate::assets::texture_asset::{SamplerDesc, TextureAsset, TextureDesc, TextureUsage};
    use std::path::PathBuf;

    fn texture(path: &str, usage: TextureUsage) -> TextureAsset {
        TextureAsset {
            desc: TextureDesc::File {
                path: PathBuf::from(path),
                usage,
                sampler: SamplerDesc::default(),
                mipmaps: true,
            },
        }
    }

    #[test]
    fn prepared_assets_are_registered_only_when_scene_spawns() {
        let mut prepared = PreparedAssets::default();
        let prepared_texture_id = prepared
            .create_texture(texture("prepared.png", TextureUsage::Albedo))
            .unwrap();

        let mut desc = MaterialDesc::default();
        desc.set_texture(Some(prepared_texture_id), MaterialTextureSlot::BaseColor, 0, None);
        let material = prepared
            .create_material(MaterialAsset { desc, key: "prepared-material".into() })
            .unwrap();

        let mesh = prepared.create_mesh(MeshAsset {
            desc: MeshDesc {
                submeshes: vec![SubMesh { index_range: 0..3, material }],
                ..MeshDesc::default()
            },
            mesh_source: MeshSource::File {
                path: PathBuf::from("prepared.gltf"),
                submesh_index: 0,
            },
        }).unwrap();

        let mut asset_store = AssetStore::default();
        let existing_texture = asset_store
            .create_texture(texture("existing.png", TextureUsage::Albedo))
            .unwrap();
        let existing_material = asset_store
            .create_material(MaterialAsset {
                desc: MaterialDesc::default(),
                key: "existing-material".into(),
            })
            .unwrap();
        let existing_mesh = asset_store.create_mesh(MeshAsset {
            desc: MeshDesc::default(),
            mesh_source: MeshSource::File {
                path: PathBuf::from("existing.gltf"),
                submesh_index: 0,
            },
        }).unwrap();

        let registered_meshes = asset_store.register(prepared, &[mesh]).unwrap();
        let registered_mesh = registered_meshes[0];
        let registered_material = asset_store.meshes.get(registered_mesh).unwrap()
            .desc.submeshes[0].material;
        let registered_texture = asset_store.materials.get(registered_material).unwrap()
            .desc.texture(MaterialTextureSlot::BaseColor).unwrap();

        assert!(asset_store.meshes.get(registered_mesh).is_some());
        assert!(asset_store.materials.get(registered_material).is_some());
        assert!(asset_store.textures.get(registered_texture).is_some());

        // Local IDs start at zero too; the global IDs must be remapped.
        assert_ne!(registered_mesh, mesh);
        assert_ne!(registered_material, material);
        assert_ne!(registered_texture, prepared_texture_id);

        asset_store.release(registered_mesh.into());
        assert!(asset_store.meshes.get(registered_mesh).is_none());
        assert!(asset_store.materials.get(registered_material).is_none());
        assert!(asset_store.textures.get(registered_texture).is_none());
        assert!(asset_store.textures.get(existing_texture).is_some());
        assert!(asset_store.materials.get(existing_material).is_some());
        assert!(asset_store.meshes.get(existing_mesh).is_some());
    }

    #[test]
    fn concrete_stores_register_and_release_dependency_chains() {
        let mut store = AssetStore::default();
        let (texture, created) = store.textures.insert(texture("albedo.png", TextureUsage::Albedo)).unwrap();
        store.track_texture_asset(texture, created);
        let mut desc = MaterialDesc::default();
        desc.set_texture(Some(texture), MaterialTextureSlot::BaseColor, 0, None);
        let material = MaterialAsset { desc, key: "mat".into() };
        let (material, created) = store.materials.insert(material).unwrap();
        store.track_material_asset(material, created);
        let mesh = MeshAsset {
            desc: MeshDesc {
                submeshes: vec![SubMesh { index_range: 0..3, material }],
                ..MeshDesc::default()
            },
            mesh_source: MeshSource::File { path: PathBuf::from("scene.gltf"), submesh_index: 0 },
        };
        let (mesh, created) = store.meshes.insert(mesh).unwrap();
        store.track_mesh_asset(mesh, created);

        store.release(texture.into());
        store.release(material.into());
        assert!(store.textures.get(texture).is_some());
        assert!(store.materials.get(material).is_some());

        store.release(mesh.into());
        assert!(store.meshes.get(mesh).is_none());
        assert!(store.materials.get(material).is_none());
        assert!(store.textures.get(texture).is_none());
        assert_eq!(store.stats.meshes.count, 0);
        assert_eq!(store.stats.materials.count, 0);
        assert_eq!(store.stats.textures.count, 0);
    }

    #[test]
    fn dependency_only_registration_is_owned_by_parent_assets() {
        let mut store = AssetStore::default();
        let texture = store
            .create_texture(texture("albedo.png", TextureUsage::Albedo))
            .unwrap();

        let mut desc = MaterialDesc::default();
        desc.set_texture(Some(texture), MaterialTextureSlot::BaseColor, 0, None);
        let material = store
            .create_material(MaterialAsset { desc, key: "gltf-material".into() })
            .unwrap();

        let mesh = MeshAsset {
            desc: MeshDesc {
                submeshes: vec![SubMesh { index_range: 0..3, material }],
                ..MeshDesc::default()
            },
            mesh_source: MeshSource::File {
                path: PathBuf::from("gltf-scene.gltf"),
                submesh_index: 0,
            },
        };
        let mesh = store.create_mesh(mesh).unwrap();

        assert_eq!(store.ref_counts.get(&mesh.into()), Some(&1));
        assert_eq!(store.ref_counts.get(&material.into()), Some(&2));
        assert_eq!(store.ref_counts.get(&texture.into()), Some(&2));

        // The importer releases its temporary material/texture ownership after
        // meshes have acquired their dependency references.
        store.release(texture.into());
        store.release(material.into());
        store.release(mesh.into());

        assert!(store.meshes.get(mesh).is_none());
        assert!(store.materials.get(material).is_none());
        assert!(store.textures.get(texture).is_none());
    }

    #[test]
    fn ibl_retains_its_hdr_texture() {
        let mut store = AssetStore::default();
        let (texture, created) = store.textures.insert(texture("env.hdr", TextureUsage::HDR16)).unwrap();
        store.track_texture_asset(texture, created);
        let ibl = IblAsset::new(texture, "env.hdr");
        let (ibl, created) = store.ibls.insert(ibl).unwrap();
        store.track_ibl_asset(ibl, created);

        store.release(texture.into());
        assert!(store.textures.get(texture).is_some());
        store.release(ibl.into());
        assert!(store.textures.get(texture).is_none());
    }
    #[test]
    fn releasing_importer_reference_preserves_dependency_reference() {
        let mut store = AssetStore::default();
        let texture = store.create_texture(texture("owned.png", TextureUsage::Albedo)).unwrap();

        let mut desc = MaterialDesc::default();
        desc.set_texture(Some(texture), MaterialTextureSlot::BaseColor, 0, None);
        let material = store
            .create_material(MaterialAsset { desc, key: "owner".into() })
            .unwrap();

        // Releasing the importer's reference must preserve the material's
        // dependency reference.
        store.release(texture.into());
        assert!(store.textures.get(texture).is_some());

        store.release(material.into());
        assert!(store.textures.get(texture).is_none());

        // Releasing an already removed asset is a no-op.
        store.release(texture.into());
        assert!(store.textures.get(texture).is_none());
    }

    #[test]
    fn updating_material_reconciles_texture_references() {
        let mut store = AssetStore::default();
        let (first_texture, created) = store.textures
            .insert(texture("first.png", TextureUsage::Albedo)).unwrap();
        store.track_texture_asset(first_texture, created);
        let (second_texture, created) = store.textures
            .insert(texture("second.png", TextureUsage::Albedo)).unwrap();
        store.track_texture_asset(second_texture, created);

        let mut initial_desc = MaterialDesc::default();
        initial_desc.set_texture(Some(first_texture), MaterialTextureSlot::BaseColor, 0, None);
        let (material, created) = store.materials
            .insert(MaterialAsset { desc: initial_desc, key: "editable".into() }).unwrap();
        store.track_material_asset(material, created);

        let mut updated_desc = MaterialDesc::default();
        updated_desc.set_texture(Some(second_texture), MaterialTextureSlot::BaseColor, 0, None);
        store.update_material(material, updated_desc);

        store.release(first_texture.into());
        store.release(second_texture.into());
        assert!(store.textures.get(first_texture).is_none());
        assert!(store.textures.get(second_texture).is_some());

        store.release(material.into());
        assert!(store.textures.get(second_texture).is_none());

        assert!(store.drain_events().iter().any(|event| {
            event.id == material.into() && event.kind == super::AssetEventKind::Updated
        }));
    }

}
