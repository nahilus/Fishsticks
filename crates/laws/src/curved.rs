//! Laws of space and time that hold in any spacetime, or beside one kind of
//! mass. See docs/laws/relativity.md.

use crate::{Verdict, verdict};
use fs_core::constants::NATURE;
use fs_core::math::{TAU, cos, sin};
use fs_core::spacetime::{Event, Spacetime, gamma_of_speed};
use fs_core::{V3, v3};
use fs_curved::{Frame, Hole, Pair, Path, Space, Star};

const C: f64 = NATURE.c;

/// (cΔt)² − Δr² between two events, in m². Above zero, the first can cause the
/// second.
pub fn interval(a: Event, b: Event) -> f64 {
    let (t, r) = (C * (b.t - a.t), (b.r - a.r).length());
    (t - r) * (t + r)
}

/// Two events, for one observer and for another who moves at `v`.
pub fn check_interval(a: Event, b: Event, v: V3) -> Vec<Verdict> {
    let m = Spacetime::Minkowski { c: C };
    let (a2, b2) = (m.change_observer(a, v), m.change_observer(b, v));
    let (one, other) = (interval(a, b), interval(a2, b2));
    let gamma = gamma_of_speed(v, C);
    let size = C * (a.t.abs() + b.t.abs()) + a.r.length() + b.r.length();
    let tolerance = 1e-13 * gamma * gamma * size * size;
    let mut out = vec![verdict("REL-8", None, other - one, 0.0, tolerance.max(1e-30), "m²")];
    // How far apart in time they are is not the same for both.
    let (t, t2) = (b.t - a.t, b2.t - a2.t);
    let expected = gamma * (t - v.dot(b.r - a.r) / (C * C)) - t;
    let moves = v != V3::ZERO && expected != 0.0;
    let why = moves.then_some(
        "Everyone finds the same time only when they are at rest with each other. Here one flies past the \
         other, so they find different times between the same two events.",
    );
    out.push(verdict("REL-23", why, t2 - t, expected, tolerance.sqrt() / C * 1e-6 + 1e-18, "s"));
    out
}

/// The speed of a flash, for observers who pass each other at `v` (parts of c).
pub fn check_light(space: Space, r: V3, way: V3, v: V3) -> Option<Verdict> {
    let here = Frame::hovering(space, r)?;
    let p = here.momentum(&here.flash(way));
    let speed = here.boosted(v).measure(&p).1.length();
    let gamma = 1.0 / (1.0 - v.length_squared()).sqrt();
    let tolerance = 1e-12 * gamma * gamma;
    Some(verdict("REL-5", None, C * (speed - 1.0), 0.0, C * tolerance, "m/s"))
}

/// Where a star stands for someone who flies at `v` (parts of c), and the colour
/// of its light, by the engine's frames.
pub fn seen(v: V3, star: V3) -> (V3, f64) {
    let rest = Frame::hovering(Space::Flat, V3::ZERO).expect("no gravity here");
    let p = rest.momentum(&rest.flash(-star));
    let (energy, way) = rest.boosted(v).measure(&p);
    (-way, energy)
}

/// A star at an angle `off` from the way ahead, for someone who flies at `v`.
pub fn check_seen(v: f64, off: f64) -> Vec<Verdict> {
    let (way, energy) = seen(v3(v, 0.0, 0.0), v3(cos(off), sin(off), 0.0));
    let says = (cos(off) + v) / (1.0 + v * cos(off));
    let gamma = 1.0 / (1.0 - v * v).sqrt();
    let doppler = gamma * (1.0 + v * cos(off));
    let slack = 1e-13 * gamma * gamma;
    vec![
        verdict("REL-20", None, way.x - says, 0.0, slack, "(cos of the angle)"),
        verdict("WAV-7", None, energy / doppler - 1.0, 0.0, slack * gamma, "of the frequency"),
    ]
}

/// Seconds that a clock with velocity `v` (m/s) gains, for each second, on one
/// that rests at `rest`.
fn gains(star: &Star, rest: V3, r: V3, v: V3) -> f64 {
    star.behind(rest, V3::ZERO) - star.behind(r, v / C)
}

/// Seconds that a clock gains along a path of straight pieces with equal times,
/// over one that stays at `rest`. Each piece is summed by Simpson's rule.
pub fn gained(star: &Star, rest: V3, path: &[V3], piece: f64) -> f64 {
    let one = |w: &[V3]| {
        let v = (w[1] - w[0]) / piece;
        let at = |s: f64| gains(star, rest, w[0] + (w[1] - w[0]) * s, v);
        piece / 6.0 * (at(0.0) + 4.0 * at(0.5) + at(1.0))
    };
    path.windows(2).map(one).sum()
}

/// A free path against the same path bent a little: which clock shows more?
/// `free` are places on it at equal times.
pub fn check_most_time(star: &Star, free: &[V3], piece: f64, tried: &[V3]) -> Verdict {
    let rest = free[0];
    let (best, other) = (gained(star, rest, free, piece), gained(star, rest, tried, piece));
    // Straight pieces in place of a curve lose a little time.
    let gone: f64 =
        free.windows(3).map(|w| (w[2] - w[1] * 2.0 + w[0]).length_squared() / (24.0 * piece * C * C)).sum();
    let attos = 1e18;
    let slack = (2.0 * gone + 1e-9 * best.abs().max(other.abs())) * attos;
    verdict("REL-16", None, (other - best).max(0.0) * attos, 0.0, slack.max(1e-12), "as")
}

/// Two that go straight ahead side by side, `apart` at first, and how far apart
/// they are found to be. `says` is what the curvature makes of it.
pub fn check_neighbours(found: f64, says: f64, apart: f64, size: f64, way: f64) -> Verdict {
    // The rule is for neighbours. It is off by the square of what lies between.
    let near = (apart.max(found) / size) * (1.0 + way / size);
    let tolerance = apart.max(says.abs()) * (near * near + 1e-6);
    verdict("REL-17", None, found - says, 0.0, tolerance, "m")
}

/// Something dropped without a turn, near a hole that spins: how fast it is
/// swept round, by far clocks.
pub fn check_dragging(path: &Path) -> Option<Verdict> {
    let Space::Hole(hole) = path.space else { return None };
    if path.r().z.abs() > 1e-9 * path.distance() || path.fallen() {
        return None;
    }
    let turn = path.x[1] * path.p[2] - path.x[2] * path.p[1];
    let (r, a, m) = (path.distance(), hole.turn(), 0.5 * hole.edge());
    // Something with a turn of its own goes round faster or slower by that.
    if turn.abs() > 1e-6 * m || a == 0.0 {
        return None;
    }
    let u = path.u();
    let flat = path.x[1] * path.x[1] + path.x[2] * path.x[2];
    let round = (path.x[1] * u[2] - path.x[2] * u[1]) / flat;
    let out = (path.x[1] * u[1] + path.x[2] * u[2]) / r;
    let delta = r * r - 2.0 * m * r + a * a;
    let far = u[0] - 2.0 * m * r / delta * out;
    // From angles on the map to those that far clocks count.
    let found = (round + (a / (r * r + a * a) - a / delta) * out) / far;
    let says = 2.0 * m * a * r / (r * r * r * r + a * a * r * r + 2.0 * m * a * a * r);
    let slack = 1e-9 * (says + (a / delta * out / far).abs());
    Some(verdict("REL-18", None, (found - says) * C, 0.0, slack * C, "rad/s"))
}

/// How much faster the lower end of something falls than its upper end, for each
/// metre and second, as found from two free paths.
pub fn check_tide(hole: Hole, r: f64, found: f64, accuracy: f64) -> Verdict {
    let says = 2.0 * hole.pull() / (r * r * r);
    verdict("REL-19", None, found / says - 1.0, 0.0, accuracy, "of the tide")
}

/// The stretch between two that fall side by side from rest, one just above the
/// other, over a short time.
pub fn tide(hole: Hole, r: f64, apart: f64, change: impl Fn(&mut Path)) -> f64 {
    let mut pair = [r - 0.5 * apart, r + 0.5 * apart].map(|r| {
        let mut p = Path::thrown(hole, v3(r, 0.0, 0.0), V3::ZERO);
        change(&mut p);
        p.clock = fs_curved::Clock::Own;
        p.fine = 0.005;
        p
    });
    let time = 0.02 / (hole.pull() / (r * r * r)).sqrt();
    let before = pair[1].distance() - pair[0].distance();
    for p in &mut pair {
        p.advance(time);
    }
    let after = pair[1].distance() - pair[0].distance();
    2.0 * (after / before - 1.0) / (time * time)
}

/// By how much light takes longer, there and back, along x than along y, as a
/// wave of gravity goes by along z. In metres of its way.
pub fn arms(space: Space, long: f64) -> f64 {
    let go = |way: V3| {
        let mut time = 0.0;
        let mut start = 0.0;
        for back in [1.0, -1.0] {
            let from = if back > 0.0 { V3::ZERO } else { way * long };
            let at = [start, from.x, from.y, from.z];
            let here = Frame::moving(space, at, [1.0, 0.0, 0.0, 0.0]);
            let mut p = Path::sent(&here, here.flash(way * back), true);
            // Things that rest keep their places on this map, so light has to
            // come as far as `long`.
            let mut far = 0.0;
            while far < long {
                let step = (long - far).min(long / 64.0);
                p.advance(step / C);
                far = (p.r() - from).dot(way * back);
                if long - far < 1e-9 * long {
                    break;
                }
            }
            // The last bit, at the speed of light.
            time += p.x[0] - start + (long - far);
            start = p.x[0];
        }
        time
    };
    go(V3::X) - go(V3::Y)
}

/// A long wave of gravity: each arm is stretched by half of h.
pub fn check_ripple(space: Space, long: f64) -> Option<Verdict> {
    let Space::Wave { size, length } = space else { return None };
    // h at the moments when light is on its way, averaged.
    let k = TAU / length;
    let mean = size * (1.0 - cos(k * 2.0 * long)) / (k * 2.0 * long);
    let says = 2.0 * long * mean;
    let slack = size * long * (size + (k * long) * 1e-3 + 1e-6) + 1e-12 * long;
    Some(verdict("REL-21", None, arms(space, long) - says, 0.0, slack, "m"))
}

/// Two that circle: what their orbit lost is what the waves took.
pub fn check_pair(start: &Pair, now: &Pair) -> Verdict {
    let lost = start.energy() - now.energy();
    let slack = 1e-4 * now.sent.abs() + 1e-12 * now.energy().abs();
    verdict("REL-22", None, lost - (now.sent - start.sent), 0.0, slack, "J")
}
