//! WGPU integration contract for toolkit-independent ORBIS UI backends.
//!
//! This crate adds GPU rendering and texture registration to the core
//! `orbis-ui` backend contract without depending on a specific UI toolkit.

use std::sync::Arc;

use orbis_ui::{UiBackend, UiIrBackend, UiTextureId};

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

pub trait UiWgpuBackend: UiBackend + UiIrBackend {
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
    use std::sync::Arc;

    use super::{UiWgpuBackend, UiWgpuBackendFactory};
    use orbis_ui::{
        UiBackend, UiEvent, UiFrameInfo, UiInput, UiInteraction, UiIrBackend, UiPointerButton,
        UiTextureId, UiTree,
    };

    /// A runtime backend used to validate the toolkit-neutral lifecycle.
    ///
    /// This is deliberately headless: it is not presented as an alternative
    /// visual toolkit and does not exercise GPU rendering.
    #[derive(Default)]
    struct HeadlessBackend {
        input: UiInput,
        frame: Option<UiFrameInfo>,
        event_count: usize,
    }

    impl UiBackend for HeadlessBackend {
        fn handle_event(&mut self, event: UiEvent) {
            self.event_count += 1;
            match event {
                UiEvent::PointerMoved { position } => {
                    self.input.pointer_position = Some(position);
                }
                UiEvent::PointerButton {
                    button: UiPointerButton::Primary,
                    pressed,
                } => self.input.primary_down = pressed,
                UiEvent::Focused(focused) => self.input.focused = focused,
                UiEvent::Resized { scale_factor, .. } => {
                    self.input.scale_factor = scale_factor as f32;
                }
                _ => {}
            }
        }

        fn begin_frame(&mut self, frame: UiFrameInfo) {
            self.frame = Some(frame);
        }

        fn input(&self) -> UiInput {
            self.input
        }
    }

    impl UiIrBackend for HeadlessBackend {
        fn render(&mut self, _tree: &UiTree) -> Vec<UiInteraction> {
            Vec::new()
        }
    }

    impl UiWgpuBackend for HeadlessBackend {
        fn render(
            &mut self,
            _encoder: &mut wgpu::CommandEncoder,
            _target: &wgpu::TextureView,
            _device: &wgpu::Device,
            _queue: &wgpu::Queue,
        ) -> Result<(), String> {
            Ok(())
        }

        fn register_texture(
            &mut self,
            _device: &wgpu::Device,
            _texture: &Arc<wgpu::Texture>,
            _view: &Arc<wgpu::TextureView>,
            _extent: wgpu::Extent3d,
        ) -> Option<UiTextureId> {
            None
        }

        fn update_texture(
            &mut self,
            _device: &wgpu::Device,
            _id: UiTextureId,
            _texture: &Arc<wgpu::Texture>,
            _view: &Arc<wgpu::TextureView>,
            _extent: wgpu::Extent3d,
        ) -> bool {
            false
        }

        fn unregister_texture(&mut self, _id: UiTextureId) -> bool {
            false
        }
    }

    struct HeadlessBackendFactory;

    impl UiWgpuBackendFactory for HeadlessBackendFactory {
        fn create(
            &self,
            _device: &wgpu::Device,
            _queue: &wgpu::Queue,
            _target_format: wgpu::TextureFormat,
        ) -> Box<dyn UiWgpuBackend> {
            Box::<HeadlessBackend>::default()
        }
    }

    #[test]
    fn headless_backend_runs_event_frame_lifecycle() {
        let mut backend = HeadlessBackend::default();
        let frame = UiFrameInfo {
            delta_seconds: 1.0 / 60.0,
            logical_size: [1280.0, 720.0],
            scale_factor: 1.5,
        };

        backend.handle_event(UiEvent::PointerMoved {
            position: [240.0, 180.0],
        });
        backend.handle_event(UiEvent::PointerButton {
            button: UiPointerButton::Primary,
            pressed: true,
        });
        backend.handle_event(UiEvent::Focused(true));
        backend.handle_event(UiEvent::Resized {
            size: [1920, 1080],
            scale_factor: 1.5,
        });
        backend.begin_frame(frame);

        let input = UiBackend::input(&backend);
        assert_eq!(input.pointer_position, Some([240.0, 180.0]));
        assert!(input.primary_down);
        assert!(input.focused);
        assert_eq!(input.scale_factor, 1.5);

        assert_eq!(backend.frame, Some(frame));
        assert_eq!(backend.event_count, 4);
        assert_eq!(
            UiBackend::input(&backend).pointer_position,
            Some([240.0, 180.0])
        );
    }

    #[test]
    fn independent_backend_implements_wgpu_factory_contract() {
        fn assert_backend<T: UiWgpuBackend>() {}
        fn assert_factory<T: UiWgpuBackendFactory>() {}

        assert_backend::<HeadlessBackend>();
        assert_factory::<HeadlessBackendFactory>();
    }
}
