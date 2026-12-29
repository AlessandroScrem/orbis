mod asset_id;
mod dependency_graph;
mod resource_stats;

mod ibl_store;
mod material_store;
mod mesh_store;
mod texture_store;

pub use self::ibl_store::IblStore;
pub use self::material_store::MaterialStore;
pub use self::mesh_store::MeshStore;
pub use self::texture_store::TextureStore;

use std::collections::{HashMap, HashSet, VecDeque};

use crate::assets::{
    ibl_asset::IblAsset, material_asset::MaterialAsset, material_desc::MaterialDesc,
    mesh_asset::MeshAsset, texture_asset::TextureAsset,
};

pub(crate) use self::asset_id::AssetIdAllocator;
pub use self::asset_id::IblId;
pub use self::asset_id::{AssetId, MeshId};
pub use self::asset_id::{MaterialId, TextureId};
use self::dependency_graph::DependencyGraph;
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

/// Coordinates CPU asset identity, storage, dependency references and lifetime.
///
/// The public typed stores provide read access. Asset creation, descriptor updates,
/// reference management and removal are coordinated through this type; low-level
/// store insertion/removal is kept internal to the engine crate.
#[derive(Default)]
pub struct AssetStore {
    pub meshes: MeshStore,
    pub textures: TextureStore,
    pub materials: MaterialStore,
    pub ibls: IblStore,
    pub(crate) stats: AssetStats,
    ref_counts: HashMap<AssetId, u32>,
    graph: DependencyGraph,
    events: VecDeque<AssetEvent>,
}

impl AssetStore {
    /// Creates an asset and returns one owned reference.
    ///
    /// Reusing an existing asset acquires another reference for the caller.
    pub(crate) fn create_mesh(&mut self, asset: MeshAsset) -> MeshId {
        let (id, created) = self.meshes.insert(asset);
        self.track_mesh_asset(id, created);
        id
    }

    /// Creates a texture and returns one owned reference.
    /// Reusing an existing texture acquires another reference for the caller.
    pub fn create_texture(&mut self, asset: TextureAsset) -> TextureId {
        let (id, created) = self.textures.insert(asset);
        self.track_texture_asset(id, created);
        id
    }

    /// Copies the CPU pixel payload for the asynchronous GPU upload job.
    /// The asset store retains the original pixels as the authoritative data.
    pub(crate) fn copy_texture_data(&self, id: TextureId) -> Option<Vec<u8>> {
        self.textures.get(id)?.cpu_data.clone()
    }

    /// Retains decoded CPU pixels and accounts for their memory.
    /// This also caches file-backed textures after their first successful decode.
    pub(crate) fn restore_texture_data(&mut self, id: TextureId, pixels: Vec<u8>) {
        let Some(asset) = self.textures.get_mut(id) else {
            return;
        };
        if asset.cpu_data.is_none() {
            self.stats.textures.estimated_bytes = self
                .stats
                .textures
                .estimated_bytes
                .saturating_add(pixels.len());
            asset.cpu_data = Some(pixels);
        }
    }

    /// Creates a material and returns one owned reference.
    /// Reusing an existing material acquires another reference for the caller.
    pub(crate) fn create_material(&mut self, asset: MaterialAsset) -> MaterialId {
        let (id, created) = self.materials.insert(asset);
        self.track_material_asset(id, created);
        id
    }

    /// Creates an IBL and returns one owned reference.
    /// Reusing an existing IBL acquires another reference for the caller.
    pub fn create_ibl(&mut self, asset: IblAsset) -> IblId {
        let (id, created) = self.ibls.insert(asset);
        self.track_ibl_asset(id, created);
        id
    }

    fn track_mesh_asset(&mut self, id: MeshId, created: bool) {
        if !created {
            self.retain(id.into());
            return;
        }
        let Some(asset) = self.meshes.get(id) else {
            return;
        };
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
        let Some(asset) = self.textures.get(id) else {
            return;
        };
        let size = asset.estimated_size();
        self.register_asset(id.into(), Vec::new());
        self.stats.textures.add(size);
    }

    fn track_material_asset(&mut self, id: MaterialId, created: bool) {
        if !created {
            self.retain(id.into());
            return;
        }
        let Some(asset) = self.materials.get(id) else {
            return;
        };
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
        let Some(asset) = self.ibls.get(id) else {
            return;
        };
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
        self.events.push_back(AssetEvent {
            id,
            kind: AssetEventKind::Created,
        });
    }

    /// Acquires one additional owned reference to an existing asset.
    /// The caller must later balance this with one `release`.
    pub fn retain(&mut self, id: AssetId) {
        if self.contains(id) {
            let count = self.ref_counts.entry(id).or_insert(0);
            *count = count
                .checked_add(1)
                .expect("asset reference count overflow");
        }
    }

    /// Relinquishes one owned reference. When the count reaches zero, the asset
    /// is removed and its dependency references are released recursively.
    /// This ID-based API cannot identify which owner is releasing a reference.
    pub fn release(&mut self, id: AssetId) {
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
    pub fn update_material(&mut self, id: MaterialId, desc: MaterialDesc) {
        let Some((previous_size, previous_dependencies)) = self.materials.get(id).map(|asset| {
            (
                asset.estimated_size(),
                unique_dependencies(asset.dependencies()),
            )
        }) else {
            return;
        };

        let Some(asset) = self.materials.get_mut(id) else {
            return;
        };
        asset.desc = desc;
        let updated_size = asset.estimated_size();
        let updated_dependencies = unique_dependencies(asset.dependencies());

        self.stats.materials.estimated_bytes = self
            .stats
            .materials
            .estimated_bytes
            .saturating_sub(previous_size)
            .saturating_add(updated_size);

        if previous_dependencies != updated_dependencies {
            self.graph
                .replace_dependencies(id.into(), &updated_dependencies);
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

        self.events.push_back(AssetEvent {
            id: id.into(),
            kind: AssetEventKind::Updated,
        });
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
                (
                    asset.estimated_size(),
                    unique_dependencies(asset.dependencies()),
                    0u8,
                )
            }),
            AssetId::Texture(id) => self
                .textures
                .remove(id)
                .map(|asset| (asset.estimated_size(), Vec::new(), 1u8)),
            AssetId::Material(id) => self.materials.remove(id).map(|asset| {
                (
                    asset.estimated_size(),
                    unique_dependencies(asset.dependencies()),
                    2u8,
                )
            }),
            AssetId::Ibl(id) => self.ibls.remove(id).map(|asset| {
                (
                    asset.estimated_size(),
                    unique_dependencies(asset.dependencies()),
                    3u8,
                )
            }),
        };

        let Some((size, dependencies, kind)) = removed else {
            self.ref_counts.remove(&id);
            self.graph.remove_asset(id);
            return;
        };

        match kind {
            0 => {
                self.stats.meshes.remove(size);
            }
            1 => {
                self.stats.textures.remove(size);
            }
            2 => {
                self.stats.materials.remove(size);
            }
            _ => {
                self.stats.ibls.remove(size);
            }
        }
        self.ref_counts.remove(&id);
        self.graph.remove_asset(id);
        self.events.push_back(AssetEvent {
            id,
            kind: AssetEventKind::Removed,
        });

        for dependency in dependencies {
            self.release(dependency);
        }
    }
}

fn unique_dependencies(dependencies: Vec<AssetId>) -> Vec<AssetId> {
    let mut seen = HashSet::new();
    dependencies
        .into_iter()
        .filter(|id| seen.insert(*id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::AssetStore;
    use crate::assets::ibl_asset::IblAsset;
    use crate::assets::material_asset::MaterialAsset;
    use crate::assets::material_desc::{MaterialDesc, MaterialTextureSlot};
    use crate::assets::mesh_asset::{MeshAsset, MeshDesc, MeshSource, SubMesh};
    use crate::assets::scene_registration::register_scene;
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
            cpu_data: None,
        }
    }

    #[test]
    fn taking_texture_pixels_keeps_cpu_data_and_resource_stats_unchanged() {
        let mut store = AssetStore::default();
        let usage = TextureUsage::Albedo;
        let id = store.create_texture(TextureAsset::from_data(
            vec![1, 2, 3, 4],
            (1, 1),
            usage.color_space(),
            usage,
            SamplerDesc::default(),
            true,
        ));

        assert_eq!(store.stats.textures.estimated_bytes, 4);
        let pixels = store.copy_texture_data(id).unwrap();
        assert_eq!(pixels, vec![1, 2, 3, 4]);
        assert_eq!(
            store.textures.get(id).unwrap().cpu_data.as_deref(),
            Some(&[1, 2, 3, 4][..])
        );
        assert_eq!(store.stats.textures.estimated_bytes, 4);

        store.restore_texture_data(id, pixels);
        assert_eq!(store.stats.textures.estimated_bytes, 4);
    }

    #[test]
    fn caching_decoded_file_texture_updates_and_releases_cpu_resource_stats() {
        let mut store = AssetStore::default();
        let id = store.create_texture(texture("cached.png", TextureUsage::Albedo));

        assert_eq!(store.stats.textures.estimated_bytes, 0);
        store.restore_texture_data(id, vec![1, 2, 3, 4]);

        assert_eq!(
            store.textures.get(id).unwrap().cpu_data.as_deref(),
            Some(&[1, 2, 3, 4][..])
        );
        assert_eq!(store.stats.textures.estimated_bytes, 4);

        store.release(id.into());
        assert_eq!(store.stats.textures.estimated_bytes, 0);
    }

    #[test]
    fn register_invalid_scene_does_not_mutate_asset_store() {
        use crate::assets::loaded_scene::{LoadedMaterial, LoadedScene, TextureInfo};

        let mut store = AssetStore::default();

        let scene = LoadedScene {
            name: "invalid-scene.gltf".into(),
            materials: vec![LoadedMaterial {
                name: "invalid-material".into(),
                base_texture: Some(TextureInfo {
                    image_index: 0,
                    ..TextureInfo::default()
                }),
                ..LoadedMaterial::default()
            }],
            ..LoadedScene::default()
        };

        assert!(register_scene(&mut store, scene).is_none());

        assert!(store.ref_counts.is_empty());
        assert_eq!(store.stats.meshes.count, 0);
        assert_eq!(store.stats.materials.count, 0);
        assert_eq!(store.stats.textures.count, 0);
        assert!(store.drain_events().is_empty());
    }

    #[test]
    fn register_maps_scene_indices_and_uses_image_pixels() {
        use crate::assets::loaded_scene::{
            LoadedMaterial, LoadedMesh, LoadedNode, LoadedScene, LoadedSubMesh, LoadedTexture,
            LoadedTransform, TextureInfo,
        };

        let mut store = AssetStore::default();
        let scene = LoadedScene {
            name: "indexed-scene.gltf".into(),
            textures: vec![Some(LoadedTexture {
                pixels: vec![10, 20, 30, 255],
                size: (1, 1),
            })],
            materials: vec![LoadedMaterial {
                name: "material-0".into(),
                base_color_factor: [1.0; 4],
                roughness_factor: 1.0,
                metallic_factor: 1.0,
                base_texture: Some(TextureInfo {
                    image_index: 0,
                    tex_coord: 0,
                    transform: None,
                }),
                ..LoadedMaterial::default()
            }],
            meshes: vec![LoadedMesh {
                vertices: Vec::new(),
                indices: Vec::new(),
                submeshes: vec![LoadedSubMesh {
                    index_range: 0..3,
                    material: 0,
                }],
                bounds: crate::BoundingBox::new_empty(),
                name: "mesh-0".into(),
            }],
            nodes: vec![LoadedNode {
                name: "root".into(),
                local_transform: LoadedTransform::default(),
                mesh: Some(0),
                children: Vec::new(),
            }],
        };

        let registered = register_scene(&mut store, scene).unwrap();
        let meshes = registered.meshes;
        let nodes = registered.nodes;
        assert_eq!(meshes.len(), 1);
        assert_eq!(nodes[0].mesh, Some(0));

        let mesh = store.meshes.get(meshes[0]).unwrap();
        let material_id = mesh.desc.submeshes[0].material;
        let material = store.materials.get(material_id).unwrap();
        let texture_id = material
            .desc
            .texture(MaterialTextureSlot::BaseColor)
            .unwrap();
        let texture = store.textures.get(texture_id).unwrap();

        assert!(matches!(
            &texture.desc,
            crate::assets::texture_asset::TextureDesc::Data {
                size,
                usage: TextureUsage::Albedo,
                ..
            } if *size == (1, 1)
        ));
        assert_eq!(texture.cpu_data.as_deref(), Some(&[10, 20, 30, 255][..]));

        store.release(meshes[0].into());
        assert!(store.meshes.get(meshes[0]).is_none());
        assert!(store.materials.get(material_id).is_none());
        assert!(store.textures.get(texture_id).is_none());
    }

    #[test]
    fn concrete_stores_register_and_release_dependency_chains() {
        let mut store = AssetStore::default();
        let (texture, created) = store
            .textures
            .insert(texture("albedo.png", TextureUsage::Albedo));
        store.track_texture_asset(texture, created);
        let mut desc = MaterialDesc::default();
        desc.set_texture(Some(texture), MaterialTextureSlot::BaseColor, 0, None);
        let material = MaterialAsset {
            desc,
            key: "mat".into(),
        };
        let (material, created) = store.materials.insert(material);
        store.track_material_asset(material, created);
        let mesh = MeshAsset {
            desc: MeshDesc {
                submeshes: vec![SubMesh {
                    index_range: 0..3,
                    material,
                }],
                ..MeshDesc::default()
            },
            mesh_source: MeshSource::File {
                path: PathBuf::from("scene.gltf"),
                submesh_index: 0,
            },
        };
        let (mesh, created) = store.meshes.insert(mesh);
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
        let texture = store.create_texture(texture("albedo.png", TextureUsage::Albedo));

        let mut desc = MaterialDesc::default();
        desc.set_texture(Some(texture), MaterialTextureSlot::BaseColor, 0, None);
        let material = store.create_material(MaterialAsset {
            desc,
            key: "gltf-material".into(),
        });

        let mesh = MeshAsset {
            desc: MeshDesc {
                submeshes: vec![SubMesh {
                    index_range: 0..3,
                    material,
                }],
                ..MeshDesc::default()
            },
            mesh_source: MeshSource::File {
                path: PathBuf::from("gltf-scene.gltf"),
                submesh_index: 0,
            },
        };
        let mesh = store.create_mesh(mesh);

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
        let (texture, created) = store
            .textures
            .insert(texture("env.hdr", TextureUsage::HDR16));
        store.track_texture_asset(texture, created);
        let ibl = IblAsset::new(texture, "env.hdr");
        let (ibl, created) = store.ibls.insert(ibl);
        store.track_ibl_asset(ibl, created);

        store.release(texture.into());
        assert!(store.textures.get(texture).is_some());
        store.release(ibl.into());
        assert!(store.textures.get(texture).is_none());
    }
    #[test]
    fn releasing_importer_reference_preserves_dependency_reference() {
        let mut store = AssetStore::default();
        let texture = store.create_texture(texture("owned.png", TextureUsage::Albedo));

        let mut desc = MaterialDesc::default();
        desc.set_texture(Some(texture), MaterialTextureSlot::BaseColor, 0, None);
        let material = store.create_material(MaterialAsset {
            desc,
            key: "owner".into(),
        });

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
        let (first_texture, created) = store
            .textures
            .insert(texture("first.png", TextureUsage::Albedo));
        store.track_texture_asset(first_texture, created);
        let (second_texture, created) = store
            .textures
            .insert(texture("second.png", TextureUsage::Albedo));
        store.track_texture_asset(second_texture, created);

        let mut initial_desc = MaterialDesc::default();
        initial_desc.set_texture(Some(first_texture), MaterialTextureSlot::BaseColor, 0, None);
        let (material, created) = store.materials.insert(MaterialAsset {
            desc: initial_desc,
            key: "editable".into(),
        });
        store.track_material_asset(material, created);

        let mut updated_desc = MaterialDesc::default();
        updated_desc.set_texture(
            Some(second_texture),
            MaterialTextureSlot::BaseColor,
            0,
            None,
        );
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

    #[test]
    fn clearing_material_texture_releases_dependency_and_preserves_uv_metadata() {
        use crate::assets::material_desc::{MaterialDesc, MaterialTextureSlot, TextureTransform};

        let mut store = AssetStore::default();
        let texture_id = store.create_texture(texture("clear-me.png", TextureUsage::Albedo));

        let mut desc = MaterialDesc::default();
        desc.set_texture(
            Some(texture_id),
            MaterialTextureSlot::BaseColor,
            1,
            Some(TextureTransform::default()),
        );
        let material_id = store.create_material(MaterialAsset {
            desc,
            key: "clear-texture".into(),
        });

        store.release(texture_id.into());
        assert!(store.textures.get(texture_id).is_some());

        let mut updated = store.materials.get(material_id).unwrap().desc.clone();
        updated.clear_texture(MaterialTextureSlot::BaseColor);
        store.update_material(material_id, updated);

        let updated = &store.materials.get(material_id).unwrap().desc;
        assert_eq!(updated.texture(MaterialTextureSlot::BaseColor), None);
        assert_eq!(updated.texture_coord(MaterialTextureSlot::BaseColor), 1);
        assert!(
            updated
                .uvtransform(MaterialTextureSlot::BaseColor)
                .is_some()
        );
        assert!(store.textures.get(texture_id).is_none());
    }
}
