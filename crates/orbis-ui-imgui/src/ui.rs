use std::collections::HashMap;

use orbis_ui::{
    ChildDesc, DragConfig, MenuItemDesc, SliderConfig, TabBarDesc, TreeNodeDesc,
    UiColor, UiInput, UiKey, UiPainter, UiPointerButton, UiRect,
    UiStyleColor, UiIcon, UiTextureId, WindowDesc,
};

/// Toolkit-independent operations used to compose ORBIS application UI.
///
/// Container methods accept closures rather than exposing begin/end pairs.
/// This allows immediate-mode and closure-based toolkits to implement the
/// same contract without leaking their native UI types.
pub(super) trait Ui {
    fn window(&mut self, desc: &WindowDesc, content: &mut dyn FnMut(&mut dyn Ui));
    fn child(&mut self, desc: &ChildDesc, content: &mut dyn FnMut(&mut dyn Ui));
    fn horizontal(&mut self, content: &mut dyn FnMut(&mut dyn Ui));
    fn group(&mut self, content: &mut dyn FnMut(&mut dyn Ui));
    fn main_menu_bar(&mut self, content: &mut dyn FnMut(&mut dyn Ui));
    fn menu(&mut self, label: &str, content: &mut dyn FnMut(&mut dyn Ui));
    fn tab_bar(&mut self, desc: &TabBarDesc, content: &mut dyn FnMut(&mut dyn Ui));
    fn tab(&mut self, label: &str, content: &mut dyn FnMut(&mut dyn Ui));
    fn tree_node(&mut self, desc: &TreeNodeDesc, content: &mut dyn FnMut(&mut dyn Ui));
    /// Draws a tree row beside its disclosure control, then draws children only when open.
    fn tree_node_row(
        &mut self,
        desc: &TreeNodeDesc,
        content: &mut dyn FnMut(&mut dyn Ui, bool),
    ) -> bool;

    fn open_popup(&mut self, id: &str);
    fn popup(&mut self, id: &str, content: &mut dyn FnMut(&mut dyn Ui));
    fn context_menu(&mut self, id: &str, content: &mut dyn FnMut(&mut dyn Ui));
    fn tooltip(&mut self, content: &mut dyn FnMut(&mut dyn Ui));
    fn disabled(&mut self, content: &mut dyn FnMut(&mut dyn Ui));
    fn with_id(&mut self, id: &str, content: &mut dyn FnMut(&mut dyn Ui));
    fn with_style_color(&mut self, slot: UiStyleColor, color: UiColor, content: &mut dyn FnMut(&mut dyn Ui));

    fn text(&mut self, text: &str);
    fn text_disabled(&mut self, text: &str);
    fn tooltip_text(&mut self, text: &str);
    fn separator(&mut self);
    fn same_line(&mut self);
    fn same_line_at(&mut self, x: f32);
    fn button(&mut self, label: &str) -> bool;
    fn small_button(&mut self, label: &str) -> bool;
    fn checkbox(&mut self, label: &str, value: &mut bool) -> bool;
    fn input_text(&mut self, label: &str, value: &mut String) -> bool;
    fn drag_f32(&mut self, label: &str, value: &mut f32, config: DragConfig) -> bool;
    fn drag_vec2(&mut self, label: &str, value: &mut [f32; 2], config: DragConfig) -> bool;
    fn drag_vec3(&mut self, label: &str, value: &mut [f32; 3], config: DragConfig) -> bool;
    fn slider_f32(&mut self, label: &str, value: &mut f32, config: SliderConfig) -> bool;
    fn color_edit3(&mut self, label: &str, value: &mut [f32; 3]) -> bool;
    fn color_edit4(&mut self, label: &str, value: &mut [f32; 4]) -> bool;
    fn combo(&mut self, label: &str, options: &[&str], selected: &mut usize) -> bool;
    fn selectable(&mut self, label: &str, selected: &mut bool) -> bool;
    fn selectable_icon(&mut self, icon: UiIcon, label: &str, selected: &mut bool) -> bool;
    fn icon_button(&mut self, icon: UiIcon, id: &str) -> bool;
    fn menu_item(&mut self, desc: &MenuItemDesc) -> bool;
    fn collapsing_header(&mut self, label: &str, default_open: bool) -> bool;
    fn image(&mut self, texture: UiTextureId, size: [f32; 2]);
    /// Displays an image as a button. `id` must be stable and unique among
    /// sibling widgets, independently of the texture being displayed.
    fn image_button(&mut self, id: &str, texture: UiTextureId, size: [f32; 2]) -> bool;

    /// Immediate-mode interaction state for the most recently submitted item.
    fn is_item_hovered(&self) -> bool;
    fn is_item_clicked(&self, button: UiPointerButton) -> bool;
    fn is_item_activated(&self) -> bool;
    fn is_item_deactivated_after_edit(&self) -> bool;
    fn is_item_toggled_open(&self) -> bool;
    fn is_any_item_hovered(&self) -> bool;
    fn is_window_hovered(&self) -> bool;
    fn window_content_region_max(&self) -> [f32; 2];
    fn calc_text_size(&self, text: &str) -> [f32; 2];

    /// Pointer and keyboard state used by viewport tools and shortcuts.
    fn is_mouse_clicked(&self, button: UiPointerButton) -> bool;
    fn is_mouse_dragging(&self, button: UiPointerButton) -> bool;
    fn is_mouse_released(&self, button: UiPointerButton) -> bool;
    fn is_key_down(&self, key: UiKey) -> bool;

    /// Emits custom overlay drawing through the backend-provided painter.
    fn paint(&mut self, content: &mut dyn FnMut(&mut dyn UiPainter));

    /// Returns the input snapshot produced by the backend for the current frame.
    fn input(&self) -> UiInput;
}

pub(super) struct ImguiUi<'ui> {
    ui: &'ui imgui::Ui,
    textures: &'ui HashMap<UiTextureId, imgui::TextureId>,
    input: UiInput,
    horizontal: bool,
    has_item: bool,
    codicon_font: imgui::FontId,
}

impl<'ui> ImguiUi<'ui> {
    pub(super) fn new(
        ui: &'ui imgui::Ui,
        textures: &'ui HashMap<UiTextureId, imgui::TextureId>,
        input: UiInput,
        codicon_font: imgui::FontId,
    ) -> Self {
        Self { ui, textures, input, horizontal: false, has_item: false, codicon_font }
    }

    fn nested(&self, content: &mut dyn FnMut(&mut dyn Ui)) {
        let mut nested = Self::new(self.ui, self.textures, self.input, self.codicon_font);
        content(&mut nested);
    }

    fn texture(&self, id: UiTextureId) -> Option<imgui::TextureId> {
        self.textures.get(&id).copied()
    }

    fn before_widget(&mut self) {
        if self.horizontal && self.has_item {
            self.ui.same_line();
        }
        self.has_item = true;
    }
}

impl Ui for ImguiUi<'_> {
    fn window(&mut self, desc: &WindowDesc, content: &mut dyn FnMut(&mut dyn Ui)) {
        let mut window = self.ui.window(&desc.title)
            .resizable(desc.resizable)
            .movable(desc.movable)
            .collapsible(desc.collapsible);
        if let Some(size) = desc.size {
            window = window.size(size, imgui::Condition::FirstUseEver);
        }
        if let Some(position) = desc.position {
            window = window.position(position, imgui::Condition::FirstUseEver);
        }
        window.build(|| self.nested(content));
    }

    fn child(&mut self, desc: &ChildDesc, content: &mut dyn FnMut(&mut dyn Ui)) {
        let mut child = self.ui.child_window(&desc.id);
        if let Some(size) = desc.size {
            child = child.size(size);
        }
        child.build(|| self.nested(content));
    }

    fn horizontal(&mut self, content: &mut dyn FnMut(&mut dyn Ui)) {
        self.ui.group(|| {
            let mut nested = Self::new(self.ui, self.textures, self.input, self.codicon_font);
            nested.horizontal = true;
            content(&mut nested);
        });
    }

    fn group(&mut self, content: &mut dyn FnMut(&mut dyn Ui)) {
        self.ui.group(|| self.nested(content));
    }

    fn main_menu_bar(&mut self, content: &mut dyn FnMut(&mut dyn Ui)) {
        self.ui.main_menu_bar(|| self.nested(content));
    }

    fn menu(&mut self, label: &str, content: &mut dyn FnMut(&mut dyn Ui)) {
        self.ui.menu(label, || self.nested(content));
    }

    fn tab_bar(&mut self, desc: &TabBarDesc, content: &mut dyn FnMut(&mut dyn Ui)) {
        if let Some(_tab_bar) = self.ui.tab_bar(&desc.id) {
            self.nested(content);
        }
    }

    fn tab(&mut self, label: &str, content: &mut dyn FnMut(&mut dyn Ui)) {
        if let Some(_tab) = self.ui.tab_item(label) {
            self.nested(content);
        }
    }

    fn tree_node(&mut self, desc: &TreeNodeDesc, content: &mut dyn FnMut(&mut dyn Ui)) {
        let _id = self.ui.push_id(&desc.id);
        self.ui.tree_node_config(&desc.label)
            .selected(desc.selected)
            .default_open(desc.default_open)
            .leaf(desc.leaf)
            .open_on_arrow(desc.open_on_arrow)
            .open_on_double_click(desc.open_on_double_click)
            .build(|| self.nested(content));
    }

    fn tree_node_row(
        &mut self,
        desc: &TreeNodeDesc,
        content: &mut dyn FnMut(&mut dyn Ui, bool),
    ) -> bool {
        let _id = self.ui.push_id(&desc.id);
        let opened = self.ui.tree_node_config(&desc.label)
            .selected(desc.selected)
            .default_open(desc.default_open)
            .leaf(desc.leaf)
            .open_on_arrow(desc.open_on_arrow)
            .open_on_double_click(desc.open_on_double_click)
            .push();
        let clicked = self.ui.is_item_clicked_with_button(imgui::MouseButton::Left);
        if let Some(_token) = opened {
            let mut nested = Self::new(self.ui, self.textures, self.input, self.codicon_font);
            content(&mut nested, true);
        } else {
            let mut nested = Self::new(self.ui, self.textures, self.input, self.codicon_font);
            content(&mut nested, false);
        }
        clicked
    }

    fn open_popup(&mut self, id: &str) {
        self.ui.open_popup(id);
    }

    fn popup(&mut self, id: &str, content: &mut dyn FnMut(&mut dyn Ui)) {
        self.ui.popup(id, || self.nested(content));
    }

    fn context_menu(&mut self, id: &str, content: &mut dyn FnMut(&mut dyn Ui)) {
        if let Some(_popup) = self.ui.begin_popup_context_with_label(id) {
            self.nested(content);
        }
    }

    fn tooltip(&mut self, content: &mut dyn FnMut(&mut dyn Ui)) {
        self.ui.tooltip(|| self.nested(content));
    }

    fn disabled(&mut self, content: &mut dyn FnMut(&mut dyn Ui)) {
        self.ui.disabled(true, || self.nested(content));
    }

    fn with_id(&mut self, id: &str, content: &mut dyn FnMut(&mut dyn Ui)) {
        let _id = self.ui.push_id(id);
        let mut nested = Self::new(self.ui, self.textures, self.input, self.codicon_font);
        nested.horizontal = self.horizontal;
        nested.has_item = self.has_item;
        content(&mut nested);
        self.has_item = nested.has_item;
    }

    fn with_style_color(
        &mut self,
        slot: UiStyleColor,
        color: UiColor,
        content: &mut dyn FnMut(&mut dyn Ui),
    ) {
        let slot = match slot {
            UiStyleColor::Text => imgui::StyleColor::Text,
            UiStyleColor::Button => imgui::StyleColor::Button,
            UiStyleColor::ButtonHovered => imgui::StyleColor::ButtonHovered,
            UiStyleColor::ButtonActive => imgui::StyleColor::ButtonActive,
        };
        let _color = self.ui.push_style_color(slot, color.0);
        self.nested(content);
    }

    fn text(&mut self, text: &str) {
        self.before_widget();
        self.ui.text(text);
    }

    fn text_disabled(&mut self, text: &str) {
        self.before_widget();
        self.ui.text_disabled(text);
    }

    fn tooltip_text(&mut self, text: &str) {
        self.ui.tooltip_text(text);
    }

    fn separator(&mut self) {
        self.before_widget();
        self.ui.separator();
    }

    fn same_line(&mut self) {
        self.ui.same_line();
    }

    fn same_line_at(&mut self, x: f32) {
        self.ui.same_line_with_pos(x);
    }

    fn button(&mut self, label: &str) -> bool {
        self.before_widget();
        self.ui.button(label)
    }

    fn small_button(&mut self, label: &str) -> bool {
        self.before_widget();
        self.ui.small_button(label)
    }

    fn checkbox(&mut self, label: &str, value: &mut bool) -> bool {
        self.before_widget();
        self.ui.checkbox(label, value)
    }

    fn input_text(&mut self, label: &str, value: &mut String) -> bool {
        self.before_widget();
        self.ui.input_text(label, value).build()
    }

    fn drag_f32(&mut self, label: &str, value: &mut f32, config: DragConfig) -> bool {
        self.before_widget();
        let mut drag = imgui::Drag::<f32, _>::new(label).speed(config.speed);
        if let (Some(min), Some(max)) = (config.min, config.max) {
            drag = drag.range(min, max);
        }
        drag.build(self.ui, value)
    }

    fn drag_vec2(&mut self, label: &str, value: &mut [f32; 2], config: DragConfig) -> bool {
        self.before_widget();
        let mut drag = imgui::Drag::<f32, _>::new(label).speed(config.speed);
        if let (Some(min), Some(max)) = (config.min, config.max) {
            drag = drag.range(min, max);
        }
        drag.build_array(self.ui, value)
    }

    fn drag_vec3(&mut self, label: &str, value: &mut [f32; 3], config: DragConfig) -> bool {
        self.before_widget();
        let mut drag = imgui::Drag::<f32, _>::new(label).speed(config.speed);
        if let (Some(min), Some(max)) = (config.min, config.max) {
            drag = drag.range(min, max);
        }
        drag.build_array(self.ui, value)
    }

    fn slider_f32(&mut self, label: &str, value: &mut f32, config: SliderConfig) -> bool {
        self.before_widget();
        let mut slider = self.ui.slider_config(label, config.min, config.max);
        if config.logarithmic {
            slider = slider.flags(imgui::SliderFlags::LOGARITHMIC);
        }
        slider.build(value)
    }

    fn color_edit3(&mut self, label: &str, value: &mut [f32; 3]) -> bool {
        self.before_widget();
        self.ui.color_edit3(label, value)
    }

    fn color_edit4(&mut self, label: &str, value: &mut [f32; 4]) -> bool {
        self.before_widget();
        self.ui.color_edit4(label, value)
    }

    fn combo(&mut self, label: &str, options: &[&str], selected: &mut usize) -> bool {
        self.before_widget();
        self.ui.combo_simple_string(label, selected, options)
    }

    fn selectable(&mut self, label: &str, selected: &mut bool) -> bool {
        self.before_widget();
        let style = self.ui.clone_style();
        let width = self.ui.calc_text_size(label)[0] + style.frame_padding[0] * 2.0;
        let clicked = self.ui.selectable_config(label)
            .size([width, 0.0])
            .selected(*selected)
            .build();
        if clicked {
            *selected = !*selected;
        }
        clicked
    }

    fn selectable_icon(&mut self, icon: UiIcon, label: &str, selected: &mut bool) -> bool {
        self.before_widget();
        {
            let _font = self.ui.push_font(self.codicon_font);
            self.ui.text(icon_glyph(icon));
        }
        self.ui.same_line();
        let style = self.ui.clone_style();
        let width = self.ui.calc_text_size(label)[0] + style.frame_padding[0] * 2.0;
        let clicked = self.ui.selectable_config(label)
            .size([width, 0.0])
            .selected(*selected)
            .build();
        if clicked {
            *selected = !*selected;
        }
        clicked
    }

    fn icon_button(&mut self, icon: UiIcon, id: &str) -> bool {
        self.before_widget();
        let _font = self.ui.push_font(self.codicon_font);
        self.ui.small_button(format!("{}##{id}", icon_glyph(icon)))
    }

    fn menu_item(&mut self, desc: &MenuItemDesc) -> bool {
        self.before_widget();
        self.ui.menu_item_config(&desc.label)
            .enabled(desc.enabled)
            .selected(desc.selected)
            .build()
    }

    fn collapsing_header(&mut self, label: &str, default_open: bool) -> bool {
        self.before_widget();
        let flags = if default_open {
            imgui::TreeNodeFlags::DEFAULT_OPEN
        } else {
            imgui::TreeNodeFlags::empty()
        };
        self.ui.collapsing_header(label, flags)
    }

    fn image(&mut self, texture: UiTextureId, size: [f32; 2]) {
        self.before_widget();
        if let Some(texture) = self.texture(texture) {
            imgui::Image::new(texture, size).build(self.ui);
        }
    }

    fn image_button(&mut self, id: &str, texture: UiTextureId, size: [f32; 2]) -> bool {
        self.before_widget();
        let Some(texture) = self.texture(texture) else {
            return false;
        };
        self.ui.image_button_config(id, texture, size).build()
    }

    fn is_item_hovered(&self) -> bool {
        self.ui.is_item_hovered()
    }

    fn is_item_clicked(&self, button: UiPointerButton) -> bool {
        mouse_button(button).is_some_and(|button| self.ui.is_item_clicked_with_button(button))
    }

    fn is_item_activated(&self) -> bool {
        self.ui.is_item_activated()
    }

    fn is_item_deactivated_after_edit(&self) -> bool {
        self.ui.is_item_deactivated_after_edit()
    }

    fn is_item_toggled_open(&self) -> bool {
        self.ui.is_item_toggled_open()
    }

    fn is_any_item_hovered(&self) -> bool {
        self.ui.is_any_item_hovered()
    }

    fn is_window_hovered(&self) -> bool {
        self.ui.is_window_hovered()
    }

    fn window_content_region_max(&self) -> [f32; 2] {
        self.ui.window_content_region_max()
    }

    fn calc_text_size(&self, text: &str) -> [f32; 2] {
        self.ui.calc_text_size(text)
    }

    fn is_mouse_clicked(&self, button: UiPointerButton) -> bool {
        mouse_button(button).is_some_and(|button| self.ui.is_mouse_clicked(button))
    }

    fn is_mouse_dragging(&self, button: UiPointerButton) -> bool {
        mouse_button(button).is_some_and(|button| self.ui.is_mouse_dragging(button))
    }

    fn is_mouse_released(&self, button: UiPointerButton) -> bool {
        mouse_button(button).is_some_and(|button| self.ui.is_mouse_released(button))
    }

    fn is_key_down(&self, key: UiKey) -> bool {
        key_code(key).is_some_and(|key| self.ui.is_key_down(key))
    }

    fn paint(&mut self, content: &mut dyn FnMut(&mut dyn UiPainter)) {
        let draw_list = self.ui.get_foreground_draw_list();
        let mut painter = ImguiPainter { draw_list };
        content(&mut painter);
    }

    fn input(&self) -> UiInput {
        UiInput {
            pointer_captured: self.ui.io().want_capture_mouse,
            keyboard_captured: self.ui.io().want_capture_keyboard,
            ..self.input
        }
    }
}

fn icon_glyph(icon: UiIcon) -> &'static str {
    match icon {
        UiIcon::MeshRoot => "\u{EBD3}",
        UiIcon::Mesh => "\u{EBD2}",
        UiIcon::SelectedMesh => "\u{EBD4}",
        UiIcon::Light => "\u{EA61}",
        UiIcon::Folder => "\u{EAF7}",
        UiIcon::Add => "\u{EA60}",
        UiIcon::Clear => "\u{EAC0}",
        UiIcon::Visibility => "\u{EA70}",
        UiIcon::Delete => "\u{EA81}",
        UiIcon::Properties => "\u{EAF8}",
    }
}

struct ImguiPainter<'ui> {
    draw_list: imgui::DrawListMut<'ui>,
}

impl UiPainter for ImguiPainter<'_> {
    fn line(&mut self, from: [f32; 2], to: [f32; 2], color: UiColor, thickness: f32) {
        self.draw_list.add_line(from, to, color32(color))
            .thickness(thickness)
            .build();
    }

    fn rect(&mut self, rect: UiRect, color: UiColor, thickness: f32) {
        self.draw_list.add_rect(rect.min, rect.max, color32(color))
            .thickness(thickness)
            .build();
    }

    fn filled_rect(&mut self, rect: UiRect, color: UiColor) {
        self.draw_list.add_rect(rect.min, rect.max, color32(color))
            .filled(true)
            .build();
    }

    fn circle(&mut self, center: [f32; 2], radius: f32, color: UiColor, thickness: f32) {
        self.draw_list.add_circle(center, radius, color32(color))
            .thickness(thickness)
            .build();
    }

    fn text(&mut self, position: [f32; 2], text: &str, color: UiColor) {
        self.draw_list.add_text(position, color32(color), text);
    }
}

fn color32(color: UiColor) -> imgui::ImColor32 {
    let [r, g, b, a] = color.0;
    imgui::ImColor32::from_rgba(
        (r.clamp(0.0, 1.0) * 255.0) as u8,
        (g.clamp(0.0, 1.0) * 255.0) as u8,
        (b.clamp(0.0, 1.0) * 255.0) as u8,
        (a.clamp(0.0, 1.0) * 255.0) as u8,
    )
}

fn mouse_button(button: UiPointerButton) -> Option<imgui::MouseButton> {
    match button {
        UiPointerButton::Primary => Some(imgui::MouseButton::Left),
        UiPointerButton::Secondary => Some(imgui::MouseButton::Right),
        UiPointerButton::Middle => Some(imgui::MouseButton::Middle),
        UiPointerButton::Other(_) => None,
    }
}

fn key_code(key: UiKey) -> Option<imgui::Key> {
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


/// Interprets semantic IR nodes using the existing toolkit adapter.
///
/// All immediate-mode details stay inside this backend. The editor only sees
/// semantic actions and value changes returned by the IR contract.
pub(super) fn render_ir(
    ui: &mut dyn Ui,
    tree: &orbis_ui::UiTree,
    region_selection_start: &mut Option<[f32; 2]>,
) -> Vec<orbis_ui::UiInteraction> {
    let mut interactions = Vec::new();
    render_ir_nodes(ui, &tree.roots, &mut interactions, region_selection_start);
    interactions
}

fn render_ir_nodes(
    ui: &mut dyn Ui,
    nodes: &[orbis_ui::UiNode],
    interactions: &mut Vec<orbis_ui::UiInteraction>,
    region_selection_start: &mut Option<[f32; 2]>,
) {
    for node in nodes {
        ui.with_id(node.id.as_str(), &mut |ui| {
            match &node.kind {
                orbis_ui::UiNodeKind::Panel { title, size } => {
                    let mut desc = WindowDesc::new(title.clone());
                    desc.size = *size;
                    ui.window(&desc, &mut |ui| {
                        render_ir_nodes(ui, &node.children, interactions, region_selection_start);
                    });
                }
                orbis_ui::UiNodeKind::Row => {
                    ui.horizontal(&mut |ui| {
                        render_ir_nodes(ui, &node.children, interactions, region_selection_start);
                    });
                }
                orbis_ui::UiNodeKind::MenuBar => {
                    ui.main_menu_bar(&mut |ui| {
                        render_ir_nodes(ui, &node.children, interactions, region_selection_start);
                    });
                }
                orbis_ui::UiNodeKind::Menu { label } => {
                    ui.menu(label, &mut |ui| {
                        render_ir_nodes(ui, &node.children, interactions, region_selection_start);
                    });
                }
                orbis_ui::UiNodeKind::Toolbar { alignment } => {
                    if *alignment == orbis_ui::UiAlignment::End {
                        let width = node.children.iter().map(estimated_ir_width).sum::<f32>();
                        let spacing = node.children.len().saturating_sub(1) as f32 * 4.0;
                        ui.same_line_at((ui.window_content_region_max()[0] - width - spacing).max(0.0));
                    }
                    ui.horizontal(&mut |ui| {
                        render_ir_nodes(ui, &node.children, interactions, region_selection_start);
                    });
                }
                orbis_ui::UiNodeKind::Column => {
                    ui.group(&mut |ui| {
                        render_ir_nodes(ui, &node.children, interactions, region_selection_start);
                    });
                }
                orbis_ui::UiNodeKind::Separator => ui.separator(),
                orbis_ui::UiNodeKind::Label { text } => ui.text(text),
                orbis_ui::UiNodeKind::Button {
                    label,
                    action,
                    tooltip,
                    enabled,
                } => {
                    let clicked = if *enabled {
                        ui.button(label)
                    } else {
                        ui.disabled(&mut |ui| { let _ = ui.button(label); });
                        false
                    };
                    if clicked {
                        interactions.push(orbis_ui::UiInteraction::Action {
                            widget: node.id.clone(),
                            action: action.clone(),
                        });
                    }
                    emit_ir_hover(ui, node, tooltip.as_deref(), interactions);
                }
                orbis_ui::UiNodeKind::IconButton {
                    icon,
                    action,
                    tooltip,
                    enabled,
                } => {
                    let clicked = if *enabled {
                        ui.icon_button(*icon, node.id.as_str())
                    } else {
                        ui.disabled(&mut |ui| { let _ = ui.icon_button(*icon, node.id.as_str()); });
                        false
                    };
                    if clicked {
                        interactions.push(orbis_ui::UiInteraction::Action {
                            widget: node.id.clone(),
                            action: action.clone(),
                        });
                    }
                    emit_ir_hover(ui, node, tooltip.as_deref(), interactions);
                }
                orbis_ui::UiNodeKind::Selectable { label, icon, selected, action, tooltip } => {
                    let mut value = *selected;
                    let clicked = if let Some(icon) = icon {
                        ui.selectable_icon(*icon, label, &mut value)
                    } else {
                        ui.selectable(label, &mut value)
                    };
                    if clicked {
                        interactions.push(orbis_ui::UiInteraction::Selection {
                            widget: node.id.clone(),
                            action: action.clone(),
                            additive: ui.input().modifiers.control,
                        });
                        interactions.push(orbis_ui::UiInteraction::ValueChanged {
                            widget: node.id.clone(),
                            value: orbis_ui::UiValue::Bool(value),
                        });
                    }
                    emit_ir_hover(ui, node, tooltip.as_deref(), interactions);
                }
                orbis_ui::UiNodeKind::MenuItem { label, action, enabled } => {
                    let mut desc = MenuItemDesc::new(label.clone());
                    desc.enabled = *enabled;
                    if ui.menu_item(&desc) {
                        interactions.push(orbis_ui::UiInteraction::Action {
                            widget: node.id.clone(),
                            action: action.clone(),
                        });
                    }
                }
                orbis_ui::UiNodeKind::ContextMenu => {
                    ui.context_menu(node.id.as_str(), &mut |ui| {
                        render_ir_nodes(ui, &node.children, interactions, region_selection_start);
                    });
                }
                orbis_ui::UiNodeKind::RegionSelection { action } => {
                    let input = ui.input();
                    if !input.pointer_captured {
                        if region_selection_start.is_none()
                            && input.modifiers.control
                            && ui.is_mouse_clicked(orbis_ui::UiPointerButton::Primary)
                        {
                            *region_selection_start = input.pointer_position;
                        }
                        if let (Some(start), Some(current)) = (*region_selection_start, input.pointer_position) {
                            if ui.is_mouse_dragging(orbis_ui::UiPointerButton::Primary)
                                && input.modifiers.control
                            {
                                ui.paint(&mut |painter| {
                                    painter.rect(
                                        UiRect { min: start, max: current },
                                        UiColor([1.0, 0.0, 0.0, 1.0]),
                                        1.0,
                                    );
                                });
                            }
                            if ui.is_mouse_released(orbis_ui::UiPointerButton::Primary) {
                                let scale = input.scale_factor;
                                let start = [start[0] * scale, start[1] * scale];
                                let current = [current[0] * scale, current[1] * scale];
                                interactions.push(orbis_ui::UiInteraction::RegionSelected {
                                    widget: node.id.clone(),
                                    action: action.clone(),
                                    origin: [start[0].min(current[0]) as u32, start[1].min(current[1]) as u32],
                                    size: [(start[0] - current[0]).abs() as u32, (start[1] - current[1]).abs() as u32],
                                });
                                *region_selection_start = None;
                            }
                        }
                    }
                }
                orbis_ui::UiNodeKind::BackgroundAction { action } => {
                    if ui.is_window_hovered()
                        && !ui.is_any_item_hovered()
                        && ui.is_mouse_clicked(orbis_ui::UiPointerButton::Primary)
                    {
                        interactions.push(orbis_ui::UiInteraction::Action {
                            widget: node.id.clone(),
                            action: action.clone(),
                        });
                    }
                }
                orbis_ui::UiNodeKind::Checkbox {
                    label,
                    checked,
                    action,
                    enabled,
                } => {
                    let mut value = *checked;
                    let changed = if *enabled {
                        ui.checkbox(label, &mut value)
                    } else {
                        ui.disabled(&mut |ui| { let _ = ui.checkbox(label, &mut value); });
                        false
                    };
                    if changed {
                        interactions.push(orbis_ui::UiInteraction::ValueChanged {
                            widget: node.id.clone(),
                            value: orbis_ui::UiValue::Bool(value),
                        });
                        interactions.push(orbis_ui::UiInteraction::Action {
                            widget: node.id.clone(),
                            action: action.clone(),
                        });
                    }
                    emit_ir_hover(ui, node, None, interactions);
                }
                orbis_ui::UiNodeKind::InputText { label, value } => {
                    let mut edited = value.clone();
                    if ui.input_text(label, &mut edited) {
                        interactions.push(orbis_ui::UiInteraction::ValueChanged {
                            widget: node.id.clone(),
                            value: orbis_ui::UiValue::Text(edited),
                        });
                    }
                    emit_ir_edit_state(ui, node, interactions);
                }
                orbis_ui::UiNodeKind::DragF32 { label, value, speed, min, max } => {
                    let mut edited = *value;
                    if ui.drag_f32(label, &mut edited, DragConfig { speed: *speed, min: *min, max: *max }) {
                        interactions.push(orbis_ui::UiInteraction::ValueChanged {
                            widget: node.id.clone(),
                            value: orbis_ui::UiValue::F32(edited),
                        });
                    }
                    emit_ir_edit_state(ui, node, interactions);
                }
                orbis_ui::UiNodeKind::DragVec2 { label, value, speed, min, max } => {
                    let mut edited = *value;
                    if ui.drag_vec2(label, &mut edited, DragConfig { speed: *speed, min: *min, max: *max }) {
                        interactions.push(orbis_ui::UiInteraction::ValueChanged {
                            widget: node.id.clone(),
                            value: orbis_ui::UiValue::Vec2(edited),
                        });
                    }
                    emit_ir_edit_state(ui, node, interactions);
                }
                orbis_ui::UiNodeKind::DragVec3 { label, value, speed, min, max } => {
                    let mut edited = *value;
                    if ui.drag_vec3(label, &mut edited, DragConfig { speed: *speed, min: *min, max: *max }) {
                        interactions.push(orbis_ui::UiInteraction::ValueChanged {
                            widget: node.id.clone(),
                            value: orbis_ui::UiValue::Vec3(edited),
                        });
                    }
                    emit_ir_edit_state(ui, node, interactions);
                }
                orbis_ui::UiNodeKind::SliderF32 { label, value, min, max, logarithmic } => {
                    let mut edited = *value;
                    if ui.slider_f32(label, &mut edited, SliderConfig {
                        min: *min, max: *max, logarithmic: *logarithmic,
                    }) {
                        interactions.push(orbis_ui::UiInteraction::ValueChanged {
                            widget: node.id.clone(),
                            value: orbis_ui::UiValue::F32(edited),
                        });
                    }
                    emit_ir_edit_state(ui, node, interactions);
                }
                orbis_ui::UiNodeKind::ColorEdit3 { label, value } => {
                    let mut edited = *value;
                    if ui.color_edit3(label, &mut edited) {
                        interactions.push(orbis_ui::UiInteraction::ValueChanged {
                            widget: node.id.clone(),
                            value: orbis_ui::UiValue::Vec3(edited),
                        });
                    }
                    emit_ir_edit_state(ui, node, interactions);
                }
                orbis_ui::UiNodeKind::ColorEdit4 { label, value } => {
                    let mut edited = *value;
                    if ui.color_edit4(label, &mut edited) {
                        interactions.push(orbis_ui::UiInteraction::ValueChanged {
                            widget: node.id.clone(),
                            value: orbis_ui::UiValue::Vec4(edited),
                        });
                    }
                    emit_ir_edit_state(ui, node, interactions);
                }
                orbis_ui::UiNodeKind::Combo { label, options, selected } => {
                    let labels: Vec<&str> = options.iter().map(String::as_str).collect();
                    let mut edited = *selected;
                    if ui.combo(label, &labels, &mut edited) {
                        interactions.push(orbis_ui::UiInteraction::ValueChanged {
                            widget: node.id.clone(),
                            value: orbis_ui::UiValue::Index(edited),
                        });
                    }
                    emit_ir_edit_state(ui, node, interactions);
                }
                orbis_ui::UiNodeKind::TreeNode {
                    label,
                    icon,
                    selected,
                    expanded,
                    action,
                    row_actions,
                    context_menu,
                } => {
                    let desc = TreeNodeDesc {
                        id: node.id.as_str().to_owned(),
                        label: format!("##{}", node.id.as_str()),
                        selected: *selected,
                        default_open: *expanded,
                        leaf: node.children.is_empty(),
                        open_on_arrow: true,
                        open_on_double_click: true,
                    };
                    let mut was_open = *expanded;
                    ui.tree_node_row(&desc, &mut |ui, opened| {
                        ui.same_line();
                        let mut selected_value = *selected;
                        let clicked = if let Some(icon) = icon {
                            ui.selectable_icon(*icon, label, &mut selected_value)
                        } else {
                            ui.selectable(label, &mut selected_value)
                        };
                        if clicked {
                            if let Some(action) = action {
                                interactions.push(orbis_ui::UiInteraction::Selection {
                                    widget: node.id.clone(),
                                    action: action.clone(),
                                    additive: ui.input().modifiers.control,
                                });
                            }
                            interactions.push(orbis_ui::UiInteraction::ValueChanged {
                                widget: node.id.clone(),
                                value: orbis_ui::UiValue::Bool(selected_value),
                            });
                        }
                        emit_ir_hover(ui, node, None, interactions);
                        for menu in context_menu {
                            render_ir_nodes(ui, std::slice::from_ref(menu), interactions, region_selection_start);
                        }
                        if !row_actions.is_empty() {
                            let width = row_actions.iter().map(estimated_ir_width).sum::<f32>()
                                + row_actions.len().saturating_sub(1) as f32 * 4.0;
                            ui.same_line_at((ui.window_content_region_max()[0] - width).max(0.0));
                            render_ir_nodes(ui, row_actions, interactions, region_selection_start);
                        }
                        was_open = opened;
                        if opened {
                            render_ir_nodes(ui, &node.children, interactions, region_selection_start);
                        }
                    });
                    if was_open != *expanded {
                        interactions.push(orbis_ui::UiInteraction::TreeExpanded {
                            widget: node.id.clone(),
                            expanded: was_open,
                        });
                    }
                }
                orbis_ui::UiNodeKind::Image { texture, size } => {
                    ui.image(*texture, *size);
                    emit_ir_hover(ui, node, None, interactions);
                }
            }
        });
    }
}


fn emit_ir_edit_state(
    ui: &dyn Ui,
    node: &orbis_ui::UiNode,
    interactions: &mut Vec<orbis_ui::UiInteraction>,
) {
    if ui.is_item_activated() {
        interactions.push(orbis_ui::UiInteraction::EditStarted {
            widget: node.id.clone(),
        });
    }
    if ui.is_item_deactivated_after_edit() {
        interactions.push(orbis_ui::UiInteraction::EditFinished {
            widget: node.id.clone(),
        });
    }
}

fn estimated_ir_width(node: &orbis_ui::UiNode) -> f32 {
    match &node.kind {
        orbis_ui::UiNodeKind::IconButton { .. } => 22.0,
        orbis_ui::UiNodeKind::Button { label, .. } => label.len() as f32 * 7.0 + 16.0,
        orbis_ui::UiNodeKind::Toolbar { .. } | orbis_ui::UiNodeKind::Row => {
            node.children.iter().map(estimated_ir_width).sum::<f32>()
                + node.children.len().saturating_sub(1) as f32 * 4.0
        }
        _ => 24.0,
    }
}

fn emit_ir_hover(
    ui: &mut dyn Ui,
    node: &orbis_ui::UiNode,
    tooltip: Option<&str>,
    interactions: &mut Vec<orbis_ui::UiInteraction>,
) {
    if ui.is_item_hovered() {
        interactions.push(orbis_ui::UiInteraction::Hovered {
            widget: node.id.clone(),
        });
        if let Some(tooltip) = tooltip {
            ui.tooltip_text(tooltip);
        }
    }
}
