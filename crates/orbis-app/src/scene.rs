use std::{
    fs,
    path::{Path, PathBuf},
};

use legion::*;
use serde::{Deserialize, Serialize};

use crate::app::{
    domain::events::{DomainEvent, SceneEvent},
    render_extraction::build_render_objects,
};
use crate::ecs::components::*;
use crate::globals::Globals;
use orbis_engine::{
    assets::{
        AssetStore, LoadedMaterial, LoadedMesh, LoadedNode, LoadedScene, LoadedSubMesh,
        LoadedTexture, LoadedTransform, MeshVertexData, RegisteredScene, TextureInfo,
        gltf_loader::load_gltf, register_scene,
    },
    engine::application::EngineRequestSink,
    renderer::RenderObjects,
};

#[derive(Serialize, Deserialize, Default)]
pub struct SceneFile {
    pub version: u32,
    pub scenes: Vec<SceneEntry>,
    pub lights: Vec<LightEntry>,
}

#[derive(Serialize, Deserialize)]
pub struct SceneEntry {
    pub path: String,
    pub transform: TransformComponent,
}

#[derive(Serialize, Deserialize)]
pub struct LightEntry {
    pub light_component: LightComponent,
    pub tag: TagComponent,
    pub transform: TransformComponent,
}

pub struct Scene {
    pub filename: Option<String>,
    pub world: World,
    pub resources: Resources,
    pub schedule: Schedule,
    dirty: bool,
    pub render_objects: RenderObjects,
}

impl Default for Scene {
    fn default() -> Self {
        let world = World::default();
        let schedule = crate::ecs::create_current_scene_schedule_builder();
        let resources = Resources::default();
        Scene {
            filename: None,
            world,
            resources,
            schedule,
            dirty: true,
            render_objects: RenderObjects::default(),
        }
    }
}

impl Scene {
    pub fn update_scene(&mut self, requests: &mut dyn EngineRequestSink, globals: &Globals) {
        self.schedule.execute(&mut self.world, &mut self.resources);
        self.render_objects = build_render_objects(&self.world, globals);

        if self.dirty {
            let title = self
                .filename
                .as_deref()
                .and_then(|path| Path::new(path).file_name())
                .and_then(|name| name.to_str())
                .unwrap_or("Untitled scene *");
            requests.set_window_title(title.into());
            self.dirty = false;
        }
    }
}

impl Scene {
    pub fn clear_scene(&mut self, asset_store: &mut AssetStore) {
        for entity in hierarchy::collect_hierarchy_root_entities(&self.world).iter() {
            hierarchy::remove_entity(asset_store, *entity, &mut self.world);
        }
        self.filename = None;
        self.dirty = true;
    }

    pub fn save(&mut self, asset_store: &AssetStore) -> anyhow::Result<()> {
        let filename = self
            .filename
            .clone()
            .ok_or_else(|| anyhow::anyhow!("Nessun file scena aperto"))?;
        self.save_persistent_scene(filename, asset_store)
    }

    pub fn save_persistent_scene<P: AsRef<Path>>(
        &mut self,
        filename: P,
        asset_store: &AssetStore,
    ) -> anyhow::Result<()> {
        use std::collections::{HashMap, HashSet};
        use uuid::Uuid;

        let roots = hierarchy::collect_hierarchy_root_entities(&self.world);
        let mut ordered = Vec::new();
        let mut visited = HashSet::new();
        let mut pending = roots;
        while let Some(entity) = pending.pop() {
            if !visited.insert(entity) {
                continue;
            }
            let entry = self
                .world
                .entry_ref(entity)
                .map_err(|_| anyhow::anyhow!("Scene hierarchy contains a missing entity"))?;
            let hierarchy = entry
                .get_component::<HierarchyComponent>()
                .map_err(|_| anyhow::anyhow!("Scene entity has no hierarchy component"))?;
            pending.extend(hierarchy.children.iter().copied());
            ordered.push(entity);
        }

        let mut ids = HashMap::with_capacity(ordered.len());
        for entity in ordered.iter().copied() {
            let existing = self.world.entry_ref(entity).ok().and_then(|entry| {
                entry
                    .get_component::<PersistentIdComponent>()
                    .ok()
                    .map(|component| component.id)
            });
            let id = existing.unwrap_or_else(Uuid::new_v4);
            if existing.is_none()
                && let Some(mut entry) = self.world.entry(entity)
            {
                entry.add_component(PersistentIdComponent { id });
            }
            ids.insert(entity, id);
        }
        let mut model_references = HashMap::<String, String>::new();
        let mut entities = Vec::with_capacity(ordered.len());

        for runtime_entity in ordered {
            let entry = self
                .world
                .entry_ref(runtime_entity)
                .map_err(|_| anyhow::anyhow!("Scene hierarchy contains a missing entity"))?;
            let tag = entry
                .get_component::<TagComponent>()
                .map_err(|_| anyhow::anyhow!("Scene entity has no tag component"))?;
            let transform = entry
                .get_component::<TransformComponent>()
                .map_err(|_| anyhow::anyhow!("Scene entity has no transform component"))?;
            let hierarchy = entry
                .get_component::<HierarchyComponent>()
                .map_err(|_| anyhow::anyhow!("Scene entity has no hierarchy component"))?;

            let mut components = vec![orbis_scene::Component::Transform(
                crate::scene_format::to_persistent_transform(transform),
            )];

            if let Ok(mesh_component) = entry.get_component::<MeshComponent>() {
                let mesh_asset =
                    asset_store
                        .meshes
                        .get(mesh_component.handle)
                        .ok_or_else(|| {
                            anyhow::anyhow!("Scene entity references a missing mesh asset")
                        })?;
                let orbis_engine::assets::mesh_asset::MeshSource::File {
                    path: source_path,
                    submesh_index,
                } = &mesh_asset.mesh_source;
                let source_key = source_path.to_string_lossy().to_string();
                let model_path = if let Some(path) = model_references.get(&source_key) {
                    path.clone()
                } else {
                    let path = persist_model_source(source_path)?;
                    model_references.insert(source_key, path.clone());
                    path
                };
                components.push(orbis_scene::Component::Mesh(orbis_scene::MeshComponent {
                    asset: orbis_scene::AssetReference::new(model_path)?,
                    submesh_index: *submesh_index,
                }));
            }

            if let Ok(light) = entry.get_component::<LightComponent>() {
                components.push(orbis_scene::Component::Light(
                    crate::scene_format::to_persistent_light(light),
                ));
            }
            if let Ok(camera) = entry.get_component::<CameraComponent>() {
                components.push(orbis_scene::Component::Camera(
                    crate::scene_format::to_persistent_camera(camera),
                ));
            }

            let parent = hierarchy
                .parent
                .map(|parent| {
                    ids.get(&parent).copied().ok_or_else(|| {
                        anyhow::anyhow!("Scene entity parent is not part of the hierarchy")
                    })
                })
                .transpose()?;

            entities.push(orbis_scene::Entity {
                id: ids[&runtime_entity],
                name: tag.name.clone(),
                parent,
                components,
            });
        }

        let mut document = orbis_scene::SceneDocument::new(
            filename
                .as_ref()
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("Scene"),
        );
        document.scene.entities = entities;
        document.save_to_file(&filename)?;

        self.filename = Some(filename.as_ref().to_string_lossy().to_string());
        self.dirty = true;
        Ok(())
    }

    pub fn save_scene_json<P: AsRef<Path>>(&mut self, filename: P) -> anyhow::Result<()> {
        let mut scenes = Vec::new();
        let mut query = <(&SceneComponent, &TransformComponent)>::query();
        for (scene, transform) in query.iter(&self.world) {
            scenes.push(SceneEntry {
                path: scene.path.clone(),
                transform: transform.clone(),
            });
        }
        let mut lights = Vec::new();
        let mut query = <(&LightComponent, &TagComponent, &TransformComponent)>::query();
        for (light, tag, transform) in query.iter(&self.world) {
            lights.push(LightEntry {
                light_component: light.clone(),
                tag: tag.clone(),
                transform: transform.clone(),
            });
        }
        let file = SceneFile {
            version: 1,
            scenes,
            lights,
        };
        let json = serde_json::to_string_pretty(&file)?;
        fs::write(&filename, json)?;
        let string_name = filename.as_ref().to_string_lossy().to_string();
        self.filename = Some(string_name);
        self.dirty = true;
        Ok(())
    }

    pub fn open_persistent_scene<P: AsRef<Path>>(
        &mut self,
        filename: P,
        document: orbis_scene::SceneDocument,
        asset_store: &mut AssetStore,
    ) -> anyhow::Result<()> {
        let spawn_started = std::time::Instant::now();
        let mut world = World::default();
        spawn_persistent_entities(&document.scene, &mut world, asset_store)?;
        log::debug!(
            "Scene load [total persistent entity/asset reconstruction]: {:.3} ms ({} entities)",
            spawn_started.elapsed().as_secs_f64() * 1000.0,
            document.scene.entities.len()
        );

        self.clear_scene(asset_store);
        self.world = world;
        self.filename = Some(filename.as_ref().to_string_lossy().to_string());
        self.dirty = true;
        Ok(())
    }

    pub fn open_scene<P: AsRef<Path>>(&mut self, filename: P) -> anyhow::Result<Vec<DomainEvent>> {
        let json = fs::read_to_string(&filename)?;
        let scene_file: SceneFile = serde_json::from_str(&json)?;
        let mut events = Vec::new();

        for scene in scene_file.scenes {
            let scene_path = PathBuf::from(&scene.path);
            let pathname = if scene_path.is_absolute() {
                scene_path
            } else {
                filename
                    .as_ref()
                    .parent()
                    .unwrap_or_else(|| Path::new(""))
                    .join(scene_path)
            };
            let root_transform = scene.transform.clone();
            if scene.path == "demo-cube" {
                events.push(DomainEvent::Scene(SceneEvent::CreateDemoCube(
                    root_transform,
                )));
            } else if let Some(loaded) = load_gltf(pathname) {
                events.push(DomainEvent::Scene(SceneEvent::AddComponent(
                    loaded,
                    root_transform,
                )));
            }
            log::info!("Loading scene: {}", scene.path);
        }
        for light in scene_file.lights {
            events.push(DomainEvent::Scene(SceneEvent::AddLightComponent(
                light.light_component,
                light.tag,
                light.transform,
            )));
            // Add the light component to the world
        }

        self.filename = Some(filename.as_ref().to_string_lossy().to_string());
        self.dirty = true;
        Ok(events)
    }
}

/// Creates the runtime entity hierarchy represented by a persistent scene.
/// Component payloads that require asset loading are applied in a separate pass.
fn spawn_persistent_entities(
    scene: &orbis_scene::Scene,
    world: &mut legion::World,
    asset_store: &mut AssetStore,
) -> anyhow::Result<std::collections::HashMap<uuid::Uuid, legion::Entity>> {
    use std::collections::HashMap;

    let phase_started = std::time::Instant::now();
    scene
        .validate_hierarchy()
        .map_err(|error| anyhow::anyhow!("Invalid persistent scene hierarchy: {error:?}"))?;
    log::debug!(
        "Scene load [hierarchy validation]: {:.3} ms",
        phase_started.elapsed().as_secs_f64() * 1000.0
    );

    // Register each referenced model once. The returned mesh IDs are temporary
    // roots; each ECS mesh component acquires its own reference below.
    let mut model_meshes = HashMap::<PathBuf, Vec<orbis_engine::assets::MeshId>>::new();
    let mut registered_roots = Vec::<orbis_engine::assets::MeshId>::new();

    for entity in &scene.entities {
        for component in &entity.components {
            let orbis_scene::Component::Mesh(mesh) = component else {
                continue;
            };
            let asset_path = mesh.asset.path().to_owned();
            let model_key = crate::scene_format::resolve_asset_reference(&mesh.asset);
            if let Some(meshes) = model_meshes.get(&model_key) {
                log::debug!("Scene load [model cache hit]: {asset_path}");
                if mesh.submesh_index >= meshes.len() {
                    for id in registered_roots.drain(..) {
                        asset_store.release(id.into());
                    }
                    return Err(anyhow::anyhow!(
                        "Model asset '{}' has no mesh at index {}",
                        asset_path,
                        mesh.submesh_index
                    ));
                }
                continue;
            }

            let model_load_started = std::time::Instant::now();
            let model = match crate::scene_format::load_persistent_model(&mesh.asset) {
                Ok(model) => model,
                Err(error) => {
                    for id in registered_roots.drain(..) {
                        asset_store.release(id.into());
                    }
                    return Err(
                        error.context(format!("Failed to load model asset '{}'", asset_path))
                    );
                }
            };
            log::debug!(
                "Scene load [model read + RON deserialization]: {:.3} ms ({})",
                model_load_started.elapsed().as_secs_f64() * 1000.0,
                asset_path
            );

            if mesh.submesh_index >= model.meshes.len() {
                for id in registered_roots.drain(..) {
                    asset_store.release(id.into());
                }
                return Err(anyhow::anyhow!(
                    "Model asset '{}' has no mesh at index {}",
                    asset_path,
                    mesh.submesh_index
                ));
            }

            let conversion_started = std::time::Instant::now();
            let loaded = crate::scene_format::to_loaded_scene(model, asset_path.clone());
            log::debug!(
                "Scene load [ModelData -> LoadedScene conversion]: {:.3} ms ({})",
                conversion_started.elapsed().as_secs_f64() * 1000.0,
                asset_path
            );

            let registration_started = std::time::Instant::now();
            let Some(registered) = register_scene(asset_store, loaded) else {
                for id in registered_roots.drain(..) {
                    asset_store.release(id.into());
                }
                return Err(anyhow::anyhow!(
                    "Failed to register model asset '{}'",
                    asset_path
                ));
            };
            log::debug!(
                "Scene load [asset registration]: {:.3} ms ({} meshes, {} models registered)",
                registration_started.elapsed().as_secs_f64() * 1000.0,
                registered.meshes.len(),
                model_meshes.len() + 1
            );
            registered_roots.extend(registered.meshes.iter().copied());
            model_meshes.insert(model_key, registered.meshes);
        }
    }

    let mut entities = HashMap::with_capacity(scene.entities.len());

    let entity_creation_started = std::time::Instant::now();
    for persistent_entity in &scene.entities {
        let transform = persistent_entity
            .components
            .iter()
            .find_map(|component| match component {
                orbis_scene::Component::Transform(transform) => {
                    Some(crate::scene_format::to_runtime_transform(transform))
                }
                _ => None,
            })
            .unwrap_or_default();

        let entity = world.push((
            TagComponent {
                name: persistent_entity.name.clone(),
            },
            transform,
            HierarchyComponent::default(),
            GlobalModelComponent::default(),
            PersistentIdComponent {
                id: persistent_entity.id,
            },
        ));

        if persistent_entity.parent.is_none()
            && let Some(mut entry) = world.entry(entity)
        {
            entry.add_component(SceneComponent {
                path: scene.name.clone(),
            });
        }

        for component in &persistent_entity.components {
            match component {
                orbis_scene::Component::Light(light) => {
                    if let Some(mut entry) = world.entry(entity) {
                        entry.add_component(crate::scene_format::to_runtime_light(light));
                    }
                }
                orbis_scene::Component::Mesh(mesh) => {
                    let model_key = crate::scene_format::resolve_asset_reference(&mesh.asset);
                    let mesh_id = model_meshes[&model_key][mesh.submesh_index];
                    asset_store.retain(mesh_id.into());
                    if let Some(mut entry) = world.entry(entity) {
                        entry.add_component(MeshComponent { handle: mesh_id });
                        if let Some(mesh_asset) = asset_store.meshes.get(mesh_id) {
                            let bounds = &mesh_asset.desc.bounds;
                            entry.add_component(BoundingBoxComponent {
                                bounding_box: bounds.clone(),
                                global_bounding_box: bounds.clone(),
                            });
                        }
                    }
                }
                orbis_scene::Component::Camera(camera) => {
                    if let Some(mut entry) = world.entry(entity) {
                        entry.add_component(crate::scene_format::to_runtime_camera(camera));
                    }
                }
                orbis_scene::Component::Transform(_) => {}
            }
        }

        entities.insert(persistent_entity.id, entity);
    }

    log::debug!(
        "Scene load [ECS entity/component creation]: {:.3} ms ({} entities)",
        entity_creation_started.elapsed().as_secs_f64() * 1000.0,
        entities.len()
    );

    let hierarchy_started = std::time::Instant::now();
    for persistent_entity in &scene.entities {
        let Some(parent_id) = persistent_entity.parent else {
            continue;
        };
        let parent = entities[&parent_id];
        let child = entities[&persistent_entity.id];

        if let Some(mut entry) = world.entry(parent)
            && let Ok(hierarchy) = entry.get_component_mut::<HierarchyComponent>()
        {
            hierarchy.children.push(child);
        }

        if let Some(mut entry) = world.entry(child)
            && let Ok(hierarchy) = entry.get_component_mut::<HierarchyComponent>()
        {
            hierarchy.parent = Some(parent);
        }
    }

    log::debug!(
        "Scene load [ECS hierarchy reconstruction]: {:.3} ms",
        hierarchy_started.elapsed().as_secs_f64() * 1000.0
    );

    for id in registered_roots {
        asset_store.release(id.into());
    }

    Ok(entities)
}

fn persist_model_source(source_path: &Path) -> anyhow::Result<String> {
    let source = source_path.to_string_lossy();

    if source == "demo-cube" {
        let relative = "models/demo-cube.orbis";
        let asset = orbis_scene::AssetReference::new(relative)?;
        let model = crate::scene_format::to_persistent_model(&demo_cube_scene())?;
        crate::scene_format::save_persistent_model(
            &model,
            crate::scene_format::resolve_asset_reference(&asset),
        )?;
        return Ok(relative.into());
    }

    match source_path
        .extension()
        .and_then(|extension| extension.to_str())
    {
        Some("orbis") => {
            let relative = source.to_string();
            let asset = orbis_scene::AssetReference::new(relative.clone())?;
            crate::scene_format::load_persistent_model(&asset)?;
            return Ok(relative);
        }
        Some("ron") => {
            let model = crate::scene_format::load_persistent_model(
                &orbis_scene::AssetReference::new(source.to_string())?,
            )?;
            let relative = if let Some(stem) = source.strip_suffix(".orbis.ron") {
                format!("{stem}.orbis")
            } else {
                source_path
                    .with_extension("orbis")
                    .to_string_lossy()
                    .to_string()
            };
            let asset = orbis_scene::AssetReference::new(relative.clone())?;
            crate::scene_format::save_persistent_model(
                &model,
                crate::scene_format::resolve_asset_reference(&asset),
            )?;
            return Ok(relative);
        }
        _ => {}
    }

    let loaded = load_gltf(source_path).ok_or_else(|| {
        anyhow::anyhow!(
            "Failed to reload imported model '{}'",
            source_path.display()
        )
    })?;
    let model = crate::scene_format::to_persistent_model(&loaded)?;

    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source_path.to_string_lossy().hash(&mut hasher);
    let hash = hasher.finish();
    let stem = source_path
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("model");
    let relative = format!("models/{stem}-{hash:016x}.orbis");
    let asset = orbis_scene::AssetReference::new(relative.clone())?;
    crate::scene_format::save_persistent_model(
        &model,
        crate::scene_format::resolve_asset_reference(&asset),
    )?;
    Ok(relative)
}

fn collect_mesh_nodes(nodes: &[LoadedNode], index: usize, output: &mut Vec<usize>) -> bool {
    let node = &nodes[index];
    let mut has_mesh_child = false;
    for &child in &node.children {
        if collect_mesh_nodes(nodes, child, output) {
            has_mesh_child = true;
        }
    }
    if node.mesh.is_some() || has_mesh_child {
        output.push(index);
        true
    } else {
        false
    }
}

/// Creates ECS entities from the imported node hierarchy and transfers mesh
/// ownership from LoadedScene to those entities. Each MeshComponent keeps a
/// MeshId; the matching GPU mesh is maintained separately by sync_gpu_assets.
pub fn spawn_scene(
    world: &mut legion::World,
    loaded: LoadedScene,
    asset_store: &mut AssetStore,
    root_transform: TransformComponent,
) {
    let Some(registered) = register_scene(asset_store, loaded) else {
        log::error!(
            "Failed to register loaded scene; see the preceding validation or asset allocation error"
        );
        return;
    };
    let RegisteredScene {
        meshes: mesh_ids,
        nodes,
        name,
    } = registered;

    let mut mesh_node_indices = Vec::new();
    if !nodes.is_empty() {
        collect_mesh_nodes(&nodes, 0, &mut mesh_node_indices);
    }
    let mut node_to_entity = vec![None; nodes.len()];

    for node_idx in mesh_node_indices.iter() {
        let node = &nodes[*node_idx];
        let transform = if *node_idx == 0 {
            root_transform.clone()
        } else {
            TransformComponent {
                position: node.local_transform.position,
                rotation: node.local_transform.rotation,
                scale: node.local_transform.scale,
            }
        };
        let entity = world.push((
            TagComponent {
                name: node.name.clone(),
            },
            transform,
            HierarchyComponent::default(),
            GlobalModelComponent::default(),
        ));
        if *node_idx == 0
            && let Some(mut entry) = world.entry(entity)
        {
            entry.add_component(SceneComponent { path: name.clone() });
        }
        node_to_entity[*node_idx] = Some(entity);
    }

    for node_idx in mesh_node_indices.iter() {
        let node = &nodes[*node_idx];
        if let Some(local_mesh_index) = node.mesh {
            let entity = node_to_entity[*node_idx].unwrap();
            // validate_scene checked this scene-local mesh index before registration.
            let mesh_id = mesh_ids[local_mesh_index];
            asset_store.retain(mesh_id.into());
            if let Some(mut entry) = world.entry(entity) {
                entry.add_component(MeshComponent { handle: mesh_id });
                if let Some(mesh_asset) = asset_store.meshes.get(mesh_id) {
                    let bbox = &mesh_asset.desc.bounds;
                    entry.add_component(BoundingBoxComponent {
                        bounding_box: bbox.clone(),
                        global_bounding_box: bbox.clone(),
                    });
                }
            }
        }
    }

    // Each entity owns its mesh reference; release the temporary references returned by registration.
    for mesh_id in mesh_ids.iter().copied() {
        asset_store.release(mesh_id.into());
    }

    for node_idx in mesh_node_indices.iter() {
        let node = &nodes[*node_idx];
        let Some(parent) = node_to_entity[*node_idx] else {
            continue;
        };
        for &child_idx in &node.children {
            let Some(child) = node_to_entity.get(child_idx).copied().flatten() else {
                continue;
            };
            if let Ok(mut entry) = world.entry_mut(parent)
                && let Ok(h) = entry.get_component_mut::<HierarchyComponent>()
            {
                h.children.push(child);
            }
            if let Ok(mut entry) = world.entry_mut(child)
                && let Ok(h) = entry.get_component_mut::<HierarchyComponent>()
            {
                h.parent = Some(parent);
            }
        }
    }
}

/// Builds the built-in textured cube payload. References are vector indices local to this scene.
/// AssetStore assigns global IDs when the scene is spawned.
pub(crate) fn demo_cube_scene() -> LoadedScene {
    // Keep vertices independent per face: sharing cube corners would average
    // the face normals and produce incorrect smooth shading.
    let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
        // -Z
        (
            [
                [-1.0, -1.0, -1.0],
                [-1.0, 1.0, -1.0],
                [1.0, 1.0, -1.0],
                [1.0, -1.0, -1.0],
            ],
            [0.0, 0.0, -1.0],
        ),
        // +Z
        (
            [
                [-1.0, -1.0, 1.0],
                [1.0, -1.0, 1.0],
                [1.0, 1.0, 1.0],
                [-1.0, 1.0, 1.0],
            ],
            [0.0, 0.0, 1.0],
        ),
        // -Y
        (
            [
                [-1.0, -1.0, -1.0],
                [1.0, -1.0, -1.0],
                [1.0, -1.0, 1.0],
                [-1.0, -1.0, 1.0],
            ],
            [0.0, -1.0, 0.0],
        ),
        // +Y
        (
            [
                [-1.0, 1.0, -1.0],
                [-1.0, 1.0, 1.0],
                [1.0, 1.0, 1.0],
                [1.0, 1.0, -1.0],
            ],
            [0.0, 1.0, 0.0],
        ),
        // -X
        (
            [
                [-1.0, -1.0, -1.0],
                [-1.0, -1.0, 1.0],
                [-1.0, 1.0, 1.0],
                [-1.0, 1.0, -1.0],
            ],
            [-1.0, 0.0, 0.0],
        ),
        // +X
        (
            [
                [1.0, -1.0, -1.0],
                [1.0, 1.0, -1.0],
                [1.0, 1.0, 1.0],
                [1.0, -1.0, 1.0],
            ],
            [1.0, 0.0, 0.0],
        ),
    ];
    let face_uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);

    for (face_index, (positions, normal)) in faces.into_iter().enumerate() {
        let edge = [
            positions[1][0] - positions[0][0],
            positions[1][1] - positions[0][1],
            positions[1][2] - positions[0][2],
        ];
        let edge_length = (edge[0] * edge[0] + edge[1] * edge[1] + edge[2] * edge[2]).sqrt();
        let tangent = [
            edge[0] / edge_length,
            edge[1] / edge_length,
            edge[2] / edge_length,
            1.0,
        ];
        for (position, uv) in positions.into_iter().zip(face_uvs) {
            vertices.push(MeshVertexData {
                position,
                normal,
                tangent,
                uv: [uv[0], uv[1], 0.0, 0.0],
            });
        }

        let base = (face_index * 4) as u32;
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    let texture_path = orbis_engine::asset_path("models/cube/Cube_BaseColor.png");
    let image = image::open(&texture_path)
        .expect("demo cube base-color image must be available")
        .into_rgba8();
    let texture_size = (image.width(), image.height());
    let texture_pixels = image.into_raw();

    LoadedScene {
        name: "demo-cube".into(),
        textures: vec![Some(LoadedTexture {
            pixels: texture_pixels,
            size: texture_size,
        })],
        materials: vec![LoadedMaterial {
            name: "Demo cube material".into(),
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
            vertices,
            indices,
            submeshes: vec![LoadedSubMesh {
                index_range: 0..36,
                material: 0,
            }],
            bounds: ([-1.0; 3], [1.0; 3]).into(),
            name: "Demo Cube".into(),
        }],
        nodes: vec![LoadedNode {
            name: "Demo Cube".into(),
            local_transform: LoadedTransform::default(),
            mesh: Some(0),
            children: Vec::new(),
        }],
    }
}

/// Adds the built-in demo cube to the current scene.
pub(crate) fn spawn_demo_cube(
    world: &mut legion::World,
    asset_store: &mut AssetStore,
    transform: TransformComponent,
) {
    spawn_scene(world, demo_cube_scene(), asset_store, transform);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::components::{MeshComponent, SceneComponent, TagComponent};
    use orbis_engine::assets::material_desc::MaterialTextureSlot;

    #[test]
    fn spawn_scene_registers_cube_mesh_material_texture_and_ecs_entity() {
        let mut world = World::default();
        let mut asset_store = AssetStore::default();

        spawn_demo_cube(&mut world, &mut asset_store, TransformComponent::default());

        let mut query = <(&MeshComponent, &TagComponent, &SceneComponent)>::query();
        let entities: Vec<_> = query.iter(&world).collect();
        assert_eq!(entities.len(), 1);

        let (mesh_component, tag, scene) = entities[0];
        assert_eq!(tag.name, "Demo Cube");
        assert_eq!(scene.path, "demo-cube");

        let mesh = asset_store
            .meshes
            .get(mesh_component.handle)
            .expect("spawned entity mesh must be registered");
        assert_eq!(mesh.desc.vertices.len(), 24);
        assert_eq!(mesh.desc.indices.len(), 36);
        for face in mesh.desc.vertices.chunks_exact(4) {
            let normal = face[0].normal;
            assert!(face.iter().all(|vertex| vertex.normal == normal));
            assert_eq!(face[0].uv, [0.0, 0.0, 0.0, 0.0]);
            assert_eq!(face[1].uv, [1.0, 0.0, 0.0, 0.0]);
            assert_eq!(face[2].uv, [1.0, 1.0, 0.0, 0.0]);
            assert_eq!(face[3].uv, [0.0, 1.0, 0.0, 0.0]);
        }
        assert_eq!(mesh.desc.submeshes.len(), 1);

        let material_id = mesh.desc.submeshes[0].material;
        let material = asset_store
            .materials
            .get(material_id)
            .expect("cube material must be registered");
        let texture_id = material
            .desc
            .texture(MaterialTextureSlot::BaseColor)
            .expect("cube base-color texture must be attached");
        let texture = asset_store
            .textures
            .get(texture_id)
            .expect("cube texture must be registered");
        assert!(matches!(
            &texture.desc,
            orbis_engine::assets::texture_asset::TextureDesc::Data {
                usage: orbis_engine::assets::texture_asset::TextureUsage::Albedo,
                ..
            }
        ));

        assert_eq!(asset_store.meshes.len(), 1);
        assert_eq!(asset_store.textures.len(), 1);
    }

    #[test]
    fn clear_scene_releases_mesh_material_and_texture_assets() {
        let mut scene = Scene::default();
        let mut asset_store = AssetStore::default();

        spawn_demo_cube(
            &mut scene.world,
            &mut asset_store,
            TransformComponent::default(),
        );

        let mesh_id = {
            let mut query = <&MeshComponent>::query();
            query.iter(&scene.world).next().unwrap().handle
        };
        let material_id = asset_store.meshes.get(mesh_id).unwrap().desc.submeshes[0].material;
        let texture_id = asset_store
            .materials
            .get(material_id)
            .unwrap()
            .desc
            .texture(MaterialTextureSlot::BaseColor)
            .unwrap();

        assert!(asset_store.meshes.get(mesh_id).is_some());
        assert!(asset_store.materials.get(material_id).is_some());
        assert!(asset_store.textures.get(texture_id).is_some());

        scene.clear_scene(&mut asset_store);

        assert!(asset_store.meshes.get(mesh_id).is_none());
        assert!(asset_store.materials.get(material_id).is_none());
        assert!(asset_store.textures.get(texture_id).is_none());
        assert_eq!(asset_store.meshes.len(), 0);
        assert_eq!(asset_store.materials.len(), 0);
        assert_eq!(asset_store.textures.len(), 0);
    }
    #[test]
    fn persistent_scene_entities_rebuild_runtime_names_transforms_and_hierarchy() {
        let mut root = orbis_scene::Entity::new("Root");
        let mut child = orbis_scene::Entity::new("Child");
        let root_id = root.id;
        let child_id = child.id;
        child.parent = Some(root_id);

        root.components
            .push(orbis_scene::Component::Transform(orbis_scene::Transform {
                translation: [1.0, 2.0, 3.0],
                rotation: [0.1, 0.2, 0.3],
                scale: [2.0, 2.0, 2.0],
            }));
        child
            .components
            .push(orbis_scene::Component::Transform(orbis_scene::Transform {
                translation: [4.0, 5.0, 6.0],
                rotation: [0.4, 0.5, 0.6],
                scale: [1.0, 1.0, 1.0],
            }));

        let persistent_scene = orbis_scene::Scene {
            name: "Test scene".into(),
            entities: vec![root, child],
        };
        let mut world = World::default();

        let entities =
            spawn_persistent_entities(&persistent_scene, &mut world, &mut AssetStore::default())
                .unwrap();

        let root_entity = entities[&root_id];
        let child_entity = entities[&child_id];
        let root_entry = world.entry_ref(root_entity).unwrap();
        let root_tag = root_entry.get_component::<TagComponent>().unwrap();
        let root_transform = root_entry.get_component::<TransformComponent>().unwrap();
        let root_hierarchy = root_entry.get_component::<HierarchyComponent>().unwrap();
        assert_eq!(root_tag.name, "Root");
        assert_eq!(root_transform.position, [1.0, 2.0, 3.0]);
        assert_eq!(root_transform.rotation, [0.1, 0.2, 0.3]);
        assert_eq!(root_transform.scale, [2.0, 2.0, 2.0]);
        assert_eq!(root_hierarchy.parent, None);
        assert_eq!(root_hierarchy.children, vec![child_entity]);
        let root_scene = root_entry.get_component::<SceneComponent>().unwrap();
        assert_eq!(root_scene.path, "Test scene");

        let child_entry = world.entry_ref(child_entity).unwrap();
        let child_tag = child_entry.get_component::<TagComponent>().unwrap();
        let child_transform = child_entry.get_component::<TransformComponent>().unwrap();
        let child_hierarchy = child_entry.get_component::<HierarchyComponent>().unwrap();
        assert_eq!(child_tag.name, "Child");
        assert_eq!(child_transform.position, [4.0, 5.0, 6.0]);
        assert_eq!(child_hierarchy.parent, Some(root_entity));
        assert!(child_hierarchy.children.is_empty());
    }

    #[test]
    fn persistent_scene_entities_rebuild_runtime_lights() {
        let mut entity = orbis_scene::Entity::new("Directional light");
        entity
            .components
            .push(orbis_scene::Component::Light(orbis_scene::LightComponent {
                color: [0.8, 0.6, 0.4],
                directional: true,
                cast_shadow: true,
                frustum: false,
            }));
        let entity_id = entity.id;
        let persistent_scene = orbis_scene::Scene {
            name: "Lighting scene".into(),
            entities: vec![entity],
        };
        let mut world = World::default();

        let entities =
            spawn_persistent_entities(&persistent_scene, &mut world, &mut AssetStore::default())
                .unwrap();
        let entry = world.entry_ref(entities[&entity_id]).unwrap();
        let light = entry
            .get_component::<crate::ecs::components::LightComponent>()
            .unwrap();

        assert_eq!(light.color, [0.8, 0.6, 0.4]);
        assert!(light.directional);
        assert!(light.cast_shadow);
        assert!(!light.frustum);
    }

    #[test]
    fn persistent_scene_rebuilds_cube_mesh_from_model_asset() {
        let model = crate::scene_format::to_persistent_model(&demo_cube_scene()).unwrap();
        let relative_path = format!("models/orbis-test-{}.orbis", uuid::Uuid::new_v4());
        let asset = orbis_scene::AssetReference::new(relative_path.clone()).unwrap();
        let model_path = crate::scene_format::resolve_asset_reference(&asset);
        crate::scene_format::save_persistent_model(&model, &model_path).unwrap();

        let mut entity = orbis_scene::Entity::new("Persistent Cube");
        let entity_id = entity.id;
        entity
            .components
            .push(orbis_scene::Component::Mesh(orbis_scene::MeshComponent {
                asset,
                submesh_index: 0,
            }));
        let mut second_entity = orbis_scene::Entity::new("Persistent Cube Instance");
        let second_entity_id = second_entity.id;
        second_entity
            .components
            .push(orbis_scene::Component::Mesh(orbis_scene::MeshComponent {
                asset: orbis_scene::AssetReference::new(relative_path).unwrap(),
                submesh_index: 0,
            }));
        let persistent_scene = orbis_scene::Scene {
            name: "Persistent cube scene".into(),
            entities: vec![entity, second_entity],
        };

        let mut world = World::default();
        let mut asset_store = AssetStore::default();
        let entities =
            spawn_persistent_entities(&persistent_scene, &mut world, &mut asset_store).unwrap();
        std::fs::remove_file(&model_path).unwrap();

        assert_eq!(asset_store.meshes.len(), 1);
        assert_eq!(entities.len(), 2);

        let runtime_entity = entities[&entity_id];
        let entry = world.entry_ref(runtime_entity).unwrap();
        let tag = entry.get_component::<TagComponent>().unwrap();
        let mesh_component = entry.get_component::<MeshComponent>().unwrap();
        assert_eq!(tag.name, "Persistent Cube");

        let second_entry = world.entry_ref(entities[&second_entity_id]).unwrap();
        let second_mesh_component = second_entry.get_component::<MeshComponent>().unwrap();
        assert_eq!(mesh_component.handle, second_mesh_component.handle);

        let mesh = asset_store.meshes.get(mesh_component.handle).unwrap();
        assert_eq!(mesh.desc.vertices.len(), 24);
        assert_eq!(mesh.desc.indices.len(), 36);
        assert_eq!(mesh.desc.submeshes.len(), 1);
        let material_id = mesh.desc.submeshes[0].material;
        let material = asset_store.materials.get(material_id).unwrap();
        let texture_id = material
            .desc
            .texture(MaterialTextureSlot::BaseColor)
            .unwrap();
        assert!(asset_store.textures.get(texture_id).is_some());
    }

    #[test]
    fn demo_cube_scene_saves_and_reloads_with_mesh_material_texture_and_transform() {
        let scene_path = std::env::temp_dir().join(format!(
            "orbis-scene-roundtrip-{}.ron",
            uuid::Uuid::new_v4()
        ));
        let model_path = orbis_engine::asset_path("models/demo-cube.orbis");
        let mut scene = Scene::default();
        let mut asset_store = AssetStore::default();
        let transform = TransformComponent {
            position: [3.0, 4.0, 5.0],
            rotation: [0.1, 0.2, 0.3],
            scale: [2.0, 2.0, 2.0],
        };

        spawn_demo_cube(&mut scene.world, &mut asset_store, transform.clone());
        scene
            .save_persistent_scene(&scene_path, &asset_store)
            .unwrap();
        let first_document = orbis_scene::SceneDocument::load_from_file(&scene_path).unwrap();
        let persistent_id = first_document.scene.entities[0].id;

        // Recreate the runtime state from scratch: the load must not depend on
        // any entities or assets left in memory by the save operation.
        drop(scene);
        drop(asset_store);

        let mut scene = Scene::default();
        let mut asset_store = AssetStore::default();
        assert!(asset_store.meshes.is_empty());
        assert!(asset_store.materials.is_empty());
        assert!(asset_store.textures.is_empty());

        scene
            .open_persistent_scene(
                &scene_path,
                orbis_scene::SceneDocument::load_from_file(&scene_path).unwrap(),
                &mut asset_store,
            )
            .unwrap();

        let mut query = <(
            &MeshComponent,
            &TagComponent,
            &TransformComponent,
            &SceneComponent,
        )>::query();
        let entities: Vec<_> = query.iter(&scene.world).collect();
        assert_eq!(entities.len(), 1);
        let (mesh_component, tag, loaded_transform, scene_component) = entities[0];
        assert_eq!(tag.name, "Demo Cube");
        assert_eq!(loaded_transform.position, transform.position);
        assert_eq!(loaded_transform.rotation, transform.rotation);
        assert_eq!(loaded_transform.scale, transform.scale);
        assert_eq!(
            scene_component.path,
            scene_path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .to_string()
        );

        let mesh = asset_store.meshes.get(mesh_component.handle).unwrap();
        assert_eq!(mesh.desc.vertices.len(), 24);
        assert_eq!(mesh.desc.indices.len(), 36);
        let material_id = mesh.desc.submeshes[0].material;
        let material = asset_store.materials.get(material_id).unwrap();
        let texture_id = material
            .desc
            .texture(MaterialTextureSlot::BaseColor)
            .unwrap();
        let texture = asset_store.textures.get(texture_id).unwrap();
        assert!(
            texture
                .cpu_data
                .as_ref()
                .is_some_and(|pixels| !pixels.is_empty())
        );

        scene
            .save_persistent_scene(&scene_path, &asset_store)
            .unwrap();
        let second_document = orbis_scene::SceneDocument::load_from_file(&scene_path).unwrap();
        assert_eq!(second_document.scene.entities[0].id, persistent_id);

        scene.clear_scene(&mut asset_store);
        let _ = std::fs::remove_file(scene_path);
        let _ = std::fs::remove_file(model_path);
    }

    #[test]
    fn persistent_scene_entities_rebuild_runtime_cameras() {
        let mut entity = orbis_scene::Entity::new("Camera");
        entity.components.push(orbis_scene::Component::Camera(
            orbis_scene::CameraComponent {
                fov_y: 1.0472,
                near: 0.1,
                far: 500.0,
            },
        ));
        let entity_id = entity.id;
        let persistent_scene = orbis_scene::Scene {
            name: "Camera scene".into(),
            entities: vec![entity],
        };
        let mut world = World::default();
        let entities =
            spawn_persistent_entities(&persistent_scene, &mut world, &mut AssetStore::default())
                .unwrap();

        let entry = world.entry_ref(entities[&entity_id]).unwrap();
        let camera = entry.get_component::<CameraComponent>().unwrap();
        assert_eq!(camera.fov_y, 1.0472);
        assert_eq!(camera.near, 0.1);
        assert_eq!(camera.far, 500.0);
    }

    #[test]
    fn failed_persistent_scene_open_preserves_current_scene() {
        let scene_path = std::env::temp_dir().join(format!(
            "orbis-invalid-model-scene-{}.ron",
            uuid::Uuid::new_v4()
        ));
        let missing_model = format!("models/missing-model-{}.orbis.ron", uuid::Uuid::new_v4());
        let mut entity = orbis_scene::Entity::new("Missing model");
        entity
            .components
            .push(orbis_scene::Component::Mesh(orbis_scene::MeshComponent {
                asset: orbis_scene::AssetReference::new(missing_model).unwrap(),
                submesh_index: 0,
            }));
        let mut document = orbis_scene::SceneDocument::new("Invalid model scene");
        document.scene.entities.push(entity);
        document.save_to_file(&scene_path).unwrap();

        let mut scene = Scene::default();
        let mut asset_store = AssetStore::default();
        spawn_demo_cube(
            &mut scene.world,
            &mut asset_store,
            TransformComponent::default(),
        );

        let document = orbis_scene::SceneDocument::load_from_file(&scene_path).unwrap();
        let result = scene.open_persistent_scene(&scene_path, document, &mut asset_store);

        assert!(result.is_err());
        let mut query = <&TagComponent>::query();
        assert_eq!(
            query
                .iter(&scene.world)
                .map(|tag| tag.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Demo Cube"]
        );

        scene.clear_scene(&mut asset_store);
        let _ = fs::remove_file(scene_path);
    }

    #[test]
    fn saving_scene_migrates_legacy_ron_model_to_binary_asset() {
        let legacy_relative = format!(
            "models/orbis-legacy-migration-{}.orbis.ron",
            uuid::Uuid::new_v4()
        );
        let legacy_asset = orbis_scene::AssetReference::new(legacy_relative.clone()).unwrap();
        let legacy_path = crate::scene_format::resolve_asset_reference(&legacy_asset);
        let model = crate::scene_format::to_persistent_model(&demo_cube_scene()).unwrap();
        std::fs::create_dir_all(legacy_path.parent().unwrap()).unwrap();
        std::fs::write(&legacy_path, ron::to_string(&model).unwrap()).unwrap();

        let binary_relative = persist_model_source(Path::new(&legacy_relative)).unwrap();
        let binary_asset = orbis_scene::AssetReference::new(binary_relative.clone()).unwrap();
        let binary_path = crate::scene_format::resolve_asset_reference(&binary_asset);
        let bytes = std::fs::read(&binary_path).unwrap();

        assert!(binary_relative.ends_with(".orbis"));
        assert!(orbis_scene::ModelData::is_binary(&bytes));
        let loaded = crate::scene_format::load_persistent_model(&binary_asset).unwrap();
        assert_eq!(loaded.meshes.len(), model.meshes.len());
        assert_eq!(loaded.textures[0].pixels, model.textures[0].pixels);

        std::fs::remove_file(legacy_path).unwrap();
        std::fs::remove_file(binary_path).unwrap();
    }
}
