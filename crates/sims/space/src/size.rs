//! How large each effect is, from where things are now: the change of speed it
//! gives, in m/s², from its formula. No simulation is needed for that, so it
//! can be asked at every step, also for effects that are off.

use crate::body::{Body, Kind, Place};
use crate::effect::{Effect, Set};
use crate::force::COULOMB;
use fs_core::V3;
use fs_core::constants::NATURE;
use fs_core::math::PI;

const C2: f64 = NATURE.c * NATURE.c;

/// Part of its mass that a star such as the Sun loses in a second: 7 × 10⁻¹⁴ a
/// year as light and 2 × 10⁻¹⁴ as wind.
const FADES: f64 = 3e-21;
/// What pulls things apart for each metre between them: (Ω_Λ − Ω_m/2)H₀².
const GROWS: f64 = 2.6e-36;

/// What is not simulated at all. Its size is known all the same, and counts
/// against what the scene can promise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unmodelled {
    /// The second order beyond Newton.
    Second,
    /// What tides do to the orbits of those that raise them.
    Tides,
    /// The push of a star's light.
    Light,
    /// A star gets lighter as it shines and blows its wind.
    Fading,
    /// The growth of the universe.
    Growth,
}

impl Unmodelled {
    pub const ALL: [Self; 5] = [Self::Second, Self::Tides, Self::Light, Self::Fading, Self::Growth];
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    /// The largest change of speed it gives to anything, in m/s².
    pub pull: f64,
    /// As a part of all that acts on that body.
    pub part: f64,
    /// The furthest it would move anything within the time that was asked for, in
    /// metres.
    pub shift: f64,
    /// The largest shift as a part of what that body may be off.
    pub weight: f64,
}

/// Sizes of all effects, in the order of `Effect::ALL`, and of the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sized {
    pub effects: [Size; 9],
    pub others: [Size; 5],
}

/// What pulls at one body, by effect, in m/s².
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pulls {
    pub effects: [f64; 9],
    pub others: [f64; 5],
    /// Where the strongest pull comes from.
    from: f64,
    strongest: f64,
}

impl Pulls {
    /// How fast it goes round what pulls it most, in radians a second.
    pub fn turning(&self) -> f64 {
        let whole = self.effects[Effect::Gravity as usize] + self.effects[Effect::Electric as usize];
        if self.strongest > 0.0 { (whole / self.from).sqrt() } else { 0.0 }
    }
}

/// How far a steady small push shifts something in this time. At first that is
/// ½at². In an orbit it changes how long each turn takes, and then what it
/// shifts grows with time, not with its square.
pub fn shift(pull: f64, turning: f64, time: f64) -> f64 {
    let free = 0.5 * pull * time * time;
    if turning * time > 6.0 { free.min(3.0 * pull * time / turning) } else { free }
}

/// The pulls at each body. A star has faded for half of `time`.
/// What is switched `off` is not worked out.
pub fn pulls(bodies: &[Body], at: &[Place], off: Set, time: f64) -> Vec<Pulls> {
    let n = bodies.len();
    let g = if off.has(Effect::Gravity) { 0.0 } else { NATURE.g };
    let k = if off.has(Effect::Electric) { 0.0 } else { COULOMB };
    let here = |i: &usize| bodies[*i].mass > 0.0;
    let all: f64 = bodies.iter().map(|b| b.mass).sum();
    let drift = at.iter().map(|p| p.push).sum::<V3>() / all;
    let speed = |i: usize| at[i].push / bodies[i].mass - drift;
    let mut depth = vec![0.0; n];
    for a in (0..n).filter(here) {
        for b in (0..n).filter(here).filter(|&b| b != a) {
            depth[a] += g * bodies[b].mass / (at[a].at - at[b].at).length();
        }
    }
    let mut pulls = vec![Pulls::default(); n];
    for a in (0..n).filter(here) {
        for b in (0..n).filter(here).filter(|&b| b != a) {
            let (one, two) = (&bodies[a], &bodies[b]);
            let r = (at[a].at - at[b].at).length();
            let (ma, mb) = (one.mass, two.mass);
            let gravity = g * mb / (r * r);
            let charge = k * (one.charge * two.charge).abs() / (ma * r * r);
            let (va, vb) = (speed(a), speed(b));
            let fast = va.length_squared() + vb.length_squared();
            let p = &mut pulls[a];
            let mut add = |e: Effect, x: f64| p.effects[e as usize] += x;
            add(Effect::Gravity, gravity);
            add(Effect::Electric, charge);
            let with = (va - vb).length();
            if !off.has(Effect::Relativity) {
                // Largest where one falls straight at the other or passes it.
                let order = (4.0 * fast + 5.0 * (depth[a] + depth[b])) / C2;
                add(Effect::Relativity, gravity * order + charge * 1.5 * fast / C2);
            }
            if !off.has(Effect::Bulge) {
                let q = |i: usize| bodies[i].bulges() * at[i].spin.length_squared();
                add(Effect::Bulge, 3.0 * g / (r * r * r * r) * (q(b) + q(a) * mb / ma));
            }
            if !off.has(Effect::Dragging) {
                let spins = [at[a].spin.length(), at[b].spin.length()];
                let turn =
                    6.0 * with * (spins[1] + spins[0] * mb / ma) + 3.0 * spins[0] * spins[1] / (ma * r);
                add(Effect::Dragging, g / (C2 * r * r * r) * turn);
            }
            if !off.has(Effect::Waves) {
                let round = (g * (ma + mb) / r).sqrt().max(with);
                let x = g * (ma + mb) / (r * C2);
                let share = ma * mb / ((ma + mb) * (ma + mb));
                add(Effect::Waves, 6.4 * gravity * share * x * round * round * round / (C2 * NATURE.c));
            }
            if !off.has(Effect::Air) && two.air > 0.0 {
                let air = two.air_at(r - two.radius);
                let wind = with + at[b].spin.length() / two.moment() * r;
                let slows = 0.5 * one.drag * PI * one.radius * one.radius * wind * wind;
                let lifts = if g > 0.0 { one.room() * two.surface_pull() } else { 0.0 };
                add(Effect::Air, air * (slows + lifts) / ma);
            }
            p.others[0] +=
                10.0 * gravity * ((fast + depth[a] + depth[b]) / C2) * ((fast + depth[a] + depth[b]) / C2);
            let five = |x: f64| x * x * x * x * x;
            let tide = |b: &Body| {
                let soft = if b.kind == Kind::Star || b.kind == Kind::Planet || b.kind == Kind::Dead {
                    b.gives
                } else {
                    0.0
                };
                soft * five(b.radius / r)
            };
            p.others[1] += 6.0 * gravity * (tide(two) * ma / mb + tide(one) * mb / ma);
            p.others[2] += two.light() / (4.0 * PI * r * r * NATURE.c) * PI * one.radius * one.radius / ma;
            if two.kind == Kind::Star {
                p.others[3] += gravity * FADES * 0.5 * time;
            }
            p.others[4] = p.others[4].max(GROWS * r);
            let strong = gravity.max(charge);
            if strong > p.strongest {
                (p.strongest, p.from) = (strong, r);
            }
        }
    }
    pulls
}

/// What these pulls do in this time. `metres` is how far each body may be off,
/// or less if something finer is measured from it: the shifts are parts of that.
pub fn sizes(pulls: &[Pulls], time: f64, metres: &[f64]) -> Sized {
    let mut out = Sized::default();
    for (p, metres) in pulls.iter().zip(metres).filter(|p| p.0.strongest > 0.0) {
        let whole = p.effects[Effect::Gravity as usize] + p.effects[Effect::Electric as usize];
        let turning = p.turning();
        let fill = |to: &mut Size, pull: f64, turning: f64| {
            let shift = shift(pull, turning, time);
            to.pull = to.pull.max(pull);
            to.part = to.part.max(pull / whole);
            to.shift = to.shift.max(shift);
            to.weight = to.weight.max(shift / metres);
        };
        // Waves take energy for good, so what they do keeps adding up.
        let steady = |e: Effect| if e == Effect::Waves { 0.0 } else { turning };
        for e in Effect::ALL {
            fill(&mut out.effects[e as usize], p.effects[e as usize], steady(e));
        }
        (0..5).for_each(|i| fill(&mut out.others[i], p.others[i], turning));
    }
    out
}
