//! Sound in a flat room on the graphics card. The processor's `Sheet` is the
//! reference; this follows the same recipe in 32-bit, for grids too large for
//! the processor.

use crate::{Kernel, Slot, storage, uniform};
use bytemuck::{Pod, Zeroable};
use fs_core::math::{PI, exp};
use fs_waves::{COURANT, Room};

/// Steps that fit in one submission.
pub const MOST_STEPS: usize = 64;
const MOST_SPEAKERS: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Settings {
    cells: [u32; 2],
    speakers: u32,
    unused: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Push {
    at: [f32; 2],
    narrow: f32,
    push: f32,
}

pub struct Sound {
    kernel: Kernel,
    cells: [u32; 2],
    dx: f64,
    h: f64,
    step: u64,
    settings: wgpu::Buffer,
    speakers: wgpu::Buffer,
    medium: wgpu::Buffer,
    psi: [wgpu::Buffer; 2],
    rate: wgpu::Buffer,
    /// For each step of a batch, from `psi[0]` to `psi[1]` and back.
    binds: Vec<[wgpu::BindGroup; 2]>,
}

impl Sound {
    /// Silence in this room, with `nx` cells along its first side.
    pub fn new(device: &wgpu::Device, room: &Room, nx: u32) -> Self {
        let dx = room.size[0] / f64::from(nx);
        let cells = [nx, (room.size[1] / dx).round() as u32];
        let count = (cells[0] * cells[1]) as usize;
        let h = COURANT * dx / room.air.speed();
        let module = device.create_shader_module(wgpu::include_wgsl!("sound.wgsl"));
        let slots =
            [Slot::Uniform, Slot::Uniform, Slot::Read, Slot::Read, Slot::Read, Slot::Write, Slot::Write];
        let kernel = Kernel::new(device, &module, "step", [8, 8, 1], &slots);
        let silent = |label| empty(device, label, count);
        let settings = uniform(device, "settings", &Settings::zeroed());
        let speakers = storage(device, "speakers", &[Push::default(); MOST_STEPS * MOST_SPEAKERS]);
        let medium = storage(device, "medium", &medium_of(room, cells, dx, h));
        let (psi, rate) = ([silent("psi"), silent("psi")], silent("rate"));
        let binds = (0..MOST_STEPS as u32).map(|i| {
            let number = uniform(device, "number", &[i, 0, 0, 0]);
            let bind = |a: usize| {
                let buffers = [&settings, &number, &speakers, &medium, &psi[a], &rate, &psi[1 - a]];
                kernel.bind(device, &buffers)
            };
            [bind(0), bind(1)]
        });
        let binds = binds.collect();
        Self { cells, dx, h, step: 0, settings, speakers, medium, psi, rate, binds, kernel }
    }

    pub fn cells(&self) -> [u32; 2] {
        self.cells
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.step
    }

    /// Walls, pockets or edges changed. Speakers are read at every step.
    pub fn change(&self, queue: &wgpu::Queue, room: &Room) {
        let medium = medium_of(room, self.cells, self.dx, self.h);
        queue.write_buffer(&self.medium, 0, bytemuck::cast_slice(&medium));
    }

    /// Back to silence at t = 0.
    pub fn restart(&mut self, encoder: &mut wgpu::CommandEncoder) {
        for b in self.psi.iter().chain([&self.rate]) {
            encoder.clear_buffer(b, 0, None);
        }
        self.step = 0;
    }

    /// Record up to `MOST_STEPS` steps. The commands must be submitted before
    /// this is called again, since the speakers' part is written for one batch.
    pub fn run(
        &mut self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        room: &Room,
        steps: usize,
    ) {
        assert!(steps <= MOST_STEPS, "one batch at a time");
        let speakers = &room.speakers[..room.speakers.len().min(MOST_SPEAKERS)];
        let settings = Settings { cells: self.cells, speakers: speakers.len() as u32, unused: 0 };
        queue.write_buffer(&self.settings, 0, bytemuck::bytes_of(&settings));
        let mut pushes = vec![];
        for i in 0..steps {
            let t = (self.step + i as u64) as f64 * self.h;
            pushes.extend(speakers.iter().map(|s| {
                let (at, radius) = (s.at(t), s.radius / self.dx);
                let place = |x: f64, size: f64| ((x + size / 2.0) / self.dx - 0.5) as f32;
                let each = 3.0 / (PI * s.radius * s.radius) * s.flow_at(t);
                Push {
                    at: [place(at.x, room.size[0]), place(at.y, room.size[1])],
                    narrow: (1.0 / (radius * radius)) as f32,
                    push: (0.5 * self.h * self.h * room.air.bulk * each) as f32,
                }
            }));
        }
        if !pushes.is_empty() {
            queue.write_buffer(&self.speakers, 0, bytemuck::cast_slice(&pushes));
        }
        let mut pass = encoder.begin_compute_pass(&Default::default());
        for i in 0..steps {
            let from = (self.step % 2) as usize;
            self.kernel.run(&mut pass, &self.binds[i][from], [self.cells[0], self.cells[1], 1]);
            self.step += 1;
        }
    }

    /// ψ in pascal seconds, row by row from the lower left.
    pub fn psi(&self) -> &wgpu::Buffer {
        &self.psi[(self.step % 2) as usize]
    }

    /// Less than zero where the pressure is higher. Times −1/h it is the
    /// pressure change in pascals, half a step before now.
    pub fn rate(&self) -> &wgpu::Buffer {
        &self.rate
    }
}

/// Zeros, without a copy of them in memory first.
fn empty(device: &wgpu::Device, label: &str, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: 4 * count as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

fn medium_of(room: &Room, cells: [u32; 2], dx: f64, h: f64) -> Vec<u32> {
    let pack = |x: f64| (x.clamp(0.0, 1.0) * 65535.0).round() as u32;
    let cell = |c: u32| {
        let r = room.middle(dx, (c % cells[0]) as usize, (c / cells[0]) as usize);
        let damping = room.damping(r);
        let left = if damping > 0.0 { exp(-damping * h) } else { 1.0 };
        pack(COURANT * COURANT * room.lightness(r)) | (pack(left) << 16)
    };
    (0..cells[0] * cells[1]).map(cell).collect()
}
