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
pub struct MeshSubmesh {
    pub index_range: [u32; 2],
    pub material_index: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MeshData {
    pub geometry: MeshGeometry,
    pub submeshes: Vec<MeshSubmesh>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MeshComponent {
    pub asset: AssetReference,
    pub submesh_index: usize,
}

#[test]
fn mesh_geometry_preserves_indices_after_roundtrip() {
    let geometry = MeshGeometry {
        vertices: Vec::new(),
        indices: vec![0, 2, 1, 1, 2, 3],
        bounds: BoundingBox {
            min: [0.0, 0.0, 0.0],
            max: [1.0, 1.0, 1.0],
        },
    };

    let serialized = ron::to_string(&geometry).unwrap();
    let deserialized: MeshGeometry = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.indices, vec![0, 2, 1, 1, 2, 3]);
}

#[test]
fn mesh_submesh_preserves_index_range_and_material_index_after_roundtrip() {
    let submesh = MeshSubmesh {
        index_range: [3, 9],
        material_index: 2,
    };

    let serialized = ron::to_string(&submesh).unwrap();
    let deserialized: MeshSubmesh = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.index_range, [3, 9]);
    assert_eq!(deserialized.material_index, 2);
}

#[test]
fn mesh_data_preserves_geometry_and_submeshes_after_roundtrip() {
    let mesh = MeshData {
        geometry: MeshGeometry {
            vertices: Vec::new(),
            indices: vec![0, 1, 2, 2, 3, 0],
            bounds: BoundingBox {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 1.0, 1.0],
            },
        },
        submeshes: vec![
            MeshSubmesh {
                index_range: [0, 3],
                material_index: 0,
            },
            MeshSubmesh {
                index_range: [3, 6],
                material_index: 1,
            },
        ],
    };

    let serialized = ron::to_string(&mesh).unwrap();
    let deserialized: MeshData = ron::from_str(&serialized).unwrap();

    assert_eq!(deserialized.geometry.indices, vec![0, 1, 2, 2, 3, 0]);
    assert_eq!(deserialized.geometry.bounds.min, [0.0, 0.0, 0.0]);
    assert_eq!(deserialized.geometry.bounds.max, [1.0, 1.0, 1.0]);
    assert_eq!(deserialized.submeshes.len(), 2);
    assert_eq!(deserialized.submeshes[0].index_range, [0, 3]);
    assert_eq!(deserialized.submeshes[0].material_index, 0);
    assert_eq!(deserialized.submeshes[1].index_range, [3, 6]);
    assert_eq!(deserialized.submeshes[1].material_index, 1);
}
