use super::entity::Entity;

pub struct SceneDocument {
    pub format_version: u32,
    pub scene: Scene,
}

pub struct Scene {
    pub name: String,
    pub entities: Vec<Entity>,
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