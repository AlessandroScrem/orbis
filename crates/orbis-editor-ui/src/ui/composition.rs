use super::entity_list::EntityListUi;
use super::menu_bar::MenuBarUi;
use super::main_wnd::ViewportUi;
use super::properties::PropertyUi;
use super::settings::SettingsUi;
use super::ui_commands::UiCommands;
use super::ui_layer::Layer;
use orbis_app::editor::EditorCommandClient;

/// Application-owned UI composition expressed only through the toolkit-neutral UI contract.
///
/// This is the migration boundary for editor panels: new layers are added here
/// and progressively moved away from the legacy ImGui-specific stack.
pub struct EditorUiComposition {
    viewport: ViewportUi,
    menu_bar: MenuBarUi,
    entity_list: EntityListUi,
    properties: PropertyUi,
    settings: SettingsUi,
}

impl EditorUiComposition {
    pub fn new() -> Self {
        Self {
            viewport: ViewportUi::default(),
            menu_bar: MenuBarUi::default(),
            entity_list: EntityListUi::default(),
            properties: PropertyUi::default(),
            settings: SettingsUi::default(),
        }
    }

    pub(crate) fn update(&mut self, commands: &UiCommands) {
        self.viewport.update(commands);
        self.menu_bar.update(commands);
        self.entity_list.update(commands);
        self.properties.update(commands);
        self.settings.update(commands);
    }

    /// Builds the migrated editor UI using the backend-independent contract.
    pub fn build(
        &mut self,
        ui: &mut dyn orbis_ui::Ui,
        commands: &EditorCommandClient,
        snapshot: &orbis_engine::EngineUiSnapshot,
        textures: &[orbis_app::editor::TextureData],
    ) -> Option<orbis_engine::MaterialId> {
        let mut context = AbstractUiContext { commands };
        self.viewport.build_abstract(ui, commands);
        self.menu_bar.build_abstract(ui, &mut context);
        self.entity_list.build_abstract(ui, &mut context);
        let material_preview = self.properties.build_abstract(ui, commands, snapshot, textures);
        self.settings.build_abstract(ui, commands, snapshot);
        material_preview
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
