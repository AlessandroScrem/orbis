//! Dear ImGui backend for ORBIS UI.
//!
//! This crate is the only layer that should depend on Dear ImGui, its Winit
//! integration, and its wgpu renderer. The host owns the render loop and
//! supplies the command encoder and target for each UI pass.

mod backend;
mod ui;

pub use backend::{ImguiBackend, ImguiRenderer};


impl orbis_ui_wgpu::UiWgpuBackend for ImguiBackend {
    fn render(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<(), String> {
        ImguiBackend::render(self, encoder, target, device, queue)
    }

    fn register_texture(
        &mut self,
        device: &wgpu::Device,
        texture: &std::sync::Arc<wgpu::Texture>,
        view: &std::sync::Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
    ) -> Option<orbis_ui::UiTextureId> {
        ImguiBackend::register_texture(self, device, texture, view, extent)
    }

    fn update_texture(
        &mut self,
        device: &wgpu::Device,
        id: orbis_ui::UiTextureId,
        texture: &std::sync::Arc<wgpu::Texture>,
        view: &std::sync::Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
    ) -> bool {
        ImguiBackend::update_texture(self, device, id, texture, view, extent)
    }

    fn unregister_texture(&mut self, id: orbis_ui::UiTextureId) -> bool {
        ImguiBackend::unregister_texture(self, id)
    }
}
