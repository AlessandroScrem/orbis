use crate::renderer::render_objects::{RenderObjectId, RenderObjects};
use crate::renderer::uniform::CameraFrame;

/// Renderer-facing data for one frame.
///
/// The application prepares this snapshot from its own scene state; the
/// renderer consumes it without knowing about application ECS entities.
pub(crate) struct RenderFrameInput<'a> {
    pub render_objects: &'a RenderObjects,
    pub camera: CameraFrame,
    pub selected: Option<RenderObjectId>,
}
