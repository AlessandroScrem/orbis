use crate::assets::{AssetStore, IblId};
use crate::input::InputFrame;
use crate::renderer::RenderFrameInput;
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

    /// Notifies the application that the drawable viewport changed.
    fn on_viewport_resized(&mut self, _width: u32, _height: u32) {}

    /// Delivers a dropped file as an application-level input, without exposing
    /// the native platform event that carried it.
    fn on_file_dropped(&mut self, _path: PathBuf) {}

    /// Gives the application a chance to persist state before shutdown.
    fn on_shutdown(&mut self) {}
}
