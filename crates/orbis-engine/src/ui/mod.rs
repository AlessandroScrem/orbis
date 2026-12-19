mod factory;
mod texture_key;
mod traits;

pub(crate) use texture_key::UiTextureKey;
pub use factory::UiWgpuBackendFactory;
pub use traits::UiTextures;

use crate::engine::statistics::{EngineFrameStatistics, EngineResourceStatistics};

/// Application-owned UI frontend contract consumed by the engine renderer.
pub trait UiFrontend {
    fn update_statistics(
        &mut self,
        frame: EngineFrameStatistics,
        resources: EngineResourceStatistics,
    );
    fn build(&mut self, textures: &UiTextures) -> Option<crate::MaterialId>;
    fn draw_data(&mut self) -> &imgui::DrawData;
}
