use serde::{Deserialize, Serialize};
use super::{CameraComponent, LightComponent, MeshComponent, Transform};

#[derive(Serialize, Deserialize)]
pub enum Component {
    Transform(Transform),
    Mesh(MeshComponent),
    Light(LightComponent),
    Camera(CameraComponent),
}
