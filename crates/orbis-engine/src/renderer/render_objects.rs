use crate::{
    assets::MeshId,
    bounding_box::BoundingBox,
    math::{Mat4, Point3f, Vec3},
    renderer::uniform::LightUniform,
};

/// Stable renderer-facing identity. The application owns the mapping to ECS entities.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct RenderObjectId(pub u64);

#[derive(Debug, Clone, Copy)]
pub struct RenderSettings {
    pub mips_cp: bool,
    pub light_enable: bool,
    pub ibl_enable: bool,
    pub skybox_enable: bool,
    pub skybox_enable_blur: bool,
    pub env_rotation: f32,
    pub exposure: f32,
    pub ibl_intensity: f32,
    pub tonemap_filter: u32,
    pub axis_enable: bool,
    pub bbox_axis_aligned: bool,
    pub debug_code: u32,
}

#[derive(Clone, Copy)]
pub struct MeshRenderObject {
    pub id: RenderObjectId,
    pub mesh: MeshId,
    pub transform: Mat4,
}

#[derive(Clone, Copy)]
pub struct LightRenderObject {
    pub id: RenderObjectId,
    pub color: [f32; 3],
    pub directional: bool,
    pub cast_shadow: bool,
    pub frustum: bool,
    pub position: Point3f,
}

impl LightRenderObject {
    const SIZE: f32 = 20.0;
    const NEAR: f32 = 0.1;
    const FAR: f32 = 100.0;

    fn get_proj_matrix() -> Mat4 {
        crate::math::ortho(
            -Self::SIZE,
            Self::SIZE,
            -Self::SIZE,
            Self::SIZE,
            Self::NEAR,
            Self::FAR,
        )
    }

    pub fn get_view_proj_matrix(&self) -> Mat4 {
        Self::get_proj_matrix() * Self::view_matrix(self.position)
    }

    pub fn view_matrix<P>(position: P) -> Mat4
    where
        P: Into<Point3f>,
    {
        Mat4::look_at_rh(position.into(), Point3f::new(0.0, 0.0, 0.0), Vec3::unit_y())
    }
}

impl From<&LightRenderObject> for LightUniform {
    fn from(value: &LightRenderObject) -> Self {
        Self {
            color: value.color,
            directional: value.directional.into(),
            position: value.position.into(),
            cast_shadow: value.cast_shadow.into(),
            entity_id: value.id.0,
            view_proj: value.get_view_proj_matrix().into(),
            ..Default::default()
        }
    }
}

#[derive(Clone)]
pub struct BboxRenderObject {
    pub id: RenderObjectId,
    pub local_bounds: BoundingBox,
    pub global_bounds: BoundingBox,
    pub transform: Mat4,
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self {
            mips_cp: false,
            light_enable: true,
            ibl_enable: true,
            skybox_enable: true,
            skybox_enable_blur: true,
            env_rotation: 0.0,
            exposure: 1.0,
            ibl_intensity: 1.0,
            tonemap_filter: 0,
            axis_enable: true,
            bbox_axis_aligned: false,
            debug_code: 0,
        }
    }
}

#[derive(Default)]
pub struct RenderObjects {
    pub meshes: Vec<MeshRenderObject>,
    pub lights: Vec<LightRenderObject>,
    pub bboxes: Vec<BboxRenderObject>,
    pub settings: RenderSettings,
}
