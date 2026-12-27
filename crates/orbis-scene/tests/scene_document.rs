use orbis_scene::SceneDocument;

#[test]
fn new_scene_document_is_empty_and_uses_current_format_version() {
    let document = SceneDocument::new("Test Scene");

    assert_eq!(document.format_version, SceneDocument::FORMAT_VERSION);
    assert_eq!(document.scene.name, "Test Scene");
    assert!(document.scene.entities.is_empty());
}