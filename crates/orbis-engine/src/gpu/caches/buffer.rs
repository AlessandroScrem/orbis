use crate::{
    assets::VertexInstance,
    renderer::{
        render_objects::RenderObjectId,
        uniform::{CameraUniform, GlobalUniform, LightUniform, LightsUniform},
    },
};

use strum::IntoEnumIterator;
use strum_macros::EnumIter;

use wgpu::util::DeviceExt;

use crate::assets::LinesVertexData;
pub const MAX_INSTANCES: usize = 1000;
pub const MAX_LINE_VERTICES: usize = 100000;

const SELECTION_HEADER_SIZE: usize = 2 * size_of::<u32>();
const SELECTION_ID_SIZE: usize = size_of::<[u32; 2]>();
const SELECTION_INITIAL_SIZE: usize = SELECTION_HEADER_SIZE + SELECTION_ID_SIZE;

const RED: [f32; 3] = [1.0, 0.0, 0.0];
const GREEN: [f32; 3] = [0.0, 1.0, 0.0];
const BLUE: [f32; 3] = [0.0, 0.0, 1.0];

type AxisData = [LinesVertexData; 6];

#[rustfmt::skip] 
pub static AXIS_VERICES: AxisData = [
    LinesVertexData{position: [0.0, 0.0, 0.0], color: RED},
    LinesVertexData{position: [10.0, 0.0, 0.0], color: RED},   //X  
    LinesVertexData{position: [0.0, 0.0, 0.0], color: GREEN},
    LinesVertexData{position: [0.0, 10.0, 0.0], color: GREEN}, //Y
    LinesVertexData{position: [0.0, 0.0, 0.0], color: BLUE},
    LinesVertexData{position: [0.0, 0.0, 10.0], color: BLUE},  //Z
];

#[derive(Debug, Clone, Copy, EnumIter)]
pub enum BufferKind {
    Camera,
    Globals,
    Lights,
    Light,
    Axis,
    Instances,
    Lines,
    Selection,
}

impl BufferKind {
    pub const fn buffer_size(kind: BufferKind) -> usize {
        match kind {
            BufferKind::Instances => size_of::<VertexInstance>() * MAX_INSTANCES,
            BufferKind::Lines => size_of::<LinesVertexData>() * MAX_LINE_VERTICES,
            BufferKind::Camera => size_of::<CameraUniform>(),
            BufferKind::Globals => size_of::<GlobalUniform>(),
            BufferKind::Lights => size_of::<LightsUniform>(),
            BufferKind::Light => size_of::<LightUniform>(),
            BufferKind::Axis => size_of::<AxisData>(),
            BufferKind::Selection => SELECTION_INITIAL_SIZE,
        }
    }
}

pub struct BufferCache {
    buffers: Vec<wgpu::Buffer>,
    selection_capacity: usize,
}

impl BufferCache {
    pub fn new(device: &wgpu::Device) -> Self {
        let buffer: Vec<wgpu::Buffer> = BufferKind::iter()
            .map(|kind| Self::create(device, kind))
            .collect();
        Self {
            buffers: buffer,
            selection_capacity: 1,
        }
    }

    pub fn get(&self, kind: BufferKind) -> &wgpu::Buffer {
        &self.buffers[kind as usize]
    }

    pub fn write<T: bytemuck::Pod>(&self, queue: &wgpu::Queue, kind: BufferKind, data: &[T]) {
        let byte_len = std::mem::size_of_val(data);
        let buffer = &self.buffers[kind as usize];

        assert!(
            byte_len <= BufferKind::buffer_size(kind),
            "Data size exceeds buffer:{:?} size",
            kind
        );

        queue.write_buffer(buffer, 0, bytemuck::cast_slice(data));
    }

    pub fn write_selection(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        selected: &[RenderObjectId],
    ) -> bool {
        let required_capacity = selected.len().max(1);
        let mut resized = false;

        if required_capacity > self.selection_capacity {
            let limits = device.limits();
            let max_size =
                (limits.max_storage_buffer_binding_size as u64).min(limits.max_buffer_size);
            let max_capacity = (max_size.saturating_sub(SELECTION_HEADER_SIZE as u64)
                / SELECTION_ID_SIZE as u64) as usize;
            let capacity = required_capacity
                .checked_next_power_of_two()
                .unwrap_or(required_capacity)
                .min(max_capacity);

            assert!(
                capacity >= required_capacity,
                "Selection buffer exceeds the device storage-buffer limit"
            );

            let size = SELECTION_HEADER_SIZE + capacity * SELECTION_ID_SIZE;

            self.buffers[BufferKind::Selection as usize] =
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Selected Objects Storage Buffer"),
                    size: size as u64,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            self.selection_capacity = capacity;
            resized = true;
        }

        let mut data = Vec::with_capacity(2 + selected.len() * 2);
        data.push(u32::try_from(selected.len()).expect("selection count exceeds u32"));
        data.push(0);

        for id in selected {
            data.push(id.0 as u32);
            data.push((id.0 >> 32) as u32);
        }

        queue.write_buffer(
            &self.buffers[BufferKind::Selection as usize],
            0,
            bytemuck::cast_slice(&data),
        );

        resized
    }
}

impl BufferCache {
    fn create(device: &wgpu::Device, kind: BufferKind) -> wgpu::Buffer {
        match kind {
            BufferKind::Camera => device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Camera Uniform Buffer"),
                contents: bytemuck::cast_slice(&[CameraUniform::default()]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }),
            BufferKind::Globals => device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Globals Uniform Buffer"),
                contents: bytemuck::cast_slice(&[GlobalUniform::default()]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }),
            BufferKind::Axis => device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("LineAxis Vertex Buffer"),
                contents: bytemuck::cast_slice(&AXIS_VERICES),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            BufferKind::Lights => device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Lights Uniform Buffer"),
                contents: bytemuck::cast_slice(&[LightsUniform::default()]),
                usage: wgpu::BufferUsages::UNIFORM
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
            }),
            BufferKind::Light => device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Light Uniform Buffer"),
                contents: bytemuck::cast_slice(&[LightUniform::default()]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            }),
            BufferKind::Instances => device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Instance Buffer"),
                size: (std::mem::size_of::<VertexInstance>() * MAX_INSTANCES) as u64, // TODO! dynamic
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            BufferKind::Lines => device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Lines Vertex Buffer"),
                size: (std::mem::size_of::<LinesVertexData>() * MAX_LINE_VERTICES) as u64, // TODO! dynamic
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            BufferKind::Selection => device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Selected Objects Storage Buffer"),
                size: SELECTION_INITIAL_SIZE as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }
}
