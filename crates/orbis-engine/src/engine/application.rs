use crate::assets::AssetStore;
use crate::engine::core::EventBus;
use crate::renderer::RenderFrameInput;
use crate::input::InputFrame;
use std::path::PathBuf;

/// Application behavior consumed by the engine lifecycle.
///
/// Implementations own application state; the engine only calls these hooks
/// and consumes the renderer-facing snapshot returned by `render_data`.
pub trait Application {
    fn init(&mut self, bus: &mut EventBus);
    fn render_data(&self) -> RenderFrameInput<'_>;
    fn on_input(&mut self, input: InputFrame);
    fn on_update(&mut self, bus: &mut EventBus);
    fn on_events(&mut self, bus: &mut EventBus);
    fn on_resize(&mut self, width: u32, height: u32);
    fn on_drop(&mut self, path: PathBuf, bus: &mut EventBus);
    fn on_close(&mut self);
}

/// Provides the CPU-side asset store synchronized by the engine runtime.
pub trait HasAssetStore {
    fn asset_store(&self) -> &AssetStore;
    fn asset_store_mut(&mut self) -> &mut AssetStore;
}

/// Complete application contract required by the current engine runtime.
pub trait RuntimeApp: Application + HasAssetStore {}
impl<T> RuntimeApp for T where T: Application + HasAssetStore {}
