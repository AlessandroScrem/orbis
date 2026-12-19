#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineFrameStatistics {
    pub fps: f32,
    pub frame_time: f32,
    pub opaque_draw_calls: u32,
    pub opaque_instances: u32,
    pub transmission_draw_calls: u32,
    pub transmission_instances: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResourceUsage {
    pub count: usize,
    pub estimated_bytes: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineResourceStatistics {
    pub textures: ResourceUsage,
    pub materials: ResourceUsage,
    pub meshes: ResourceUsage,
    pub ibl: ResourceUsage,
    pub gpu_textures: ResourceUsage,
    pub gpu_materials: ResourceUsage,
    pub gpu_meshes: ResourceUsage,
    pub gpu_shadows: ResourceUsage,
    pub gpu_ibl: ResourceUsage,
}

use std::collections::HashMap;

use crate::assets::TextureId;
use orbis_ui::UiTextureId;

/// Toolkit-independent snapshot of the Engine data exposed to application UI.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineUiSnapshot {
    pub frame: EngineFrameStatistics,
    pub resources: EngineResourceStatistics,
    /// GPU asset textures available to UI image widgets.
    pub textures: HashMap<TextureId, UiTextureId>,
    /// Debug shadow-map texture, when registered with the UI backend.
    pub shadow_map: Option<UiTextureId>,
    /// Active material preview texture, when available.
    pub material_preview: Option<UiTextureId>,
}
