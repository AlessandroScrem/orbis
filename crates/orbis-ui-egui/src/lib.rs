//! egui backend for ORBIS UI.
//!
//! This crate adapts the shared UI IR to egui and integrates its renderer
//! with wgpu. The host owns the render loop and supplies each frame.

mod backend;

/// Factory for the egui WGPU backend.
pub struct EguiBackendFactory;

impl orbis_ui_wgpu::UiWgpuBackendFactory for EguiBackendFactory {
    fn create(
        &self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
    ) -> Box<dyn orbis_ui_wgpu::UiWgpuBackend> {
        Box::new(backend::EguiBackend::new(device, target_format))
    }
}
