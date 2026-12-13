use super::editor_backend::EditorBackend;
use crate::editor::{EditorCommand, EditorEvent, EditorResourceStatsData, EditorServiceChannels, EditorStatisticsData, Query, QueryResponse, QueryResult};
use crate::engine::core::EventBus;

pub(crate) struct EditorService {
    pub(super) channels: EditorServiceChannels,
    last_scene_revision: u64,
    last_selection: Vec<u64>,
    last_ibl_revision: u64,
    pub(super) statistics: EditorStatisticsData,
    pub(super) resource_stats: EditorResourceStatsData,
}

impl EditorService {
    pub(crate) fn new(channels: EditorServiceChannels) -> Self { Self { channels, last_scene_revision: 0, last_selection: Vec::new(), last_ibl_revision: 0, statistics: Default::default(), resource_stats: Default::default() } }
    pub(crate) fn process<B: EditorBackend>(&mut self, backend: &mut B, bus: &mut EventBus) {
        while let Ok(command) = self.channels.command_rx.try_recv() { if let Some(event) = backend.execute_command(command, bus) { let _ = self.channels.event_tx.send(event); } }
        while let Ok(request) = self.channels.query_rx.try_recv() {
            let result = match &request.query { Query::Statistics => QueryResult::Statistics(self.statistics.clone()), Query::ResourceStats => QueryResult::ResourceStats(self.resource_stats.clone()), _ => backend.query(&request.query) };
            let _ = self.channels.response_tx.send(QueryResponse { id: request.id, result });
        }
        let revision = backend.editor_scene_revision(); if revision != self.last_scene_revision { self.last_scene_revision = revision; let _ = self.channels.event_tx.send(EditorEvent::SceneChanged); }
        let revision = backend.editor_ibl_revision(); if revision != self.last_ibl_revision { self.last_ibl_revision = revision; let _ = self.channels.event_tx.send(EditorEvent::IblsChanged); }
        let selection = backend.editor_selection(); if selection != self.last_selection { self.last_selection = selection.clone(); let _ = self.channels.event_tx.send(EditorEvent::SelectionChanged { entities: selection }); }
    }
}
