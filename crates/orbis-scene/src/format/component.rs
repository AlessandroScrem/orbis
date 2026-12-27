use super::transform::Transform;
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct MeshComponent {}

#[derive(Serialize, Deserialize)]
struct LightComponent {}

#[derive(Serialize, Deserialize)]
struct CameraComponent {}

#[derive(Serialize, Deserialize)]
pub enum Component {
    Transform(Transform),
    Mesh(MeshComponent),
    Light(LightComponent),
    Camera(CameraComponent),
}