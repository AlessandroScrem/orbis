//! Dear ImGui backend for ORBIS UI.
//!
//! This crate is the only layer that should depend on Dear ImGui, its Winit
//! integration, and its wgpu renderer. The host owns the render loop and
//! supplies the command encoder and target for each UI pass.

mod backend;
mod dock;
mod ui;

/// Factory for the Dear ImGui WGPU backend.
pub struct ImguiBackendFactory;

impl orbis_ui_wgpu::UiWgpuBackendFactory for ImguiBackendFactory {
    fn create(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
    ) -> Box<dyn orbis_ui_wgpu::UiWgpuBackend> {
        Box::new(backend::ImguiBackend::new(device, queue, target_format))
    }
}
