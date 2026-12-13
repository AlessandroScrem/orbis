use crate::assets::{AssetStore, IblId};
use crate::engine::statistics::{EngineFrameStatistics, EngineResourceStatistics};
use crate::renderer::RenderFrameInput;
use crate::input::InputFrame;
use std::path::PathBuf;

/// Narrow command port through which an application can request engine work.
pub trait EngineRequestSink {
    fn request_close(&mut self);
    fn set_window_title(&mut self, title: String);
    fn update_ibl_maps(&mut self, id: IblId);
    fn clear_ibl_maps(&mut self);
    fn readback_selection(&mut self, origin: (u32, u32), size: (u32, u32));
}

/// Application behavior and CPU assets consumed by the engine lifecycle.
///
/// Implementations own application state and the CPU-side asset store; the
/// engine calls these hooks and consumes the renderer-facing snapshot.
pub trait Application {
    fn asset_store(&self) -> &AssetStore;
    fn asset_store_mut(&mut self) -> &mut AssetStore;

    fn init(&mut self);
    fn render_data(&self) -> RenderFrameInput<'_>;
    fn on_input(&mut self, input: InputFrame);
    fn on_update(&mut self, requests: &mut dyn EngineRequestSink);
    fn on_events(&mut self, requests: &mut dyn EngineRequestSink);
    fn on_statistics(&mut self, frame: EngineFrameStatistics, resources: EngineResourceStatistics);
    fn on_ibl_selected(&mut self, id: IblId);
    fn on_resize(&mut self, width: u32, height: u32);
    fn on_drop(&mut self, path: PathBuf);
    fn on_close(&mut self);
}
