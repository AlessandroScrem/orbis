use serde::{Deserialize, Serialize};

use super::{MeshData, MaterialData};

#[derive(Debug, Serialize, Deserialize)]
pub struct ModelData {
    pub meshes: Vec<MeshData>,
    pub materials: Vec<MaterialData>,
}