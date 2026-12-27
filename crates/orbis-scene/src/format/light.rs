use serde::{Serialize, Deserialize};

#[derive(Serialize, Deserialize)]
pub struct LightComponent { 
    pub color: [f32; 3],
    pub directional: bool,
    pub cast_shadow: bool,
    pub frustum: bool,
}
