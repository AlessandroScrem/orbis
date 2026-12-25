use std::collections::HashMap;
use std::sync::Arc;

use egui::{
    Color32, Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Sense,
    TextureId, Vec2,
};
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor};
use orbis_ui::{
    UiActionId, UiBackend, UiEvent, UiFrameInfo, UiInput, UiInteraction, UiIrBackend, UiKey,
    UiModifiers, UiNode, UiNodeKind, UiPointerButton, UiTextureId, UiTextureIdAllocator, UiTree,
    UiValue,
};
use orbis_ui_wgpu::UiWgpuBackend;

struct RegisteredTexture {
    native_id: TextureId,
    // Keep the source handles alive for as long as egui has the native texture registered.
    _texture: Arc<wgpu::Texture>,
    _view: Arc<wgpu::TextureView>,
}

/// Default panel proportions matching the ImGui DockBuilder layout.
/// egui persists the actual resizable panel state in its Context across frames.
struct EguiPanelLayout {
    left_panel_ratio: f32,
    right_panel_ratio: f32,
}

const LEFT_PANEL_RATIO: f32 = 0.22;
const RIGHT_PANEL_RATIO: f32 = LEFT_PANEL_RATIO / (1.0 - LEFT_PANEL_RATIO);

impl Default for EguiPanelLayout {
    fn default() -> Self {
        Self {
            left_panel_ratio: LEFT_PANEL_RATIO,
            right_panel_ratio: RIGHT_PANEL_RATIO,
        }
    }
}

pub(super) struct EguiBackend {
    context: Context,
    renderer: Renderer,
    input: UiInput,
    events: Vec<Event>,
    logical_size: [f32; 2],
    scale_factor: f32,
    delta_seconds: f32,
    textures: HashMap<UiTextureId, RegisteredTexture>,
    texture_ids: UiTextureIdAllocator,
    paint_jobs: Vec<egui::ClippedPrimitive>,
    texture_delta: egui::TexturesDelta,
    pixels_per_point: f32,
    physical_size: [u32; 2],
    region_start: Option<Pos2>,
    layout: EguiPanelLayout,
}

impl EguiBackend {
    pub(super) fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let context = Context::default();
        context.set_visuals(egui::Visuals::dark());
        let renderer = Renderer::new(device, target_format, RendererOptions::default());
        Self {
            context,
            renderer,
            input: UiInput::default(),
            events: Vec::new(),
            logical_size: [1280.0, 720.0],
            scale_factor: 1.0,
            delta_seconds: 1.0 / 60.0,
            textures: HashMap::new(),
            texture_ids: UiTextureIdAllocator::default(),
            paint_jobs: Vec::new(),
            texture_delta: egui::TexturesDelta::default(),
            pixels_per_point: 1.0,
            physical_size: [1280, 720],
            region_start: None,
            layout: EguiPanelLayout::default(),
        }
    }

    fn register_texture_inner(
        &mut self,
        device: &wgpu::Device,
        id: UiTextureId,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<wgpu::TextureView>,
    ) -> bool {
        // egui-wgpu's native texture contract requires Rgba8Unorm.
        if texture.format() != wgpu::TextureFormat::Rgba8Unorm {
            return false;
        }
        // This is a new registration, not an update: egui-wgpu only accepts
        // update_egui_texture_from_wgpu_texture for IDs already in its texture map.
        let native_id =
            self.renderer
                .register_native_texture(device, view, wgpu::FilterMode::Linear);
        self.textures.insert(
            id,
            RegisteredTexture {
                native_id,
                _texture: texture.clone(),
                _view: view.clone(),
            },
        );
        true
    }

    fn run_tree(&mut self, tree: &UiTree) -> Vec<UiInteraction> {
        let mut raw_input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                Vec2::new(self.logical_size[0], self.logical_size[1]),
            )),
            predicted_dt: self.delta_seconds.max(1.0 / 1000.0),
            time: None,
            modifiers: egui_modifiers(self.input.modifiers),
            events: std::mem::take(&mut self.events),
            focused: self.input.focused,
            ..Default::default()
        };
        // Pointer events and screen_rect use logical points. Tell egui how many
        // physical pixels each point occupies so tessellation and egui-wgpu's
        // ScreenDescriptor use the same DPI scale as winit.
        raw_input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(self.scale_factor);
        let mut interactions = Vec::new();
        let region_start = &mut self.region_start;
        let textures = &self.textures;
        let mut panel_rects = Vec::new();
        let output = self.context.run_ui(raw_input, |ui| {
            let ctx = ui.ctx().clone();
            // Keep text readable when a panel is narrower than its content.
            ctx.global_style_mut(|style| style.wrap_mode = Some(egui::TextWrapMode::Wrap));

            let screen = Vec2::new(self.logical_size[0], self.logical_size[1]);
            // let margin = 8.0;
            // let top = 32.0;
            // let gap = 8.0;
            let left_panel_width = (screen.x * self.layout.left_panel_ratio).min(screen.x * 0.45);
            let right_panel_width = ((screen.x - left_panel_width) * self.layout.right_panel_ratio)
                .min(screen.x * 0.45);
            let left_panel_size_range = left_panel_width..=(screen.x * 0.45);
            let right_panel_size_range = right_panel_width..=(screen.x * 0.45);
            // let available_height = (screen.y - top - margin - gap).max(160.0);
            // let entries_height = (available_height * 0.42).max(150.0);
            // let properties_height = (available_height - entries_height - gap).max(150.0);

            let mut entities = None;
            let mut properties = None;
            let mut settings = None;
            let mut menu_bars = Vec::new();
            let mut central_nodes = Vec::new();

            for node in &tree.roots {
                match &node.kind {
                    UiNodeKind::Panel { title, .. } => match title.as_str() {
                        "Entities" => entities = Some(node),
                        "Properties" => properties = Some(node),
                        "Settings" => settings = Some(node),
                        _ => central_nodes.push(node),
                    },
                    UiNodeKind::MenuBar => menu_bars.push(node),
                    _ => central_nodes.push(node),
                }
            }
            // Render MenuBar
            for node in menu_bars {
                let response =
                    egui::Panel::top(format!("{}-menu", node.id.as_str())).show_inside(ui, |ui| {
                        egui::MenuBar::new().ui(ui, |ui| {
                            render_children(
                                ui,
                                node,
                                textures,
                                &mut interactions,
                                region_start,
                                self.scale_factor,
                            );
                        });
                    });
                panel_rects.push(response.response.rect);
            }

            // Render left panel: Entities + Properties
            if entities.is_some() || properties.is_some() {
                let response = egui::Panel::left("orbis-left-panel")
                    .default_size(left_panel_width)
                    .size_range(&left_panel_size_range)
                    .resizable(true)
                    .show_inside(ui, |ui| {
                        let available_height = ui.available_height();
                        let entities_height = available_height * 0.42;

                        if let Some(node) = entities {
                            egui::ScrollArea::vertical()
                                .id_salt("entities-scroll")
                                .max_height(entities_height)
                                .show(ui, |ui| {
                                    render_children(
                                        ui,
                                        node,
                                        textures,
                                        &mut interactions,
                                        region_start,
                                        self.scale_factor,
                                    );
                                });
                        }

                        if entities.is_some() && properties.is_some() {
                            ui.separator();
                        }

                        if let Some(node) = properties {
                            egui::ScrollArea::both()
                                .id_salt("properties-scroll")
                                .show(ui, |ui| {
                                    render_children(
                                        ui,
                                        node,
                                        textures,
                                        &mut interactions,
                                        region_start,
                                        self.scale_factor,
                                    );
                                });
                        }
                    });
                panel_rects.push(response.response.rect);
            }

            // Render right Panel
            if let Some(node) = settings {
                let response = egui::Panel::right("orbis-settings-panel")
                    .default_size(right_panel_width)
                    .size_range(right_panel_size_range)
                    .resizable(true)
                    .show_inside(ui, |ui| {
                        egui::ScrollArea::both()
                            .id_salt("settings-scroll")
                            .show(ui, |ui| {
                                render_children(
                                    ui,
                                    node,
                                    textures,
                                    &mut interactions,
                                    region_start,
                                    self.scale_factor,
                                );
                            });
                    });
                panel_rects.push(response.response.rect);
            }

            if !central_nodes.is_empty() {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show_inside(ui, |ui| {
                        for node in central_nodes {
                            render_node_in_ui(
                                ui,
                                node,
                                textures,
                                &mut interactions,
                                region_start,
                                self.scale_factor,
                            );
                        }
                    });
            }
        });

        self.input.cursor = Some(egui_cursor(output.platform_output.cursor_icon));

        self.pixels_per_point = output.pixels_per_point;
        self.physical_size = [
            (self.logical_size[0] * self.scale_factor).round().max(1.0) as u32,
            (self.logical_size[1] * self.scale_factor).round().max(1.0) as u32,
        ];
        self.paint_jobs = self
            .context
            .tessellate(output.shapes, output.pixels_per_point);
        // Keep texture changes until a surface frame is actually rendered. The surface can
        // temporarily fail to provide a frame (e.g. during startup or resize); dropping a
        // full allocation here would make the next partial atlas update panic in egui-wgpu.
        self.texture_delta.append(output.textures_delta);
        let pointer_position = self
            .input
            .pointer_position
            .map(|position| Pos2::new(position[0], position[1]));
        let pointer_over_panel = pointer_position
            .is_some_and(|position| panel_rects.iter().any(|rect| rect.contains(position)));
        self.input.pointer_captured = pointer_over_panel || self.context.egui_is_using_pointer();
        self.input.keyboard_captured = self.context.egui_wants_keyboard_input();
        interactions
    }

    fn handle_event_inner(&mut self, event: UiEvent) {
        match event {
            UiEvent::PointerMoved { position } => {
                self.events
                    .push(Event::PointerMoved(Pos2::new(position[0], position[1])));
                self.input.pointer_position = Some(position);
            }
            UiEvent::PointerButton { button, pressed } => {
                let Some(button) = egui_pointer_button(button) else {
                    return;
                };
                let pos = self
                    .input
                    .pointer_position
                    .map(|p| Pos2::new(p[0], p[1]))
                    .unwrap_or(Pos2::ZERO);
                self.events.push(Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: egui_modifiers(self.input.modifiers),
                });
                match button {
                    PointerButton::Primary => self.input.primary_down = pressed,
                    PointerButton::Secondary => self.input.secondary_down = pressed,
                    PointerButton::Middle => self.input.middle_down = pressed,
                    _ => {}
                }
            }
            UiEvent::PointerWheel { delta } => {
                self.events.push(Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: Vec2::new(delta[0], delta[1]),
                    phase: egui::TouchPhase::Move,
                    modifiers: egui_modifiers(self.input.modifiers),
                });
            }
            UiEvent::Key { key, pressed } => {
                if let Some(key) = egui_key(key) {
                    self.events.push(Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: egui_modifiers(self.input.modifiers),
                    });
                }
            }
            UiEvent::Text(text) => self.events.push(Event::Text(text)),
            UiEvent::ModifiersChanged(modifiers) => {
                self.input.modifiers = modifiers;
            }
            UiEvent::Focused(focused) => self.input.focused = focused,
            UiEvent::Resized { size, scale_factor } => {
                self.logical_size = [
                    size[0] as f32 / scale_factor as f32,
                    size[1] as f32 / scale_factor as f32,
                ];
                self.scale_factor = scale_factor as f32;
                self.input.scale_factor = self.scale_factor;
            }
        }
    }

    fn begin_frame_inner(&mut self, frame: UiFrameInfo) {
        self.delta_seconds = frame.delta_seconds;
        self.logical_size = frame.logical_size;
        self.scale_factor = frame.scale_factor;
        self.input.scale_factor = frame.scale_factor;
    }

    fn input_inner(&self) -> UiInput {
        self.input
    }

    fn render_tree_inner(&mut self, tree: &UiTree) -> Vec<UiInteraction> {
        self.run_tree(tree)
    }

    fn render_gpu_inner(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<(), String> {
        for (id, delta) in &self.texture_delta.set {
            self.renderer.update_texture(device, queue, *id, delta);
        }
        let screen = ScreenDescriptor {
            size_in_pixels: self.physical_size,
            pixels_per_point: self.pixels_per_point,
        };
        let _callback_commands =
            self.renderer
                .update_buffers(device, queue, encoder, &self.paint_jobs, &screen);
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ORBIS egui UI"),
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
        let mut pass = pass.forget_lifetime();
        self.renderer.render(&mut pass, &self.paint_jobs, &screen);
        for id in &self.texture_delta.free {
            self.renderer.free_texture(id);
        }
        self.texture_delta = egui::TexturesDelta::default();
        Ok(())
    }

    fn register_ui_texture_inner(
        &mut self,
        device: &wgpu::Device,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<wgpu::TextureView>,
        _extent: wgpu::Extent3d,
    ) -> Option<UiTextureId> {
        let id = self.texture_ids.allocate()?;
        self.register_texture_inner(device, id, texture, view)
            .then_some(id)
    }

    fn update_ui_texture_inner(
        &mut self,
        device: &wgpu::Device,
        id: UiTextureId,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<wgpu::TextureView>,
        _extent: wgpu::Extent3d,
    ) -> bool {
        let Some(existing) = self.textures.remove(&id) else {
            return false;
        };
        self.renderer.free_texture(&existing.native_id);
        self.register_texture_inner(device, id, texture, view)
    }

    fn unregister_ui_texture_inner(&mut self, id: UiTextureId) -> bool {
        let Some(existing) = self.textures.remove(&id) else {
            return false;
        };
        self.renderer.free_texture(&existing.native_id);
        true
    }
}

impl UiBackend for EguiBackend {
    fn handle_event(&mut self, event: UiEvent) {
        Self::handle_event_inner(self, event)
    }

    fn begin_frame(&mut self, frame: UiFrameInfo) {
        Self::begin_frame_inner(self, frame)
    }

    fn input(&self) -> UiInput {
        Self::input_inner(self)
    }
}

impl UiIrBackend for EguiBackend {
    fn render(&mut self, tree: &UiTree) -> Vec<UiInteraction> {
        Self::render_tree_inner(self, tree)
    }
}

impl UiWgpuBackend for EguiBackend {
    fn render(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<(), String> {
        Self::render_gpu_inner(self, encoder, target, device, queue)
    }

    fn register_texture(
        &mut self,
        device: &wgpu::Device,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<wgpu::TextureView>,
        _extent: wgpu::Extent3d,
    ) -> Option<UiTextureId> {
        Self::register_ui_texture_inner(self, device, texture, view, _extent)
    }

    fn update_texture(
        &mut self,
        device: &wgpu::Device,
        id: UiTextureId,
        texture: &Arc<wgpu::Texture>,
        view: &Arc<wgpu::TextureView>,
        _extent: wgpu::Extent3d,
    ) -> bool {
        Self::update_ui_texture_inner(self, device, id, texture, view, _extent)
    }

    fn unregister_texture(&mut self, id: UiTextureId) -> bool {
        Self::unregister_ui_texture_inner(self, id)
    }
}

fn render_children(
    ui: &mut egui::Ui,
    node: &UiNode,
    textures: &HashMap<UiTextureId, RegisteredTexture>,
    interactions: &mut Vec<UiInteraction>,
    region_start: &mut Option<Pos2>,
    scale_factor: f32,
) {
    for child in &node.children {
        render_node_in_ui(
            ui,
            child,
            textures,
            interactions,
            region_start,
            scale_factor,
        );
    }
}

fn render_node_in_ui(
    ui: &mut egui::Ui,
    node: &UiNode,
    textures: &HashMap<UiTextureId, RegisteredTexture>,
    interactions: &mut Vec<UiInteraction>,
    region_start: &mut Option<Pos2>,
    scale_factor: f32,
) {
    match &node.kind {
        UiNodeKind::Panel { title, size } => {
            ui.group(|ui| {
                ui.heading(title);
                if let Some(size) = size {
                    ui.set_min_size(Vec2::new(size[0], size[1]));
                }
                render_children(ui, node, textures, interactions, region_start, scale_factor);
            });
        }
        UiNodeKind::Row
        | UiNodeKind::Toolbar {
            alignment: orbis_ui::UiAlignment::Start,
        } => {
            ui.horizontal(|ui| {
                render_children(ui, node, textures, interactions, region_start, scale_factor)
            });
        }
        UiNodeKind::Toolbar {
            alignment: orbis_ui::UiAlignment::End,
        } => {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for child in node.children.iter().rev() {
                    render_node_in_ui(
                        ui,
                        child,
                        textures,
                        interactions,
                        region_start,
                        scale_factor,
                    );
                }
            });
        }
        UiNodeKind::Column => {
            ui.vertical(|ui| {
                render_children(ui, node, textures, interactions, region_start, scale_factor)
            });
        }
        UiNodeKind::Separator => {
            ui.separator();
        }
        UiNodeKind::Label { text } => {
            ui.label(text);
        }
        UiNodeKind::Button {
            label,
            action,
            tooltip,
            enabled,
        } => {
            let response = ui.add_enabled(*enabled, egui::Button::new(label));
            emit_response(&response, node, tooltip.as_deref(), interactions);
            if response.clicked() {
                emit_action(node, action, interactions);
            }
        }
        UiNodeKind::IconButton {
            icon,
            action,
            tooltip,
            enabled,
        } => {
            let response = ui.add_enabled(*enabled, egui::Button::new(icon_text(*icon)));
            emit_response(&response, node, tooltip.as_deref(), interactions);
            if response.clicked() {
                emit_action(node, action, interactions);
            }
        }
        UiNodeKind::Checkbox {
            label,
            checked,
            action,
            enabled,
        } => {
            let mut value = *checked;
            let response = ui.add_enabled(*enabled, egui::Checkbox::new(&mut value, label));
            emit_response(&response, node, None, interactions);
            if response.changed() {
                interactions.push(UiInteraction::ValueChanged {
                    widget: node.id.clone(),
                    value: UiValue::Bool(value),
                });
                emit_action(node, action, interactions);
            }
        }
        UiNodeKind::Selectable {
            label,
            icon,
            selected,
            action,
            tooltip,
        } => {
            let mut text = label.clone();
            if let Some(icon) = icon {
                text = format!("{} {}", icon_text(*icon), text);
            }
            let response = ui.selectable_label(*selected, text);
            emit_response(&response, node, tooltip.as_deref(), interactions);
            if response.clicked() {
                interactions.push(UiInteraction::Selection {
                    widget: node.id.clone(),
                    action: action.clone(),
                    additive: ui.input(|input| input.modifiers.ctrl),
                });
            }
            // Context menus belong to the selectable's response. Rendering them
            // as a sibling creates a second click target over the row and
            // prevents the selectable from receiving its primary click.
            for child in &node.children {
                if matches!(&child.kind, UiNodeKind::ContextMenu) {
                    response.context_menu(|ui| {
                        render_children(
                            ui,
                            child,
                            textures,
                            interactions,
                            region_start,
                            scale_factor,
                        );
                    });
                }
            }
        }
        UiNodeKind::MenuBar => {
            egui::MenuBar::new().ui(ui, |ui| {
                render_children(ui, node, textures, interactions, region_start, scale_factor)
            });
        }
        UiNodeKind::Menu { label } => {
            ui.menu_button(label, |ui| {
                render_children(ui, node, textures, interactions, region_start, scale_factor)
            });
        }
        UiNodeKind::MenuItem {
            label,
            action,
            enabled,
        } => {
            let response = ui.add_enabled(*enabled, egui::Button::new(label).frame(false));
            if response.clicked() {
                emit_action(node, action, interactions);
                ui.close();
            }
        }
        UiNodeKind::ContextMenu => {
            let response = ui.interact(ui.min_rect(), Id::new(node.id.as_str()), Sense::click());
            response.context_menu(|ui| {
                render_children(ui, node, textures, interactions, region_start, scale_factor)
            });
        }
        UiNodeKind::BackgroundAction { action } => {
            let clicked_in_region = ui.input(|input| {
                input.pointer.button_clicked(PointerButton::Primary)
                    && input
                        .pointer
                        .interact_pos()
                        .is_some_and(|position| ui.min_rect().contains(position))
            });
            if clicked_in_region && !ui.ctx().egui_is_using_pointer() {
                emit_action(node, action, interactions);
            }
        }
        UiNodeKind::RegionSelection { action } => {
            let input = ui.input(|i| {
                (
                    i.pointer.button_pressed(PointerButton::Primary),
                    i.pointer.button_down(PointerButton::Primary),
                    i.pointer.button_released(PointerButton::Primary),
                    i.pointer.interact_pos(),
                    i.modifiers.ctrl,
                )
            });
            if input.4
                && input.0
                && ui.rect_contains_pointer(ui.min_rect())
                && !ui.ctx().egui_is_using_pointer()
            {
                *region_start = input.3;
            }
            if input.4
                && input.1
                && let (Some(start), Some(current)) = (*region_start, input.3)
            {
                let rect = Rect::from_two_pos(start, current);
                ui.painter().rect_stroke(
                    rect,
                    0.0,
                    egui::Stroke::new(1.0_f32, Color32::RED),
                    egui::StrokeKind::Inside,
                );
            }
            if input.4 && input.2 {
                if let (Some(start), Some(current)) = (*region_start, input.3) {
                    let rect = Rect::from_two_pos(start, current);
                    interactions.push(UiInteraction::RegionSelected {
                        widget: node.id.clone(),
                        action: action.clone(),
                        origin: [
                            (rect.min.x * scale_factor).max(0.0) as u32,
                            (rect.min.y * scale_factor).max(0.0) as u32,
                        ],
                        size: [
                            (rect.width() * scale_factor).max(0.0) as u32,
                            (rect.height() * scale_factor).max(0.0) as u32,
                        ],
                    });
                }
                *region_start = None;
            }
        }
        UiNodeKind::TreeNode {
            label,
            icon,
            selected,
            expanded,
            action,
            row_actions,
            context_menu,
        } => {
            ui.horizontal(|ui| {
                let title = icon
                    .map(|i| format!("{} {}", icon_text(i), label))
                    .unwrap_or_else(|| label.clone());
                let response = ui
                    .scope(|ui| {
                        if *selected {
                            let selected_fill = ui.visuals().selection.bg_fill;
                            let visuals = ui.visuals_mut();
                            visuals.widgets.inactive.bg_fill = selected_fill;
                            visuals.widgets.hovered.bg_fill = selected_fill;
                            visuals.widgets.open.bg_fill = selected_fill;
                        }
                        egui::CollapsingHeader::new(title)
                            .id_salt(node.id.as_str())
                            .default_open(*expanded)
                            .show(ui, |ui| {
                                render_children(
                                    ui,
                                    node,
                                    textures,
                                    interactions,
                                    region_start,
                                    scale_factor,
                                )
                            })
                    })
                    .inner;
                if response.header_response.clicked()
                    && let Some(action) = action
                {
                    interactions.push(UiInteraction::Selection {
                        widget: node.id.clone(),
                        action: action.clone(),
                        additive: ui.input(|i| i.modifiers.ctrl),
                    });
                }
                if let Some(open) = response.body_returned.as_ref() {
                    let _ = open;
                }
                if let Some(context) = context_menu.first() {
                    response.header_response.context_menu(|ui| {
                        render_children(
                            ui,
                            context,
                            textures,
                            interactions,
                            region_start,
                            scale_factor,
                        );
                    });
                }
                if !row_actions.is_empty() {
                    ui.allocate_ui_with_layout(
                        ui.available_size(),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            for child in row_actions.iter().rev() {
                                render_node_in_ui(
                                    ui,
                                    child,
                                    textures,
                                    interactions,
                                    region_start,
                                    scale_factor,
                                );
                            }
                        },
                    );
                }
                let is_open = response.body_returned.is_some();
                if is_open != *expanded {
                    interactions.push(UiInteraction::TreeExpanded {
                        widget: node.id.clone(),
                        expanded: is_open,
                    });
                }
            });
        }
        UiNodeKind::InputText { label, value } => {
            let mut value = value.clone();
            let response = ui
                .horizontal(|ui| {
                    ui.label(label);
                    ui.text_edit_singleline(&mut value)
                })
                .inner;
            emit_response(&response, node, None, interactions);
            if response.changed() {
                interactions.push(UiInteraction::ValueChanged {
                    widget: node.id.clone(),
                    value: UiValue::Text(value),
                });
            }
            emit_edit_state(&response, node, interactions);
        }
        UiNodeKind::DragF32 {
            label,
            value,
            speed,
            min,
            max,
        } => {
            let mut v = *value;
            let mut drag = egui::DragValue::new(&mut v).speed(*speed);
            if let (Some(min), Some(max)) = (min, max) {
                drag = drag.range(*min..=*max);
            }
            let response = ui
                .horizontal(|ui| {
                    ui.label(label);
                    ui.add(drag)
                })
                .inner;
            emit_response(&response, node, None, interactions);
            if response.changed() {
                interactions.push(UiInteraction::ValueChanged {
                    widget: node.id.clone(),
                    value: UiValue::F32(v),
                });
            }
            emit_edit_state(&response, node, interactions);
        }
        UiNodeKind::DragVec2 {
            label,
            value,
            speed,
            min,
            max,
        } => {
            let mut v = *value;
            let response = ui.horizontal(|ui| {
                ui.label(label);
                let mut changed = false;
                for component in &mut v {
                    let mut drag = egui::DragValue::new(component).speed(*speed);
                    if let (Some(min), Some(max)) = (min, max) {
                        drag = drag.range(*min..=*max);
                    }
                    changed |= ui.add(drag).changed();
                }
                changed
            });
            if response.inner {
                interactions.push(UiInteraction::ValueChanged {
                    widget: node.id.clone(),
                    value: UiValue::Vec2(v),
                });
            }
            emit_edit_state(&response.response, node, interactions);
        }
        UiNodeKind::DragVec3 {
            label,
            value,
            speed,
            min,
            max,
        } => {
            let mut v = *value;
            let response = ui.horizontal(|ui| {
                ui.label(label);
                let mut changed = false;
                for component in &mut v {
                    let mut drag = egui::DragValue::new(component).speed(*speed);
                    if let (Some(min), Some(max)) = (min, max) {
                        drag = drag.range(*min..=*max);
                    }
                    changed |= ui.add(drag).changed();
                }
                changed
            });
            if response.inner {
                interactions.push(UiInteraction::ValueChanged {
                    widget: node.id.clone(),
                    value: UiValue::Vec3(v),
                });
            }
            emit_edit_state(&response.response, node, interactions);
        }
        UiNodeKind::SliderF32 {
            label,
            value,
            min,
            max,
            logarithmic,
        } => {
            let mut v = *value;
            let mut slider = egui::Slider::new(&mut v, *min..=*max).text(label);
            if *logarithmic {
                slider = slider.logarithmic(true);
            }
            let response = ui.add(slider);
            if response.changed() {
                interactions.push(UiInteraction::ValueChanged {
                    widget: node.id.clone(),
                    value: UiValue::F32(v),
                });
            }
            emit_edit_state(&response, node, interactions);
        }
        UiNodeKind::ColorEdit3 { label, value } => {
            let mut v = *value;
            let response = ui
                .horizontal(|ui| {
                    ui.label(label);
                    ui.color_edit_button_rgb(&mut v)
                })
                .inner;
            if response.changed() {
                interactions.push(UiInteraction::ValueChanged {
                    widget: node.id.clone(),
                    value: UiValue::Vec3(v),
                });
            }
            emit_edit_state(&response, node, interactions);
        }
        UiNodeKind::ColorEdit4 { label, value } => {
            let mut rgba = *value;
            let response = ui
                .horizontal(|ui| {
                    ui.label(label);
                    ui.color_edit_button_rgba_unmultiplied(&mut rgba)
                })
                .inner;
            if response.changed() {
                interactions.push(UiInteraction::ValueChanged {
                    widget: node.id.clone(),
                    value: UiValue::Vec4(rgba),
                });
            }
            emit_edit_state(&response, node, interactions);
        }
        UiNodeKind::Combo {
            label,
            options,
            selected,
        } => {
            let mut selected = *selected;
            let selected_text = options.get(selected).map(String::as_str).unwrap_or("");
            let response = egui::ComboBox::from_id_salt(node.id.as_str())
                .selected_text(format!("{label}: {selected_text}"))
                .show_ui(ui, |ui| {
                    for (index, option) in options.iter().enumerate() {
                        if ui.selectable_value(&mut selected, index, option).clicked() {
                            interactions.push(UiInteraction::ValueChanged {
                                widget: node.id.clone(),
                                value: UiValue::Index(selected),
                            });
                        }
                    }
                });
            emit_edit_state(&response.response, node, interactions);
        }
        UiNodeKind::Image { texture, size } => {
            if let Some(texture) = textures.get(texture) {
                let response = ui.add(egui::Image::new((
                    texture.native_id,
                    Vec2::new(size[0], size[1]),
                )));
                emit_response(&response, node, None, interactions);
            }
        }
    }
}

fn emit_action(node: &UiNode, action: &UiActionId, interactions: &mut Vec<UiInteraction>) {
    interactions.push(UiInteraction::Action {
        widget: node.id.clone(),
        action: action.clone(),
    });
}

fn emit_response(
    response: &egui::Response,
    node: &UiNode,
    tooltip: Option<&str>,
    interactions: &mut Vec<UiInteraction>,
) {
    if response.hovered() {
        interactions.push(UiInteraction::Hovered {
            widget: node.id.clone(),
        });
        if let Some(tooltip) = tooltip {
            response.clone().on_hover_text(tooltip);
        }
    }
}

fn emit_edit_state(
    response: &egui::Response,
    node: &UiNode,
    interactions: &mut Vec<UiInteraction>,
) {
    if response.gained_focus() || response.drag_started() {
        interactions.push(UiInteraction::EditStarted {
            widget: node.id.clone(),
        });
    }
    if response.lost_focus() || response.drag_stopped() {
        interactions.push(UiInteraction::EditFinished {
            widget: node.id.clone(),
        });
    }
}

fn icon_text(icon: orbis_ui::UiIcon) -> &'static str {
    match icon {
        orbis_ui::UiIcon::MeshRoot => "◈",
        orbis_ui::UiIcon::Mesh => "◇",
        orbis_ui::UiIcon::SelectedMesh => "◆",
        orbis_ui::UiIcon::Light => "☼",
        orbis_ui::UiIcon::Folder => "▸",
        orbis_ui::UiIcon::Add => "+",
        orbis_ui::UiIcon::Clear => "×",
        orbis_ui::UiIcon::Visibility => "◉",
        orbis_ui::UiIcon::Delete => "⌫",
        orbis_ui::UiIcon::Properties => "⚙",
    }
}

fn egui_pointer_button(button: UiPointerButton) -> Option<PointerButton> {
    match button {
        UiPointerButton::Primary => Some(PointerButton::Primary),
        UiPointerButton::Secondary => Some(PointerButton::Secondary),
        UiPointerButton::Middle => Some(PointerButton::Middle),
        UiPointerButton::Other(_) => None,
    }
}

fn egui_modifiers(modifiers: UiModifiers) -> Modifiers {
    Modifiers {
        alt: modifiers.alt,
        ctrl: modifiers.control,
        shift: modifiers.shift,
        mac_cmd: modifiers.super_key,
        command: modifiers.control || modifiers.super_key,
    }
}

fn egui_key(key: UiKey) -> Option<Key> {
    match key {
        UiKey::Tab => Some(Key::Tab),
        UiKey::Enter => Some(Key::Enter),
        UiKey::Escape => Some(Key::Escape),
        UiKey::Space => Some(Key::Space),
        UiKey::Backspace => Some(Key::Backspace),
        UiKey::Delete => Some(Key::Delete),
        UiKey::ArrowLeft => Some(Key::ArrowLeft),
        UiKey::ArrowRight => Some(Key::ArrowRight),
        UiKey::ArrowUp => Some(Key::ArrowUp),
        UiKey::ArrowDown => Some(Key::ArrowDown),
        UiKey::Home => Some(Key::Home),
        UiKey::End => Some(Key::End),
        UiKey::PageUp => Some(Key::PageUp),
        UiKey::PageDown => Some(Key::PageDown),
        UiKey::Character(c) => match c.to_ascii_lowercase() {
            'a' => Some(Key::A),
            'c' => Some(Key::C),
            'v' => Some(Key::V),
            'x' => Some(Key::X),
            'z' => Some(Key::Z),
            _ => None,
        },
        UiKey::Other(_) => None,
    }
}

fn egui_cursor(cursor: egui::CursorIcon) -> orbis_ui::UiCursor {
    use egui::CursorIcon;
    use orbis_ui::UiCursor;

    match cursor {
        CursorIcon::Default => UiCursor::Arrow,
        CursorIcon::None => UiCursor::Hidden,
        CursorIcon::Text => UiCursor::Text,
        CursorIcon::PointingHand => UiCursor::Hand,
        CursorIcon::Move | CursorIcon::AllScroll => UiCursor::Move,
        CursorIcon::ResizeHorizontal
        | CursorIcon::ResizeColumn
        | CursorIcon::ResizeEast
        | CursorIcon::ResizeWest => UiCursor::ResizeHorizontal,
        CursorIcon::ResizeVertical
        | CursorIcon::ResizeRow
        | CursorIcon::ResizeNorth
        | CursorIcon::ResizeSouth => UiCursor::ResizeVertical,
        CursorIcon::ResizeNeSw => UiCursor::ResizeNesw,
        CursorIcon::ResizeNwSe => UiCursor::ResizeNwse,
        CursorIcon::NotAllowed | CursorIcon::NoDrop => UiCursor::NotAllowed,
        _ => UiCursor::Arrow,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbis_ui::{UiAlignment, UiIcon};

    #[test]
    fn egui_interprets_the_shared_ir_without_an_engine_or_gpu_context() {
        let mut texture_ids = UiTextureIdAllocator::default();
        let texture = texture_ids.allocate().expect("first texture id");
        let tree = UiTree::new(vec![
            UiNode::new(
                "editor-panel",
                UiNodeKind::Panel {
                    title: "Editor".into(),
                    size: Some([320.0, 240.0]),
                },
            )
            .with_children(vec![
                UiNode::new(
                    "toolbar",
                    UiNodeKind::Toolbar {
                        alignment: UiAlignment::End,
                    },
                )
                .with_children(vec![UiNode::new(
                    "add",
                    UiNodeKind::IconButton {
                        icon: UiIcon::Add,
                        action: UiActionId::new("add"),
                        tooltip: Some("Add".into()),
                        enabled: true,
                    },
                )]),
                UiNode::new(
                    "tree",
                    UiNodeKind::TreeNode {
                        label: "Mesh".into(),
                        icon: Some(UiIcon::Mesh),
                        selected: true,
                        expanded: true,
                        action: Some(UiActionId::new("select")),
                        row_actions: Vec::new(),
                        context_menu: Vec::new(),
                    },
                ),
                UiNode::new(
                    "name",
                    UiNodeKind::InputText {
                        label: "Name".into(),
                        value: "Mesh".into(),
                    },
                ),
                UiNode::new(
                    "position",
                    UiNodeKind::DragVec3 {
                        label: "Position".into(),
                        value: [1.0, 2.0, 3.0],
                        speed: 0.1,
                        min: None,
                        max: None,
                    },
                ),
                UiNode::new(
                    "color",
                    UiNodeKind::ColorEdit4 {
                        label: "Color".into(),
                        value: [1.0, 0.5, 0.25, 1.0],
                    },
                ),
                UiNode::new(
                    "texture",
                    UiNodeKind::Image {
                        texture,
                        size: [128.0, 128.0],
                    },
                ),
                UiNode::new("context", UiNodeKind::ContextMenu),
            ]),
            UiNode::new("menu-bar", UiNodeKind::MenuBar).with_children(vec![
                UiNode::new(
                    "file",
                    UiNodeKind::Menu {
                        label: "File".into(),
                    },
                )
                .with_children(vec![UiNode::new(
                    "exit",
                    UiNodeKind::MenuItem {
                        label: "Exit".into(),
                        action: UiActionId::new("exit"),
                        enabled: true,
                    },
                )]),
            ]),
        ]);

        let context = Context::default();
        let textures = HashMap::new();
        let mut interactions = Vec::new();
        let mut region_start = None;
        let _ = context.run_ui(RawInput::default(), |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| {
                for node in &tree.roots {
                    render_node_in_ui(
                        ui,
                        node,
                        &textures,
                        &mut interactions,
                        &mut region_start,
                        1.0,
                    );
                }
            });
        });
    }
}
