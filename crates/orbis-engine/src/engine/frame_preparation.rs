use crate::assets::AssetStore;
use crate::gpu::{BufferKind, GpuCache, GpuContext, GpuManager, GpuSurface};
use crate::renderer::FrameData;
use crate::renderer::framebuilder::{FrameBuilder, FrameTasks};
use crate::renderer::uniform::{CameraFrame, CameraUniform, GlobalUniform};
use crate::renderer::render_objects::{RenderObjectId, RenderObjects};

pub(crate) struct RenderFrameInput<'a> {
    pub render_objects: &'a RenderObjects,
    pub camera: CameraFrame,
    pub selected: Option<RenderObjectId>,
}

pub(crate) fn prepare_frame_data(
    render_data: RenderFrameInput<'_>,
    asset_store: &AssetStore,
    gpu_context: &GpuContext,
    gpu_surface: &GpuSurface,
    gpu_cache: &GpuCache,
    gpu_manager: &GpuManager,
) -> FrameData {
    let RenderFrameInput {
        render_objects,
        camera,
        selected,
    } = render_data;
    let frame = FrameBuilder::prepare(render_objects, asset_store, gpu_cache);
    let config = gpu_surface.get_config();
    let camera_uniform = CameraUniform::from_frame(&camera, (config.width, config.height));
    let global_uniform = GlobalUniform::from_render_settings(
        &render_objects.settings,
        selected.map(|id| id.0).unwrap_or(0),
    );

    gpu_manager.update_buffer(
        &gpu_context.queue,
        BufferKind::Lights,
        std::slice::from_ref(&frame.light_uniform),
    );
    gpu_manager.update_buffer(
        &gpu_context.queue,
        BufferKind::Camera,
        std::slice::from_ref(&camera_uniform),
    );
    gpu_manager.update_buffer(
        &gpu_context.queue,
        BufferKind::Globals,
        std::slice::from_ref(&global_uniform),
    );
    gpu_manager.update_buffer(
        &gpu_context.queue,
        BufferKind::Instances,
        frame.instances.as_slice(),
    );
    gpu_manager.update_buffer(
        &gpu_context.queue,
        BufferKind::Lines,
        frame.lines.as_slice(),
    );

    let settings = &render_objects.settings;
    let tasks = FrameTasks {
        axis_enable: settings.axis_enable,
        build_mips_cp: settings.mips_cp,
        selected_object: selected,
        skybox_enable: settings.skybox_enable,
        skybox_blur: settings.skybox_enable_blur,
    };

    FrameData {
        opaque_batches: frame.opaque_batches,
        transmission_batches: frame.transmission_batches,
        transmission_stats: frame.transmission_stats,
        lights: Some(frame.light_uniform),
        lines: frame.lines,
        opaque_stats: frame.opaque_stats,
        tasks,
    }
}
