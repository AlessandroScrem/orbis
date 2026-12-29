use orbis_scene::{
    AssetReference, CameraComponent, Component, Entity, LightComponent, MeshComponent,
    SceneDocument, SceneFileError, Transform,
};
use std::env::temp_dir;
use uuid::Uuid;

fn temporary_path(prefix: &str) -> std::path::PathBuf {
    temp_dir().join(format!("orbis-{prefix}-{}.json", Uuid::new_v4()))
}

#[test]
fn scene_document_preserves_entities_hierarchy_and_components_after_roundtrip() {
    let mut document = SceneDocument::new("Test Scene");

    let mut parent = Entity::new("Parent");
    parent.components.push(Component::Transform(Transform {
        translation: [1.0, 2.0, 3.0],
        rotation: [0.1, 0.2, 0.3],
        scale: [1.0, 1.0, 1.0],
    }));

    let mut child = Entity::new("Child");
    child.parent = Some(parent.id);
    child.components = vec![
        Component::Mesh(MeshComponent {
            asset: AssetReference::new("models/cube").unwrap(),
            submesh_index: 2,
        }),
        Component::Light(LightComponent {
            color: [0.8, 0.6, 0.4],
            directional: true,
            cast_shadow: true,
            frustum: false,
        }),
        Component::Camera(CameraComponent {
            fov_y: 1.0472,
            near: 0.1,
            far: 1000.0,
        }),
    ];

    let parent_id = parent.id;
    let child_id = child.id;
    document.scene.entities = vec![parent, child];

    let serialized = serde_json::to_string_pretty(&document).unwrap();
    let loaded: SceneDocument = serde_json::from_str(&serialized).unwrap();

    assert_eq!(loaded.format_version, SceneDocument::FORMAT_VERSION);
    assert_eq!(loaded.scene.name, "Test Scene");
    assert_eq!(loaded.scene.entities.len(), 2);
    assert_eq!(loaded.scene.entities[0].id, parent_id);
    assert_eq!(loaded.scene.entities[1].id, child_id);
    assert_eq!(loaded.scene.entities[1].parent, Some(parent_id));
    assert!(loaded.scene.validate_hierarchy().is_ok());

    assert!(matches!(
        loaded.scene.entities[0].components[0],
        Component::Transform(_)
    ));
    match &loaded.scene.entities[1].components[..] {
        [
            Component::Mesh(mesh),
            Component::Light(light),
            Component::Camera(camera),
        ] => {
            assert_eq!(mesh.asset.path(), "models/cube");
            assert_eq!(mesh.submesh_index, 2);
            assert_eq!(light.color, [0.8, 0.6, 0.4]);
            assert!(light.directional && light.cast_shadow && !light.frustum);
            assert_eq!(camera.fov_y, 1.0472);
            assert_eq!(camera.near, 0.1);
            assert_eq!(camera.far, 1000.0);
        }
        _ => panic!("Unexpected child components"),
    }
}

#[test]
fn scene_document_can_be_saved_and_loaded_from_file() {
    let path = temporary_path("scene");
    let mut document = SceneDocument::new("Test Scene");
    document.scene.entities.push(Entity::new("Cube"));

    document.save_to_file(&path).unwrap();
    let loaded = SceneDocument::load_from_file(&path).unwrap();

    assert_eq!(loaded.scene.name, "Test Scene");
    assert_eq!(loaded.scene.entities.len(), 1);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn scene_document_rejects_legacy_gltf_scene_descriptor() {
    let path = temporary_path("legacy-gltf-scene");
    let legacy = r#"{
        "version": 1,
        "scenes": [{
            "path": "../models/cube/cube.gltf",
            "transform": {
                "position": [0.0, 0.0, 0.0],
                "rotation": [0.0, 0.0, 0.0],
                "scale": [1.0, 1.0, 1.0]
            }
        }],
        "lights": []
    }"#;
    std::fs::write(&path, legacy).unwrap();

    assert!(matches!(
        SceneDocument::load_from_file(&path),
        Err(SceneFileError::Deserialization(_))
    ));

    std::fs::remove_file(path).unwrap();
}

#[test]
fn scene_document_returns_io_error_when_loading_missing_file() {
    let path = temporary_path("missing");

    assert!(matches!(
        SceneDocument::load_from_file(path),
        Err(SceneFileError::Io(_))
    ));
}

#[test]
fn scene_document_rejects_malformed_file() {
    let path = temporary_path("malformed");
    std::fs::write(&path, "invalid json {").unwrap();

    assert!(matches!(
        SceneDocument::load_from_file(&path),
        Err(SceneFileError::Deserialization(_))
    ));

    std::fs::remove_file(path).unwrap();
}

#[test]
fn scene_document_rejects_unsupported_version_when_loading() {
    let path = temporary_path("version");
    let mut document = SceneDocument::new("Test Scene");
    document.format_version = 999;
    std::fs::write(&path, serde_json::to_string_pretty(&document).unwrap()).unwrap();

    assert!(matches!(
        SceneDocument::load_from_file(&path),
        Err(SceneFileError::UnsupportedVersion(999))
    ));

    std::fs::remove_file(path).unwrap();
}

#[test]
fn scene_document_does_not_modify_existing_file_when_saving_unsupported_version() {
    let path = temporary_path("preserve");
    let original_contents = "existing file contents";
    std::fs::write(&path, original_contents).unwrap();

    let mut document = SceneDocument::new("Test Scene");
    document.format_version = 999;

    assert!(matches!(
        document.save_to_file(&path),
        Err(SceneFileError::UnsupportedVersion(999))
    ));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), original_contents);

    std::fs::remove_file(path).unwrap();
}

#[test]
fn scene_document_returns_io_error_when_saving_to_missing_directory() {
    let directory = temp_dir().join(format!("orbis-missing-{}", Uuid::new_v4()));
    let path = directory.join("scene.json");

    assert!(matches!(
        SceneDocument::new("Test Scene").save_to_file(&path),
        Err(SceneFileError::Io(_))
    ));
    assert!(!directory.exists());
}
