use super::App;
use orbis_engine::engine::Application;
use crate::editor::EditorEvent;
use crate::app::Settings;

use crate::app::domain::events::SelectionEvent::{Hovered, Select, SelectIbl};
use crate::app::domain::events::CameraEvent;
use crate::app::domain::events::{AssetEvent, DomainEvent, SceneEvent};
use orbis_engine::assets::TextureAsset;
use orbis_engine::assets::ibl_asset::IblAsset;
use crate::ecs::entity_id::EntityRawU64;
use orbis_engine::engine::application::EngineRequestSink;
use orbis_engine::engine::PlatformEvent;

use crate::prelude::*;
use orbis_engine::input::{InputFrame, MouseButton};
use orbis_engine::renderer::RenderFrameInput;
use orbis_engine::renderer::RenderObjectId;
use orbis_engine::renderer::CameraFrame;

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
    fn asset_store(&self) -> &orbis_engine::assets::AssetStore {
        &self.asset_store
    }

    fn asset_store_mut(&mut self) -> &mut orbis_engine::assets::AssetStore {
        &mut self.asset_store
    }

    fn init(&mut self) {
        let timer = std::time::Instant::now();
        self.settings = Settings::load();
        crate::ecs::components::light::new(&mut self.current_scene.world);
        let hdr_path = orbis_engine::asset_path("core/Cannon_Exterior.hdr");
        let hdr_texture_asset = TextureAsset::from_file(
            hdr_path.clone(),
            orbis_engine::assets::texture_asset::TextureUsage::HDR16,
        );
        let hdr_id = self.asset_store.create_texture(hdr_texture_asset);
        let ibl_id = self.asset_store.create_ibl(IblAsset::new(hdr_id, hdr_path));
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

    fn on_platform_event(&mut self, event: PlatformEvent) {
        match event {
            PlatformEvent::Resized { width, height } => {
                self.camera
                    .set_aspect(width.max(1) as f32 / height.max(1) as f32);
            }
            PlatformEvent::DroppedFile(path) => {
                match path.extension().and_then(|ext| ext.to_str()) {
                    Some("json") => self.send_domain_event(DomainEvent::Scene(SceneEvent::Open(path))),
                    Some("gltf") | Some("glb") => {
                        self.send_domain_event(DomainEvent::Assets(AssetEvent::LoadGltf(path)))
                    }
                    _ => {}
                }
            }
            PlatformEvent::CloseRequested => {
                let _ = self.settings.save();
                info!("Exit requested; App stopping");
            }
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
}
