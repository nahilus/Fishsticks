//! What may turn into what, and how it then flies apart.

use crate::particle::Particle;
use fs_core::math::{TAU, cos, sin};
use fs_core::spacetime::Spacetime;
use fs_core::{Random, V3, v3};

/// Energies and masses are in MeV and momenta in MeV/c, so c is 1.
pub const UNITS: Spacetime = Spacetime::Minkowski { c: 1.0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Force {
    /// The strong or the electromagnetic one. They keep strangeness.
    Strong,
    /// The slow one, which may change it by one.
    Weak,
}

/// What a reaction would change that nature never changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    Charge,
    Baryon,
    Electron,
    Muon,
    Strangeness,
    /// A half more or less: no way of flying apart can make up for that.
    Spin,
    /// One thing cannot turn into one other and keep both energy and momentum.
    Momentum,
    /// Too little of it, even at full speed.
    Energy,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reaction {
    /// One that decays, or a beam particle and one that it hits at rest.
    pub before: Vec<&'static Particle>,
    pub after: Vec<&'static Particle>,
}

#[derive(Clone, Copy, Debug)]
pub struct Flying {
    pub what: &'static Particle,
    pub p: V3,
}

impl Flying {
    pub fn energy(&self) -> f64 {
        UNITS.energy(self.p, self.what.mass)
    }

    pub fn kinetic(&self) -> f64 {
        UNITS.kinetic(self.p, self.what.mass)
    }
}

impl Reaction {
    pub fn of(before: &[&str], after: &[&str]) -> Self {
        let read = |ids: &[&str]| {
            let one = |id: &&str| crate::find(id).unwrap_or_else(|| panic!("no particle called {id}"));
            ids.iter().map(one).collect()
        };
        Self { before: read(before), after: read(after) }
    }

    /// After less before, of something that is counted.
    fn change(&self, of: impl Fn(&Particle) -> i32) -> i32 {
        let sum = |all: &[&'static Particle]| all.iter().map(|p| of(p)).sum::<i32>();
        sum(&self.after) - sum(&self.before)
    }

    /// Changes of charge, baryon number, electron number, muon number and
    /// strangeness.
    pub fn changes(&self) -> [i32; 5] {
        [
            self.change(|p| p.charge),
            self.change(|p| p.baryon),
            self.change(|p| p.lepton[0]),
            self.change(|p| p.lepton[1]),
            self.change(|p| p.strange),
        ]
    }

    /// Kaons and the like take part in the weak force only if they must.
    pub fn force(&self) -> Force {
        let any = |f: &dyn Fn(&Particle) -> bool| self.before.iter().chain(&self.after).any(|p| f(p));
        let neutrinos = any(&|p| p.mass == 0.0 && p.lepton != [0, 0]);
        if neutrinos || (self.before.len() == 1 && self.changes()[4].abs() == 1) {
            Force::Weak
        } else {
            Force::Strong
        }
    }

    /// Rest energy that is set free, or that must be paid if below zero.
    pub fn q(&self) -> f64 {
        let sum = |all: &[&'static Particle]| all.iter().map(|p| p.mass).sum::<f64>();
        sum(&self.before) - sum(&self.after)
    }

    /// Least kinetic energy of the beam that can pay for it: at that energy, all
    /// that comes out moves together.
    pub fn threshold(&self) -> f64 {
        let q = self.q();
        if q >= 0.0 || self.before.len() < 2 {
            return 0.0;
        }
        let all: f64 = self.before.iter().chain(&self.after).map(|p| p.mass).sum();
        -q * all / (2.0 * self.before[1].mass)
    }

    /// Everything that forbids it, whatever the beam's energy.
    pub fn wrong(&self) -> Vec<Wrong> {
        let [charge, baryon, electron, muon, strange] = self.changes();
        let mut out = vec![];
        for (change, wrong) in [
            (charge, Wrong::Charge),
            (baryon, Wrong::Baryon),
            (electron, Wrong::Electron),
            (muon, Wrong::Muon),
        ] {
            if change != 0 {
                out.push(wrong);
            }
        }
        if strange.abs() > i32::from(self.force() == Force::Weak) {
            out.push(Wrong::Strangeness);
        }
        if self.before.iter().chain(&self.after).map(|p| p.spin).sum::<u32>() % 2 == 1 {
            out.push(Wrong::Spin);
        }
        if self.after.len() < 2 && self.before != self.after {
            out.push(Wrong::Momentum);
        }
        if self.before.len() < 2 && self.q() <= 0.0 && self.before != self.after {
            out.push(Wrong::Energy);
        }
        out
    }

    /// Those that come in: the first with this kinetic energy along x, the
    /// second at rest.
    pub fn incoming(&self, kinetic: f64) -> Vec<Flying> {
        let one = |(i, what): (usize, &&'static Particle)| {
            let k = if i == 0 && self.before.len() > 1 { kinetic } else { 0.0 };
            Flying { what, p: V3::X * (k * (k + 2.0 * what.mass)).sqrt() }
        };
        self.before.iter().enumerate().map(one).collect()
    }

    /// Let it happen, once. `None` if the energy is too low.
    ///
    /// Every way of flying apart that keeps energy and momentum is as likely as
    /// its share of all of them. The forces at work may prefer some; that is
    /// left out.
    pub fn happen(&self, kinetic: f64, random: &mut Random) -> Option<Vec<Flying>> {
        let (p, e) = total(&self.incoming(kinetic));
        let whole = (e * e - p.length_squared()).sqrt();
        let masses: Vec<f64> = self.after.iter().map(|p| p.mass).collect();
        let free = whole - masses.iter().sum::<f64>();
        let n = masses.len();
        if n < 2 || free <= 0.0 {
            return None;
        }
        // Split off one after the other: pick the masses of what remains, and
        // keep a pick as often as it has room to fly in.
        let mut groups = vec![0.0; n];
        let most: f64 = (1..n)
            .map(|i| {
                let rest: f64 = masses[..i].iter().sum();
                apart(rest + free + masses[i], rest, masses[i])
            })
            .product();
        for _ in 0..100_000 {
            let mut cuts: Vec<f64> = (0..n - 2).map(|_| random.range(0.0, 1.0)).collect();
            cuts.sort_by(f64::total_cmp);
            let mut sum = 0.0;
            for i in 0..n {
                sum += masses[i];
                groups[i] = sum
                    + match i {
                        0 => 0.0,
                        _ if i == n - 1 => free,
                        _ => free * cuts[i - 1],
                    };
            }
            let room: f64 = (1..n).map(|i| apart(groups[i], groups[i - 1], masses[i])).product();
            if random.range(0.0, most) <= room {
                break;
            }
        }
        // Fly apart, each time as seen by the group that breaks up.
        let mut out: Vec<Flying> = vec![Flying { what: self.after[0], p: V3::ZERO }];
        for i in 1..n {
            let size = apart(groups[i], groups[i - 1], masses[i]);
            let up = random.range(-1.0, 1.0);
            let round = random.range(0.0, TAU);
            let flat = (1.0 - up * up).sqrt();
            let way = v3(flat * cos(round), flat * sin(round), up);
            if i == 1 {
                // The first of all may have no mass, and then it is never at rest.
                out[0].p = way * size;
                out.push(Flying { what: self.after[1], p: -way * size });
                continue;
            }
            let v = way * (size / UNITS.energy(way * size, groups[i - 1]));
            for f in &mut out {
                f.p = UNITS.relative_momentum(f.p, f.what.mass, -v);
            }
            out.push(Flying { what: self.after[i], p: -way * size });
        }
        let v = p / e;
        for f in &mut out {
            f.p = UNITS.relative_momentum(f.p, f.what.mass, -v);
        }
        Some(out)
    }
}

/// Momentum and energy of all together.
pub fn total(all: &[Flying]) -> (V3, f64) {
    all.iter().fold((V3::ZERO, 0.0), |(p, e), f| (p + f.p, e + f.energy()))
}

/// Momentum of each half when a mass breaks in two.
fn apart(whole: f64, a: f64, b: f64) -> f64 {
    let (sum, gap) = (a + b, a - b);
    ((whole - sum) * (whole + sum) * (whole - gap) * (whole + gap)).max(0.0).sqrt() / (2.0 * whole)
}
