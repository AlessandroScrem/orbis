use serde::{Deserialize, Serialize};

use super::AssetReference;

#[derive(Debug, Serialize, Deserialize)]
pub struct MeshVertexData {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub tangent: [f32; 4],
    pub uv: [f32; 4],
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BoundingBox {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MeshGeometry {
    pub vertices: Vec<MeshVertexData>,
    pub indices: Vec<u32>,
    pub bounds: BoundingBox,
}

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
    let deserialized: MeshComponent = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.submesh_index, 3);
}
