use orbis_scene::{Entity, SceneDocument};

#[test]
fn new_scene_document_is_empty_and_uses_current_format_version() {
    let document = SceneDocument::new("Test Scene");

    assert_eq!(document.format_version, SceneDocument::FORMAT_VERSION);
    assert_eq!(document.scene.name, "Test Scene");
    assert!(document.scene.entities.is_empty());
}

#[test]
fn scene_can_contain_entities() {
    let mut document = SceneDocument::new("Test Scene");
    let entity = Entity::new("Cube");
    let entity_id = entity.id;

    document.scene.entities.push(entity);

    assert_eq!(document.scene.entities.len(), 1);
    assert_eq!(document.scene.entities[0].id, entity_id);
}