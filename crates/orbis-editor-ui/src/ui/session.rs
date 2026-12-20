use orbis_app::editor::{EditorConnection, EditorResourceStatsData, EditorStatisticsData};
use orbis_ui::{UiInteraction, UiTree};
use orbis_ui::Ui;

use super::ui_commands::UiCommands;
use super::{EditorUiComposition, EditorUiSnapshot};

/// Stateful editor UI session, independent from the windowing and rendering adapters.
pub struct EditorUiSession {
    commands: UiCommands,
    composition: EditorUiComposition,
}

impl EditorUiSession {
    pub fn new(connection: EditorConnection, adapter_string: String) -> Self {
        Self {
            commands: UiCommands::new(connection),
            composition: EditorUiComposition::new(adapter_string),
        }
    }

    pub fn update_statistics(
        &mut self,
        frame: EditorStatisticsData,
        resources: EditorResourceStatsData,
    ) {
        self.commands.update_statistics(frame, resources);
    }

    pub fn build(
        &mut self,
        ui: &mut dyn Ui,
        snapshot: &EditorUiSnapshot,
    ) -> (Option<u32>, UiTree) {
        self.commands.process();
        self.composition.update(&self.commands);
        let (material_preview, tree) = self.composition.build(
            ui,
            self.commands.command_client(),
            snapshot,
            self.commands.textures(),
        );
        (material_preview.map(|material| material.raw()), tree)
    }

    pub fn handle_interactions(&mut self, interactions: &[UiInteraction]) {
        self.composition.handle_interactions(
            interactions,
            self.commands.command_client(),
        );
    }
}
