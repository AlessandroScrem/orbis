//! WGPU integration contract for toolkit-independent ORBIS UI backends.
//!
//! This crate adds GPU rendering and texture registration to the core
//! `orbis-ui` backend contract without depending on a specific UI toolkit.

use std::sync::Arc;

use orbis_ui::{UiBackend, UiTextureId};

/// A UI backend that can render into an Engine-owned WGPU command encoder.
///
/// The trait is toolkit-agnostic: implementations may use ImGui or another
/// UI library, while Engine only depends on this WGPU integration contract.
/// Creates a WGPU UI backend after the host has initialized its device and surface format.
pub trait UiWgpuBackendFactory {
    fn create(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
    ) -> Box<dyn UiWgpuBackend>;
}

pub trait UiWgpuBackend: UiBackend {
    /// Encodes the UI pass into the supplied command encoder and target.
    fn render(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<(), String>;

    /// Registers an Engine-owned texture for use by UI draw commands.
    fn register_texture(
        &mut self,
        device: &wgpu::Device,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
    ) -> Option<UiTextureId>;

    /// Updates the GPU resource associated with an existing UI texture ID.
    fn update_texture(
        &mut self,
        device: &wgpu::Device,
        id: UiTextureId,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
    ) -> bool;

    /// Releases the backend registration for a UI texture ID.
    fn unregister_texture(&mut self, id: UiTextureId) -> bool;
}


#[cfg(test)]
mod tests {
    use super::{UiWgpuBackend, UiWgpuBackendFactory};
    use orbis_ui::{UiBackend, UiEvent, UiFrameInfo, UiInput};

    struct AlternateBackend;

    impl UiBackend for AlternateBackend {
        fn handle_event(&mut self, _event: UiEvent) {}
        fn begin_frame(&mut self, _frame: UiFrameInfo) {}
        fn build(&mut self, _content: &mut dyn FnMut(&mut dyn orbis_ui::Ui)) {}
        fn input(&self) -> UiInput { UiInput::default() }
    }

    impl UiWgpuBackend for AlternateBackend {
        fn render(
            &mut self,
            _encoder: &mut wgpu::CommandEncoder,
            _target: &wgpu::TextureView,
            _device: &wgpu::Device,
            _queue: &wgpu::Queue,
        ) -> Result<(), String> { Ok(()) }

        fn register_texture(
            &mut self,
            _device: &wgpu::Device,
            _texture: &std::sync::Arc<wgpu::Texture>,
            _view: &std::sync::Arc<wgpu::TextureView>,
            _extent: wgpu::Extent3d,
        ) -> Option<orbis_ui::UiTextureId> { None }

        fn update_texture(
            &mut self,
            _device: &wgpu::Device,
            _id: orbis_ui::UiTextureId,
            _texture: &std::sync::Arc<wgpu::Texture>,
            _view: &std::sync::Arc<wgpu::TextureView>,
            _extent: wgpu::Extent3d,
        ) -> bool { false }

        fn unregister_texture(&mut self, _id: orbis_ui::UiTextureId) -> bool { false }
    }

    impl UiWgpuBackendFactory for AlternateBackendFactory {
        fn create(
            &self,
            _device: &wgpu::Device,
            _queue: &wgpu::Queue,
            _target_format: wgpu::TextureFormat,
        ) -> Box<dyn UiWgpuBackend> { Box::new(AlternateBackend) }
    }

    struct AlternateBackendFactory;

    #[test]
    fn alternative_toolkit_can_implement_the_engine_backend_contract() {
        fn assert_backend<T: UiWgpuBackend>() {}
        fn assert_factory<T: UiWgpuBackendFactory>() {}
        assert_backend::<AlternateBackend>();
        assert_factory::<AlternateBackendFactory>();
    }
}
