use crate::AssetReference;

use super::transform::Transform;
use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct MeshComponent {
    pub asset: AssetReference,
}

#[derive(Serialize, Deserialize)]
pub struct LightComponent { 
    pub color: [f32; 3],
    pub directional: bool,
    pub cast_shadow: bool,
    pub frustum: bool,
}

#[derive(Serialize, Deserialize)]
pub struct CameraComponent {
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

#[derive(Serialize, Deserialize)]
pub enum Component {
    Transform(Transform),
    Mesh(MeshComponent),
    Light(LightComponent),
    Camera(CameraComponent),
}