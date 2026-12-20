use super::entity_list::EntityListUi;
use super::menu_bar::MenuBarUi;
use super::main_wnd::ViewportUi;
use super::properties::PropertyUi;
use super::settings::SettingsUi;
use super::ui_commands::UiCommands;
use orbis_app::editor::{EditorCommandClient, MaterialId};
use std::collections::HashMap;
use orbis_ui::{UiInteraction, UiTextureId, UiTree};

#[derive(Clone, Debug, Default)]
pub struct EditorUiSnapshot {
    pub textures: HashMap<u32, UiTextureId>,
    pub shadow_map: Option<UiTextureId>,
    pub material_preview: Option<UiTextureId>,
}

/// Application-owned UI composition expressed only through the toolkit-neutral UI contract.
///
/// Panels are composed here using only the toolkit-neutral UI contract.
pub struct EditorUiComposition {
    viewport: ViewportUi,
    menu_bar: MenuBarUi,
    entity_list: EntityListUi,
    properties: PropertyUi,
    settings: SettingsUi,
}

impl EditorUiComposition {
    pub fn new(adapter_string: String) -> Self {
        Self {
            viewport: ViewportUi::default(),
            menu_bar: MenuBarUi::default(),
            entity_list: EntityListUi::default(),
            properties: PropertyUi::default(),
            settings: SettingsUi::new(adapter_string),
        }
    }

    pub(crate) fn update(&mut self, commands: &UiCommands) {
        self.menu_bar.update(commands);
        self.entity_list.update(commands);
        self.properties.update(commands);
        self.settings.update(commands);
    }

    /// Builds the migrated editor UI using the backend-independent contract.
    pub fn build(
        &mut self,
        _ui: &mut dyn orbis_ui::Ui,
        _commands: &EditorCommandClient,
        snapshot: &EditorUiSnapshot,
        textures: &[orbis_app::editor::TextureData],
    ) -> (Option<MaterialId>, UiTree) {
        let mut menu_tree = self.menu_bar.build_ir();
        let mut settings_tree = self.settings.build_ir(snapshot);
        let (material_preview, properties_tree) = self.properties.build_ir(
            snapshot.shadow_map,
            snapshot.material_preview,
            textures,
        );
        let mut tree = UiTree::default();
        tree.roots.extend(menu_tree.roots.drain(..));
        tree.roots.extend(properties_tree.roots);
        tree.roots.push(self.viewport.build_ir());
        tree.roots.extend(settings_tree.roots.drain(..));
        tree.roots.extend(self.entity_list.build_ir().roots);
        (material_preview, tree)
    }

    pub(crate) fn handle_interactions(
        &mut self,
        interactions: &[UiInteraction],
        commands: &EditorCommandClient,
    ) {
        self.viewport.handle_interactions(interactions, commands);
        self.menu_bar.handle_interactions(interactions, commands);
        self.properties.handle_interactions(interactions, commands);
        self.settings.handle_interactions(interactions, commands);
        self.entity_list.handle_interactions(interactions, commands);
    }
}

impl Default for EditorUiComposition {
    fn default() -> Self {
        Self::new(String::new())
    }
}
