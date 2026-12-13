use crate::assets::AssetStore;
use crate::engine::core::EventBus;
use crate::engine::editor::EditorBackend;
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

pub trait RuntimeApp: Application + HasAssetStore + EditorBackend {}
impl<T> RuntimeApp for T where T: Application + HasAssetStore + EditorBackend {}

pub trait Application {
    fn init(&mut self, bus: &mut EventBus);
    fn render_data(&self) -> AppRenderData<'_>;
    fn on_update(&mut self, bus: &mut EventBus);
    fn on_resize(&mut self, width: u32, height: u32);
    fn on_drop(&mut self, path: PathBuf, bus: &mut EventBus);
    fn on_close(&mut self);
}
