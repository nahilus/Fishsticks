//! Every effect that takes no energy away comes from one energy function H of
//! places x, momenta p and spins S:
//!
//! dx/dt = ∂H/∂p,  dp/dt = −∂H/∂x,  dS/dt = ∂H/∂S × S.
//!
//! So energy, momentum and angular momentum are kept whichever effects are on.
//! The terms beyond Newton are the first order in 1/c² for any number of
//! bodies (Einstein, Infeld and Hoffmann, in the ADM form of Schäfer), Darwin's
//! for charges, those of spin with orbit and spin with spin (Barker and
//! O'Connell), and the quadrupole. What waves of gravity take is the order
//! 1/c⁵ in the form of Burke, Thorne and Schäfer.

use crate::body::{Body, Kind, Place};
use crate::effect::{Effect, Set};
use crate::joint::{Joint, Turns};
use crate::shape::{Contact, Faces, Shape, Spring, contacts, flat_stiffness, round_stiffness};
use fs_core::V3;
use fs_core::constants::{EPSILON_0, NATURE};
use fs_core::math::{PI, ln, pow};

pub const COULOMB: f64 = 1.0 / (4.0 * PI * EPSILON_0);
const C2: f64 = NATURE.c * NATURE.c;
/// Metres a second below which friction fades, so that rolling can settle.
pub const CREEP: f64 = 0.01;

/// Deliberate bugs, so tests can prove that the laws catch them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sabotage {
    /// A bulge pulls, but nothing turns it back.
    NoTorque,
    /// Gravity does not pull itself.
    NoSelf,
    /// Only one of two feels the first order.
    OneSided,
    /// Heat from rubbing is not written down.
    HeatLost,
}

/// How fast everything changes. The last six count what left: heat from
/// bounces, heat from rubbing, energy of waves and their angular momentum.
#[derive(Clone, Debug, Default)]
pub struct Rates {
    pub all: Vec<Place>,
    pub heat: [f64; 2],
    pub waves: f64,
    pub twist: V3,
    /// Of what turns with the two ends of each joint.
    pub hooks: Vec<Turns>,
    pub lies: Vec<Faces>,
    /// Newtons with which each thing that lies still is held, in the order of the joints.
    pub holds: Vec<V3>,
    /// Room to work in.
    contacts: Vec<Contact>,
}

/// Everything at one moment.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub bodies: &'a [Body],
    pub at: &'a [Place],
    pub lies: &'a [Faces],
    pub joints: &'a [Joint],
}

fn g(on: Set) -> f64 {
    if on.has(Effect::Gravity) { NATURE.g } else { 0.0 }
}

fn coulomb(on: Set) -> f64 {
    if on.has(Effect::Electric) { COULOMB } else { 0.0 }
}

/// γ of a momentum.
fn gamma(m: f64, p: V3) -> f64 {
    (1.0 + p.length_squared() / (m * m * C2)).sqrt()
}

/// A symmetric matrix, by its columns.
type Square = [V3; 3];

fn times(q: &Square, v: V3) -> V3 {
    q[0] * v.x + q[1] * v.y + q[2] * v.z
}

/// q += f·(a bᵀ + b aᵀ)/2 without its trace.
fn spread(q: &mut Square, a: V3, b: V3, f: f64) {
    let third = a.dot(b) / 3.0;
    let axes = [V3::X, V3::Y, V3::Z];
    for (i, axis) in axes.into_iter().enumerate() {
        q[i] += (a * b[i] + b * a[i]) * (0.5 * f) - axis * (f * third);
    }
}

/// A body with mass 0 has become part of another, and is passed over.
pub fn rates(scene: &Scene, on: Set, bug: Option<Sabotage>, out: &mut Rates) {
    let Scene { bodies, at, lies, joints } = *scene;
    let n = bodies.len();
    let (g, k) = (g(on), coulomb(on));
    let first = on.has(Effect::Relativity);
    out.all.clear();
    out.all.resize(n, Place::default());
    (out.heat, out.waves, out.twist) = ([0.0; 2], 0.0, V3::ZERO);
    let mut depth = [0.0; 64];
    let depth = &mut depth[..n];
    for a in 0..n {
        let m = bodies[a].mass;
        if m == 0.0 {
            continue;
        }
        out.all[a].at = at[a].push / if first { m * gamma(m, at[a].push) } else { m };
        if first && g > 0.0 {
            for b in 0..a {
                if bodies[b].mass > 0.0 {
                    let d = (at[a].at - at[b].at).length();
                    depth[a] += g * bodies[b].mass / d;
                    depth[b] += g * m / d;
                }
            }
        }
    }
    let mut turns = [V3::ZERO; 64];
    for a in 0..n {
        for b in a + 1..n {
            let (one, two) = (&bodies[a], &bodies[b]);
            let (ma, mb) = (one.mass, two.mass);
            if ma == 0.0 || mb == 0.0 {
                continue;
            }
            let r = at[a].at - at[b].at;
            let d = r.length();
            let r = r / d;
            let (pa, pb) = (at[a].push, at[b].push);
            let (sa, sb) = (at[a].spin, at[b].spin);
            // Newton and Coulomb. `f` is the push on a, and b gets the opposite.
            let charges = k * one.charge * two.charge;
            let mut f = r * ((charges - g * ma * mb) / (d * d));
            if first {
                let (na, nb) = (r.dot(pa), r.dot(pb));
                let across = ((pa - r * na) * nb + (pb - r * nb) * na) / d;
                if g > 0.0 {
                    let half = g / (2.0 * d * C2);
                    let square = 3.0 * mb / ma * pa.length_squared() + 3.0 * ma / mb * pb.length_squared();
                    let all = square - 7.0 * pa.dot(pb) - na * nb;
                    out.all[a].at -= (pa * (6.0 * mb / ma) - pb * 7.0 - r * nb) * half;
                    if bug != Some(Sabotage::OneSided) {
                        out.all[b].at -= (pb * (6.0 * ma / mb) - pa * 7.0 - r * na) * half;
                    }
                    f -= (r * (all / d) + across) * half;
                    if bug != Some(Sabotage::NoSelf) {
                        f += r * (g * ma * mb * (depth[a] + depth[b]) / (d * d * C2));
                    }
                }
                if charges != 0.0 {
                    let half = charges / (2.0 * ma * mb * C2 * d);
                    out.all[a].at -= (pb + r * nb) * half;
                    out.all[b].at -= (pa + r * na) * half;
                    f -= (r * ((pa.dot(pb) + na * nb) / d) - across) * half;
                }
            }
            if on.has(Effect::Bulge) && g > 0.0 {
                for (i, s, m, q) in [(a, sa, mb, one.bulges()), (b, sb, ma, two.bulges())] {
                    if q == 0.0 || s == V3::ZERO {
                        continue;
                    }
                    let (w, ns) = (g * m * q / (2.0 * d * d * d), r.dot(s));
                    let h = w * (3.0 * ns * ns - s.length_squared());
                    f += r * (3.0 * h / d) - (s - r * ns) * (6.0 * w * ns / d);
                    if bug != Some(Sabotage::NoTorque) {
                        turns[i] += (r * (6.0 * ns) - s * 2.0) * w;
                    }
                }
            }
            if on.has(Effect::Dragging) && g > 0.0 && (sa != V3::ZERO || sb != V3::ZERO) {
                let w = g / (C2 * d * d);
                let ua = pa * (1.5 * mb / ma) - pb * 2.0;
                let ub = pb * (1.5 * ma / mb) - pa * 2.0;
                let v = ua.cross(sa) - ub.cross(sb);
                let (ca, cb) = (sa.cross(r), sb.cross(r));
                f -= (v - r * (3.0 * r.dot(v))) * (w / d);
                out.all[a].at += (ca * (1.5 * mb / ma) + cb * 2.0) * w;
                out.all[b].at -= (ca * 2.0 + cb * (1.5 * ma / mb)) * w;
                turns[a] += r.cross(ua) * w;
                turns[b] -= r.cross(ub) * w;
                // Spin with spin.
                let (na, nb) = (r.dot(sa), r.dot(sb));
                let h = 3.0 * na * nb - sa.dot(sb);
                f += (r * h - (sa - r * na) * nb - (sb - r * nb) * na) * (3.0 * w / (d * d));
                turns[a] += (r * (3.0 * nb) - sb) * (w / d);
                turns[b] += (r * (3.0 * na) - sa) * (w / d);
            }
            out.all[a].push += f;
            out.all[b].push -= f;
        }
    }
    for a in 0..n {
        out.all[a].spin = turns[a].cross(at[a].spin);
    }
    if on.has(Effect::Waves) && g > 0.0 {
        waves(bodies, at, g, k, out);
    }
    let turning = |i: usize| bodies[i].turning(at[i].spin, &lies[i]) + turns[i];
    if on.has(Effect::Air) {
        air(bodies, at, turning, g > 0.0, out);
    }
    for j in joints {
        j.pull(bodies, at, turning, on, out);
    }
    touching(scene, on, turning, bug, out);
    crate::rest::carry(scene, turning, out);
    out.hooks.clear();
    out.hooks.extend(joints.iter().map(|j| j.turns(turning)));
    out.lies.clear();
    let with = |i: usize| joints.iter().find(|j| j.rests() && j.a == i).map_or(i, |j| j.b);
    out.lies.extend(lies.iter().enumerate().map(|(i, f)| f.map(|v| turning(with(i)).cross(v))));
}

/// By what part the clock of each goes faster than one far away. It lies on its
/// surface, at a pole, so its own mass counts and its spin does not. This is right to
/// the first order for masses, and to all orders for speed alone.
pub fn clocks(bodies: &[Body], at: &[Place], speeds: &[Place], weighs: bool, out: &mut [f64]) {
    let g = if weighs { NATURE.g } else { 0.0 };
    for (a, one) in bodies.iter().enumerate().filter(|x| x.1.mass > 0.0) {
        out[a] += speeds[a].at.length_squared();
        // Inside a hole no clock stays anywhere.
        if one.kind != Kind::Hole {
            out[a] += 2.0 * g * one.mass / one.radius;
        }
        for (b, two) in bodies.iter().enumerate().take(a).filter(|x| x.1.mass > 0.0) {
            let near = 2.0 * g / (at[a].at - at[b].at).length();
            out[a] += near * two.mass;
            out[b] += near * one.mass;
        }
    }
    for slow in out {
        let x = (*slow / C2).min(1.0);
        *slow = -x / (1.0 + (1.0 - x).sqrt());
    }
}

/// The air of one slows the other, F = ½ρCAv², and lifts it by the weight of the
/// air in its place. It turns with the one it belongs to.
fn air(bodies: &[Body], at: &[Place], turning: impl Fn(usize) -> V3, weighs: bool, out: &mut Rates) {
    for (b, two) in bodies.iter().enumerate().filter(|x| x.1.air > 0.0 && x.1.mass > 0.0) {
        for (a, one) in bodies.iter().enumerate().filter(|x| x.0 != b && x.1.mass > 0.0) {
            let r = at[a].at - at[b].at;
            let d = r.length();
            let thick = two.air_at(d - two.radius);
            if thick == 0.0 {
                continue;
            }
            let wind = out.all[a].at - out.all[b].at - turning(b).cross(r);
            let area = one.area();
            let brake = wind * (-0.5 * thick * one.drag * area * wind.length());
            out.heat[1] -= brake.dot(wind);
            let lift = if weighs { thick * one.room() * two.surface_pull() } else { 0.0 };
            let f = brake + r * (if d > two.radius { lift } else { 0.0 } / d);
            out.all[a].push += f;
            out.all[b].push -= f;
            out.all[b].spin -= r.cross(brake);
        }
    }
}

/// Waves of gravity push back on what makes them, so that they carry off as
/// much as they have: G/5c⁵ times the square of the third rate of change of the
/// quadrupole.
fn waves(bodies: &[Body], at: &[Place], g: f64, k: f64, out: &mut Rates) {
    let all: f64 = bodies.iter().map(|b| b.mass).sum();
    let drift = at.iter().zip(bodies).filter(|x| x.1.mass > 0.0).map(|x| x.0.push).sum::<V3>() / all;
    let speed = |a: usize| at[a].push / bodies[a].mass - drift;
    let (mut second, mut third) = (Square::default(), Square::default());
    let n = bodies.len();
    for a in 0..n {
        if bodies[a].mass == 0.0 {
            continue;
        }
        spread(&mut second, speed(a), speed(a), 2.0 * bodies[a].mass);
        for b in (a + 1..n).filter(|&b| bodies[b].mass > 0.0) {
            let (r, v) = (at[a].at - at[b].at, speed(a) - speed(b));
            let d2 = r.length_squared();
            let w = (g * bodies[a].mass * bodies[b].mass - k * bodies[a].charge * bodies[b].charge)
                / (d2 * d2.sqrt());
            spread(&mut second, r, r, -2.0 * w);
            spread(&mut third, r, v, -8.0 * w);
            spread(&mut third, r, r, 6.0 * w * r.dot(v) / d2);
        }
    }
    let part = NATURE.g / (5.0 * C2 * C2 * NATURE.c);
    for a in 0..n {
        if bodies[a].mass == 0.0 {
            continue;
        }
        out.all[a].at += times(&third, speed(a)) * (4.0 * part);
        for b in (a + 1..n).filter(|&b| bodies[b].mass > 0.0) {
            let r = at[a].at - at[b].at;
            let d2 = r.length_squared();
            let w = (g * bodies[a].mass * bodies[b].mass - k * bodies[a].charge * bodies[b].charge)
                / (d2 * d2.sqrt());
            let to = times(&third, r);
            let f = (to * 2.0 - r * (3.0 * r.dot(to) / d2)) * (2.0 * w * part);
            out.all[a].push += f;
            out.all[b].push -= f;
        }
    }
    out.waves = part * third.iter().map(|c| c.length_squared()).sum::<f64>();
    // ε times second·third, the part of it that is not symmetric.
    for (q, w) in second.iter().zip(&third) {
        out.twist += q.cross(*w) * (2.0 * part);
    }
}

/// How two solids stop each other when they touch.
pub struct Touch {
    /// Their mass as one, m₁m₂/(m₁ + m₂).
    pub mass: f64,
    /// Of what is round, by Hertz.
    round: f64,
    /// Newtons for a metre, where a flat side lies on something.
    pub flat: f64,
    /// Part of the damping after which nothing swings any more.
    part: f64,
    rub: f64,
    /// Newton metres that stop rolling, for each newton of the push.
    rolls: f64,
    /// Metres under which flat sides hardly brake yet, so that a push never jumps.
    soft: f64,
}

/// A tyre and its spring take most of a jolt.
const TYRE: f64 = 0.35;

impl Touch {
    pub fn of(a: &Body, b: &Body) -> Self {
        let l = ln((a.bounce * b.bounce).sqrt().clamp(1e-3, 1.0));
        Self {
            mass: a.mass * b.mass / (a.mass + b.mass),
            round: round_stiffness(a, b),
            flat: flat_stiffness(a, b),
            part: -l / (l * l + PI * PI).sqrt(),
            rub: (a.friction * b.friction).sqrt(),
            rolls: a.rolls.max(b.rolls) * a.radius * b.radius / (a.radius + b.radius),
            soft: 1e-4 * a.reach().min(b.reach()),
        }
    }

    /// Seconds of a bounce of something round at this speed.
    pub fn lasts(&self, v: f64) -> f64 {
        2.94 * pow(self.mass / self.round, 0.4) * pow(v.max(1e-6), -0.2)
    }

    /// The most that a step may be while it is this deep: a swing. The step looks at
    /// the push thirty times on the way, so no bounce slips through, and its error
    /// decides whether it has to be shorter.
    pub fn beat(&self, deep: f64) -> f64 {
        7.0 * (self.mass / (1.5 * self.round * deep.sqrt())).sqrt()
    }

    /// Newtons for a metre, this deep.
    pub fn firm(&self, deep: f64, edges: bool) -> f64 {
        if edges { self.flat } else { 1.5 * self.round * deep.sqrt() }
    }

    /// The same for something with edges, which may rock faster than it bounces.
    pub fn flat_beat(&self) -> f64 {
        0.35 * (self.mass / self.flat).sqrt()
    }

    /// Newtons for a metre a second.
    fn brakes(&self, c: &Contact) -> f64 {
        match c.spring {
            // Tsuji's damping leaves the same part of the speed after any bounce.
            Spring::Round(k) => (5.0f64).sqrt() * self.part * (self.mass * k * c.deep.sqrt()).sqrt(),
            Spring::Flat(k) if c.axle.is_some() => 2.0 * TYRE * k * (self.mass / (4.0 * k)).sqrt(),
            Spring::Flat(k) => {
                let grows = c.deep / (c.deep + self.soft);
                2.0 * self.part * k * (self.mass / self.flat).sqrt() * grows
            }
        }
    }
}

fn touching(scene: &Scene, on: Set, turning: impl Fn(usize) -> V3, bug: Option<Sabotage>, out: &mut Rates) {
    let bodies = scene.bodies;
    let n = bodies.len();
    let mut all = std::mem::take(&mut out.contacts);
    for a in 0..n {
        for b in a + 1..n {
            let (one, two) = (&bodies[a], &bodies[b]);
            if one.mass == 0.0 || two.mass == 0.0 {
                continue;
            }
            contacts([a, b], bodies, scene.at, scene.lies, scene.joints, &mut all);
            if all.is_empty() {
                continue;
            }
            let touch = Touch::of(one, two);
            let (spins, speed) = ([turning(a), turning(b)], out.all[a].at - out.all[b].at);
            for c in &all {
                let arms = c.at;
                let slip = speed + spins[0].cross(arms[0]) - spins[1].cross(arms[1]);
                let away = c.way.dot(slip);
                let mut press = c.push();
                if on.has(Effect::Loss) {
                    let brake = touch.brakes(c);
                    press -= brake * away;
                    out.heat[0] += brake * away * away;
                }
                let mut f = c.way * press;
                if on.has(Effect::Friction) {
                    // Wheels roll freely, and rub only along their axles.
                    let along = c.axle.map_or(slip - c.way * away, |axle| axle * axle.dot(slip));
                    let rub = match (c.axle, one.shape) {
                        (None, _) => touch.rub,
                        (_, Shape::Car { .. }) => one.friction,
                        _ => two.friction,
                    };
                    let rub =
                        along * (-rub * press.max(0.0) / (along.length_squared() + CREEP * CREEP).sqrt());
                    // What is round also bends where it presses, which brakes its rolling.
                    if let (Spring::Round(_), true) = (c.spring, touch.rolls > 0.0) {
                        let w = spins[0] - spins[1];
                        let slow = CREEP * (1.0 / one.radius + 1.0 / two.radius);
                        let turn =
                            w * (-touch.rolls * press.max(0.0) / (w.length_squared() + slow * slow).sqrt());
                        out.all[a].spin += turn;
                        out.all[b].spin -= turn;
                        if bug != Some(Sabotage::HeatLost) {
                            out.heat[1] -= turn.dot(w);
                        }
                    }
                    f += rub;
                    if let (Some(axle), true) = (c.axle, touch.rolls > 0.0) {
                        let ahead = slip - c.way * away - axle * axle.dot(slip);
                        let part = one.rolls.max(two.rolls) * press.max(0.0);
                        let brake = ahead * (-part / (ahead.length_squared() + CREEP * CREEP).sqrt());
                        f += brake;
                        if bug != Some(Sabotage::HeatLost) {
                            out.heat[1] -= brake.dot(ahead);
                        }
                    }
                    if bug != Some(Sabotage::HeatLost) {
                        out.heat[1] -= rub.dot(along);
                    }
                }
                out.all[a].push += f;
                out.all[b].push -= f;
                out.all[a].spin += arms[0].cross(f);
                out.all[b].spin -= arms[1].cross(f);
            }
        }
    }
    out.contacts = all;
}

/// The part of H that is not motion or spin of a body by itself.
pub fn between(scene: &Scene, on: Set) -> f64 {
    let Scene { bodies, at, lies, joints } = *scene;
    let mut touch = vec![];
    let n = bodies.len();
    let (g, k) = (g(on), coulomb(on));
    let first = on.has(Effect::Relativity);
    let mut sum = fs_core::Sum::default();
    let mut depth = vec![0.0; n];
    for a in 0..n {
        for b in a + 1..n {
            let (one, two) = (&bodies[a], &bodies[b]);
            let (ma, mb) = (one.mass, two.mass);
            if ma == 0.0 || mb == 0.0 {
                continue;
            }
            let r = at[a].at - at[b].at;
            let d = r.length();
            let r = r / d;
            let (pa, pb) = (at[a].push, at[b].push);
            let (sa, sb) = (at[a].spin, at[b].spin);
            let charges = k * one.charge * two.charge;
            sum.add((charges - g * ma * mb) / d);
            if first {
                let (na, nb) = (r.dot(pa), r.dot(pb));
                let square = 3.0 * mb / ma * pa.length_squared() + 3.0 * ma / mb * pb.length_squared();
                sum.add(-g / (2.0 * d * C2) * (square - 7.0 * pa.dot(pb) - na * nb));
                sum.add(-charges / (2.0 * ma * mb * C2 * d) * (pa.dot(pb) + na * nb));
                depth[a] += g * mb / d;
                depth[b] += g * ma / d;
            }
            if on.has(Effect::Bulge) && g > 0.0 {
                for (s, m, q) in [(sa, mb, one.bulges()), (sb, ma, two.bulges())] {
                    let ns = r.dot(s);
                    sum.add(g * m * q / (2.0 * d * d * d) * (3.0 * ns * ns - s.length_squared()));
                }
            }
            if on.has(Effect::Dragging) && g > 0.0 {
                let w = g / (C2 * d * d);
                let ua = pa * (1.5 * mb / ma) - pb * 2.0;
                let ub = pb * (1.5 * ma / mb) - pa * 2.0;
                sum.add(w * (sa.cross(r).dot(ua) - sb.cross(r).dot(ub)));
                sum.add(w / d * (3.0 * r.dot(sa) * r.dot(sb) - sa.dot(sb)));
            }
            if on.has(Effect::Air) && g > 0.0 {
                // The push of the air gets less upwards, and that is what lifts.
                for (small, big) in [(one, two), (two, one)].into_iter().filter(|x| x.1.air > 0.0) {
                    let push = big.air_at(d - big.radius) * big.surface_pull() * big.thins;
                    sum.add(push * small.room());
                }
            }
            contacts([a, b], bodies, at, lies, joints, &mut touch);
            touch.iter().for_each(|c| sum.add(c.energy()));
        }
    }
    for (b, d) in bodies.iter().zip(depth) {
        sum.add(0.5 * b.mass * d * d / C2);
    }
    joints.iter().for_each(|j| sum.add(j.energy(at)));
    sum.get()
}

/// Change of the energy of motion and spin, from what changed, so that a pebble
/// beside a planet is not lost in rounding. `lies` is how things lay before, and how
/// they lie now.
pub fn motion_since(bodies: &[Body], from: &[Place], by: &[Place], lies: [&[Faces]; 2], on: Set) -> f64 {
    let mut sum = fs_core::Sum::default();
    for (i, b) in bodies.iter().enumerate().filter(|x| x.1.mass > 0.0) {
        let (from, by) = (&from[i], &by[i]);
        let m = b.mass;
        let square = by.push.dot(from.push * 2.0 + by.push);
        if on.has(Effect::Relativity) {
            sum.add(square / (m * (gamma(m, from.push) + gamma(m, from.push + by.push))));
        } else {
            sum.add(square / (2.0 * m));
        }
        if b.shape.half().is_some() {
            sum.add(b.spinning(from.spin + by.spin, &lies[1][i]));
            sum.add(-b.spinning(from.spin, &lies[0][i]));
        } else {
            sum.add(by.spin.dot(from.spin * 2.0 + by.spin) / (2.0 * b.moment()));
        }
    }
    sum.get()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Kind;
    use fs_core::constants::SUN_MASS;
    use fs_core::v3;

    fn crowd() -> (Vec<Body>, Vec<Place>) {
        let mut bodies = vec![
            Body::new(Kind::Dead, 1.4 * SUN_MASS, 1.2e4),
            Body::hole(3.0 * SUN_MASS),
            Body::new(Kind::Dead, 1.1 * SUN_MASS, 1.2e4),
        ];
        bodies[0].charge = 2e20;
        bodies[1].charge = 1e20;
        bodies[2].charge = -3e20;
        let at = [v3(0.0, 0.0, 0.0), v3(3e5, 1e5, -4e4), v3(-1e5, 2e5, 1.5e5)];
        let v = [v3(1e7, -2e7, 5e6), v3(-1e7, 1e7, 1e7), v3(3e7, 2e7, -1e7)];
        let spin = [v3(1e41, 2e41, 3e41), v3(2e42, -1e42, 1e42), v3(-3e41, 1e41, 1e41)];
        let places = (0..3).map(|i| Place { at: at[i], push: v[i] * bodies[i].mass, spin: spin[i] });
        let places = places.collect();
        (bodies, places)
    }

    /// The formulas for the rates were worked out by hand. Here they are held
    /// against differences of the energy itself.
    #[test]
    fn rates_are_the_slopes_of_one_energy() {
        let (bodies, at) = crowd();
        let zero = vec![Place::default(); 3];
        let lies = [crate::shape::UPRIGHT; 3];
        let scene = |at| Scene { bodies: &bodies, at, lies: &lies, joints: &[] };
        let whole = |p: &[Place], on| {
            between(&Scene { bodies: &bodies, at: p, lies: &lies, joints: &[] }, on)
                + motion_since(&bodies, &zero, p, [&lies, &lies], on)
        };
        let base = Set::NONE.with(Effect::Gravity).with(Effect::Electric);
        for extra in [Effect::Gravity, Effect::Relativity, Effect::Bulge, Effect::Dragging] {
            let on = base.with(extra);
            // Newton's part is far larger, so it is taken away from both.
            let less = if extra == Effect::Gravity { Set::NONE } else { base };
            let (mut with, mut without) = (Rates::default(), Rates::default());
            rates(&scene(&at), on, None, &mut with);
            rates(&scene(&at), less, None, &mut without);
            for i in 0..3 {
                let slope = |step: f64, part: fn(&mut Place) -> &mut V3| {
                    let mut out = V3::ZERO;
                    for axis in [V3::X, V3::Y, V3::Z] {
                        let far = |by: f64| {
                            let mut p = at.clone();
                            *part(&mut p[i]) += axis * by;
                            whole(&p, on) - whole(&p, less)
                        };
                        out += axis
                            * ((8.0 * (far(step) - far(-step)) - far(2.0 * step) + far(-2.0 * step))
                                / (12.0 * step));
                    }
                    out
                };
                let size = |v: V3| v.length();
                let force = -slope(300.0, |p| &mut p.at);
                let found = with.all[i].push - without.all[i].push;
                assert!(size(force - found) < 1e-4 * size(found), "{extra:?} {i} force {force} {found}");
                let speed = slope(1e-2 * size(at[i].push), |p| &mut p.push);
                let found = with.all[i].at - without.all[i].at;
                if extra != Effect::Bulge && extra != Effect::Gravity {
                    assert!(size(speed - found) < 1e-3 * size(found), "{extra:?} {i} speed {speed} {found}");
                }
                let turn = slope(1e-2 * size(at[i].spin), |p| &mut p.spin).cross(at[i].spin);
                let found = with.all[i].spin - without.all[i].spin;
                let least = 1e-3 * size(found) + 1e-9 * size(at[i].spin);
                assert!(size(turn - found) < least, "{extra:?} {i} turn {turn} {found}");
            }
        }
    }
}
