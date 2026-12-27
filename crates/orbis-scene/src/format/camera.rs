use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct CameraComponent {
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}
