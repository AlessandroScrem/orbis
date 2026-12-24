use std::num::NonZeroU64;
use std::sync::Arc;

pub(crate) struct UiTexturePresenter {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

impl UiTexturePresenter {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("UI Texture Presentation Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(16),
                    },
                    count: None,
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!(
            "../gpu/shaders/ui_texture_present.wgsl"
        ));
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("UI Texture Presentation Pipeline Layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("UI Texture Presentation Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            multiview_mask: None,
            cache: None,
        });

        Self { layout, pipeline }
    }

    pub(crate) fn present(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        source: &Arc<wgpu::Texture>,
        source_view: &Arc<wgpu::TextureView>,
        extent: wgpu::Extent3d,
        format: wgpu::TextureFormat,
    ) -> Option<(Arc<wgpu::Texture>, Arc<wgpu::TextureView>)> {
        if extent.depth_or_array_layers != 1 || !is_presentable(format) {
            return None;
        }
        if format == wgpu::TextureFormat::Rgba8Unorm {
            return Some((source.clone(), source_view.clone()));
        }

        let display = Arc::new(device.create_texture(&wgpu::TextureDescriptor {
            label: Some("UI Texture Presentation Target"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        }));
        let display_view = Arc::new(display.create_view(&Default::default()));
        let tone_map = if matches!(
            format,
            wgpu::TextureFormat::Rgba16Float | wgpu::TextureFormat::Rgba32Float
        ) {
            1_u32
        } else {
            0_u32
        };
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("UI Texture Presentation Params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&params, 0, bytemuck::cast_slice(&[tone_map, 0_u32, 0, 0]));
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("UI Texture Presentation Bind Group"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: params.as_entire_binding(),
                },
            ],
        });

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("UI Texture Presentation Encoder"),
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("UI Texture Presentation Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &display_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        queue.submit([encoder.finish()]);

        Some((display, display_view))
    }
}

fn is_presentable(format: wgpu::TextureFormat) -> bool {
    matches!(
        format,
        wgpu::TextureFormat::Rgba8Unorm
            | wgpu::TextureFormat::Rgba8UnormSrgb
            | wgpu::TextureFormat::Rgba16Float
            | wgpu::TextureFormat::Rgba32Float
    )
}

#[cfg(test)]
mod tests {
    use super::is_presentable;
    use std::sync::Arc;

    #[test]
    fn converts_srgb_and_hdr_textures_to_rgba8_display_targets() {
        let gpu = crate::test_utils::get_gpu_context_test();
        let presenter = super::UiTexturePresenter::new(gpu.device);
        let formats = [
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wgpu::TextureFormat::Rgba16Float,
            wgpu::TextureFormat::Rgba32Float,
        ];

        for format in formats {
            let texture = Arc::new(gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("UI Texture Presentation Test Source"),
                size: wgpu::Extent3d {
                    width: 4,
                    height: 4,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            }));
            let view = Arc::new(texture.create_view(&Default::default()));
            let (display, _) = presenter
                .present(
                    gpu.device,
                    gpu.queue,
                    &texture,
                    &view,
                    wgpu::Extent3d {
                        width: 4,
                        height: 4,
                        depth_or_array_layers: 1,
                    },
                    format,
                )
                .expect("supported color texture should be presented");

            assert_eq!(display.format(), wgpu::TextureFormat::Rgba8Unorm);
        }
    }

    #[test]
    fn only_color_texture_formats_are_exposed_as_ui_images() {
        assert!(is_presentable(wgpu::TextureFormat::Rgba8Unorm));
        assert!(is_presentable(wgpu::TextureFormat::Rgba8UnormSrgb));
        assert!(is_presentable(wgpu::TextureFormat::Rgba16Float));
        assert!(is_presentable(wgpu::TextureFormat::Rgba32Float));
        assert!(!is_presentable(wgpu::TextureFormat::Rg32Uint));
        assert!(!is_presentable(wgpu::TextureFormat::Depth32Float));
    }
}
