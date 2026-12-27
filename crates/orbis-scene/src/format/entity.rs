use super::component::Component;

pub struct Entity {
    pub id: String,
    pub name: String,
    pub parent: Option<String>,
    pub components: Vec<Component>,
}