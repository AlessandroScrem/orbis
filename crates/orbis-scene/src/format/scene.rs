use super::entity::Entity;
use uuid::Uuid;

pub struct SceneDocument {
    pub format_version: u32,
    pub scene: Scene,
}

pub struct Scene {
    pub name: String,
    pub entities: Vec<Entity>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum HierarchyError {
    MissingParent { entity_id: Uuid, parent_id: Uuid },
    SelfParent { entity_id: Uuid },
    Cycle { entity_id: Uuid },
}

impl Scene {
    pub fn children_of(&self, parent_id: Uuid) -> impl Iterator<Item = &Entity> {
        self.entities
            .iter()
            .filter(move |entity| entity.parent == Some(parent_id))
    }

    pub fn validate_hierarchy(&self) -> Result<(), HierarchyError> {
        for entity in &self.entities {
            let Some(parent_id) = entity.parent else {
                continue;
            };

            if parent_id == entity.id {
                return Err(HierarchyError::SelfParent {
                    entity_id: entity.id,
                });
            }

            if !self
                .entities
                .iter()
                .any(|candidate| candidate.id == parent_id)
            {
                return Err(HierarchyError::MissingParent {
                    entity_id: entity.id,
                    parent_id,
                });
            }

            let mut current_id = parent_id;
            let mut visited = std::collections::HashSet::new();
            loop {
                if !visited.insert(current_id) {
                    return Err(HierarchyError::Cycle {
                        entity_id: current_id,
                    });
                }

                let Some(parent) = self
                    .entities
                    .iter()
                    .find(|candidate| candidate.id == current_id)
                else {
                    break;
                };

                let Some(next_id) = parent.parent else {
                    break;
                };

                current_id = next_id;
            }
        }
        Ok(())
    }
}

impl SceneDocument {
    pub const FORMAT_VERSION: u32 = 1;

    pub fn new(name: &str) -> Self {
        Self {
            format_version: Self::FORMAT_VERSION,
            scene: Scene {
                name: name.into(),
                entities: Vec::new(),
            },
        }
    }
}
