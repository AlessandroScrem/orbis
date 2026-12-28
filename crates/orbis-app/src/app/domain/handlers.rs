use std::collections::HashSet;

use crate::app::domain::events::*;
use crate::app::editor_commands::material_desc_to_engine;
use crate::app::*;
use crate::ecs::components::light;
use crate::ecs::components::*;
use crate::ecs::entity_id::EntityRawU64;
use crate::prelude::*;
use crate::scene;
use orbis_engine::assets::IblAsset;
use orbis_engine::engine::application::EngineRequestSink;

impl App {
    pub fn update_domain_event(&mut self, requests: &mut dyn EngineRequestSink) {
        let mut domain_events = self.drain_domain_events();
        while let Some(event) = domain_events.pop() {
            match event {
                DomainEvent::Camera(event) => handle_camera_event(self, event),
                DomainEvent::Global(event) => handle_global_event(self, event),
                DomainEvent::Entity(event) => handle_entity_event(self, event),
                DomainEvent::Assets(event) => handle_asset_event(self, event),
                DomainEvent::Selection(event) => handle_selection_event(self, event, requests),
                DomainEvent::Scene(event) => handle_scene_event(self, event),
            }
        }
    }
}

pub fn handle_camera_event(app: &mut App, event: CameraEvent) {
    match event {
        CameraEvent::RecenterCamera => app.recenter_camera(),
        CameraEvent::CameraFov(fov) => app.camera.set_fov(fov),
        CameraEvent::CameraDistance(distance) => app.camera.set_distance(distance),
        CameraEvent::CameraNearFar(near_far) => app.camera.set_near_far(near_far),
        CameraEvent::CameraOrbit(dx, dy) => app.camera.orbit((dx, dy)),
        CameraEvent::CameraPan(dx, dy) => app.camera.pan((dx, dy)),
        CameraEvent::CameraZoom(delta) => app.camera.zoom(delta),
    }
}

pub fn handle_scene_event(app: &mut App, event: SceneEvent) {
    match event {
        SceneEvent::ClearScene => {
            app.current_scene.clear_scene(&mut app.asset_store);
            app.selected.clear();
            app.editor_scene_revision = app.editor_scene_revision.wrapping_add(1);
        }
        SceneEvent::SaveAs(path) => match app
            .current_scene
            .save_persistent_scene(&path, &app.asset_store)
        {
            Ok(()) => {
                log::info!("Scene saved: {}", path.display());
                add_recent_file(app, path);
            }
            Err(error) => {
                log::warn!("Failed to save scene '{}': {error}", path.display());
            }
        },
        SceneEvent::Save => match app.current_scene.save(&app.asset_store) {
            Ok(()) => {
                if let Some(path) = app.current_scene.filename.clone() {
                    log::info!("Scene saved: {path}");
                    add_recent_file(app, path.into());
                }
            }
            Err(error) => log::warn!("Failed to save current scene: {error}"),
        },
        SceneEvent::Open(path) => {
            let format_check_started = std::time::Instant::now();
            let document = orbis_scene::SceneDocument::load_from_file(&path);
            log::debug!(
                "Scene load [format detection + document read/deserialization]: {:.3} ms ({})",
                format_check_started.elapsed().as_secs_f64() * 1000.0,
                path.display()
            );
            if let Ok(document) = document {
                let entity_count = document.scene.entities.len();
                match app
                    .current_scene
                    .open_persistent_scene(&path, document, &mut app.asset_store)
                {
                    Ok(()) => {
                        log::info!(
                            "Scene loaded: {} ({} entities)",
                            path.display(),
                            entity_count
                        );
                        app.selected.clear();
                        add_recent_file(app, path);
                        app.editor_scene_revision = app.editor_scene_revision.wrapping_add(1);
                        app.send_domain_event(DomainEvent::Camera(CameraEvent::RecenterCamera));
                    }
                    Err(error) => {
                        log::warn!("Failed to open native scene '{}': {error}", path.display());
                    }
                }
            } else {
                match app.current_scene.open_scene(&path) {
                    Ok(events) => {
                        log::info!("Scene loaded: {}", path.display());
                        app.current_scene.clear_scene(&mut app.asset_store);
                        app.selected.clear();
                        for event in events {
                            app.send_domain_event(event);
                        }
                        add_recent_file(app, path);
                    }
                    Err(error) => {
                        log::warn!("Failed to open scene '{}': {error}", path.display());
                    }
                }
            }
        }
        // Loading produced CPU assets and a temporary GltfGroup. Spawning
        // creates the ECS owners; GPU resources are synchronized separately
        // from the AssetStore events on the render/runtime side.
        SceneEvent::AddComponent(loaded_scene, transform) => {
            scene::spawn_scene(
                &mut app.current_scene.world,
                loaded_scene,
                &mut app.asset_store,
                transform,
            );
            app.editor_scene_revision = app.editor_scene_revision.wrapping_add(1);
            app.send_domain_event(DomainEvent::Camera(CameraEvent::RecenterCamera));
        }

        SceneEvent::CreateDemoCube(transform) => {
            scene::spawn_demo_cube(
                &mut app.current_scene.world,
                &mut app.asset_store,
                transform,
            );
            app.editor_scene_revision = app.editor_scene_revision.wrapping_add(1);
            app.send_domain_event(DomainEvent::Camera(CameraEvent::RecenterCamera));
        }
        SceneEvent::AddLightComponent(light_component, tag, transform) => {
            light::add(
                &mut app.current_scene.world,
                light_component,
                tag,
                transform,
            );
            app.editor_scene_revision = app.editor_scene_revision.wrapping_add(1);
        }
    }
}

fn add_recent_file(app: &mut App, path: std::path::PathBuf) {
    log::debug!("Adding recent scene '{}'", path.display());
    app.settings.add_recent_file(path.into());
    let _ = app.settings.save();
    app.editor_scene_revision = app.editor_scene_revision.wrapping_add(1);
}

pub fn handle_global_event(app: &mut App, event: GlobalEvent) {
    let g = &mut app.globals;
    match event {
        GlobalEvent::LightEnable(flag) => {
            g.light_enable = flag;
            app.send_domain_event(DomainEvent::Entity(EntityEvent::EnableAllLight(flag)));
        }
        GlobalEvent::IblEnable(flag) => g.ibl_enable = flag,
        GlobalEvent::SkyboxEnable(flag) => g.skybox_enable = flag,
        GlobalEvent::SkyboxEnableBlur(flag) => g.skybox_enable_blur = flag,
        GlobalEvent::AxisEnable(flag) => g.axis_enable = flag,
        GlobalEvent::BboxEnable(flag) => g.bbox_enable = flag,
        GlobalEvent::BboxAxisAligned(flag) => g.bbox_axis_aligned = flag,
        GlobalEvent::DebugCode(code) => g.debug_code = code,
        GlobalEvent::Exposure(value) => g.exposure = value,
        GlobalEvent::IblIntensity(value) => g.ibl_intensity = value,
        GlobalEvent::TonemapFilter(filter_code) => g.tonemap_filter = filter_code,
        GlobalEvent::MipsCsEnable(flag) => g.mips_cp = flag,
        GlobalEvent::EnvRotation(value) => g.env_rotation = value,
    }
}

pub fn handle_entity_event(app: &mut App, event: EntityEvent) {
    let world = &mut app.current_scene.world;
    match event {
        EntityEvent::RemoveEntity(entity) => {
            hierarchy::remove_entity(&mut app.asset_store, entity, world);
            app.selected.remove(&entity);
            app.editor_scene_revision = app.editor_scene_revision.wrapping_add(1);
        }
        EntityEvent::AddParent(entity) => {
            hierarchy::add_parent(entity, world);
            app.editor_scene_revision = app.editor_scene_revision.wrapping_add(1);
        }
        EntityEvent::EnableAllLight(enable) => light::enable_all_lights(enable, world),
        EntityEvent::AddLight => {
            light::new(world);
            app.editor_scene_revision = app.editor_scene_revision.wrapping_add(1);
        }
        EntityEvent::DisableEntity(entity, disable) => {
            hierarchy::disable_entity(entity, world, disable);
            app.editor_scene_revision = app.editor_scene_revision.wrapping_add(1);
        }
    }
}

pub fn handle_asset_event(app: &mut App, event: AssetEvent) {
    match event {
        AssetEvent::UpdateMaterial(material_id, desc) => {
            app.asset_store.update_material(
                orbis_engine::assets::MaterialId::from_raw(material_id.raw()),
                material_desc_to_engine(desc),
            );
        }
        // Decode the file into raw CPU vectors, then enqueue scene creation.
        // AssetStore registration and GPU synchronization happen in later stages.
        AssetEvent::ImportExternalFile(path) => {
            if let Some(loaded) = orbis_engine::assets::gltf_loader::load_gltf(path) {
                info!("Loaded: {} Meshes", loaded.meshes.len());
                app.send_domain_event(DomainEvent::Scene(SceneEvent::AddComponent(
                    loaded,
                    TransformComponent::default(),
                )));
            }
        }
        AssetEvent::AddIbl(path) => {
            use orbis_engine::assets::texture_asset::*;
            let texture_asset = create_texture(path.clone(), TextureUsage::HDR16);
            let hdr_id = app.asset_store.create_texture(texture_asset);
            let _ibl_id = app.asset_store.create_ibl(IblAsset::new(hdr_id, path));
            app.asset_store.release(hdr_id.into());
            app.editor_ibl_revision = app.editor_ibl_revision.wrapping_add(1);
        }
    }
}

pub fn handle_selection_event(
    app: &mut App,
    event: SelectionEvent,
    requests: &mut dyn EngineRequestSink,
) {
    match event {
        SelectionEvent::Hovered(entity) => app.hovered = entity,
        SelectionEvent::Select(entities) => {
            app.selected = entities
                .into_iter()
                .map(EntityRawU64::from_raw_u64)
                .collect::<HashSet<_>>();
        }
        SelectionEvent::SelectIbl(ibl_id) => {
            let engine_id = orbis_engine::assets::IblId::new(ibl_id.raw());
            app.selected_ibl = Some(engine_id);
            app.editor_ibl_revision = app.editor_ibl_revision.wrapping_add(1);
            requests.update_ibl_maps(engine_id);
        }
    }
}
