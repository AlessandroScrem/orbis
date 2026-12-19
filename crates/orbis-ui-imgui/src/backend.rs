use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use imgui_wgpu::{RawTextureConfig, Renderer, RendererConfig, Texture};
use imgui_winit_support::{HiDpiMode, WinitPlatform};
use orbis_ui::{UiTextureId, UiTextureIdAllocator};
use wgpu::{Device, Extent3d, Queue, TextureFormat, TextureView};
use winit::{event::Event, window::Window};

/// Owns the Dear ImGui renderer and the mapping from ORBIS UI texture IDs
/// to the renderer's native texture IDs.
pub struct ImguiRenderer {
    renderer: Renderer,
    textures: HashMap<UiTextureId, imgui::TextureId>,
    texture_ids: UiTextureIdAllocator,
}

impl ImguiRenderer {
    pub fn new(
        context: &mut imgui::Context,
        device: &Device,
        queue: &Queue,
        texture_format: TextureFormat,
    ) -> Self {
        let config = RendererConfig {
            texture_format,
            ..Default::default()
        };

        Self {
            renderer: Renderer::new(context, device, queue, config),
            textures: HashMap::new(),
            texture_ids: UiTextureIdAllocator::default(),
        }
    }

    /// Registers a GPU texture and returns its backend-independent UI ID.
    pub fn register_texture(
        &mut self,
        device: &Device,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<TextureView>,
        extent: Extent3d,
    ) -> Option<UiTextureId> {
        let id = self.texture_ids.allocate()?;
        let texture = Self::create_texture(&mut self.renderer, device, texture, view, extent);
        let native_id = self.renderer.textures.insert(texture);
        self.textures.insert(id, native_id);
        Some(id)
    }

    /// Replaces the GPU resource associated with an existing UI ID.
    ///
    /// The public ID remains stable across resource replacement.
    pub fn update_texture(
        &mut self,
        device: &Device,
        id: UiTextureId,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<TextureView>,
        extent: Extent3d,
    ) -> bool {
        let Some(native_id) = self.textures.get(&id).copied() else {
            return false;
        };

        let native = Self::create_texture(&mut self.renderer, device, texture, view, extent);
        self.renderer.textures.replace(native_id, native);
        true
    }

    /// Removes a registered texture. The ID is never reused.
    pub fn unregister_texture(&mut self, id: UiTextureId) -> bool {
        let Some(native_id) = self.textures.remove(&id) else {
            return false;
        };
        self.renderer.textures.remove(native_id);
        true
    }

    fn create_texture(
        renderer: &mut Renderer,
        device: &Device,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<TextureView>,
        extent: Extent3d,
    ) -> Texture {
        let config = RawTextureConfig {
            label: None,
            sampler_desc: wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            },
        };

        Texture::from_raw_parts(
            device,
            renderer,
            texture.clone(),
            view.clone(),
            None,
            Some(&config),
            extent,
        )
    }

    fn render(
        &mut self,
        context: &mut imgui::Context,
        encoder: &mut wgpu::CommandEncoder,
        target: &TextureView,
        device: &Device,
        queue: &Queue,
    ) -> Result<(), String> {
        let draw_data = context.render();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ORBIS UI"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            ..Default::default()
        });

        self.renderer
            .render(draw_data, queue, device, &mut pass)
            .map_err(|error| format!("{error:?}"))
    }
}

/// Dear ImGui implementation of the ORBIS UI platform and renderer lifecycle.
///
/// Owns Dear ImGui, its Winit platform integration, the wgpu renderer, and
/// the registry for textures exposed to UI composition. The application-facing
/// `orbis-ui::Ui` adapter is added separately; native ImGui types are not part
/// of this crate's public API.
pub struct ImguiBackend {
    window: Arc<Window>,
    context: imgui::Context,
    platform: WinitPlatform,
    renderer: ImguiRenderer,
}

impl ImguiBackend {
    pub fn new(
        window: Arc<Window>,
        device: &Device,
        queue: &Queue,
        texture_format: TextureFormat,
    ) -> Self {
        let mut context = imgui::Context::create();
        context.set_ini_filename(None);

        let mut platform = WinitPlatform::new(&mut context);
        platform.attach_window(
            context.io_mut(),
            window.as_ref(),
            HiDpiMode::Default,
        );

        let renderer = ImguiRenderer::new(&mut context, device, queue, texture_format);

        Self {
            window,
            context,
            platform,
            renderer,
        }
    }

    /// Forwards a native Winit event to Dear ImGui.
    pub fn handle_winit_event(&mut self, event: &Event<()>) {
        self.platform
            .handle_event::<()>(self.context.io_mut(), self.window.as_ref(), event);
    }

    /// Prepares the next frame using the host's frame timing.
    pub fn begin_frame(&mut self, delta_seconds: f32) -> Result<(), String> {
        self.context.io_mut().update_delta_time(Duration::from_secs_f32(
            delta_seconds.max(1.0 / 1000.0),
        ));
        self.platform
            .prepare_frame(self.context.io_mut(), self.window.as_ref())
            .map_err(|error| format!("{error:?}"))
    }

    /// Internal native frame hook. The public application-facing adapter will
    /// call this through the backend-neutral `orbis-ui::Ui` implementation.
    pub(crate) fn build_frame(&mut self, build: impl FnOnce(&imgui::Ui)) {
        let ui = self.context.frame();
        build(ui);
        self.platform.prepare_render(ui, self.window.as_ref());
    }

    /// Encodes the UI pass into the host's command encoder.
    pub fn render(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &TextureView,
        device: &Device,
        queue: &Queue,
    ) -> Result<(), String> {
        self.renderer
            .render(&mut self.context, encoder, target, device, queue)
    }

    pub fn want_capture_mouse(&self) -> bool {
        self.context.io().want_capture_mouse
    }

    pub fn want_capture_keyboard(&self) -> bool {
        self.context.io().want_capture_keyboard
    }

    pub fn register_texture(
        &mut self,
        device: &Device,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<TextureView>,
        extent: Extent3d,
    ) -> Option<UiTextureId> {
        self.renderer.register_texture(device, texture, view, extent)
    }

    pub fn update_texture(
        &mut self,
        device: &Device,
        id: UiTextureId,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<TextureView>,
        extent: Extent3d,
    ) -> bool {
        self.renderer
            .update_texture(device, id, texture, view, extent)
    }

    pub fn unregister_texture(&mut self, id: UiTextureId) -> bool {
        self.renderer.unregister_texture(id)
    }
}
