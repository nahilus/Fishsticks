//! Draws a list of shapes with wgpu. Knows no physics: everything arrives in
//! pixels relative to the camera, already in 32-bit. See docs/app/rendering.md.

mod field;

pub use field::{Field, Look};

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

/// Straight-alpha sRGB colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colour(pub [f32; 4]);

impl Colour {
    pub const NONE: Self = Self([0.0; 4]);

    pub const fn rgb(hex: u32) -> Self {
        Self([
            ((hex >> 16) & 255) as f32 / 255.0,
            ((hex >> 8) & 255) as f32 / 255.0,
            (hex & 255) as f32 / 255.0,
            1.0,
        ])
    }

    pub const fn fade(self, alpha: f32) -> Self {
        let [r, g, b, a] = self.0;
        Self([r, g, b, a * alpha])
    }
}

/// A round-ended bar from `a` to `b`, which may be thicker at one end. With
/// both ends together it is a disc; with the second radius negative, an arrowhead.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Mark {
    a: [f32; 2],
    b: [f32; 2],
    radii: [f32; 2],
    border: f32,
    /// Dash length in pixels, or 0 for a solid bar.
    dash: f32,
    fill: [f32; 4],
    edge: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Corner {
    at: [f32; 2],
    colour: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct View {
    size: [f32; 2],
    /// A crossing of two major grid lines.
    origin: [f32; 2],
    /// Direction of the grid's x axis on screen.
    axis: [f32; 2],
    /// Pixels between major lines.
    major: f32,
    minor_per_major: f32,
    paper: [f32; 4],
    line: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Corners,
    Marks,
}

/// One picture. Pixels, y down, origin at the top left of the view.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    view: View,
    corners: Vec<Corner>,
    marks: Vec<Mark>,
    /// Runs of one kind of shape, each with the count at its end, so that
    /// shapes cover each other in the order they were added.
    runs: Vec<(Kind, u32)>,
}

type P = [f32; 2];

impl Frame {
    pub fn new(size: P, paper: Colour) -> Self {
        let view = View {
            size,
            paper: paper.0,
            major: 1e9,
            minor_per_major: 1.0,
            axis: [1.0, 0.0],
            ..View::default()
        };
        Self { view, ..Self::default() }
    }

    pub fn grid(&mut self, origin: P, axis: P, major: f32, minor_per_major: f32, line: Colour) {
        self.view = View { origin, axis, major, minor_per_major, line: line.0, ..self.view };
    }

    pub fn disc(&mut self, centre: P, radius: f32, fill: Colour, border: f32, edge: Colour) {
        self.mark(centre, centre, [radius, radius], border, 0.0, fill, edge);
    }

    pub fn line(&mut self, a: P, b: P, width: f32, colour: Colour) {
        self.mark(a, b, [width / 2.0; 2], 0.0, 0.0, colour, colour);
    }

    pub fn dashed(&mut self, a: P, b: P, width: f32, dash: f32, colour: Colour) {
        self.mark(a, b, [width / 2.0; 2], 0.0, dash, colour, colour);
    }

    pub fn arrow(&mut self, a: P, b: P, width: f32, dash: f32, colour: Colour) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let length = (dx * dx + dy * dy).sqrt();
        if length < 0.5 {
            return;
        }
        let head = (width * 4.0).min(length * 0.6);
        let neck = [b[0] - dx / length * head, b[1] - dy / length * head];
        self.mark(a, neck, [width / 2.0; 2], 0.0, dash, colour, colour);
        self.mark(neck, b, [head * 0.45, -1.0], 0.0, 0.0, colour, colour);
    }

    /// A filled convex shape.
    pub fn convex(&mut self, points: &[P], colour: Colour) {
        for i in 1..points.len().saturating_sub(1) {
            for at in [points[0], points[i], points[i + 1]] {
                self.corners.push(Corner { at, colour: colour.0 });
            }
        }
        self.extend_run(Kind::Corners, self.corners.len());
    }

    pub fn outline(&mut self, points: &[P], width: f32, colour: Colour) {
        for (i, &p) in points.iter().enumerate() {
            self.line(p, points[(i + 1) % points.len()], width, colour);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn mark(&mut self, a: P, b: P, radii: [f32; 2], border: f32, dash: f32, fill: Colour, edge: Colour) {
        self.marks.push(Mark { a, b, radii, border, dash, fill: fill.0, edge: edge.0 });
        self.extend_run(Kind::Marks, self.marks.len());
    }

    fn extend_run(&mut self, kind: Kind, end: usize) {
        match self.runs.last_mut() {
            Some((k, e)) if *k == kind => *e = end as u32,
            _ => self.runs.push((kind, end as u32)),
        }
    }
}

/// Owns the pipelines and the buffers of the frame being drawn.
pub struct Renderer {
    pub format: wgpu::TextureFormat,
    grid: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    marks: wgpu::RenderPipeline,
    view: wgpu::Buffer,
    bind: wgpu::BindGroup,
    corner_buffer: Growing,
    mark_buffer: Growing,
    runs: Vec<(Kind, u32)>,
}

/// A vertex buffer that is replaced by a larger one when it is too small.
struct Growing(wgpu::Buffer);

impl Growing {
    fn new(device: &wgpu::Device, bytes: u64) -> Self {
        Self(device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shapes"),
            size: bytes,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }))
    }

    fn fill<T: Pod>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, items: &[T]) {
        let bytes: &[u8] = bytemuck::cast_slice(items);
        if bytes.len() as u64 > self.0.size() {
            *self = Self::new(device, (bytes.len() as u64).next_power_of_two());
        }
        queue.write_buffer(&self.0, 0, bytes);
    }
}

impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, samples: u32) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("shapes.wgsl"));
        let view = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("view"),
            contents: bytemuck::bytes_of(&View::default()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("view"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("view"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shapes"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |name: &str, buffers: &[Option<wgpu::VertexBufferLayout<'_>>]| {
            let (vertex, fragment) = (format!("{name}_vertex"), format!("{name}_pixel"));
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(&vertex),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState { count: samples, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(&fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let corner = wgpu::VertexBufferLayout {
            array_stride: size_of::<Corner>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x4],
        };
        let mark = wgpu::VertexBufferLayout {
            array_stride: size_of::<Mark>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4
            ],
        };
        Self {
            format,
            grid: make("grid", &[]),
            solid: make("solid", &[Some(corner)]),
            marks: make("mark", &[Some(mark)]),
            view,
            bind,
            corner_buffer: Growing::new(device, 1 << 14),
            mark_buffer: Growing::new(device, 1 << 16),
            runs: vec![],
        }
    }

    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &Frame) {
        queue.write_buffer(&self.view, 0, bytemuck::bytes_of(&frame.view));
        self.corner_buffer.fill(device, queue, &frame.corners);
        self.mark_buffer.fill(device, queue, &frame.marks);
        self.runs.clone_from(&frame.runs);
    }

    pub fn paint(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_pipeline(&self.grid);
        pass.draw(0..3, 0..1);
        let (mut corners, mut marks) = (0, 0);
        for &(kind, end) in &self.runs {
            match kind {
                Kind::Corners => {
                    pass.set_pipeline(&self.solid);
                    pass.set_vertex_buffer(0, self.corner_buffer.0.slice(..));
                    pass.draw(corners..end, 0..1);
                    corners = end;
                }
                Kind::Marks => {
                    pass.set_pipeline(&self.marks);
                    pass.set_vertex_buffer(0, self.mark_buffer.0.slice(..));
                    pass.draw(0..6, marks..end);
                    marks = end;
                }
            }
        }
    }
}
