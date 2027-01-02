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
    pub fn happen(&self, kinetic: f64, random: &mut Random) -> Option<Vec<Flying>> {
        let (p, e) = total(&self.incoming(kinetic));
        self.happen_with(p, e, random)
    }

    /// The same, with this momentum and energy in all.
    ///
    /// Every way of flying apart that keeps both is as likely as its share of
    /// all of them. The forces at work may prefer some, which is left out, but
    /// for one case: in beta decay, the chance also goes with the energies of
    /// the electron and the neutrino, as Fermi found.
    pub fn happen_with(&self, p: V3, e: f64, random: &mut Random) -> Option<Vec<Flying>> {
        let light: Vec<usize> = (0..self.after.len()).filter(|&i| self.after[i].lepton != [0, 0]).collect();
        let beta = light.len() == 2 && self.after.len() == 3 && self.before[0].baryon > 0;
        if !beta {
            return fly_apart(&self.after, p, e, random);
        }
        let whole = (e * e - p.length_squared()).sqrt();
        let heavy: f64 = self.after.iter().filter(|p| p.lepton == [0, 0]).map(|p| p.mass).sum();
        let most = 0.25 * (whole - heavy) * (whole - heavy);
        for _ in 0..1000 {
            let out = fly_apart(&self.after, V3::ZERO, whole, random)?;
            if random.range(0.0, most) <= light.iter().map(|&i| out[i].energy()).product() {
                return Some(seen_moving(out, p / e));
            }
        }
        fly_apart(&self.after, p, e, random)
    }
}

/// Pieces with this momentum and energy in all, and at random otherwise. `None`
/// if the energy is too low.
pub fn fly_apart(after: &[&'static Particle], p: V3, e: f64, random: &mut Random) -> Option<Vec<Flying>> {
    let whole = (e * e - p.length_squared()).sqrt();
    let masses: Vec<f64> = after.iter().map(|p| p.mass).collect();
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
    let mut out: Vec<Flying> = vec![Flying { what: after[0], p: V3::ZERO }];
    for i in 1..n {
        let size = apart(groups[i], groups[i - 1], masses[i]);
        let up = random.range(-1.0, 1.0);
        let round = random.range(0.0, TAU);
        let flat = (1.0 - up * up).sqrt();
        let way = v3(flat * cos(round), flat * sin(round), up);
        if i == 1 {
            // The first of all may have no mass, and then it is never at rest.
            out[0].p = way * size;
            out.push(Flying { what: after[1], p: -way * size });
            continue;
        }
        let v = way * (size / UNITS.energy(way * size, groups[i - 1]));
        for f in &mut out {
            f.p = UNITS.relative_momentum(f.p, f.what.mass, -v);
        }
        out.push(Flying { what: after[i], p: -way * size });
    }
    Some(seen_moving(out, p / e))
}

/// The same pieces for someone who sees all of them go by at this velocity.
fn seen_moving(mut out: Vec<Flying>, v: V3) -> Vec<Flying> {
    for f in &mut out {
        f.p = UNITS.relative_momentum(f.p, f.what.mass, -v);
    }
    out
}

/// Two that are close and push each other, as they were far apart, if this is their
/// momentum and energy in all.
pub(crate) fn from_far(two: [Flying; 2], p: V3, e: f64) -> Vec<Flying> {
    let v = p / e;
    let whole = (e * e - p.length_squared()).sqrt();
    let [a, b] = two;
    let now = UNITS.relative_momentum(a.p, a.what.mass, v);
    let size = apart(whole, a.what.mass, b.what.mass);
    let way = now.normalize_or(V3::X) * size;
    seen_moving(vec![Flying { p: way, ..a }, Flying { p: -way, ..b }], v)
}

/// Turn what happened so that it lies in the plane of the picture. All ways round
/// are as likely, so this only chooses which ones are shown. It works for up to
/// three pieces from something at rest, and for two from something that moves in
/// the plane. Others stay as they are.
pub fn lay_flat(out: &mut [Flying], random: &mut Random) {
    let (p, e) = total(out);
    let still = p.length() < 1e-9 * e;
    if still && out.len() <= 3 {
        let along = out[0].p.normalize_or(V3::X);
        // The one with the most to the side says where the plane is.
        let side = |f: &Flying| f.p - along * f.p.dot(along);
        let across = out[1..].iter().map(side).max_by(|a, b| a.length().total_cmp(&b.length()));
        let across = across.filter(|a| a.length() > 1e-9 * out[0].p.length());
        let across = across.map_or(V3::ZERO, V3::normalize);
        let angle = random.range(0.0, TAU);
        let (x, y) = (v3(cos(angle), sin(angle), 0.0), v3(-sin(angle), cos(angle), 0.0));
        for f in out {
            f.p = x * f.p.dot(along) + y * f.p.dot(across);
        }
    } else if out.len() == 2 && p.z.abs() < 1e-9 * e {
        let along = p.normalize();
        let across = v3(-along.y, along.x, 0.0) * if random.range(-1.0, 1.0) < 0.0 { -1.0 } else { 1.0 };
        let side = (out[0].p - along * out[0].p.dot(along)).length();
        for (f, s) in out.iter_mut().zip([side, -side]) {
            f.p = along * f.p.dot(along) + across * s;
        }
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
