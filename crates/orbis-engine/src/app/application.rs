use crate::assets::{AssetStore, IblId};
use crate::engine::core::EventBus;
use crate::editor::EditorServiceChannels;
use crate::engine::statistics::{EngineFrameStatistics, EngineResourceStatistics};
use crate::renderer::render_objects::{RenderObjectId, RenderObjects};
use crate::renderer::uniform::CameraFrame;
use std::path::PathBuf;

pub struct AppRenderData<'a> {
    pub render_objects: &'a RenderObjects,
    pub camera: CameraFrame,
    pub selected: Option<RenderObjectId>,
}

pub trait HasAssetStore {
    fn asset_store(&self) -> &AssetStore;
    fn asset_store_mut(&mut self) -> &mut AssetStore;
}

pub trait RuntimeApp: Application + HasAssetStore {}
impl<T> RuntimeApp for T where T: Application + HasAssetStore {}

pub trait Application {
    fn init(&mut self, bus: &mut EventBus, editor_channels: EditorServiceChannels);
    fn on_engine_statistics(&mut self, frame: EngineFrameStatistics, resources: EngineResourceStatistics, bus: &mut EventBus);
    fn render_data(&self) -> AppRenderData<'_>;
    fn on_update(&mut self, bus: &mut EventBus);
    fn on_resize(&mut self, width: u32, height: u32);
    fn on_camera_orbit(&mut self, dx: f64, dy: f64);
    fn on_camera_pan(&mut self, dx: f64, dy: f64);
    fn on_camera_zoom(&mut self, delta: f32);
    fn on_hovered(&mut self, entity: Option<u64>);
    fn on_selection(&mut self, entities: Vec<u64>);
    fn on_ibl_selected(&mut self, id: IblId);
    fn on_drop(&mut self, path: PathBuf, bus: &mut EventBus);
    fn on_close(&mut self);
}
