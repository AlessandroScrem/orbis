use orbis_scene::{Entity, SceneDocument, SceneFileError};
use std::env::temp_dir;
use uuid::Uuid;

#[test]
fn scene_document_returns_io_error_when_file_does_not_exist() {
    let path = temp_dir().join(format!("orbis-missing-{}.ron", Uuid::new_v4()));

    assert!(matches!(
        SceneDocument::load_from_file(&path),
        Err(SceneFileError::Io(_))
    ));
}

#[test]
fn scene_document_can_be_serialized_and_deserialized() {
    let document = SceneDocument::new("Test Scene");

    let serialized = ron::to_string(&document).unwrap();
    let deserialized: SceneDocument = ron::from_str(&serialized).unwrap();

    let reserialized = ron::to_string(&deserialized).unwrap();

    assert_eq!(serialized, reserialized);
}

#[test]
fn scene_document_preserves_entity_hierarchy_after_roundtrip() {
    let mut document = SceneDocument::new("Test Scene");

    let parent = Entity::new("Parent");
    let child = Entity::new("Child");

    let parent_id = parent.id;
    let child_id = child.id;

    let mut child = child;
    child.parent = Some(parent_id);

    document.scene.entities.push(parent);
    document.scene.entities.push(child);

    let serialized = ron::to_string(&document).unwrap();
    let deserialized: SceneDocument = ron::from_str(&serialized).unwrap();

    let entities = &deserialized.scene.entities;

    assert_eq!(entities.len(), 2);
    assert_eq!(entities[0].id, parent_id);
    assert_eq!(entities[1].id, child_id);
    assert_eq!(entities[1].parent, Some(parent_id));
}

#[test]
fn scene_document_preserves_valid_hierarchy_after_roundtrip() {
    let mut document = SceneDocument::new("Test Scene");

    let parent = Entity::new("Parent");
    let mut child = Entity::new("Child");
    child.parent = Some(parent.id);

    document.scene.entities.push(parent);
    document.scene.entities.push(child);

    let serialized = ron::to_string(&document).unwrap();
    let deserialized: SceneDocument = ron::from_str(&serialized).unwrap();

    assert!(deserialized.scene.validate_hierarchy().is_ok());
}

#[test]
fn scene_document_preserves_invalid_hierarchy_after_roundtrip() {
    let mut document = SceneDocument::new("Test Scene");

    let mut child = Entity::new("Child");
    let missing_parent_id = uuid::Uuid::new_v4();
    child.parent = Some(missing_parent_id);

    let child_id = child.id;
    document.scene.entities.push(child);

    let serialized = ron::to_string(&document).unwrap();
    let deserialized: SceneDocument = ron::from_str(&serialized).unwrap();

    assert_eq!(
        deserialized.scene.validate_hierarchy(),
        Err(orbis_scene::HierarchyError::MissingParent {
            entity_id: child_id,
            parent_id: missing_parent_id,
        })
    );
}

#[test]
fn scene_document_can_be_saved_and_loaded_from_file() {
    let path = temp_dir().join(format!("orbis-scene-{}.ron", Uuid::new_v4()));

    let mut document = SceneDocument::new("Test Scene");

    let parent = Entity::new("Parent");
    let mut child = Entity::new("Child");
    child.parent = Some(parent.id);

    document.scene.entities.push(parent);
    document.scene.entities.push(child);

    document.save_to_file(&path).unwrap();

    let loaded = SceneDocument::load_from_file(&path).unwrap();

    assert_eq!(loaded.scene.name, "Test Scene");
    assert_eq!(loaded.scene.entities.len(), 2);
    assert!(loaded.scene.validate_hierarchy().is_ok());

    std::fs::remove_file(path).unwrap();
}

#[test]
fn scene_document_rejects_unsupported_format_version() {
    let path = temp_dir().join(format!("orbis-version-{}.ron", Uuid::new_v4()));

    let mut document = SceneDocument::new("Test Scene");
    document.format_version = 999;

    let serialized = ron::to_string(&document).unwrap();
    std::fs::write(&path, serialized).unwrap();

    let result = SceneDocument::load_from_file(&path);

    assert!(matches!(
        result,
        Err(SceneFileError::UnsupportedVersion(999))
    ));

    std::fs::remove_file(path).unwrap();
}

#[test]
fn scene_document_rejects_unsupported_format_version_when_saving() {
    let path = temp_dir().join(format!("orbis-version-{}.ron", Uuid::new_v4()));

    let mut document = SceneDocument::new("Test Scene");
    document.format_version = 999;

    assert!(matches!(
        document.save_to_file(&path),
        Err(SceneFileError::UnsupportedVersion(999))
    ));

    assert!(!path.exists());
}

#[test]
fn scene_file_error_implements_std_error() {
    fn assert_error<T: std::error::Error>() {}

    assert_error::<SceneFileError>();
}
