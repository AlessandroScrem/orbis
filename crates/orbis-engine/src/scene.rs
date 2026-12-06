use std::{fs, path::{Path, PathBuf}};

use legion::*;
use serde::{Deserialize, Serialize};

use crate::{
    Globals,
    app::domain::events::{DomainEvent, SceneEvent},
    assets::{
        AssetStore, LoadedMaterial, LoadedMaterialId, LoadedMaterialTexture, LoadedMesh,
        LoadedMeshId, LoadedNode, LoadedScene, LoadedSubMesh, LoadedTexture, LoadedTextureId,
        MeshVertexData,
        material_desc::{MaterialDesc, MaterialTextureSlot},
        texture_asset::{SamplerDesc, TextureDesc, TextureUsage},
        gltf_loader::load_gltf,
    },
    ecs::components::*,
    engine::{RuntimeEvent, core::EventBus},
    renderer::render_objects::RenderObjects,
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
    pub fn update_scene(&mut self, bus: &mut EventBus, globals: &Globals) {
        self.schedule.execute(&mut self.world, &mut self.resources);
        self.render_objects = RenderObjects::build(&self.world, globals);

        if self.dirty {
            let title = self
                .filename
                .as_deref()
                .and_then(|path| Path::new(path).file_name())
                .and_then(|name| name.to_str())
                .unwrap_or("Untitled scene *");
            bus.send_runtime(RuntimeEvent::SetWindowTitle(title.into()));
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

    pub fn save(&mut self) -> anyhow::Result<()> {
        let filename = self
            .filename
            .clone()
            .ok_or_else(|| anyhow::anyhow!("Nessun file scena aperto"))?;
        self.save_scene_json(filename)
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

    pub fn open_scene<P: AsRef<Path>>(
        &mut self,
        filename: P,
        bus: &mut EventBus,
    ) -> anyhow::Result<()> {
        let json = fs::read_to_string(&filename)?;
        let scene_file: SceneFile = serde_json::from_str(&json)?;

        for scene in scene_file.scenes {
            let pathname = std::path::PathBuf::from(&scene.path);
            let root_transform = scene.transform.clone();
            if scene.path == "demo-cube" {
                bus.send_domain(DomainEvent::Scene(SceneEvent::CreateDemoCube(root_transform)));
            } else if let Some(loaded) = load_gltf(pathname) {
                bus.send_domain(DomainEvent::Scene(SceneEvent::AddComponent(
                    loaded,
                    root_transform,
                )));
            }
            println!("Loading scene: {}", scene.path);
        }
        for light in scene_file.lights {
            bus.send_domain(DomainEvent::Scene(SceneEvent::AddLightComponent(
                light.light_component,
                light.tag,
                light.transform,
            )));
            // Add the light component to the world
        }

        self.filename = Some(filename.as_ref().to_string_lossy().to_string());
        self.dirty = true;
        Ok(())
    }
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
    let LoadedScene { meshes, materials, textures, nodes, name } = loaded;
    let Some(registered_meshes) = asset_store.register(meshes, materials, textures) else {
        log::error!("Failed to register loaded scene assets: invalid local references or asset ID exhaustion");
        return;
    };
    let mesh_ids: std::collections::HashMap<LoadedMeshId, _> =
        registered_meshes.iter().copied().collect();
    if nodes.iter().filter_map(|node| node.mesh).any(|id| !mesh_ids.contains_key(&id)) {
        asset_store.release_many(registered_meshes.iter().map(|(_, id)| (*id).into()));
        log::error!("Loaded scene contains a node with an unknown local mesh ID");
        return;
    }

    let mut mesh_node_indices = Vec::new();
    collect_mesh_nodes(&nodes, 0, &mut mesh_node_indices);
    let mut node_to_entity = vec![None; nodes.len()];

    for node_idx in mesh_node_indices.iter() {
        let node = &nodes[*node_idx];
        let transform = if *node_idx == 0 {
            root_transform.clone()
        } else {
            node.local_transform.clone()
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
            entry.add_component(SceneComponent {
                path: name.clone(),
            });
        }
        node_to_entity[*node_idx] = Some(entity);
    }

    for node_idx in mesh_node_indices.iter() {
        let node = &nodes[*node_idx];
        if let Some(source_mesh_id) = node.mesh {
            let entity = node_to_entity[*node_idx].unwrap();
            let mesh_id = mesh_ids.get(&source_mesh_id).expect("node references a loaded mesh");
            // Acquire one reference for this entity before releasing the group's
            // temporary references below. The entity now owns this MeshId.
            asset_store.retain((*mesh_id).into());
            if let Some(mut entry) = world.entry(entity) {
                entry.add_component(MeshComponent { handle: *mesh_id });
                if let Some(mesh_asset) = asset_store.meshes.get(*mesh_id) {
                    let bbox = &mesh_asset.desc.bounds;
                    entry.add_component(BoundingBoxComponent {
                        bounding_box: bbox.clone(),
                        global_bounding_box: bbox.clone(),
                    });
                }
            }
        }
    }

    // Each entity has acquired its own mesh reference. Release the loaded scene's
    // temporary references; meshes remain alive for as long as their entities do.
    asset_store.release_many(registered_meshes.iter().map(|(_, mesh_id)| (*mesh_id).into()));

    for node_idx in mesh_node_indices.iter() {
        let node = &nodes[*node_idx];
        let Some(parent) = node_to_entity[*node_idx] else {
            continue;
        };
        for &child_idx in &node.children {
            let Some(child) = node_to_entity[child_idx] else {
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



/// Builds the built-in textured cube scene payload. It contains only scene-local IDs;
/// AssetStore assigns global IDs when the scene is spawned.
pub(crate) fn demo_cube_scene() -> LoadedScene {
    // Keep vertices independent per face: sharing cube corners would average
    // the face normals and produce incorrect smooth shading.
    let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
        // -Z
        ([
            [-1.0, -1.0, -1.0],
            [-1.0,  1.0, -1.0],
            [ 1.0,  1.0, -1.0],
            [ 1.0, -1.0, -1.0],
        ], [0.0, 0.0, -1.0]),
        // +Z
        ([
            [-1.0, -1.0,  1.0],
            [ 1.0, -1.0,  1.0],
            [ 1.0,  1.0,  1.0],
            [-1.0,  1.0,  1.0],
        ], [0.0, 0.0, 1.0]),
        // -Y
        ([
            [-1.0, -1.0, -1.0],
            [ 1.0, -1.0, -1.0],
            [ 1.0, -1.0,  1.0],
            [-1.0, -1.0,  1.0],
        ], [0.0, -1.0, 0.0]),
        // +Y
        ([
            [-1.0,  1.0, -1.0],
            [-1.0,  1.0,  1.0],
            [ 1.0,  1.0,  1.0],
            [ 1.0,  1.0, -1.0],
        ], [0.0, 1.0, 0.0]),
        // -X
        ([
            [-1.0, -1.0, -1.0],
            [-1.0, -1.0,  1.0],
            [-1.0,  1.0,  1.0],
            [-1.0,  1.0, -1.0],
        ], [-1.0, 0.0, 0.0]),
        // +X
        ([
            [ 1.0, -1.0, -1.0],
            [ 1.0,  1.0, -1.0],
            [ 1.0,  1.0,  1.0],
            [ 1.0, -1.0,  1.0],
        ], [1.0, 0.0, 0.0]),
    ];
    let face_uvs = [
        [0.0, 0.0],
        [1.0, 0.0],
        [1.0, 1.0],
        [0.0, 1.0],
    ];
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
        indices.extend_from_slice(&[
            base, base + 1, base + 2,
            base, base + 2, base + 3,
        ]);
    }

    let texture_id = LoadedTextureId(0);
    let material_id = LoadedMaterialId(0);
    let mesh_id = LoadedMeshId(0);

    let mut material_desc = MaterialDesc::default();
    material_desc.name = "Demo cube material".into();
    material_desc.base_color_factor = crate::math::Vec4::new(1.0, 1.0, 1.0, 1.0);
    material_desc.set_texture_metadata(MaterialTextureSlot::BaseColor, 0, None);

    LoadedScene {
        name: "demo-cube".into(),
        textures: vec![LoadedTexture {
            id: texture_id,
            desc: TextureDesc::File {
                path: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("assets/cube/Cube_BaseColor.png"),
                usage: TextureUsage::Albedo,
                sampler: SamplerDesc::default(),
                mipmaps: true,
            },
        }],
        materials: vec![LoadedMaterial {
            id: material_id,
            desc: material_desc,
            key: "demo-cube-material".into(),
            textures: vec![LoadedMaterialTexture {
                slot: MaterialTextureSlot::BaseColor,
                texture: texture_id,
            }],
        }],
        meshes: vec![LoadedMesh {
            id: mesh_id,
            vertices,
            indices,
            submeshes: vec![LoadedSubMesh {
                index_range: 0..36,
                material: material_id,
            }],
            bounds: ([-1.0; 3], [1.0; 3]).into(),
            source: PathBuf::from("demo-cube"),
        }],
        nodes: vec![LoadedNode {
            name: "Demo Cube".into(),
            local_transform: TransformComponent::default(),
            mesh: Some(mesh_id),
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
    use crate::{
        ecs::components::{MeshComponent, SceneComponent, TagComponent},
    };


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

        let mesh = asset_store.meshes.get(mesh_component.handle)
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
        let material = asset_store.materials.get(material_id)
            .expect("cube material must be registered");
        let texture_id = material.desc.texture(MaterialTextureSlot::BaseColor)
            .expect("cube base-color texture must be attached");
        let texture = asset_store.textures.get(texture_id)
            .expect("cube texture must be registered");
        assert!(matches!(
            &texture.desc,
            TextureDesc::File { path, usage: TextureUsage::Albedo, .. }
                if path.ends_with("assets/cube/Cube_BaseColor.png")
        ));

        assert_eq!(asset_store.meshes.iter().count(), 1);
        assert_eq!(asset_store.materials.iter().count(), 1);
        assert_eq!(asset_store.textures.iter().count(), 1);
    }
}
