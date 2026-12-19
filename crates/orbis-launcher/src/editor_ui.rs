use orbis_app::editor::{
    EditorConnection, EditorResourceStatsData, EditorStatisticsData, ResourceStatsData,
};
use orbis_editor_ui::{EditorUiComposition, EditorUiSnapshot};
use orbis_editor_ui::ui_commands::UiCommands;
use orbis_platform::{PlatformUi, PlatformUiFactory};

/// Creates the editor frontend and adapts Engine frame data at the application boundary.
pub struct EditorUiFactory {
    connection: Option<EditorConnection>,
}

impl EditorUiFactory {
    pub fn new(connection: EditorConnection) -> Self {
        Self { connection: Some(connection) }
    }
}

struct EditorUiFrontend {
    commands: UiCommands,
    composition: EditorUiComposition,
}

impl EditorUiFrontend {
    fn new(connection: EditorConnection, adapter_string: String) -> Self {
        Self {
            commands: UiCommands::new(connection),
            composition: EditorUiComposition::new(adapter_string),
        }
    }
}

impl PlatformUiFactory for EditorUiFactory {
    fn create(&mut self, adapter_string: String) -> Box<dyn PlatformUi> {
        let connection = self.connection.take()
            .expect("editor UI factory can only create one frontend");
        Box::new(EditorUiFrontend::new(connection, adapter_string))
    }
}

impl PlatformUi for EditorUiFrontend {
    fn build(
        &mut self,
        ui: &mut dyn orbis_engine::Ui,
        snapshot: &orbis_engine::EngineUiSnapshot,
    ) -> Option<u32> {
        let frame = &snapshot.frame;
        let resources = &snapshot.resources;
        let to_editor = |value: &orbis_engine::engine::statistics::ResourceUsage| {
            ResourceStatsData {
                count: value.count,
                estimated_bytes: value.estimated_bytes,
            }
        };
        self.commands.update_statistics(
            EditorStatisticsData {
                fps: frame.fps,
                frametime: frame.frame_time,
                opaque_draw_calls: frame.opaque_draw_calls,
                opaque_instances: frame.opaque_instances,
                transmission_draw_calls: frame.transmission_draw_calls,
                transmission_instances: frame.transmission_instances,
            },
            EditorResourceStatsData {
                textures: to_editor(&resources.textures),
                materials: to_editor(&resources.materials),
                meshes: to_editor(&resources.meshes),
                ibl: to_editor(&resources.ibl),
                gpu_textures: to_editor(&resources.gpu_textures),
                gpu_materials: to_editor(&resources.gpu_materials),
                gpu_meshes: to_editor(&resources.gpu_meshes),
                gpu_shadows: to_editor(&resources.gpu_shadows),
                gpu_ibl: to_editor(&resources.gpu_ibl),
            },
        );
        let editor_snapshot = EditorUiSnapshot {
            textures: snapshot.textures.clone(),
            shadow_map: snapshot.shadow_map,
            material_preview: snapshot.material_preview,
        };
        self.commands.process();
        self.composition.update(&self.commands);
        self.composition
            .build(
                ui,
                self.commands.command_client(),
                &editor_snapshot,
                self.commands.textures(),
            )
            .map(|material| material.raw())
    }
}
