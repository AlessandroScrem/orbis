mod entity_list;
mod main_wnd;
mod menu_bar;
mod properties;
mod properties_material;
mod properties_transform;
mod settings;
mod texture_key;
mod tools;
mod traits;
mod ui_commands;
mod ui_layer;

pub(crate) use texture_key::UiTextureKey;
pub use traits::UiTextures;
pub use ui_layer::EditorUiFactory;
pub trait UiFrontend {
    fn want_capture_mouse(&self) -> bool;
    fn handle_event(&mut self, window: &winit::window::Window, event: &winit::event::Event<()>);
    fn build(&mut self, window: &winit::window::Window, textures: &UiTextures) -> Option<crate::assets::MaterialId>;
    fn draw_data(&mut self) -> &imgui::DrawData;
}
pub trait UiFrontendFactory {
    fn create(&mut self, window: &winit::window::Window, context: imgui::Context, adapter_string: String) -> Box<dyn UiFrontend>;
}
pub(crate) use ui_layer::{UiContext, UiLayer};

use entity_list::EntityListUi;
use main_wnd::ViewportUi;
use menu_bar::MenuBarUi;
use properties::PropertyUi;
use settings::SettingsUi;
