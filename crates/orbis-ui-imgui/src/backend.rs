use std::collections::HashMap;
use std::ffi::CString;
use std::sync::Arc;
use std::time::Duration;

use imgui_wgpu::{RawTextureConfig, Renderer, RendererConfig, Texture};
use orbis_ui::{
    UiEvent, UiInput, UiKey, UiModifiers, UiPointerButton, UiTextureId, UiTextureIdAllocator,
};
use wgpu::{Device, Extent3d, Queue, TextureFormat, TextureView};

/// Owns the Dear ImGui renderer and the mapping from ORBIS UI texture IDs
/// to the renderer's native texture IDs.
struct ImguiRenderer {
    renderer: Renderer,
    pub(super) textures: HashMap<UiTextureId, imgui::TextureId>,
    texture_ids: UiTextureIdAllocator,
}

impl ImguiRenderer {
    fn new(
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
    fn register_texture(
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
    fn update_texture(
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
    fn unregister_texture(&mut self, id: UiTextureId) -> bool {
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

/// Dear ImGui backend. It receives toolkit-independent events and frame
/// dimensions from the host; it has no dependency on a windowing library.
pub(super) struct ImguiBackend {
    context: imgui::Context,
    renderer: ImguiRenderer,
    input: UiInput,
    codicon_font: imgui::FontId,
    region_selection_start: Option<[f32; 2]>,
    pending_dock_layout: Option<()>,
}

impl ImguiBackend {
    pub(super) fn new(device: &Device, queue: &Queue, texture_format: TextureFormat) -> Self {
        let mut context = imgui::Context::create();
        context.set_ini_filename(None);
        context.io_mut().config_flags |=
            imgui::ConfigFlags::DOCKING_ENABLE | imgui::ConfigFlags::VIEWPORTS_ENABLE;
        let codicon_font = configure_fonts(&mut context);
        set_dark_theme_colors(context.style_mut());
        let renderer = ImguiRenderer::new(&mut context, device, queue, texture_format);

        Self {
            context,
            renderer,
            input: UiInput::default(),
            codicon_font,
            region_selection_start: None,
            pending_dock_layout: Some(()),
        }
    }

    /// Delivers an event that has already been translated by the platform layer.
    fn handle_event(&mut self, event: UiEvent) {
        let io = self.context.io_mut();

        match event {
            UiEvent::PointerMoved { position } => {
                io.add_mouse_pos_event(position);
                self.input.pointer_position = Some(position);
            }
            UiEvent::PointerButton { button, pressed } => {
                if let Some(native) = mouse_button(button) {
                    io.add_mouse_button_event(native, pressed);
                }
                match button {
                    UiPointerButton::Primary => self.input.primary_down = pressed,
                    UiPointerButton::Secondary => self.input.secondary_down = pressed,
                    UiPointerButton::Middle => self.input.middle_down = pressed,
                    UiPointerButton::Other(_) => {}
                }
            }
            UiEvent::PointerWheel { delta } => io.add_mouse_wheel_event(delta),
            UiEvent::Key { key, pressed } => {
                if let Some(native) = key_code(key) {
                    io.add_key_event(native, pressed);
                }
            }
            UiEvent::Text(text) => {
                for character in text.chars() {
                    io.add_input_character(character);
                }
            }
            UiEvent::ModifiersChanged(modifiers) => {
                set_modifiers(io, modifiers);
                self.input.modifiers = modifiers;
            }
            UiEvent::Focused(focused) => {
                self.input.focused = focused;
            }
            UiEvent::Resized { size, scale_factor } => {
                io.display_size = [size[0] as f32, size[1] as f32];
                let scale = scale_factor as f32;
                io.display_framebuffer_scale = [scale, scale];
                self.input.scale_factor = scale;
            }
        }
    }

    /// Starts a frame with host-provided timing and logical dimensions.
    fn begin_frame(&mut self, delta_seconds: f32, logical_size: [f32; 2], scale_factor: f32) {
        let io = self.context.io_mut();
        io.update_delta_time(Duration::from_secs_f32(delta_seconds.max(1.0 / 1000.0)));
        io.display_size = logical_size;
        io.display_framebuffer_scale = [scale_factor, scale_factor];
        self.input.scale_factor = scale_factor;
    }

    /// Encodes the completed UI frame into the host's command encoder.
    ///
    /// This is deliberately backend-specific: the generic UiBackend contract
    /// does not expose wgpu types, while the Engine can call this method from
    /// its renderer integration.
    fn render(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &TextureView,
        device: &Device,
        queue: &Queue,
    ) -> Result<(), String> {
        self.renderer
            .render(&mut self.context, encoder, target, device, queue)
    }

    fn input(&self) -> UiInput {
        UiInput {
            pointer_captured: self.context.io().want_capture_mouse,
            keyboard_captured: self.context.io().want_capture_keyboard,
            ..self.input
        }
    }

    fn register_texture(
        &mut self,
        device: &Device,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<TextureView>,
        extent: Extent3d,
    ) -> Option<UiTextureId> {
        self.renderer
            .register_texture(device, texture, view, extent)
    }

    fn update_texture(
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

    fn unregister_texture(&mut self, id: UiTextureId) -> bool {
        self.renderer.unregister_texture(id)
    }


    fn render_tree(&mut self, tree: &orbis_ui::UiTree) -> Vec<orbis_ui::UiInteraction> {
        let ImguiBackend {
            context,
            renderer,
            input,
            codicon_font,
            region_selection_start,
            pending_dock_layout,
        } = self;
        let input = orbis_ui::UiInput {
            pointer_captured: context.io().want_capture_mouse,
            keyboard_captured: context.io().want_capture_keyboard,
            ..*input
        };
        let display_size = context.io().display_size;
        let initialize_layout = pending_dock_layout.take().is_some();
        if initialize_layout {
            context.style_mut().window_min_size[0] = display_size[0] * LEFT_PANEL_RATIO;
        }
        let native_ui = context.frame();
        let dockspace_id = unsafe {
            imgui::sys::igDockSpaceOverViewport(
                imgui::sys::igGetMainViewport(),
                imgui::sys::ImGuiDockNodeFlags_PassthruCentralNode as i32,
                std::ptr::null(),
            )
        };
        if initialize_layout {
            initialize_default_dock_layout(dockspace_id, display_size);
        }
        let mut ui = super::ui::ImguiUi::new(
            native_ui,
            &renderer.textures,
            input,
            *codicon_font,
        );
        super::ui::render_ir(&mut ui, tree, region_selection_start)
    }
}

const LEFT_PANEL_RATIO: f32 = 0.22;
const RIGHT_PANEL_RATIO: f32 = LEFT_PANEL_RATIO / (1.0 - LEFT_PANEL_RATIO);

fn initialize_default_dock_layout(dockspace_id: u32, size: [f32; 2]) {
    let size = imgui::sys::ImVec2 {
        x: size[0].max(1.0),
        y: size[1].max(1.0),
    };

    // DockBuilder is an internal Dear ImGui API exposed by the docking build.
    // Keep the unsafe FFI calls isolated here and run them only once per backend.
    unsafe {
        imgui::sys::igDockBuilderRemoveNode(dockspace_id);
        imgui::sys::igDockBuilderAddNode(
            dockspace_id,
            imgui::sys::ImGuiDockNodeFlags_DockSpace,
        );
        imgui::sys::igDockBuilderSetNodeSize(dockspace_id, size);

        let mut left = 0;
        let mut remaining = 0;
        imgui::sys::igDockBuilderSplitNode(
            dockspace_id,
            imgui::sys::ImGuiDir_Left,
            LEFT_PANEL_RATIO,
            &mut left,
            &mut remaining,
        );

        let mut right = 0;
        let mut center = 0;
        imgui::sys::igDockBuilderSplitNode(
            remaining,
            imgui::sys::ImGuiDir_Right,
            RIGHT_PANEL_RATIO,
            &mut right,
            &mut center,
        );

        let mut properties = 0;
        let mut entities = 0;
        imgui::sys::igDockBuilderSplitNode(
            left,
            imgui::sys::ImGuiDir_Down,
            0.45,
            &mut properties,
            &mut entities,
        );

        for (title, node_id) in [
            ("Entities", entities),
            ("Properties", properties),
            ("Settings", right),
        ] {
            let title = CString::new(title).expect("panel title has no NUL bytes");
            imgui::sys::igDockBuilderDockWindow(title.as_ptr(), node_id);
        }

        imgui::sys::igDockBuilderFinish(dockspace_id);
    }
}

fn configure_fonts(context: &mut imgui::Context) -> imgui::FontId {
    context.fonts().add_font(&[
        imgui::FontSource::DefaultFontData {
            config: Some(imgui::FontConfig {
                size_pixels: 13.0,
                oversample_h: 1,
                pixel_snap_h: true,
                ..Default::default()
            }),
        },
        imgui::FontSource::TtfData {
            data: include_bytes!("../assets/fonts/codicon.ttf"),
            size_pixels: 9.0,
            config: Some(imgui::FontConfig {
                pixel_snap_h: true,
                oversample_h: 1,
                glyph_ranges: imgui::FontGlyphRanges::from_slice(&[0xEA60, 0xEC1E, 0]),
                ..Default::default()
            }),
        },
    ])
}

fn set_dark_theme_colors(style: &mut imgui::Style) {
    const DARK_GREY: [f32; 4] = [0.1, 0.105, 0.11, 1.0];
    const COLD_GREY: [f32; 4] = [0.2, 0.205, 0.21, 1.0];
    const DARK_COLD_GREY: [f32; 4] = [0.15, 0.1505, 0.151, 1.0];
    const GREY: [f32; 4] = [0.28, 0.2805, 0.281, 1.0];
    const MEDIUM_GREY: [f32; 4] = [0.3, 0.305, 0.31, 1.0];
    const LIGHT_GREY: [f32; 4] = [0.38, 0.3805, 0.381, 1.0];

    let colors = &mut style.colors;
    colors[imgui::StyleColor::WindowBg as usize] = DARK_GREY;

    colors[imgui::StyleColor::Header as usize] = COLD_GREY;
    colors[imgui::StyleColor::HeaderHovered as usize] = MEDIUM_GREY;
    colors[imgui::StyleColor::HeaderActive as usize] = DARK_COLD_GREY;

    colors[imgui::StyleColor::Button as usize] = COLD_GREY;
    colors[imgui::StyleColor::ButtonHovered as usize] = MEDIUM_GREY;
    colors[imgui::StyleColor::ButtonActive as usize] = DARK_COLD_GREY;

    colors[imgui::StyleColor::FrameBg as usize] = COLD_GREY;
    colors[imgui::StyleColor::FrameBgHovered as usize] = MEDIUM_GREY;
    colors[imgui::StyleColor::FrameBgActive as usize] = DARK_COLD_GREY;

    colors[imgui::StyleColor::Tab as usize] = DARK_COLD_GREY;
    colors[imgui::StyleColor::TabHovered as usize] = LIGHT_GREY;
    colors[imgui::StyleColor::TabActive as usize] = GREY;
    colors[imgui::StyleColor::TabUnfocused as usize] = DARK_COLD_GREY;
    colors[imgui::StyleColor::TabUnfocusedActive as usize] = COLD_GREY;

    colors[imgui::StyleColor::TitleBg as usize] = DARK_COLD_GREY;
    colors[imgui::StyleColor::TitleBgActive as usize] = DARK_COLD_GREY;
    colors[imgui::StyleColor::TitleBgCollapsed as usize] = DARK_COLD_GREY;
}

fn mouse_button(button: UiPointerButton) -> Option<imgui::MouseButton> {
    match button {
        UiPointerButton::Primary => Some(imgui::MouseButton::Left),
        UiPointerButton::Secondary => Some(imgui::MouseButton::Right),
        UiPointerButton::Middle => Some(imgui::MouseButton::Middle),
        UiPointerButton::Other(_) => None,
    }
}

pub(super) fn key_code(key: UiKey) -> Option<imgui::Key> {
    match key {
        UiKey::Tab => Some(imgui::Key::Tab),
        UiKey::Enter => Some(imgui::Key::Enter),
        UiKey::Escape => Some(imgui::Key::Escape),
        UiKey::Space => Some(imgui::Key::Space),
        UiKey::Backspace => Some(imgui::Key::Backspace),
        UiKey::Delete => Some(imgui::Key::Delete),
        UiKey::ArrowLeft => Some(imgui::Key::LeftArrow),
        UiKey::ArrowRight => Some(imgui::Key::RightArrow),
        UiKey::ArrowUp => Some(imgui::Key::UpArrow),
        UiKey::ArrowDown => Some(imgui::Key::DownArrow),
        UiKey::Home => Some(imgui::Key::Home),
        UiKey::End => Some(imgui::Key::End),
        UiKey::PageUp => Some(imgui::Key::PageUp),
        UiKey::PageDown => Some(imgui::Key::PageDown),
        UiKey::Character(_) | UiKey::Other(_) => None,
    }
}

fn set_modifiers(io: &mut imgui::Io, modifiers: UiModifiers) {
    io.add_key_event(imgui::Key::ModShift, modifiers.shift);
    io.add_key_event(imgui::Key::ModCtrl, modifiers.control);
    io.add_key_event(imgui::Key::ModAlt, modifiers.alt);
    io.add_key_event(imgui::Key::ModSuper, modifiers.super_key);
}

impl orbis_ui::UiBackend for ImguiBackend {
    fn handle_event(&mut self, event: UiEvent) {
        ImguiBackend::handle_event(self, event);
    }

    fn begin_frame(&mut self, frame: orbis_ui::UiFrameInfo) {
        ImguiBackend::begin_frame(
            self,
            frame.delta_seconds,
            frame.logical_size,
            frame.scale_factor,
        );
    }

    fn input(&self) -> UiInput {
        ImguiBackend::input(self)
    }
}

impl orbis_ui::UiIrBackend for ImguiBackend {
    fn render(&mut self, tree: &orbis_ui::UiTree) -> Vec<orbis_ui::UiInteraction> {
        self.render_tree(tree)
    }
}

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
