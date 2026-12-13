use crate::assets::{AssetStore, IblId};
use crate::engine::core::EventBus;
use crate::editor::EditorServiceChannels;
use crate::engine::statistics::{EngineFrameStatistics, EngineResourceStatistics};
use crate::engine::frame_preparation::RenderFrameInput;
use std::path::PathBuf;
use crate::input::InputFrame;

pub trait HasAssetStore {
    fn asset_store(&self) -> &AssetStore;
    fn asset_store_mut(&mut self) -> &mut AssetStore;
}

pub trait RuntimeApp: Application + HasAssetStore {}
impl<T> RuntimeApp for T where T: Application + HasAssetStore {}

pub trait Application {
    fn init(&mut self, bus: &mut EventBus, editor_channels: EditorServiceChannels);
    fn on_engine_statistics(&mut self, frame: EngineFrameStatistics, resources: EngineResourceStatistics, bus: &mut EventBus);
    fn render_data(&self) -> RenderFrameInput<'_>;
    fn on_update(&mut self, bus: &mut EventBus);
    fn on_resize(&mut self, width: u32, height: u32);
    fn on_input(&mut self, input: InputFrame);
    fn on_ibl_selected(&mut self, id: IblId);
    fn on_drop(&mut self, path: PathBuf, bus: &mut EventBus);
    fn on_close(&mut self);
}
