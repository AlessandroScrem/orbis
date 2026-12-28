use serde::{Deserialize, Serialize};

use super::MeshData;

#[derive(Debug, Serialize, Deserialize)]
pub struct ModelData {
    pub meshes: Vec<MeshData>,
}