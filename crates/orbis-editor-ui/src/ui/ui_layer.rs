use super::ui_commands::UiCommands;
use super::EditorUiComposition;
use orbis_app::editor::EditorConnection;
use orbis_platform::{PlatformUi, PlatformUiFactory};
use std::sync::Arc;
use winit::window::Window;

/// Creates the application-owned UI composition for the platform event loop.
pub struct EditorUiFactory {
    connection: Option<EditorConnection>,
}

impl EditorUiFactory {
    pub fn new(connection: EditorConnection) -> Self {
        Self {
            connection: Some(connection),
        }
    }
}

struct EditorUiFrontend {
    commands: UiCommands,
    composition: EditorUiComposition,
}

impl EditorUiFrontend {
    fn new(connection: EditorConnection) -> Self {
        Self {
            commands: UiCommands::new(connection),
            composition: EditorUiComposition::new(),
        }
    }
}

impl PlatformUiFactory for EditorUiFactory {
    fn create(
        &mut self,
        _window: Arc<Window>,
        _adapter_string: String,
    ) -> Box<dyn PlatformUi> {
        let connection = self
            .connection
            .take()
            .expect("editor UI factory can only create one frontend");
        Box::new(EditorUiFrontend::new(connection))
    }
}

impl PlatformUi for EditorUiFrontend {
    fn build(
        &mut self,
        ui: &mut dyn orbis_engine::Ui,
        snapshot: &orbis_engine::EngineUiSnapshot,
    ) -> Option<orbis_engine::MaterialId> {
        self.commands
            .update_statistics(snapshot.frame.clone(), snapshot.resources.clone());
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
