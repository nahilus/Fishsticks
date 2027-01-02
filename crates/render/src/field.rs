//! Draws a grid of numbers that is already on the graphics card, without a trip
//! through memory. WebGL2 cannot do this, and there the picture is a texture.

use crate::Colour;
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

/// How to draw it. Lengths are in points, from the top left of the view.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Look {
    /// The grid's lower left corner.
    pub corner: [f32; 2],
    /// Width of a cell.
    pub cell: f32,
    /// The number that has nearly its full colour. Less than zero turns the
    /// colours round.
    pub full: f32,
    /// Of the view.
    pub size: [f32; 2],
    pub cells: [u32; 2],
    pub low: [f32; 4],
    pub zero: [f32; 4],
    pub high: [f32; 4],
}

impl Look {
    pub fn colours(self, low: Colour, zero: Colour, high: Colour) -> Self {
        Self { low: low.0, zero: zero.0, high: high.0, ..self }
    }
}

pub struct Field {
    pipeline: wgpu::RenderPipeline,
    look: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

impl Field {
    /// `values` holds one f32 for each cell, row by row from the lower left.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, values: &wgpu::Buffer) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("field.wgsl"));
        let look = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("look"),
            contents: bytemuck::bytes_of(&Look::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let mut second = entry(1, wgpu::BufferBindingType::Storage { read_only: true });
        second.visibility = wgpu::ShaderStages::FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("field"),
            entries: &[entry(0, wgpu::BufferBindingType::Uniform), second],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("field"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: look.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: values.as_entire_binding() },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("field"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("field"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("pixel"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, look, bind }
    }

    pub fn prepare(&self, queue: &wgpu::Queue, look: &Look) {
        queue.write_buffer(&self.look, 0, bytemuck::bytes_of(look));
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.draw(0..3, 0..1);
    }
}
