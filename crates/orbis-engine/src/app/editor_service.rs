use crate::app::App;
use crate::editor::{EditorEvent, EditorResourceStatsData, EditorServiceChannels, EditorStatisticsData, Query, QueryResponse, QueryResult};
use crate::engine::application::EngineRequestSink;

pub(crate) struct EditorService {
    pub(super) channels: EditorServiceChannels,
    last_scene_revision: u64,
    last_selection: Vec<u64>,
    last_ibl_revision: u64,
    pub(super) statistics: EditorStatisticsData,
    pub(super) resource_stats: EditorResourceStatsData,
}

impl EditorService {
    pub(crate) fn new(channels: EditorServiceChannels) -> Self {
        Self {
            channels,
            last_scene_revision: 0,
            last_selection: Vec::new(),
            last_ibl_revision: 0,
            statistics: Default::default(),
            resource_stats: Default::default(),
        }
    }

    pub(crate) fn process(&mut self, app: &mut App, requests: &mut dyn EngineRequestSink) {
        while let Ok(command) = self.channels.command_rx.try_recv() {
            if let Some(event) = app.execute_editor_command(command, requests) {
                let _ = self.channels.event_tx.send(event);
            }
        }

        while let Ok(request) = self.channels.query_rx.try_recv() {
            let result = match &request.query {
                Query::Statistics => QueryResult::Statistics(self.statistics.clone()),
                Query::ResourceStats => QueryResult::ResourceStats(self.resource_stats.clone()),
                _ => app.editor_query(&request.query),
            };
            let _ = self.channels.response_tx.send(QueryResponse {
                id: request.id,
                result,
            });
        }

        if app.editor_scene_revision != self.last_scene_revision {
            self.last_scene_revision = app.editor_scene_revision;
            let _ = self.channels.event_tx.send(EditorEvent::SceneChanged);
        }

        if app.editor_ibl_revision != self.last_ibl_revision {
            self.last_ibl_revision = app.editor_ibl_revision;
            let _ = self.channels.event_tx.send(EditorEvent::IblsChanged);
        }

        let selection = app.editor_selection_ids();
        if selection != self.last_selection {
            self.last_selection = selection.clone();
            let _ = self.channels.event_tx.send(EditorEvent::SelectionChanged {
                entities: selection,
            });
        }
    }
}
