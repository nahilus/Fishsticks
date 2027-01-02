//! Energy and momentum accounts of a whole scene. Every entry is worked out from
//! its own cause; what does not balance is an error, and shows. See
//! docs/engine/ledger.md.

use crate::lab::{Kind, Lab, Motion};
use crate::mesh::{area, middle};
use fs_core::{Id, Sum, V3, VecSum};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Kept as the scene runs, as its starting point measures it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Tally {
    pub stored: f64,
    pub kinetic: f64,
    pub momentum: V3,
    /// Heat made in resistance, I²R.
    pub heat: Sum,
    /// Work by batteries.
    pub battery: Sum,
    /// Work by the hands that lead things along or turn them.
    pub hand: Sum,
    /// Push on free things by what is held, or far away.
    pub impulse: VecSum,
    /// Charge that came onto metal through wires.
    pub charge: Sum,
    /// Charge on each piece of metal at the last whole step.
    pub on_metal: Vec<f64>,
    /// Sizes of all changes, whatever their sign.
    pub moved: f64,
    pub traffic: f64,
}

/// What has happened in the whole scene since the last change by hand, for an
/// observer that nothing pushes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Books {
    pub kinetic: f64,
    /// Kinetic energy now. The others are changes.
    pub kinetic_now: f64,
    pub stored: f64,
    pub heat: f64,
    pub battery: f64,
    pub hand: f64,
    pub momentum: V3,
    pub impulse: V3,
    /// Size of the amounts that should cancel.
    pub energy_scale: f64,
    /// The most that turning in the field from far away can send through the
    /// circuits in one step. Until more than this has flowed, the size of the
    /// accounts says little about how close they should be.
    pub energy_step: f64,
    pub momentum_scale: f64,
    /// All sizes of momentum added up, as they are now.
    pub momentum_now: f64,
}

impl Lab {
    pub(crate) fn kinetic(&self) -> f64 {
        let own = |t: &crate::lab::Thing| match t.motion {
            Motion::Free { p } => self.spacetime.kinetic(p, t.mass),
            Motion::Held { .. } => 0.0,
        };
        self.things.iter().map(own).sum()
    }

    fn kinetic_past(&self, i: usize, v: V3) -> f64 {
        let t = &self.things[i];
        let Motion::Free { p } = t.motion else { return 0.0 };
        self.spacetime.kinetic(self.spacetime.relative_momentum(p, t.mass, v), t.mass)
    }

    pub(crate) fn momentum(&self) -> V3 {
        let own = |t: &crate::lab::Thing| if let Motion::Free { p } = t.motion { p } else { V3::ZERO };
        self.things.iter().map(own).sum()
    }

    /// Energy that depends only on places, charges and currents. Magnets and
    /// steady coils count together with what keeps their current steady.
    pub(crate) fn stored(&self) -> f64 {
        let n = self.things.len();
        let mut sum = 0.0;
        for i in 0..n {
            let t = &self.things[i];
            let (charge, weight) = (t.charge(), self.uniform.g * t.mass);
            sum -= weight.dot(t.at);
            if charge != 0.0 {
                for p in t.pieces(self.fineness) {
                    let (at, q) = (t.at + p.at, p.charge * charge);
                    sum -= q * self.uniform.e.dot(at);
                    // Each pair once, and half of what metal adds.
                    for j in 0..n {
                        let metal = self.things[j].panels() > 0;
                        if metal || (j < i && self.things[j].charge() != 0.0) {
                            sum += if metal { 0.5 } else { 1.0 } * q * self.potential_of(j, at);
                        }
                    }
                }
            }
            for (p, s) in self.sheet_of(i) {
                // The other half: charge on metal, in the whole potential. What
                // comes from far away counts in full.
                let far = -self.uniform.e.dot(middle(p));
                sum += 0.5 * area(p) * s * (self.now.volts[i] + far);
            }
        }
        sum += self.now.magnetic;
        for i in 0..n {
            if self.steady_winding(i) {
                sum -= self.now.current[i] * self.flux_from_steady(i);
            }
        }
        sum
    }

    fn steady_winding(&self, i: usize) -> bool {
        matches!(self.things[i].kind, Kind::Magnet { .. } | Kind::Coil { .. })
    }

    /// Flux through a magnet or steady coil from others of the kind, each pair
    /// once, and from wires and far away.
    fn flux_from_steady(&self, i: usize) -> f64 {
        let mut sum = self.far_flux(i);
        for j in 0..self.things.len() {
            let pair =
                if self.steady_winding(j) { j < i } else { matches!(self.things[j].kind, Kind::Wire { .. }) };
            if pair {
                sum += self.flux_from(i, j);
            }
        }
        sum
    }

    /// Emf²·h / (R + L/h), with the coil at its best angle.
    fn turning_step(&self) -> f64 {
        let own = |i: usize| {
            let Kind::Circuit { radius, turns, ohms, .. } = self.things[i].kind else { return 0.0 };
            let area = PI * radius * radius;
            let emf = turns * area * self.uniform.b.length() * self.spin_of(i).length();
            emf * emf * self.h / (ohms + self.mutual(i, i) / self.h)
        };
        (0..self.things.len()).map(own).sum()
    }

    pub fn books(&self, by: Id) -> Books {
        let v = self.velocity_of(by.0 as usize);
        let t = &self.tally;
        let (momentum, impulse) = (self.momentum() - t.momentum, t.impulse.get());
        let (stored, now) = (self.stored() - t.stored, self.kinetic());
        let kinetic = now - t.kinetic;
        let (heat, battery, hand) = (t.heat.get(), t.battery.get(), t.hand.get());
        let flows = heat.abs() + battery.abs() + hand.abs();
        Books {
            // Another observer finds other amounts of kinetic energy and work.
            kinetic: kinetic - v.dot(momentum),
            kinetic_now: (0..self.things.len()).map(|i| self.kinetic_past(i, v)).sum(),
            stored,
            heat,
            battery,
            hand: hand - v.dot(impulse),
            momentum,
            impulse,
            energy_scale: t.traffic + stored.abs() + flows + v.length() * t.moved,
            energy_step: self.turning_step(),
            momentum_scale: t.moved,
            momentum_now: self
                .things
                .iter()
                .map(|t| if let Motion::Free { p } = t.motion { p.length() } else { 0.0 })
                .sum(),
        }
    }
}

impl Books {
    /// ΔK + ΔU + heat − work. Zero but for error.
    pub fn energy_error(&self) -> f64 {
        self.kinetic + self.stored + self.heat - self.battery - self.hand
    }
}
