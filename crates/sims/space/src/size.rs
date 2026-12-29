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
}

/// Sizes of all effects, in the order of `Effect::ALL`, and of the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sized {
    pub effects: [Size; 8],
    pub others: [Size; 5],
}

/// For each body, by effect.
#[derive(Clone, Copy, Default)]
struct Pulls {
    effects: [f64; 8],
    others: [f64; 5],
    /// Where the strongest pull comes from.
    from: f64,
    strongest: f64,
}

/// How far a steady small push shifts something in this time. At first that is
/// ½at². In an orbit it changes how long each turn takes, and then what it
/// shifts grows with time, not with its square.
fn shift(pull: f64, turning: f64, time: f64) -> f64 {
    let free = 0.5 * pull * time * time;
    if turning * time > 6.0 { free.min(3.0 * pull * time / turning) } else { free }
}

/// `off` are effects that do not act now.
pub fn sizes(bodies: &[Body], at: &[Place], off: Set, time: f64) -> Sized {
    let n = bodies.len();
    let here = |i: &usize| bodies[*i].mass > 0.0;
    let all: f64 = bodies.iter().map(|b| b.mass).sum();
    let drift = at.iter().map(|p| p.push).sum::<V3>() / all;
    let speed = |i: usize| at[i].push / bodies[i].mass - drift;
    let mut depth = vec![0.0; n];
    for a in (0..n).filter(here) {
        for b in (0..n).filter(here).filter(|&b| b != a) {
            depth[a] += NATURE.g * bodies[b].mass / (at[a].at - at[b].at).length();
        }
    }
    let mut pulls = vec![Pulls::default(); n];
    for a in (0..n).filter(here) {
        for b in (0..n).filter(here).filter(|&b| b != a) {
            let (one, two) = (&bodies[a], &bodies[b]);
            let r = (at[a].at - at[b].at).length();
            let (ma, mb) = (one.mass, two.mass);
            let gravity = NATURE.g * mb / (r * r);
            let charge = COULOMB * (one.charge * two.charge).abs() / (ma * r * r);
            let (va, vb) = (speed(a), speed(b));
            let fast = va.length_squared() + vb.length_squared();
            let p = &mut pulls[a];
            let mut add = |e: Effect, x: f64| p.effects[e as usize] += x;
            add(Effect::Gravity, gravity);
            add(Effect::Electric, charge);
            // Largest where one falls straight at the other or passes it.
            let order = (4.0 * fast + 5.0 * (depth[a] + depth[b])) / C2;
            add(Effect::Relativity, gravity * order + charge * 1.5 * fast / C2);
            let q = |i: usize| bodies[i].bulges() * at[i].spin.length_squared();
            add(Effect::Bulge, 3.0 * NATURE.g / (r * r * r * r) * (q(b) + q(a) * mb / ma));
            let spins = [at[a].spin.length(), at[b].spin.length()];
            let with = (va - vb).length();
            let turn = 6.0 * with * (spins[1] + spins[0] * mb / ma) + 3.0 * spins[0] * spins[1] / (ma * r);
            add(Effect::Dragging, NATURE.g / (C2 * r * r * r) * turn);
            let round = (NATURE.g * (ma + mb) / r).sqrt().max(with);
            let x = NATURE.g * (ma + mb) / (r * C2);
            let share = ma * mb / ((ma + mb) * (ma + mb));
            add(Effect::Waves, 6.4 * gravity * share * x * round * round * round / (C2 * NATURE.c));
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
    let mut out = Sized::default();
    for p in pulls.iter().filter(|p| p.strongest > 0.0) {
        let acts = |e: Effect| if off.has(e) { 0.0 } else { p.effects[e as usize] };
        let main = acts(Effect::Gravity) + acts(Effect::Electric);
        let turning = (main / p.from).sqrt();
        let whole = p.effects[0] + p.effects[1];
        let fill = |to: &mut Size, pull: f64| {
            to.pull = to.pull.max(pull);
            to.part = to.part.max(pull / whole);
            to.shift = to.shift.max(shift(pull, turning, time));
        };
        (0..8).for_each(|i| fill(&mut out.effects[i], p.effects[i]));
        (0..5).for_each(|i| fill(&mut out.others[i], p.others[i]));
    }
    out
}
