use super::App;
use crate::engine::{Application, HasAssetStore};
use crate::editor::{EditorEvent, EditorResourceStatsData, EditorStatisticsData};
use crate::app::Settings;

use crate::app::domain::events::SelectionEvent::{Hovered, Select, SelectIbl};
use crate::app::domain::events::CameraEvent;
use crate::app::domain::events::{AssetEvent, DomainEvent, SceneEvent};
use crate::assets::AssetStore;
use crate::assets::TextureAsset;
use crate::assets::ibl_asset::IblAsset;
use crate::ecs::entity_id::EntityRawU64;
use crate::engine::application::EngineRequestSink;

use crate::prelude::*;
use crate::input::{InputFrame, MouseButton};
use crate::renderer::RenderFrameInput;
use crate::renderer::render_objects::RenderObjectId;
use crate::renderer::uniform::CameraFrame;

impl HasAssetStore for App {
    fn asset_store(&self) -> &AssetStore {
        &self.asset_store
    }

    fn asset_store_mut(&mut self) -> &mut AssetStore {
        &mut self.asset_store
    }
}
impl App {
    fn handle_input(&mut self, input: InputFrame) {
        let dragging = input.cursor_moved;
        let left_down = input.mouse_buttons_down.contains(&MouseButton::Left);
        let middle_down = input.mouse_buttons_down.contains(&MouseButton::Middle);

        if dragging && left_down && input.keys_down.is_empty() {
            self.send_domain_event(DomainEvent::Camera(CameraEvent::CameraOrbit(
                input.mouse_delta[0],
                input.mouse_delta[1],
            )));
        }
        if dragging && middle_down {
            self.send_domain_event(DomainEvent::Camera(CameraEvent::CameraPan(
                input.mouse_delta[0],
                input.mouse_delta[1],
            )));
        }
        if let Some(delta) = input.mouse_wheel_delta {
            self.send_domain_event(DomainEvent::Camera(CameraEvent::CameraZoom(delta)));
        }
        if let Some(entity) = input.hovered {
            self.send_domain_event(DomainEvent::Selection(Hovered(
                entity.map(EntityRawU64::from_raw_u64),
            )));
        }
        if let Some(entities) = input.selection {
            self.send_domain_event(DomainEvent::Selection(Select(entities)));
        }
    }
}

impl Application for App {
    fn init(&mut self) {
        let timer = std::time::Instant::now();
        self.settings = Settings::load();
        crate::ecs::components::light::new(&mut self.current_scene.world);
        const HDRPATH: &str = crate::asset_path!("core/Cannon_Exterior.hdr");
        let hdr_texture_asset =
            TextureAsset::from_file(HDRPATH, crate::assets::texture_asset::TextureUsage::HDR16);
        let hdr_id = self.asset_store.create_texture(hdr_texture_asset);
        let ibl_id = self.asset_store.create_ibl(IblAsset::new(hdr_id, HDRPATH));
        self.asset_store.release(hdr_id.into());
        self.send_domain_event(DomainEvent::Selection(SelectIbl(ibl_id)));
        debug!("App initialized in {} ms", timer.elapsed().as_millis());
    }

    fn on_input(&mut self, input: InputFrame) {
        self.handle_input(input);
    }

    fn on_update(&mut self, requests: &mut dyn EngineRequestSink) {
        self.update_domain_event(requests);
        self.current_scene.update_scene(requests, &self.globals);
    }

    fn on_events(&mut self, requests: &mut dyn EngineRequestSink) {
        if let Some(mut service) = self.editor_service.take() {
            service.process(self, requests);
            self.editor_service = Some(service);
        }
    }

    fn on_statistics(
        &mut self,
        frame: crate::engine::statistics::EngineFrameStatistics,
        resources: crate::engine::statistics::EngineResourceStatistics,
    ) {
        let statistics = EditorStatisticsData {
            fps: frame.fps,
            frametime: frame.frame_time,
            opaque_draw_calls: frame.opaque_draw_calls,
            opaque_instances: frame.opaque_instances,
            transmission_draw_calls: frame.transmission_draw_calls,
            transmission_instances: frame.transmission_instances,
        };
        let to_editor = |value: crate::engine::statistics::ResourceUsage| {
            crate::editor::ResourceStatsData {
                count: value.count,
                estimated_bytes: value.estimated_bytes,
            }
        };
        let resources = EditorResourceStatsData {
            textures: to_editor(resources.textures),
            materials: to_editor(resources.materials),
            meshes: to_editor(resources.meshes),
            ibl: to_editor(resources.ibl),
            gpu_textures: to_editor(resources.gpu_textures),
            gpu_materials: to_editor(resources.gpu_materials),
            gpu_meshes: to_editor(resources.gpu_meshes),
            gpu_shadows: to_editor(resources.gpu_shadows),
            gpu_ibl: to_editor(resources.gpu_ibl),
        };
        if let Some(service) = self.editor_service.as_mut() {
            if service.statistics != statistics {
                service.statistics = statistics;
                let _ = service.channels.event_tx.send(EditorEvent::StatisticsChanged);
            }
            if service.resource_stats != resources {
                service.resource_stats = resources;
                let _ = service.channels.event_tx.send(EditorEvent::ResourceStatsChanged);
            }
        }
    }

    fn on_ibl_selected(&mut self, id: crate::assets::IblId) {
        self.send_domain_event(DomainEvent::Selection(SelectIbl(id)));
    }

    fn on_resize(&mut self, width: u32, height: u32) {
        self.camera
            .set_aspect(width.max(1) as f32 / height.max(1) as f32);
    }

    fn on_drop(&mut self, path: std::path::PathBuf) {
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("json") => self.send_domain_event(DomainEvent::Scene(SceneEvent::Open(path))),
            Some("gltf") | Some("glb") => {
                self.send_domain_event(DomainEvent::Assets(AssetEvent::LoadGltf(path)))
            }
            _ => {}
        }
    }

    fn render_data(&self) -> RenderFrameInput<'_> {
        RenderFrameInput {
            render_objects: &self.current_scene.render_objects,
            camera: CameraFrame {
                view_position: self.camera.get_position().to_homogeneous().into(),
                view: self.camera.get_view_mat().into(),
                projection: self.camera.get_projection_mat().into(),
            },
            selected: if self.selected.len() == 1 {
                self.selected.iter().next().copied().map(|entity| {
                    RenderObjectId(entity.as_raw_u64())
                })
            } else {
                None
            },
        }
    }

    fn on_close(&mut self) {
        let _ = self.settings.save();
        info!("Exit requested; App stopping");
    }
}
