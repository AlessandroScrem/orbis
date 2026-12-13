use super::{App, Application, HasAssetStore};
use super::editor_backend::EditorBackend;
use crate::editor::{EditorCommand, EditorEvent, EditorResourceStatsData, EditorServiceChannels, EditorStatisticsData, Query, QueryResponse, QueryResult};
use crate::app::Settings;

use crate::app::domain::events::SelectionEvent::{Hovered, Select, SelectIbl};
use crate::app::domain::events::CameraEvent;
use crate::app::domain::events::{AssetEvent, DomainEvent, SceneEvent};
use crate::assets::AssetStore;
use crate::assets::TextureAsset;
use crate::assets::ibl_asset::IblAsset;
use crate::ecs::entity_id::EntityRawU64;
use crate::engine::core::EventBus;

pub(crate) struct EditorService {
    channels: EditorServiceChannels,
    last_scene_revision: u64,
    last_selection: Vec<u64>,
    last_ibl_revision: u64,
    statistics: EditorStatisticsData,
    resource_stats: EditorResourceStatsData,
}

impl EditorService {
    fn new(channels: EditorServiceChannels) -> Self { Self { channels, last_scene_revision: 0, last_selection: Vec::new(), last_ibl_revision: 0, statistics: Default::default(), resource_stats: Default::default() } }
    fn process<B: EditorBackend>(&mut self, backend: &mut B, bus: &mut EventBus) {
        while let Ok(command) = self.channels.command_rx.try_recv() { if let Some(event) = backend.execute_command(command, bus) { let _ = self.channels.event_tx.send(event); } }
        while let Ok(request) = self.channels.query_rx.try_recv() {
            let result = match &request.query { Query::Statistics => QueryResult::Statistics(self.statistics.clone()), Query::ResourceStats => QueryResult::ResourceStats(self.resource_stats.clone()), _ => backend.query(&request.query) };
            let _ = self.channels.response_tx.send(QueryResponse { id: request.id, result });
        }
        let revision = backend.editor_scene_revision(); if revision != self.last_scene_revision { self.last_scene_revision = revision; let _ = self.channels.event_tx.send(EditorEvent::SceneChanged); }
        let revision = backend.editor_ibl_revision(); if revision != self.last_ibl_revision { self.last_ibl_revision = revision; let _ = self.channels.event_tx.send(EditorEvent::IblsChanged); }
        let selection = backend.editor_selection(); if selection != self.last_selection { self.last_selection = selection.clone(); let _ = self.channels.event_tx.send(EditorEvent::SelectionChanged { entities: selection }); }
    }
}
use crate::prelude::*;
use crate::engine::frame_preparation::RenderFrameInput;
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
impl Application for App {
    fn init(&mut self, _bus: &mut EventBus, editor_channels: EditorServiceChannels) {
        self.editor_service = Some(EditorService::new(editor_channels));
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

    fn on_engine_statistics(&mut self, frame: crate::engine::statistics::EngineFrameStatistics, resources: crate::engine::statistics::EngineResourceStatistics, bus: &mut EventBus) {
        let statistics = EditorStatisticsData { fps: frame.fps, frametime: frame.frame_time, opaque_draw_calls: frame.opaque_draw_calls, opaque_instances: frame.opaque_instances, transmission_draw_calls: frame.transmission_draw_calls, transmission_instances: frame.transmission_instances };
        let to_editor = |value: crate::engine::statistics::ResourceUsage| crate::editor::ResourceStatsData { count: value.count, estimated_bytes: value.estimated_bytes };
        let resources = EditorResourceStatsData { textures: to_editor(resources.textures), materials: to_editor(resources.materials), meshes: to_editor(resources.meshes), ibl: to_editor(resources.ibl), gpu_textures: to_editor(resources.gpu_textures), gpu_materials: to_editor(resources.gpu_materials), gpu_meshes: to_editor(resources.gpu_meshes), gpu_shadows: to_editor(resources.gpu_shadows), gpu_ibl: to_editor(resources.gpu_ibl) };
        let Some(mut service) = self.editor_service.take() else { return; };
        if service.statistics != statistics { service.statistics = statistics; let _ = service.channels.event_tx.send(EditorEvent::StatisticsChanged); }
        if service.resource_stats != resources { service.resource_stats = resources; let _ = service.channels.event_tx.send(EditorEvent::ResourceStatsChanged); }
        service.process(self, bus);
        self.editor_service = Some(service);
    }

    fn on_update(&mut self, bus: &mut EventBus) {
        self.update_domain_event(bus);
        self.current_scene.update_scene(bus, &self.globals);
    }

    fn on_resize(&mut self, width: u32, height: u32) {
        self.camera
            .set_aspect(width.max(1) as f32 / height.max(1) as f32);
    }

    fn on_drop(&mut self, path: std::path::PathBuf, _bus: &mut EventBus) {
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

    fn on_camera_orbit(&mut self, dx: f64, dy: f64) {
        self.send_domain_event(DomainEvent::Camera(CameraEvent::CameraOrbit(dx, dy)));
    }

    fn on_camera_pan(&mut self, dx: f64, dy: f64) {
        self.send_domain_event(DomainEvent::Camera(CameraEvent::CameraPan(dx, dy)));
    }

    fn on_camera_zoom(&mut self, delta: f32) {
        self.send_domain_event(DomainEvent::Camera(CameraEvent::CameraZoom(delta)));
    }

    fn on_hovered(&mut self, entity: Option<u64>) {
        self.send_domain_event(DomainEvent::Selection(Hovered(
            entity.map(EntityRawU64::from_raw_u64),
        )));
    }

    fn on_selection(&mut self, entities: Vec<u64>) {
        self.send_domain_event(DomainEvent::Selection(Select(entities)));
    }

    fn on_ibl_selected(&mut self, id: crate::assets::IblId) {
        self.send_domain_event(DomainEvent::Selection(SelectIbl(id)));
    }

    fn on_close(&mut self) {
        let _ = self.settings.save();
        info!("Exit requested; App stopping");
    }
}
