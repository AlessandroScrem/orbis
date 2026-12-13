use crate::assets::AssetStore;
use crate::engine::core::EventBus;
use crate::renderer::RenderFrameInput;
use std::path::PathBuf;
use crate::input::InputFrame;

pub trait HasAssetStore {
    fn asset_store(&self) -> &AssetStore;
    fn asset_store_mut(&mut self) -> &mut AssetStore;
}

pub trait RuntimeApp: Application + HasAssetStore {}
impl<T> RuntimeApp for T where T: Application + HasAssetStore {}

pub trait Application {
    fn init(&mut self, bus: &mut EventBus);
    fn take_editor_connection(&mut self) -> crate::editor::EditorConnection;
    fn render_data(&self) -> RenderFrameInput<'_>;
    fn on_update(&mut self, bus: &mut EventBus);
    fn on_events(&mut self, bus: &mut EventBus);
    fn on_resize(&mut self, width: u32, height: u32);
    fn on_input(&mut self, input: InputFrame);
    fn on_drop(&mut self, path: PathBuf, bus: &mut EventBus);
    fn on_close(&mut self);
}
