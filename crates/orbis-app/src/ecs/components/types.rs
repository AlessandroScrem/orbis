use legion::Entity;
use orbis_engine::BoundingBox;
use orbis_engine::math::Mat4;

use orbis_engine::assets::MeshId;

use serde::{Deserialize, Serialize};

// Ecs Components
#[derive(Clone, Serialize, Deserialize)]
pub struct LightComponent {
    pub color: [f32; 3],
    pub directional: bool,
    pub cast_shadow: bool,
    pub frustum: bool,
}
impl Default for LightComponent {
    fn default() -> Self {
        const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

        Self {
            color: WHITE,
            frustum: false,
            cast_shadow: false,
            directional: true,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PersistentIdComponent {
    pub id: uuid::Uuid,
}

#[derive(Clone, Debug)]
pub struct CameraComponent {
    pub fov_y: f32,
    pub near: f32,
    pub far: f32,
}

#[derive(Clone)]
pub struct MeshComponent {
    pub handle: MeshId,
}

impl Default for MeshComponent {
    fn default() -> Self {
        Self {
            handle: MeshId::new(u32::MAX),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransformComponent {
    pub position: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
}

impl Default for TransformComponent {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            rotation: [0.0, 0.0, 0.0],
            scale: [1.0, 1.0, 1.0],
        }
    }
}

#[derive(Clone)]
pub struct GlobalModelComponent {
    pub mat: Mat4,
}

impl Default for GlobalModelComponent {
    fn default() -> Self {
        Self {
            mat: Mat4::new(
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
            ),
        }
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct TagComponent {
    pub name: String,
}

#[derive(Clone)]
pub struct BoundingBoxComponent {
    pub global_bounding_box: BoundingBox,
    pub bounding_box: BoundingBox,
}

#[derive(Default, Clone)]
pub struct HierarchyComponent {
    pub parent: Option<Entity>,
    pub children: Vec<Entity>,
}

#[derive(Clone, Debug)]
pub struct SceneComponent {
    /// Asset da cui proviene la scena
    pub path: String,
}

#[derive(Clone, Debug)]
pub struct Hidden;
