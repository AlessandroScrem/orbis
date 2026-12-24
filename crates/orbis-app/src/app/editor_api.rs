use crate::app::App;
use crate::ecs::entity_id::EntityRawU64;
use crate::editor::{EditorCommand, EditorEvent, EntityId, Query, QueryResult};
use orbis_engine::engine::application::EngineRequestSink;

impl App {
    pub(crate) fn editor_query(&self, query: &Query) -> QueryResult {
        match query {
            Query::Hierarchy => QueryResult::Hierarchy(self.hierarchy_data()),
            Query::Entity { entity } => QueryResult::Entity(self.entity_data(*entity)),
            Query::Children { parent } => QueryResult::Children(self.children_data(*parent)),
            Query::Inspector { entity } => QueryResult::Inspector(self.inspector_data(*entity)),
            Query::Selection => QueryResult::Selection(self.editor_selection_ids()),
            Query::Settings => QueryResult::Settings(self.editor_settings()),
            Query::SceneSettings => QueryResult::SceneSettings(self.scene_settings()),
            Query::Ibls => QueryResult::Ibls(self.ibl_data()),
            Query::Textures => QueryResult::Textures(self.texture_data()),
        }
    }

    pub(crate) fn execute_editor_command(
        &mut self,
        command: EditorCommand,
        requests: &mut dyn EngineRequestSink,
    ) -> Option<EditorEvent> {
        match command {
            EditorCommand::Exit => {
                requests.request_close();
                None
            }
            command => {
                let settings_changed = command.settings_changed();
                if settings_changed {
                    self.dispatch_editor_command(command, requests);
                    Some(EditorEvent::SettingsChanged)
                } else {
                    self.dispatch_editor_command(command, requests)
                }
            }
        }
    }

    pub(crate) fn editor_selection_ids(&self) -> Vec<EntityId> {
        self.selected.iter().map(EntityRawU64::as_raw_u64).collect()
    }
}
