use crate::{
    ChildDesc, DragConfig, MenuItemDesc, SliderConfig, TabBarDesc, TreeNodeDesc,
    UiPainter, UiPointerButton, UiKey, UiStyleColor, UiColor, UiIcon, UiTextureId, WindowDesc, UiInput,
};

/// Toolkit-independent operations used to compose ORBIS application UI.
///
/// Container methods accept closures rather than exposing begin/end pairs.
/// This allows immediate-mode and closure-based toolkits to implement the
/// same contract without leaking their native UI types.
pub trait Ui {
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
        row: &mut dyn FnMut(&mut dyn Ui),
        children: &mut dyn FnMut(&mut dyn Ui),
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
