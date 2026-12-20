//! WGPU integration contract for toolkit-independent ORBIS UI backends.
//!
//! This crate adds GPU rendering and texture registration to the core
//! `orbis-ui` backend contract without depending on a specific UI toolkit.

use std::sync::Arc;

use orbis_ui::{UiBackend, UiInteraction, UiIrBackend, UiTextureId, UiTree};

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
        ChildDesc, DragConfig, MenuItemDesc, SliderConfig, TabBarDesc, TreeNodeDesc,
        Ui, UiBackend, UiColor, UiEvent, UiFrameInfo, UiIcon, UiInput, UiInteraction, UiIrBackend, UiKey, UiPainter,
        UiPointerButton, UiRect, UiStyleColor, UiTextureId, UiTree, WindowDesc,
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
        build_count: usize,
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

        fn build(&mut self, content: &mut dyn FnMut(&mut dyn Ui)) {
            self.build_count += 1;
            content(self);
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

    // The test backend only needs to expose input to the composition callback.
    // Other UI operations are intentionally unsupported and fail loudly if a
    // test accidentally relies on visual-toolkit behavior.
    impl Ui for HeadlessBackend {
        fn window(&mut self, _: &WindowDesc, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn child(&mut self, _: &ChildDesc, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn horizontal(&mut self, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn group(&mut self, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn main_menu_bar(&mut self, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn menu(&mut self, _: &str, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn tab_bar(&mut self, _: &TabBarDesc, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn tab(&mut self, _: &str, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn tree_node(&mut self, _: &TreeNodeDesc, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn tree_node_row(&mut self, _: &TreeNodeDesc, _: &mut dyn FnMut(&mut dyn Ui, bool)) -> bool { unreachable!() }
        fn open_popup(&mut self, _: &str) { unreachable!() }
        fn popup(&mut self, _: &str, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn context_menu(&mut self, _: &str, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn tooltip(&mut self, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn disabled(&mut self, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn with_id(&mut self, _: &str, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn with_style_color(&mut self, _: UiStyleColor, _: UiColor, _: &mut dyn FnMut(&mut dyn Ui)) { unreachable!() }
        fn text(&mut self, _: &str) { unreachable!() }
        fn text_disabled(&mut self, _: &str) { unreachable!() }
        fn tooltip_text(&mut self, _: &str) { unreachable!() }
        fn separator(&mut self) { unreachable!() }
        fn same_line(&mut self) { unreachable!() }
        fn same_line_at(&mut self, _: f32) { unreachable!() }
        fn button(&mut self, _: &str) -> bool { unreachable!() }
        fn small_button(&mut self, _: &str) -> bool { unreachable!() }
        fn checkbox(&mut self, _: &str, _: &mut bool) -> bool { unreachable!() }
        fn input_text(&mut self, _: &str, _: &mut String) -> bool { unreachable!() }
        fn drag_f32(&mut self, _: &str, _: &mut f32, _: DragConfig) -> bool { unreachable!() }
        fn drag_vec2(&mut self, _: &str, _: &mut [f32; 2], _: DragConfig) -> bool { unreachable!() }
        fn drag_vec3(&mut self, _: &str, _: &mut [f32; 3], _: DragConfig) -> bool { unreachable!() }
        fn slider_f32(&mut self, _: &str, _: &mut f32, _: SliderConfig) -> bool { unreachable!() }
        fn color_edit3(&mut self, _: &str, _: &mut [f32; 3]) -> bool { unreachable!() }
        fn color_edit4(&mut self, _: &str, _: &mut [f32; 4]) -> bool { unreachable!() }
        fn combo(&mut self, _: &str, _: &[&str], _: &mut usize) -> bool { unreachable!() }
        fn selectable(&mut self, _: &str, _: &mut bool) -> bool { unreachable!() }
        fn selectable_icon(&mut self, _: UiIcon, _: &str, _: &mut bool) -> bool { unreachable!() }
        fn icon_button(&mut self, _: UiIcon, _: &str) -> bool { unreachable!() }
        fn menu_item(&mut self, _: &MenuItemDesc) -> bool { unreachable!() }
        fn collapsing_header(&mut self, _: &str, _: bool) -> bool { unreachable!() }
        fn image(&mut self, _: UiTextureId, _: [f32; 2]) { unreachable!() }
        fn image_button(&mut self, _: &str, _: UiTextureId, _: [f32; 2]) -> bool { unreachable!() }
        fn is_item_hovered(&self) -> bool { unreachable!() }
        fn is_item_clicked(&self, _: UiPointerButton) -> bool { unreachable!() }
        fn is_item_activated(&self) -> bool { unreachable!() }
        fn is_item_deactivated_after_edit(&self) -> bool { unreachable!() }
        fn is_item_toggled_open(&self) -> bool { unreachable!() }
        fn is_any_item_hovered(&self) -> bool { unreachable!() }
        fn is_window_hovered(&self) -> bool { unreachable!() }
        fn window_content_region_max(&self) -> [f32; 2] { unreachable!() }
        fn calc_text_size(&self, _: &str) -> [f32; 2] { unreachable!() }
        fn is_mouse_clicked(&self, _: UiPointerButton) -> bool { unreachable!() }
        fn is_mouse_dragging(&self, _: UiPointerButton) -> bool { unreachable!() }
        fn is_mouse_released(&self, _: UiPointerButton) -> bool { unreachable!() }
        fn is_key_down(&self, _: UiKey) -> bool { unreachable!() }
        fn paint(&mut self, _: &mut dyn FnMut(&mut dyn UiPainter)) { unreachable!() }
        fn input(&self) -> UiInput { self.input }
    }

    #[test]
    fn headless_backend_runs_event_frame_and_composition_lifecycle() {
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

        let mut callback_ran = false;
        backend.build(&mut |ui| {
            callback_ran = true;
            let input = ui.input();
            assert_eq!(input.pointer_position, Some([240.0, 180.0]));
            assert!(input.primary_down);
            assert!(input.focused);
            assert_eq!(input.scale_factor, 1.5);
        });

        assert!(callback_ran);
        assert_eq!(backend.frame, Some(frame));
        assert_eq!(backend.event_count, 4);
        assert_eq!(backend.build_count, 1);
        assert_eq!(UiBackend::input(&backend).pointer_position, Some([240.0, 180.0]));
    }

    #[test]
    fn independent_backend_implements_wgpu_factory_contract() {
        fn assert_backend<T: UiWgpuBackend>() {}
        fn assert_factory<T: UiWgpuBackendFactory>() {}

        assert_backend::<HeadlessBackend>();
        assert_factory::<HeadlessBackendFactory>();
    }
}
