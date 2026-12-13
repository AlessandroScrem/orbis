use std::collections::{HashSet, VecDeque};

use crate::app::domain::events::DomainEvent;

use crate::Camera;
use crate::Globals;
use crate::app::Settings;
use crate::assets::{AssetStore, IblId};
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
    pub(crate) transform_edit: Option<(Entity, crate::editor::TransformData)>,
    pub(crate) domain_events: VecDeque<DomainEvent>,
}

impl App {
    pub(crate) fn send_domain_event(&mut self, event: DomainEvent) {
        self.domain_events.push_back(event);
    }

    pub(crate) fn drain_domain_events(&mut self) -> Vec<DomainEvent> {
        self.domain_events.drain(..).collect()
    }
}
