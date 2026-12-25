//! What can be read from the gas. Velocities and energies name who measures
//! them, by that observer's velocity relative to the box.

use crate::Gas;
use crate::gas::{NOBODY, SKIN, WALLS};
use fs_core::{Sum, V3, VecSum, v3};

impl Gas {
    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }

    /// Directions in which molecules can move.
    pub fn directions(&self) -> usize {
        self.dims
    }

    pub fn boltzmann(&self) -> f64 {
        self.constants.k_b
    }

    pub fn diameter(&self) -> f64 {
        self.diameter
    }

    /// Energy that would bring two centres together, in joules. A wall is as hard.
    pub fn hardness(&self) -> f64 {
        self.hardness
    }

    /// Distance at which a wall begins to push.
    pub fn skin(&self) -> f64 {
        SKIN * self.diameter
    }

    /// Length of the box along an axis. The first one ends at the piston.
    pub fn side(&self, axis: usize) -> f64 {
        self.size[axis] as f64 * self.unit
    }

    pub fn divider(&self) -> Option<f64> {
        self.divider.map(|d| d.at as f64 * self.unit)
    }

    pub fn wall_temperature(&self, wall: usize) -> Option<f64> {
        self.warm[wall]
    }

    pub fn pull(&self) -> f64 {
        self.pull
    }

    /// Relative to the lower left corner of the box.
    pub fn place(&self, i: usize) -> V3 {
        let [x, y, z] = self.r[i].map(|x| x as f64 * self.unit);
        v3(x, y, z)
    }

    /// Relative to the box.
    pub fn velocity(&self, i: usize) -> V3 {
        self.momentum_of(i) / self.mass(i)
    }

    fn momentum_of(&self, i: usize) -> V3 {
        let [x, y, z] = self.p[i].map(|x| x as f64 * self.grain);
        v3(x, y, z)
    }

    pub fn kind(&self, i: usize) -> usize {
        self.kind[i] as usize
    }

    pub fn mass_of(&self, i: usize) -> f64 {
        self.mass(i)
    }

    /// Where it was when the divider was put in.
    pub fn from_right(&self, i: usize) -> bool {
        self.right[i]
    }

    pub fn partner(&self, i: usize) -> Option<usize> {
        (self.partner[i] != NOBODY).then(|| self.partner[i] as usize)
    }

    pub fn total_mass(&self) -> f64 {
        (0..self.len()).map(|i| self.mass(i)).sum()
    }

    /// Total momentum, for an observer moving at `by` relative to the box.
    pub fn momentum(&self, by: V3) -> V3 {
        // Whole numbers add up exactly.
        let mut sum = [0i64; 3];
        for p in &self.p {
            (0..3).for_each(|a| sum[a] += p[a]);
        }
        let [x, y, z] = sum.map(|x| x as f64 * self.grain);
        v3(x, y, z) - by * self.total_mass()
    }

    pub fn kinetic_of(&self, i: usize) -> f64 {
        let square: f64 = self.p[i].iter().map(|&x| x as f64 * x as f64).sum();
        square * self.grain * self.grain / (2.0 * self.mass(i))
    }

    /// Kinetic energy of all molecules, for an observer moving at `by`.
    pub fn kinetic(&self, by: V3) -> f64 {
        let mut sum = Sum::default();
        for i in 0..self.len() {
            let away = self.velocity(i) - by;
            sum.add(if by == V3::ZERO {
                self.kinetic_of(i)
            } else {
                0.5 * self.mass(i) * away.length_squared()
            });
        }
        sum.get()
    }

    /// Kinetic and potential energy in the gas's own rest frame.
    pub fn internal(&self) -> f64 {
        let p = self.momentum(V3::ZERO);
        self.kinetic(V3::ZERO) - p.length_squared() / (2.0 * self.total_mass()) + self.potential()
    }

    /// Kelvins, from the mean kinetic energy of an atom in the box's frame.
    pub fn temperature(&self) -> f64 {
        2.0 * self.kinetic(V3::ZERO) / (self.len() * self.dims) as f64 / self.constants.k_b
    }

    /// The same for one kind of molecule.
    pub fn temperature_of(&self, kind: usize) -> f64 {
        let (mut sum, mut count) = (0.0, 0);
        for i in (0..self.len()).filter(|&i| self.kind(i) == kind) {
            (sum, count) = (sum + self.kinetic_of(i), count + 1);
        }
        2.0 * sum / (count * self.dims) as f64 / self.constants.k_b
    }

    /// Heat into the gas since the start.
    pub fn heat(&self) -> f64 {
        self.heat
    }

    pub fn heat_over_temperature(&self) -> f64 {
        self.heat_over_t
    }

    /// Work done on the gas by the piston since the start.
    pub fn work(&self) -> f64 {
        self.work
    }

    /// Impulse on the gas by one wall, along its inward normal.
    pub fn impulse(&self, wall: usize) -> f64 {
        self.impulse[wall] as f64 * self.grain
    }

    /// Impulse on the gas by all walls and the divider.
    pub fn impulse_from_walls(&self) -> V3 {
        let mut sum = VecSum::default();
        let [x, y, z] = self.rubbed.map(|x| x as f64 * self.grain);
        sum.add(v3(x + self.across as f64 * self.grain, y, z));
        for w in 0..WALLS {
            let normal = [V3::X, V3::Y, V3::Z][w / 2];
            sum.add(normal * self.impulse(w) * if w.is_multiple_of(2) { 1.0 } else { -1.0 });
        }
        sum.get()
    }

    /// Impulse of the pull on the gas.
    pub fn impulse_from_pull(&self) -> V3 {
        V3::NEG_Y * (self.fallen as f64 * self.grain)
    }

    /// Entropy in units of k_B, counted by sorting the gas into `parts` cells
    /// along x and `rows` along y, up to a constant that depends only on how
    /// many molecules there are.
    pub fn disorder(&self, parts: usize, rows: usize) -> f64 {
        use fs_core::math::ln;
        let kinds = self.masses.len();
        let mut count = vec![0u32; parts * rows * kinds];
        let index =
            |x: i64, size: i64, n: usize| ((x.max(0) as i128 * n as i128 / size as i128) as usize).min(n - 1);
        for i in 0..self.len() {
            let c = index(self.r[i][0], self.size[0], parts) * rows + index(self.r[i][1], self.size[1], rows);
            count[c * kinds + self.kind(i)] += 1;
        }
        let cell = self.side(0) * self.side(1) / (parts * rows) as f64 / (self.diameter * self.diameter);
        let placing: f64 =
            count.iter().filter(|&&n| n > 0).map(|&n| f64::from(n) * ln(cell / f64::from(n))).sum();
        let moving = (self.len() * self.dims) as f64 / 2.0 * ln(self.temperature());
        placing + moving
    }
}
