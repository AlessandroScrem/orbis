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

use std::{collections::{HashMap, HashSet, VecDeque}, path::PathBuf, sync::Arc};

use crate::assets::{
    ibl_asset::IblAsset,
    loaded_scene::{AlphaMode as LoadedAlphaMode, LoadedNode, LoadedScene, LoadedTexture, TextureInfo},
    material_asset::MaterialAsset,
    material_desc::{AlphaMode, MaterialDesc, MaterialTextureSlot, Sheen, TextureTransform, Transmission, Volume, IOR},
    mesh_asset::{MeshAsset, MeshDesc, MeshSource, SubMesh},
    texture_asset::{SamplerDesc, TextureAsset, TextureDesc},
};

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

    /// Converts scene-local vector indices into global asset IDs and registers dependencies.
    /// The returned mesh IDs are ordered exactly like LoadedScene::meshes.
    pub(crate) fn register(&mut self, loaded: LoadedScene) -> Option<(Vec<MeshId>, Vec<LoadedNode>, String)> {
        let LoadedScene { meshes, materials, textures, nodes, name } = loaded;

        // Validate every local reference before mutating the stores. Report the
        // exact broken edge instead of collapsing it into an apparent ID failure.
        for (material_index, material) in materials.iter().enumerate() {
            let refs = [
                ("base color", material.base_texture.as_ref()),
                ("normal", material.normal_texture.as_ref().map(|v| &v.0)),
                ("metallic-roughness", material.metallic_roughness_texture.as_ref()),
                ("occlusion", material.occlusion_texture.as_ref().map(|v| &v.0)),
                ("emissive", material.emissive_texture.as_ref()),
                ("transmission", material.transmission.as_ref().and_then(|v| v.texture.as_ref())),
                ("volume", material.volume.as_ref().and_then(|v| v.thickness_texture.as_ref())),
            ];
            for (slot, info) in refs {
                let Some(info) = info else { continue; };
                match textures.get(info.image_index) {
                    Some(Some(_)) => {}
                    Some(None) => {
                        log::error!(
                            "Loaded material {} ({:?}) references image {} which failed to decode (texture slot: {})",
                            material_index, material.name, info.image_index, slot
                        );
                        return None;
                    }
                    None => {
                        log::error!(
                            "Loaded material {} ({:?}) references out-of-range image {} (texture count: {}, slot: {})",
                            material_index, material.name, info.image_index, textures.len(), slot
                        );
                        return None;
                    }
                }
            }
        }

        for (mesh_index, mesh) in meshes.iter().enumerate() {
            for (submesh_index, submesh) in mesh.submeshes.iter().enumerate() {
                if submesh.material >= materials.len() {
                    log::error!(
                        "Loaded mesh {} ({:?}) submesh {} references out-of-range material {} (material count: {})",
                        mesh_index, mesh.name, submesh_index, submesh.material, materials.len()
                    );
                    return None;
                }
            }
        }
        for (node_index, node) in nodes.iter().enumerate() {
            if let Some(mesh_index) = node.mesh
                && mesh_index >= meshes.len()
            {
                log::error!(
                    "Loaded node {} ({:?}) references out-of-range mesh {} (mesh count: {})",
                    node_index, node.name, mesh_index, meshes.len()
                );
                return None;
            }
            for &child_index in &node.children {
                if child_index >= nodes.len() {
                    log::error!(
                        "Loaded node {} ({:?}) references out-of-range child node {} (node count: {})",
                        node_index, node.name, child_index, nodes.len()
                    );
                    return None;
                }
            }
        }

        // Share one immutable CPU pixel buffer for every use of the same imported image.
        let texture_pixels = textures.iter().map(|texture| {
            texture.as_ref().map(|texture| Arc::<[u8]>::from(texture.pixels.clone()))
        }).collect::<Vec<_>>();

        let mut texture_roots = Vec::<TextureId>::new();
        let mut material_roots = Vec::<MaterialId>::new();
        let mut registered_meshes = Vec::<MeshId>::with_capacity(meshes.len());

        for (material_index, material) in materials.into_iter().enumerate() {
            let mut desc = MaterialDesc::default();
            desc.name = material.name;
            desc.base_color_factor = crate::math::Vec4::new(
                material.base_color_factor[0], material.base_color_factor[1],
                material.base_color_factor[2], material.base_color_factor[3],
            );
            desc.emissive_factor = crate::math::Vec4::new(
                material.emissive_factor[0], material.emissive_factor[1],
                material.emissive_factor[2], 0.0,
            );
            desc.roughness_factor = material.roughness_factor;
            desc.metallic_factor = material.metallic_factor;
            desc.ior = material.ior.unwrap_or(IOR);
            desc.alpha_mode = match material.alpha_mode {
                LoadedAlphaMode::Opaque => AlphaMode::Opaque,
                LoadedAlphaMode::Blend => AlphaMode::Blend,
                LoadedAlphaMode::Mask { alpha_cutoff } => AlphaMode::Mask { alpha_cutoff },
            };
            desc.sheen = material.sheen.map(|sheen| Sheen {
                color_factor: sheen.color_factor.unwrap_or([0.0; 3]),
                roughness_factor: sheen.roughness_factor.unwrap_or(0.0),
            });
            desc.transmission = material.transmission.as_ref().map(|value| Transmission {
                factor: value.factor,
            });
            desc.volume = material.volume.as_ref().map(|value| Volume {
                thickness_factor: value.thickness_factor,
                attenuation_distance: value.attenuation_distance,
                attenuation_color: value.attenuation_color,
            });

            if let Some(info) = material.base_texture.as_ref() {
                if !self.attach_loaded_texture(&mut desc, &textures, &texture_pixels, info, MaterialTextureSlot::BaseColor, &mut texture_roots) { self.rollback_import(&[], &material_roots, &texture_roots); return None; }
            }
            if let Some((info, scale)) = material.normal_texture.as_ref() {
                desc.normal_scale = *scale;
                if !self.attach_loaded_texture(&mut desc, &textures, &texture_pixels, info, MaterialTextureSlot::Normal, &mut texture_roots) { self.rollback_import(&[], &material_roots, &texture_roots); return None; }
            }
            if let Some(info) = material.metallic_roughness_texture.as_ref() {
                if !self.attach_loaded_texture(&mut desc, &textures, &texture_pixels, info, MaterialTextureSlot::MetallicRoughness, &mut texture_roots) { self.rollback_import(&[], &material_roots, &texture_roots); return None; }
            }
            if let Some((info, strength)) = material.occlusion_texture.as_ref() {
                desc.occlusion_strength = *strength;
                if !self.attach_loaded_texture(&mut desc, &textures, &texture_pixels, info, MaterialTextureSlot::Occlusion, &mut texture_roots) { self.rollback_import(&[], &material_roots, &texture_roots); return None; }
            }
            if let Some(info) = material.emissive_texture.as_ref() {
                if !self.attach_loaded_texture(&mut desc, &textures, &texture_pixels, info, MaterialTextureSlot::Emissive, &mut texture_roots) { self.rollback_import(&[], &material_roots, &texture_roots); return None; }
            }
            if let Some(info) = material.transmission.as_ref().and_then(|value| value.texture.as_ref()) {
                if !self.attach_loaded_texture(&mut desc, &textures, &texture_pixels, info, MaterialTextureSlot::Transmission, &mut texture_roots) { self.rollback_import(&[], &material_roots, &texture_roots); return None; }
            }
            if let Some(info) = material.volume.as_ref().and_then(|value| value.thickness_texture.as_ref()) {
                if !self.attach_loaded_texture(&mut desc, &textures, &texture_pixels, info, MaterialTextureSlot::Volume, &mut texture_roots) { self.rollback_import(&[], &material_roots, &texture_roots); return None; }
            }

            let key = format!("{}:{}", name, material_index);
            let Some(id) = self.create_material(MaterialAsset { desc, key }) else {
                log::error!("Failed to allocate/register material asset at scene-local index {}", material_index);
                self.rollback_import(&[], &material_roots, &texture_roots);
                return None;
            };
            material_roots.push(id);
        }

        for (mesh_index, mesh) in meshes.into_iter().enumerate() {
            let submeshes = mesh.submeshes.into_iter().map(|submesh| SubMesh {
                index_range: submesh.index_range,
                material: material_roots[submesh.material],
            }).collect();

            let asset = MeshAsset {
                desc: MeshDesc {
                    vertices: mesh.vertices,
                    indices: mesh.indices,
                    submeshes,
                    bounds: mesh.bounds,
                },
                mesh_source: MeshSource::File {
                    path: PathBuf::from(name.as_str()),
                    submesh_index: mesh_index,
                },
            };
            let Some(id) = self.create_mesh(asset) else {
                log::error!("Failed to allocate/register mesh asset at scene-local index {}", mesh_index);
                self.rollback_import(&registered_meshes, &material_roots, &texture_roots);
                return None;
            };
            registered_meshes.push(id);
        }

        // Meshes own materials and materials own textures; release importer's temporary roots.
        self.release_many(material_roots.into_iter().map(Into::into));
        self.release_many(texture_roots.into_iter().map(Into::into));
        Some((registered_meshes, nodes, name))
    }

    fn attach_loaded_texture(
        &mut self,
        desc: &mut MaterialDesc,
        textures: &[Option<LoadedTexture>],
        pixel_data: &[Option<Arc<[u8]>>],
        info: &TextureInfo,
        slot: MaterialTextureSlot,
        roots: &mut Vec<TextureId>,
    ) -> bool {
        let Some(Some(texture)) = textures.get(info.image_index) else { return false; };
        let Some(Some(pixels)) = pixel_data.get(info.image_index) else { return false; };
        let usage = crate::assets::texture_asset::TextureUsage::from(slot);
        let asset = TextureAsset {
            desc: TextureDesc::Data {
                pixels: pixels.clone(),
                size: texture.size,
                format: usage.color_space(),
                usage,
                sampler: SamplerDesc::default(),
                mipmaps: true,
            },
        };
        let Some(id) = self.create_texture(asset) else {
            log::error!("Failed to allocate/register texture asset for image {} (slot: {:?})", info.image_index, slot);
            return false;
        };
        roots.push(id);
        let transform = info.transform.as_ref().map(|value| TextureTransform {
            offset: value.offset,
            rotation: value.rotation,
            scale: value.scale,
        });
        desc.set_texture(Some(id), slot, info.tex_coord, transform);
        true
    }

    fn rollback_import(&mut self, meshes: &[MeshId], materials: &[MaterialId], textures: &[TextureId]) {
        self.release_many(meshes.iter().copied().map(Into::into));
        self.release_many(materials.iter().copied().map(Into::into));
        self.release_many(textures.iter().copied().map(Into::into));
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
    fn register_maps_scene_indices_and_uses_image_pixels() {
        use crate::assets::loaded_scene::{
            Format, LoadedMaterial, LoadedMesh, LoadedNode, LoadedScene, LoadedSubMesh,
            LoadedTexture, TextureInfo,
        };
        use crate::ecs::components::TransformComponent;

        let mut store = AssetStore::default();
        let scene = LoadedScene {
            name: "indexed-scene.gltf".into(),
            textures: vec![Some(LoadedTexture {
                pixels: vec![10, 20, 30, 255],
                size: (1, 1),
                format: Format::R8G8B8A8,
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
                local_transform: TransformComponent::default(),
                mesh: Some(0),
                children: Vec::new(),
            }],
        };

        let (meshes, nodes, _) = store.register(scene).unwrap();
        assert_eq!(meshes.len(), 1);
        assert_eq!(nodes[0].mesh, Some(0));

        let mesh = store.meshes.get(meshes[0]).unwrap();
        let material_id = mesh.desc.submeshes[0].material;
        let material = store.materials.get(material_id).unwrap();
        let texture_id = material.desc.texture(MaterialTextureSlot::BaseColor).unwrap();
        let texture = store.textures.get(texture_id).unwrap();

        assert!(matches!(
            &texture.desc,
            crate::assets::texture_asset::TextureDesc::Data { pixels, size, usage: TextureUsage::Albedo, .. }
                if pixels.as_ref() == &[10, 20, 30, 255] && *size == (1, 1)
        ));

        store.release(meshes[0].into());
        assert!(store.meshes.get(meshes[0]).is_none());
        assert!(store.materials.get(material_id).is_none());
        assert!(store.textures.get(texture_id).is_none());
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
