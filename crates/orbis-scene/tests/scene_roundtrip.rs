use orbis_scene::SceneDocument;

#[test]
fn scene_document_can_be_serialized_and_deserialized() {
    let document = SceneDocument::new("Test Scene");

    let serialized = ron::to_string(&document).unwrap();
    let deserialized: SceneDocument = ron::from_str(&serialized).unwrap();

    let reserialized = ron::to_string(&deserialized).unwrap();

    assert_eq!(serialized, reserialized);
}