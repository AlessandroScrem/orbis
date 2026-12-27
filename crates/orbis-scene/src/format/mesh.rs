use serde::{Serialize, Deserialize};

use super::AssetReference;

#[derive(Debug, Serialize, Deserialize)]
pub struct MeshComponent {
    pub asset: AssetReference,
    pub submesh_index: usize,
}

#[test]
fn mesh_preserves_submesh_index_after_roundtrip() {
    let mesh = MeshComponent {
        asset: AssetReference::new("models/robot").unwrap(),
        submesh_index: 3,
    };

    let serialized = ron::to_string(&mesh).unwrap();
    let deserialized: MeshComponent =
        ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.submesh_index, 3);
}

