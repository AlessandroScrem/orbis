use super::entity::Entity;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::{collections::HashMap, fs};
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
pub struct SceneDocument {
    pub format_version: u32,
    pub scene: Scene,
}

#[derive(Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub entities: Vec<Entity>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum HierarchyError {
    MissingParent { entity_id: Uuid, parent_id: Uuid },
    SelfParent { entity_id: Uuid },
    Cycle { entity_id: Uuid },
    DuplicateEntityId { entity_id: Uuid },
}

#[derive(Debug)]
pub enum SceneFileError {
    Io(std::io::Error),
    Serialization(serde_json::Error),
    Deserialization(serde_json::Error),
    UnsupportedVersion(u32),
}

impl std::fmt::Display for SceneFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(f, "I/O error: {error}"),
            Self::Serialization(error) => {
                write!(f, "Serialization error: {error}")
            }
            Self::Deserialization(error) => {
                write!(f, "Deserialization error: {error}")
            }
            Self::UnsupportedVersion(version) => {
                write!(f, "Unsupported scene format version: {version}")
            }
        }
    }
}

impl std::error::Error for SceneFileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Serialization(error) => Some(error),
            Self::Deserialization(error) => Some(error),
            Self::UnsupportedVersion(_) => None,
        }
    }
}

impl Scene {
    pub fn children_of(&self, parent_id: Uuid) -> impl Iterator<Item = &Entity> {
        self.entities
            .iter()
            .filter(move |entity| entity.parent == Some(parent_id))
    }

    pub fn validate_hierarchy(&self) -> Result<(), HierarchyError> {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum VisitState {
            Visiting,
            Done,
        }

        let mut entities_by_id = HashMap::with_capacity(self.entities.len());

        for entity in &self.entities {
            if entities_by_id.insert(entity.id, entity).is_some() {
                return Err(HierarchyError::DuplicateEntityId {
                    entity_id: entity.id,
                });
            }
        }

        // Validate parent references.
        for entity in &self.entities {
            let Some(parent_id) = entity.parent else {
                continue;
            };

            if parent_id == entity.id {
                return Err(HierarchyError::SelfParent {
                    entity_id: entity.id,
                });
            }

            if !entities_by_id.contains_key(&parent_id) {
                return Err(HierarchyError::MissingParent {
                    entity_id: entity.id,
                    parent_id,
                });
            }
        }

        // Detect cycles.
        let mut states = HashMap::with_capacity(self.entities.len());

        for entity in &self.entities {
            if states.get(&entity.id) == Some(&VisitState::Done) {
                continue;
            }

            let mut path = Vec::new();
            let mut current_id = entity.id;

            loop {
                match states.get(&current_id) {
                    Some(VisitState::Visiting) => {
                        return Err(HierarchyError::Cycle {
                            entity_id: current_id,
                        });
                    }
                    Some(VisitState::Done) => break,
                    None => {}
                }

                states.insert(current_id, VisitState::Visiting);
                path.push(current_id);

                let current = entities_by_id[&current_id];

                let Some(parent_id) = current.parent else {
                    break;
                };

                current_id = parent_id;
            }

            for id in path {
                states.insert(id, VisitState::Done);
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

    pub fn save_to_file(&self, path: impl AsRef<Path>) -> Result<(), SceneFileError> {
        if self.format_version != Self::FORMAT_VERSION {
            return Err(SceneFileError::UnsupportedVersion(self.format_version));
        }

        let serialize =
            serde_json::to_string_pretty(self).map_err(SceneFileError::Serialization)?;

        fs::write(path, serialize).map_err(SceneFileError::Io)
    }

    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Self, SceneFileError> {
        let contents = fs::read_to_string(path).map_err(SceneFileError::Io)?;
        let document: Self =
            serde_json::from_str(&contents).map_err(SceneFileError::Deserialization)?;

        if document.format_version != Self::FORMAT_VERSION {
            return Err(SceneFileError::UnsupportedVersion(document.format_version));
        }

        Ok(document)
    }
}
