use super::component::Component;
use uuid::Uuid;

pub struct Entity {
    pub id: Uuid,
    pub name: String,
    pub parent: Option<String>,
    pub components: Vec<Component>,
}

impl Entity {
    pub fn new(name: &str) -> Self {
        Self {
            id: uuid::Uuid::new_v4(),
            name: name.into(),
            parent: None,
            components: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Entity;

    #[test]
    fn new_entity_has_unique_uuid_and_no_parent() {
        let first = Entity::new("Cube");
        let second = Entity::new("Cube");

        assert!(!first.id.is_nil());
        assert_ne!(first.id, second.id);
        assert_eq!(first.name, "Cube");
        assert!(first.parent.is_none());
    }
}
