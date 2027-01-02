//! Heat in a flat plate: ∂T/∂t = ∇·(k∇T)/(ρc), on square cells.
//!
//! Each step finds the temperatures at its end (backward Euler), which can never
//! make a new hottest or coldest spot. Energy then moves between neighbours by
//! the flow k A ΔT/Δx, out of one and into the other.

use fs_core::Sum;
use fs_core::math::ln;

/// What a solid does with heat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub name: &'static str,
    /// k, in W/(m·K).
    pub conductivity: f64,
    /// ρc, in J/(m³·K).
    pub capacity: f64,
}

/// Near room temperature.
pub const SOLIDS: [Material; 5] = [
    Material { name: "Copper", conductivity: 401.0, capacity: 8960.0 * 385.0 },
    Material { name: "Aluminium", conductivity: 237.0, capacity: 2700.0 * 897.0 },
    Material { name: "Iron", conductivity: 80.0, capacity: 7870.0 * 449.0 },
    Material { name: "Glass", conductivity: 0.8, capacity: 2500.0 * 840.0 },
    Material { name: "Wood", conductivity: 0.12, capacity: 600.0 * 1700.0 },
];

/// Still air, as between things that do not touch.
pub const AIR: Material = Material { name: "Air", conductivity: 0.026, capacity: 1.2 * 1005.0 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    /// No heat passes.
    Insulated,
    /// Kept at this temperature.
    Held(f64),
}

/// Something small and very large in heat, pressed on one cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    pub cell: [usize; 2],
    pub temperature: f64,
}

/// Deliberate bugs, to prove that the laws catch them.
#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sabotage {
    /// Heat arrives in a cell without leaving its neighbour.
    Doubled,
    /// Heat runs from cold to hot.
    Backwards,
}

/// How well a pin touches, in units of the plate's own conductance.
const GRIP: f64 = 8.0;

#[derive(Clone, Debug)]
pub struct Plate {
    n: [usize; 2],
    /// Width of a cell, and thickness of the plate.
    cell: f64,
    depth: f64,
    h: f64,
    steps: u64,
    material: Vec<Material>,
    t: Vec<f64>,
    before: Vec<f64>,
    /// Left, right, bottom, top.
    edges: [Edge; 4],
    pins: Vec<Pin>,
    /// Heat in through each edge, and through the pins, since the start.
    through: [f64; 4],
    pinned: f64,
    /// The same divided by the temperature it came from.
    over_t: f64,
    /// Power in through each edge during the last step.
    power: [f64; 4],
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

impl Plate {
    /// `n` cells of width `cell`, all at `temperature`, with steps of `h` seconds.
    pub fn new(n: [usize; 2], cell: f64, depth: f64, material: Material, temperature: f64, h: f64) -> Self {
        let total = n[0] * n[1];
        Self {
            n,
            cell,
            depth,
            h,
            steps: 0,
            material: vec![material; total],
            t: vec![temperature; total],
            before: vec![temperature; total],
            edges: [Edge::Insulated; 4],
            pins: vec![],
            through: [0.0; 4],
            pinned: 0.0,
            over_t: 0.0,
            power: [0.0; 4],
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    pub fn size(&self) -> [usize; 2] {
        self.n
    }

    pub fn cell(&self) -> f64 {
        self.cell
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.steps
    }

    fn index(&self, x: usize, y: usize) -> usize {
        y * self.n[0] + x
    }

    pub fn temperature(&self, x: usize, y: usize) -> f64 {
        self.t[self.index(x, y)]
    }

    pub fn material(&self, x: usize, y: usize) -> Material {
        self.material[self.index(x, y)]
    }

    pub fn set_temperature(&mut self, x: usize, y: usize, t: f64) {
        let i = self.index(x, y);
        (self.t[i], self.before[i]) = (t, t);
    }

    pub fn set_material(&mut self, x: usize, y: usize, m: Material) {
        let i = self.index(x, y);
        self.material[i] = m;
    }

    pub fn edges(&self) -> [Edge; 4] {
        self.edges
    }

    pub fn set_edge(&mut self, edge: usize, to: Edge) {
        self.edges[edge] = to;
    }

    pub fn pins(&self) -> &[Pin] {
        &self.pins
    }

    pub fn pins_mut(&mut self) -> &mut Vec<Pin> {
        &mut self.pins
    }

    /// Conductance between the middles of two neighbours, in W/K.
    fn between(&self, i: usize, j: usize) -> f64 {
        let (a, b) = (self.material[i].conductivity, self.material[j].conductivity);
        self.depth * 2.0 * a * b / (a + b)
    }

    /// From the middle of a cell to an edge half a cell away.
    fn to_edge(&self, i: usize) -> f64 {
        2.0 * self.depth * self.material[i].conductivity
    }

    /// J/K in a cell.
    fn heat_capacity(&self, i: usize) -> f64 {
        self.material[i].capacity * self.cell * self.cell * self.depth
    }

    /// Every pair of neighbours, with the conductance between them.
    fn links(&self) -> Vec<(usize, usize, f64)> {
        let mut out = Vec::with_capacity(2 * self.t.len());
        for y in 0..self.n[1] {
            for x in 0..self.n[0] {
                let i = self.index(x, y);
                if x + 1 < self.n[0] {
                    out.push((i, i + 1, self.between(i, i + 1)));
                }
                if y + 1 < self.n[1] {
                    out.push((i, i + self.n[0], self.between(i, i + self.n[0])));
                }
            }
        }
        out
    }

    /// Cells beside each edge.
    fn beside(&self, edge: usize) -> Vec<usize> {
        let [w, h] = self.n;
        match edge {
            0 => (0..h).map(|y| self.index(0, y)).collect(),
            1 => (0..h).map(|y| self.index(w - 1, y)).collect(),
            2 => (0..w).map(|x| self.index(x, 0)).collect(),
            _ => (0..w).map(|x| self.index(x, h - 1)).collect(),
        }
    }

    /// Contacts with the outside: cell, conductance, temperature, and which edge
    /// (4 for a pin).
    fn contacts(&self) -> Vec<(usize, f64, f64, usize)> {
        let mut out = vec![];
        for (e, edge) in self.edges.iter().enumerate() {
            if let Edge::Held(t) = *edge {
                out.extend(self.beside(e).into_iter().map(|i| (i, self.to_edge(i), t, e)));
            }
        }
        for p in &self.pins {
            let i = self.index(p.cell[0], p.cell[1]);
            out.push((i, GRIP * self.to_edge(i), p.temperature, 4));
        }
        out
    }

    pub fn step(&mut self) {
        let (links, contacts) = (self.links(), self.contacts());
        let end = self.solve(&links, &contacts);
        self.before.clone_from(&self.t);
        // What leaves one cell enters the next, so nothing is lost in between.
        let mut gained = vec![0.0; self.t.len()];
        for &(i, j, g) in &links {
            #[allow(unused_mut)]
            let mut q = self.h * g * (end[j] - end[i]);
            #[cfg(feature = "sabotage")]
            match self.sabotage {
                Some(Sabotage::Doubled) if i == 0 => gained[i] += q,
                Some(Sabotage::Backwards) => q *= -0.1,
                _ => {}
            }
            gained[i] += q;
            gained[j] -= q;
        }
        self.power = [0.0; 4];
        for (i, g, t, edge) in contacts {
            let p = g * (t - end[i]);
            gained[i] += p * self.h;
            self.over_t += p * self.h / t;
            if edge < 4 {
                self.power[edge] += p;
                self.through[edge] += p * self.h;
            } else {
                self.pinned += p * self.h;
            }
        }
        for (i, q) in gained.into_iter().enumerate() {
            self.t[i] += q / self.heat_capacity(i);
        }
        self.steps += 1;
    }

    pub fn run(&mut self, steps: u64) {
        for _ in 0..steps {
            self.step();
        }
    }

    /// Temperatures at the end of the step: (C/h + G) T = C/h T₀ + G_out T_out,
    /// by conjugate gradients.
    fn solve(&self, links: &[(usize, usize, f64)], contacts: &[(usize, f64, f64, usize)]) -> Vec<f64> {
        let n = self.t.len();
        let mut own: Vec<f64> = (0..n).map(|i| self.heat_capacity(i) / self.h).collect();
        let mut right: Vec<f64> = (0..n).map(|i| own[i] * self.t[i]).collect();
        for &(i, g, t, _) in contacts {
            own[i] += g;
            right[i] += g * t;
        }
        let times = |v: &[f64]| {
            let mut out: Vec<f64> = own.iter().zip(v).map(|(a, x)| a * x).collect();
            for &(i, j, g) in links {
                let q = g * (v[i] - v[j]);
                out[i] += q;
                out[j] -= q;
            }
            out
        };
        // Dividing by the diagonal evens out copper beside wood.
        let mut scale = own.clone();
        for &(i, j, g) in links {
            scale[i] += g;
            scale[j] += g;
        }
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        let mut t = self.t.clone();
        let mut left: Vec<f64> = right.iter().zip(times(&t)).map(|(b, a)| b - a).collect();
        let eased = |r: &[f64]| r.iter().zip(&scale).map(|(r, s)| r / s).collect::<Vec<f64>>();
        let mut z = eased(&left);
        let mut way = z.clone();
        let mut size = dot(&left, &z);
        let good = 1e-26 * dot(&right, &eased(&right));
        for _ in 0..4 * n {
            if size <= good {
                break;
            }
            let pushed = times(&way);
            let a = size / dot(&way, &pushed);
            for i in 0..n {
                t[i] += a * way[i];
                left[i] -= a * pushed[i];
            }
            z = eased(&left);
            let new = dot(&left, &z);
            let b = new / size;
            size = new;
            for i in 0..n {
                way[i] = z[i] + b * way[i];
            }
        }
        t
    }

    // ---- what the laws read

    /// Internal energy, counted from absolute zero as if ρc never changed.
    pub fn energy(&self) -> f64 {
        let mut sum = Sum::default();
        (0..self.t.len()).for_each(|i| sum.add(self.heat_capacity(i) * self.t[i]));
        sum.get()
    }

    /// Entropy, up to a constant: ΔS = ∫C dT/T for each cell.
    pub fn entropy(&self) -> f64 {
        let mut sum = Sum::default();
        (0..self.t.len()).for_each(|i| sum.add(self.heat_capacity(i) * ln(self.t[i])));
        sum.get()
    }

    /// Heat in from outside since the start, and the same divided by the
    /// temperature it came from.
    pub fn heat(&self) -> (f64, f64) {
        (self.through.iter().sum::<f64>() + self.pinned, self.over_t)
    }

    /// Power in through an edge in the last step.
    pub fn power(&self, edge: usize) -> f64 {
        self.power[edge]
    }

    /// Power in now through one cell of an edge, counted from the left or from
    /// the bottom.
    pub fn power_at(&self, edge: usize, along: usize) -> f64 {
        let Edge::Held(t) = self.edges[edge] else { return 0.0 };
        let i = self.beside(edge)[along];
        self.to_edge(i) * (t - self.t[i])
    }

    /// Hottest and coldest cell.
    pub fn range(&self) -> (f64, f64) {
        self.t.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &t| (a.min(t), b.max(t)))
    }

    /// For a plate whose left and right edges are held, with nothing else
    /// touching it, and either layers that run from bottom to top or bars that run
    /// from left to right: the thermal resistance between those edges, and how
    /// much of the power that enters on the left is still warming the plate, seen
    /// at the left edge.
    pub fn resistance(&self) -> Option<(f64, f64)> {
        let held = |e: usize| matches!(self.edges[e], Edge::Held(_));
        let row = |x: usize| (0..self.n[1]).map(move |y| (x, y));
        let layered = (0..self.n[0]).all(|x| row(x).all(|(x, y)| self.material(x, y) == self.material(x, 0)));
        // Side by side, bars that are each of one kind all fall evenly from end to
        // end, so nothing flows between them once they are steady.
        let bars = (0..self.n[1]).all(|y| (0..self.n[0]).all(|x| self.material(x, y) == self.material(0, y)));
        if !(held(0) && held(1) && !held(2) && !held(3) && self.pins.is_empty() && (layered || bars)) {
            return None;
        }
        // Between the left edge, the middles of the layers, and the right edge.
        let all = |g: &dyn Fn(usize) -> f64| 1.0 / (0..self.n[1]).map(g).sum::<f64>();
        let mut gaps = vec![all(&|y| self.to_edge(self.index(0, y)))];
        for x in 1..self.n[0] {
            gaps.push(all(&|y| self.between(self.index(x - 1, y), self.index(x, y))));
        }
        gaps.push(all(&|y| self.to_edge(self.index(self.n[0] - 1, y))));
        let whole: f64 = gaps.iter().sum();
        let (mut after, mut storing) = (whole, 0.0);
        for (x, gap) in gaps[..self.n[0]].iter().enumerate() {
            after -= gap;
            let warming: f64 = row(x)
                .map(|(x, y)| self.index(x, y))
                .map(|i| self.heat_capacity(i) * (self.t[i] - self.before[i]) / self.h)
                .sum();
            storing += warming * after / whole;
        }
        Some((whole, storing))
    }
}
