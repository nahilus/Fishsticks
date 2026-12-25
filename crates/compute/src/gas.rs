//! A planar gas on the graphics card, for more molecules than the processor can
//! follow. The processor's `Gas` is the reference; this follows the same recipe
//! with 32-bit whole numbers.

use crate::{Kernel, Slot, storage, uniform};
use bytemuck::{Pod, Zeroable};
use fs_core::V3;
use fs_particles::Gas;

/// Units of position in a diameter, and units of momentum in the momentum that
/// crosses one unit of position a step.
const FINE: f64 = 65_536.0;
const FINER: f64 = 256.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Settings {
    size: [i32; 2],
    cells: [u32; 2],
    count: u32,
    finer: f32,
    reach: f32,
    skin: f32,
    pair: f32,
    wall: f32,
    width: [f32; 2],
}

pub struct Crowd {
    settings: Settings,
    /// Metres and kg·m/s in a unit, and the mass of a molecule.
    unit: f64,
    grain: f64,
    mass: f64,
    clear: Kernel,
    drift: Kernel,
    kick: Kernel,
    bind: wgpu::BindGroup,
    places: wgpu::Buffer,
    momenta: wgpu::Buffer,
}

impl Crowd {
    /// Take over from a gas on the processor. It has to be planar, of like
    /// molecules of one atom, in a box that stays as it is.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, gas: &Gas) -> Self {
        assert!(gas.directions() == 2 && gas.partner(0).is_none(), "a planar gas of single atoms");
        let (count, mass, h) = (gas.len(), gas.mass_of(0), gas.step_size());
        assert!((0..count).all(|i| gas.kind(i) == 0), "molecules of one kind");
        let unit = gas.diameter() / FINE;
        let grain = mass * unit / h / FINER;
        let size = [gas.side(0), gas.side(1)].map(|s| s / unit);
        assert!(
            size.iter().all(|&s| s < f64::from(i32::MAX) / 2.0),
            "the box is too large for 32-bit numbers"
        );
        // Cells about as large as the space of two molecules.
        let each = (2.0 * size[0] * size[1] / count as f64).sqrt().max(FINE);
        let cells = size.map(|s| ((s / each) as u32).max(1));
        let half = 0.5 * h / grain;
        let skin = gas.skin() / unit;
        let settings = Settings {
            size: size.map(|s| s.round() as i32),
            cells,
            count: count as u32,
            finer: FINER as f32,
            reach: FINE as f32,
            skin: skin as f32,
            pair: (6.0 * gas.hardness() * half / unit / (FINE * FINE)) as f32,
            wall: (3.0 * gas.hardness() / gas.skin() * half) as f32,
            width: std::array::from_fn(|a| (size[a] / f64::from(cells[a])) as f32),
        };
        let whole = |v: V3, unit: f64| [(v.x / unit).round() as i32, (v.y / unit).round() as i32];
        let r: Vec<_> = (0..count).map(|i| whole(gas.place(i), unit)).collect();
        let p: Vec<_> = (0..count).map(|i| whole(gas.velocity(i) * mass, grain)).collect();
        let module = device.create_shader_module(wgpu::include_wgsl!("gas.wgsl"));
        let slots = [Slot::Uniform, Slot::Write, Slot::Write, Slot::Write, Slot::Write, Slot::Write];
        let kernel = |entry| Kernel::new(device, &module, entry, [64, 1, 1], &slots);
        let (clear, sort, start) = (kernel("clear"), kernel("sort"), kernel("start"));
        let (places, momenta) = (storage(device, "places", &r), storage(device, "momenta", &p));
        let bind = {
            let buffers = [
                &uniform(device, "gas", &settings),
                &places,
                &momenta,
                &storage(device, "push", &vec![[0i32; 2]; count]),
                &storage(device, "first", &vec![0u32; (cells[0] * cells[1]) as usize]),
                &storage(device, "next", &vec![0u32; count]),
            ];
            // Every entry point has the same bindings, so one group serves all.
            clear.bind(device, &buffers)
        };
        let crowd = Self {
            settings,
            unit,
            grain,
            mass,
            clear,
            drift: kernel("drift"),
            kick: kernel("kick"),
            bind,
            places,
            momenta,
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let pass = &mut encoder.begin_compute_pass(&Default::default());
            crowd.clear.run(pass, &crowd.bind, [cells[0] * cells[1], 1, 1]);
            sort.run(pass, &crowd.bind, [count as u32, 1, 1]);
            start.run(pass, &crowd.bind, [count as u32, 1, 1]);
        }
        queue.submit([encoder.finish()]);
        crowd
    }

    pub fn len(&self) -> usize {
        self.settings.count as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn run(&self, pass: &mut wgpu::ComputePass<'_>, steps: u32) {
        let all = [self.settings.count, 1, 1];
        let [w, h] = self.settings.cells;
        for _ in 0..steps {
            self.clear.run(pass, &self.bind, [w * h, 1, 1]);
            self.drift.run(pass, &self.bind, all);
            self.kick.run(pass, &self.bind, all);
        }
    }

    /// Two whole numbers for each molecule, for drawing or reading back. Times
    /// `units()` they are metres, and kg·m/s.
    pub fn places(&self) -> &wgpu::Buffer {
        &self.places
    }

    pub fn momenta(&self) -> &wgpu::Buffer {
        &self.momenta
    }

    pub fn units(&self) -> (f64, f64) {
        (self.unit, self.grain)
    }

    /// Kinetic energy of a molecule from its momentum in units.
    pub fn kinetic(&self, p: [i32; 2]) -> f64 {
        let [x, y] = p.map(|x| f64::from(x) * self.grain);
        (x * x + y * y) / (2.0 * self.mass)
    }
}
