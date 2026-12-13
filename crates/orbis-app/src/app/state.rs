use std::collections::{HashSet, VecDeque};

use crate::app::domain::events::DomainEvent;
use crate::app::editor_service::EditorService;

use crate::camera::Camera;
use crate::globals::Globals;
use crate::app::Settings;
use orbis_engine::assets::{AssetStore, IblId};
use crate::scene::Scene;
use legion::Entity;

#[derive(Default)]
pub struct App {
    pub current_scene: Scene,
    pub asset_store: AssetStore,
    pub globals: Globals,
    pub camera: Camera,
    pub selected: HashSet<Entity>,
    pub hovered: Option<Entity>,
    pub selected_ibl: Option<IblId>,
    pub settings: Settings,
    pub(crate) editor_scene_revision: u64,
    pub(crate) editor_ibl_revision: u64,
    pub(crate) transform_edit: Option<(Entity, orbis_engine::editor::TransformData)>,
    pub(crate) domain_events: VecDeque<DomainEvent>,
    pub(crate) editor_service: Option<EditorService>,
}

impl App {
    pub fn new(channels: orbis_engine::editor::EditorServiceChannels) -> Self {
        Self {
            editor_service: Some(EditorService::new(channels)),
            ..Self::default()
        }
    }

    pub(crate) fn send_domain_event(&mut self, event: DomainEvent) {
        self.domain_events.push_back(event);
    }

    pub(crate) fn drain_domain_events(&mut self) -> Vec<DomainEvent> {
        self.domain_events.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::domain::events::{CameraEvent, DomainEvent};

    #[test]
    fn app_owns_and_drains_its_domain_events() {
        let mut app = App::default();
        app.send_domain_event(DomainEvent::Camera(CameraEvent::CameraZoom(1.0)));

        let events = app.drain_domain_events();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            DomainEvent::Camera(CameraEvent::CameraZoom(delta)) if *delta == 1.0
        ));
        assert!(app.drain_domain_events().is_empty());
    }
}
