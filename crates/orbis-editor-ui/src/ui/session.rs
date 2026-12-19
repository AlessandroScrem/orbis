use orbis_app::editor::{
    EditorConnection, EditorResourceStatsData, EditorStatisticsData, MaterialId, ResourceStatsData,
};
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
    ) -> Option<MaterialId> {
        self.commands.process();
        self.composition.update(&self.commands);
        self.composition.build(
            ui,
            self.commands.command_client(),
            snapshot,
            self.commands.textures(),
        )
    }
}

/// Converts renderer-independent resource counters into editor-owned data.
pub fn resource_stats(
    count: usize,
    estimated_bytes: usize,
) -> ResourceStatsData {
    ResourceStatsData { count, estimated_bytes }
}
