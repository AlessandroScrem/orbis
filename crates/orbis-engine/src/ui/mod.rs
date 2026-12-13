mod texture_key;
mod traits;

pub(crate) use texture_key::UiTextureKey;
pub use traits::UiTextures;
use crate::engine::statistics::{EngineFrameStatistics, EngineResourceStatistics};

pub trait UiFrontend {
    fn want_capture_mouse(&self) -> bool;
    fn handle_event(&mut self, window: &winit::window::Window, event: &winit::event::Event<()>);
    fn update_statistics(&mut self, frame: EngineFrameStatistics, resources: EngineResourceStatistics);
    fn build(&mut self, window: &winit::window::Window, textures: &UiTextures) -> Option<crate::MaterialId>;
    fn draw_data(&mut self) -> &imgui::DrawData;
}

pub trait UiFrontendFactory {
    fn create(
        &mut self,
        window: &winit::window::Window,
        context: imgui::Context,
        adapter_string: String,
    ) -> Box<dyn UiFrontend>;
}
