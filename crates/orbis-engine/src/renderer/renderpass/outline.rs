use super::*;

pub struct OutlinePass {}

const FIELDS: &[ResourceUse] = &[
    ResourceUse {
        resource: RenderResource::ENTITY,
        access: ResourceAccess::Read,
    },
    ResourceUse {
        resource: RenderResource::LDR,
        access: ResourceAccess::ReadWrite,
    },
];

impl RenderPass for OutlinePass {
    fn name(&self) -> &'static str {
        "OutlinePass"
    }

    fn resources(&self) -> &[ResourceUse] {
        FIELDS
    }

    fn execute(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        ctx: &mut RenderContext,
        frame: &FrameData,
    ) {
        if frame.tasks.selected_object.is_empty() {
            return;
        }

        let frame_view = &ctx.target;
        let pipeline_manager = ctx.pip_mgr;

        // Render pass
        let mut renderpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Outline Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: frame_view,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                resolve_target: None,
                depth_slice: None,
            })],
            ..Default::default()
        });

        let pipeline = pipeline_manager.get_render_pipeline(PipelineKind::Outline);

        renderpass.set_pipeline(pipeline);
        renderpass.set_bind_group(
            0,
            ctx.framebuffer_bind_group(FramebufferKind::EntityId),
            &[],
        );
        renderpass.set_bind_group(1, ctx.bindgroup(BindgroupKind::Perframe), &[]);
        renderpass.set_bind_group(2, ctx.bindgroup(BindgroupKind::Selection), &[]);
        renderpass.draw(0..3, 0..1);
    }
}
