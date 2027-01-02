//! Light through a row of polarising filters. It travels along x, so E lies in
//! the plane of y and z. Angles are from y.

use fs_core::constants::NATURE;
use fs_core::math::{TAU, cos, sin};
use fs_core::{Random, V3, v3};

/// Averages of E_y², E_z² and E_y E_z over a long time. Their sum gives the
/// brightness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mean {
    pub yy: f64,
    pub zz: f64,
    pub yz: f64,
}

impl Mean {
    /// As from a lamp: every direction alike.
    pub const MIXED: Self = Self { yy: 0.5, zz: 0.5, yz: 0.0 };

    pub fn along(angle: f64) -> Self {
        let (c, s) = (cos(angle), sin(angle));
        Self { yy: c * c, zz: s * s, yz: c * s }
    }

    pub fn total(&self) -> f64 {
        self.yy + self.zz
    }

    /// How much more there is one way than across it, from 0 to 1.
    pub fn degree(&self) -> f64 {
        let gap = self.yy - self.zz;
        (gap * gap + 4.0 * self.yz * self.yz).sqrt() / self.total()
    }

    /// The direction in which E is strongest.
    pub fn angle(&self) -> f64 {
        fs_core::math::atan2(2.0 * self.yz, self.yy - self.zz) / 2.0
    }

    /// Only the part of E along the filter gets through.
    pub fn through(&self, filter: f64) -> Self {
        let (c, s) = (cos(filter), sin(filter));
        let part = c * c * self.yy + s * s * self.zz + 2.0 * c * s * self.yz;
        let one = Self::along(filter);
        Self { yy: part * one.yy, zz: part * one.zz, yz: part * one.yz }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    /// Along the light's path.
    pub at: f64,
    pub angle: f64,
}

/// One pure tone of the light: how strongly it swings along y and z, and where
/// in its swing it is at time zero.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tone {
    omega: f64,
    size: [f64; 2],
    phase: [f64; 2],
}

/// Light and the filters in its way. Light from a lamp is many tones close
/// together, each with a direction of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    tones: Vec<Tone>,
    /// Direction of light from a laser. `None` for a lamp.
    pub laser: Option<f64>,
    /// From the first that the light meets to the last.
    pub filters: Vec<Filter>,
    h: f64,
    step: u64,
}

impl Row {
    /// Light of mean wavelength `wave`, and `steps` time steps in one swing.
    pub fn new(wave: f64, laser: Option<f64>, filters: Vec<Filter>, steps: u32) -> Self {
        let omega = TAU * NATURE.c / wave;
        let mut dice = Random::new(12);
        // Closer tones make light that keeps its direction for longer.
        let one = |i: u32| Tone {
            omega: omega * (1.0 + 0.012 * (f64::from(i) - 7.5)),
            size: [(1.0 / 16f64).sqrt(); 2],
            phase: [dice.range(0.0, TAU), dice.range(0.0, TAU)],
        };
        let tones = (0..16).map(one).collect();
        let mut row = Self { tones, laser, filters, h: TAU / omega / f64::from(steps), step: 0 };
        row.sort();
        row
    }

    /// Keep the filters in the order in which light meets them.
    pub fn sort(&mut self) {
        self.filters.sort_by(|a, b| a.at.total_cmp(&b.at));
    }

    pub fn step(&mut self) {
        self.step += 1;
    }

    pub fn step_size(&self) -> f64 {
        self.h
    }

    pub fn step_number(&self) -> u64 {
        self.step
    }

    pub fn time(&self) -> f64 {
        self.step as f64 * self.h
    }

    /// E at a place along the path. Its mean square is 1 before the filters.
    pub fn field(&self, x: f64) -> V3 {
        let time = self.time() - x / NATURE.c;
        let mut e = match self.laser {
            Some(angle) => {
                let swing = 2f64.sqrt() * cos(self.tones[8].omega * time);
                v3(0.0, cos(angle), sin(angle)) * swing
            }
            None => {
                let part = |a: usize| -> f64 {
                    self.tones.iter().map(|t| t.size[a] * cos(t.omega * time + t.phase[a])).sum()
                };
                v3(0.0, part(0), part(1))
            }
        };
        for f in self.filters.iter().take_while(|f| f.at < x) {
            let way = v3(0.0, cos(f.angle), sin(f.angle));
            e = way * e.dot(way);
        }
        e
    }

    /// Averages before the first filter, and after each of them.
    pub fn means(&self) -> Vec<Mean> {
        let mut all = vec![self.laser.map_or(Mean::MIXED, Mean::along)];
        for f in &self.filters {
            all.push(all[all.len() - 1].through(f.angle));
        }
        all
    }
}
