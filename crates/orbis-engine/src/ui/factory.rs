/// Creates a toolkit-specific UI backend after the Engine has initialized WGPU.
///
/// The factory belongs to the application/platform integration layer. Engine
/// owns the returned backend but never knows which UI toolkit implements it.
pub trait UiWgpuBackendFactory {
    fn create(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_format: wgpu::TextureFormat,
    ) -> Box<dyn orbis_ui_wgpu::UiWgpuBackend>;
}
