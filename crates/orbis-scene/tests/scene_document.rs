use orbis_scene::{Entity, HierarchyError, SceneDocument};
use std::{sync::mpsc, thread, time::Duration};

#[test]
fn new_scene_document_is_empty_and_uses_current_format_version() {
    let document = SceneDocument::new("Test Scene");

    assert_eq!(document.format_version, SceneDocument::FORMAT_VERSION);
    assert_eq!(document.scene.name, "Test Scene");
    assert!(document.scene.entities.is_empty());
}

#[test]
fn scene_accepts_empty_hierarchy() {
    let document = SceneDocument::new("Empty Scene");

    assert_eq!(document.scene.validate_hierarchy(), Ok(()));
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

#[test]
fn scene_returns_direct_children_of_entity() {
    let mut document = SceneDocument::new("Test Scene");

    let parent = Entity::new("Parent");
    let parent_id = parent.id;

    let mut child = Entity::new("Child");
    child.parent = Some(parent_id);

    let unrelated = Entity::new("Unrelated");

    document.scene.entities.push(parent);
    document.scene.entities.push(child);
    document.scene.entities.push(unrelated);

    let children: Vec<_> = document.scene.children_of(parent_id).collect();

    assert_eq!(children.len(), 1);
    assert_eq!(children[0].name, "Child");
}

#[test]
fn scene_rejects_missing_parent_reference() {
    let mut document = SceneDocument::new("Test Scene");

    let parent = Entity::new("Parent");
    let mut child = Entity::new("Child");
    child.parent = Some(parent.id);

    document.scene.entities.push(child);

    assert!(document.scene.validate_hierarchy().is_err());
}

#[test]
fn scene_accepts_valid_parent_reference() {
    let mut document = SceneDocument::new("Test Scene");

    let parent = Entity::new("Parent");
    let mut child = Entity::new("Child");
    child.parent = Some(parent.id);

    document.scene.entities.push(parent);
    document.scene.entities.push(child);

    assert_eq!(document.scene.validate_hierarchy(), Ok(()));
}

#[test]
fn scene_rejects_entity_as_its_own_parent() {
    let mut document = SceneDocument::new("Test Scene");

    let mut entity = Entity::new("Cube");
    entity.parent = Some(entity.id);

    document.scene.entities.push(entity);

    assert_eq!(
        document.scene.validate_hierarchy(),
        Err(HierarchyError::SelfParent {
            entity_id: document.scene.entities[0].id,
        })
    );
}

#[test]
fn scene_rejects_circular_parent_references() {
    let mut document = SceneDocument::new("Test Scene");

    let mut first = Entity::new("First");
    let mut second = Entity::new("Second");

    first.parent = Some(second.id);
    second.parent = Some(first.id);

    document.scene.entities.push(first);
    document.scene.entities.push(second);

    assert!(matches!(
        document.scene.validate_hierarchy(),
        Err(HierarchyError::Cycle { .. })
    ));
}

#[test]
fn scene_rejects_cycle_in_ancestor_hierarchy() {
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        let mut document = SceneDocument::new("Test Scene");

        let mut child = Entity::new("Child");
        let mut first = Entity::new("First");
        let mut second = Entity::new("Second");

        child.parent = Some(first.id);
        first.parent = Some(second.id);
        second.parent = Some(first.id);

        document.scene.entities.push(child);
        document.scene.entities.push(first);
        document.scene.entities.push(second);

        let result = document.scene.validate_hierarchy();
        sender.send(result).unwrap();
    });

    let result = receiver
        .recv_timeout(Duration::from_secs(2))
        .expect("Hierarchy validation did not finish within 2 seconds");

    assert!(matches!(result, Err(HierarchyError::Cycle { .. })));
}

#[test]
fn scene_rejects_cycle_of_three_entities() {
    let mut document = SceneDocument::new("Test Scene");

    let mut first = Entity::new("First");
    let mut second = Entity::new("Second");
    let mut third = Entity::new("Third");

    first.parent = Some(second.id);
    second.parent = Some(third.id);
    third.parent = Some(first.id);

    document.scene.entities.push(first);
    document.scene.entities.push(second);
    document.scene.entities.push(third);

    assert!(matches!(
        document.scene.validate_hierarchy(),
        Err(HierarchyError::Cycle { .. })
    ));
}

#[test]
fn scene_rejects_duplicate_entity_ids() {
    let mut document = SceneDocument::new("Test Scene");

    let first = Entity::new("First");
    let mut second = Entity::new("Second");
    second.id = first.id;

    document.scene.entities.push(first);
    document.scene.entities.push(second);

    assert_eq!(
        document.scene.validate_hierarchy(),
        Err(HierarchyError::DuplicateEntityId {
            entity_id: document.scene.entities[0].id,
        })
    );
}
