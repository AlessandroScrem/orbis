use super::menu_bar::MenuBarUi;
use super::ui_commands::UiCommands;
use super::ui_layer::Layer;
use orbis_app::editor::EditorCommandClient;

/// Application-owned UI composition expressed only through the toolkit-neutral UI contract.
///
/// This is the migration boundary for editor panels: new layers are added here
/// and progressively moved away from the legacy ImGui-specific stack.
pub struct EditorUiComposition {
    menu_bar: MenuBarUi,
}

impl EditorUiComposition {
    pub fn new() -> Self {
        Self {
            menu_bar: MenuBarUi::default(),
        }
    }

    pub(crate) fn update(&mut self, commands: &UiCommands) {
        self.menu_bar.update(commands);
    }

    /// Builds the migrated editor UI using the backend-independent contract.
    pub fn build(&mut self, ui: &mut dyn orbis_ui::Ui, commands: &EditorCommandClient) {
        let mut context = AbstractUiContext { commands };
        self.menu_bar.build_abstract(ui, &mut context);
    }
}

impl Default for EditorUiComposition {
    fn default() -> Self {
        Self::new()
    }
}

/// Data and commands exposed to application UI layers without renderer/toolkit types.
pub struct AbstractUiContext<'a> {
    pub commands: &'a EditorCommandClient,
}
