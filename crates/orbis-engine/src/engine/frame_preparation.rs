use crate::assets::AssetStore;
use crate::gpu::{BufferKind, GpuCache, GpuContext, GpuManager, GpuSurface};
use crate::renderer::framebuilder::{FrameBuilder, FrameTasks};
use crate::renderer::uniform::{CameraUniform, GlobalUniform};
use crate::renderer::{FrameData, RenderFrameInput};

pub(crate) fn prepare_frame_data(
    render_data: RenderFrameInput<'_>,
    asset_store: &AssetStore,
    gpu_context: &GpuContext,
    gpu_surface: &GpuSurface,
    gpu_cache: &GpuCache,
    gpu_manager: &mut GpuManager,
) -> FrameData {
    let RenderFrameInput {
        render_objects,
        camera,
        selected,
    } = render_data;
    let frame = FrameBuilder::prepare(render_objects, asset_store, gpu_cache);
    let config = gpu_surface.get_config();
    let camera_uniform = CameraUniform::from_frame(&camera, (config.width, config.height));
    let selected_id = selected.first().map_or(0, |id| id.0);
    let global_uniform =
        GlobalUniform::from_render_settings(&render_objects.settings, selected_id);

    gpu_manager.update_selection(&gpu_context.as_ref(), &selected);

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
