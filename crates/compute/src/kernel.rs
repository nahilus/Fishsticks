//! A compute shader with its buffers in order.

use bytemuck::Pod;
use wgpu::util::DeviceExt;

/// What a shader does with the buffer at one `@binding`, in `@group(0)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// `var<uniform>`
    Uniform,
    /// `var<storage, read>`
    Read,
    /// `var<storage, read_write>`
    Write,
}

/// One entry point of a shader, ready to run.
pub struct Kernel {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    group: [u32; 3],
}

impl Kernel {
    /// `group` must be the entry point's `@workgroup_size`, and `slots` its
    /// bindings in order from 0.
    pub fn new(
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        entry: &str,
        group: [u32; 3],
        slots: &[Slot],
    ) -> Self {
        let entries: Vec<_> = (0..).zip(slots).map(|(i, s)| layout_entry(i, *s)).collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(entry),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(entry),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(&pipeline_layout),
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        });
        Self { pipeline, layout, group }
    }

    pub fn bind(&self, device: &wgpu::Device, buffers: &[&wgpu::Buffer]) -> wgpu::BindGroup {
        let entries: Vec<_> = (0..)
            .zip(buffers)
            .map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() })
            .collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries,
        })
    }

    /// Run once for each of `items`, such as the cells of a grid. The shader
    /// must ignore calls beyond the end, since whole groups are run. Runs in one
    /// pass happen in order, and each sees what the one before it wrote.
    pub fn run(&self, pass: &mut wgpu::ComputePass<'_>, buffers: &wgpu::BindGroup, items: [u32; 3]) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, buffers, &[]);
        let count = |i: usize| items[i].div_ceil(self.group[i]);
        pass.dispatch_workgroups(count(0), count(1), count(2));
    }
}

fn layout_entry(binding: u32, slot: Slot) -> wgpu::BindGroupLayoutEntry {
    let ty = match slot {
        Slot::Uniform => wgpu::BufferBindingType::Uniform,
        Slot::Read => wgpu::BufferBindingType::Storage { read_only: true },
        Slot::Write => wgpu::BufferBindingType::Storage { read_only: false },
    };
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

/// A buffer that shaders can read and write, and that can be copied to and from.
pub fn storage<T: Pod>(device: &wgpu::Device, label: &str, contents: &[T]) -> wgpu::Buffer {
    let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC;
    filled(device, label, bytemuck::cast_slice(contents), usage)
}

/// A small block of settings, the same for every call of a run.
pub fn uniform<T: Pod>(device: &wgpu::Device, label: &str, contents: &T) -> wgpu::Buffer {
    let usage = wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST;
    filled(device, label, bytemuck::bytes_of(contents), usage)
}

fn filled(device: &wgpu::Device, label: &str, contents: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents, usage })
}
