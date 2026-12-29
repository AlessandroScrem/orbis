use super::{CameraComponent, LightComponent, MeshComponent, Transform};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub enum Component {
    Transform(Transform),
    Mesh(MeshComponent),
    Light(LightComponent),
    Camera(CameraComponent),
}
