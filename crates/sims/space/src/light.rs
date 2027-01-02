//! The way of light past everything here. Light has no mass, so it moves nothing,
//! but masses bend it: it goes slower near them, as in glass, by the index
//! n = (1 + x/2)³ / (1 − x/2) with x = Σ GM/rc². Beside one mass at rest that is
//! exact in the metres of this engine. Beside many it is right to the first order.
//!
//! Light crosses a scene far sooner than anything in it goes anywhere. So each mass
//! is taken to fly on straight in the meantime, and its speed counts to the first
//! order as well.

use crate::body::{Body, Kind};
use fs_core::V3;
use fs_core::constants::NATURE;

const C: f64 = NATURE.c;
/// Length of a step, as a part of how far the nearest mass is.
const STEP: f64 = 0.04;
/// Light that goes round a hole more often than this has steps for is lost in it.
const MOST: usize = 6000;
/// Where light circles a hole, in GM/c².
const CIRCLE: f64 = 1.866_025_403_784_438_6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// It flies on.
    Away,
    /// It lands on this one.
    On(usize),
    /// It falls into this hole.
    Into(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: V3,
    /// Which way it goes there.
    pub way: V3,
    /// Metres that light through empty space would be ahead by.
    pub behind: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ray {
    pub marks: Vec<Mark>,
    pub end: End,
    /// What it comes closest to, and how far that is from its middle.
    pub nearest: Option<(usize, f64)>,
    /// The part that its angle may be off by, since more than one mass pulls hard.
    pub rough: f64,
}

impl Ray {
    /// Radians between its first way and its last.
    pub fn turned(&self) -> f64 {
        let (Some(a), Some(b)) = (self.marks.first(), self.marks.last()) else { return 0.0 };
        fs_core::math::atan2(a.way.cross(b.way).length(), a.way.dot(b.way))
    }
}

pub struct Mass {
    pub body: Body,
    pub at: V3,
    pub velocity: V3,
}

/// Follow light that would pass `through` this way if nothing bent it, from `back`
/// metres before that to `ahead` metres behind. The masses are where they are when it
/// passes there.
pub fn ray(all: &[Option<Mass>], bends: bool, through: V3, way: V3, back: f64, ahead: f64) -> Ray {
    let way = way.normalize_or(V3::X);
    let all: Vec<(usize, &Mass)> =
        all.iter().enumerate().filter_map(|(i, m)| Some((i, m.as_ref()?))).collect();
    let deep = |m: &Mass| if bends { NATURE.g * m.body.mass / (C * C) } else { 0.0 };
    // Seconds before or after it passes `through` give where a mass is.
    let place = |m: &Mass, s: f64| m.at + m.velocity * (s / C);
    // How fast its way turns for each metre, and how much later it gets.
    let look = |at: V3, n: V3, s: f64| {
        let (mut x, mut slope) = (0.0, V3::ZERO);
        for (_, m) in &all {
            let k = deep(m);
            if k > 0.0 {
                let r = at - place(m, s);
                let d = r.length();
                let one = k / d * (1.0 - 2.0 * n.dot(m.velocity) / C);
                x += one;
                slope -= r * (one / (d * d));
            }
        }
        let x = x.min(1.99);
        let (up, down) = (1.0 + 0.5 * x, 1.0 - 0.5 * x);
        let turn = slope * (1.5 / up + 0.5 / down);
        // n − 1, without losing what is small.
        let late = (x * (2.0 + 0.75 * x + 0.125 * x * x)) / down;
        (turn - n * n.dot(turn), late)
    };
    let (mut at, mut n, mut s, mut behind) = (through - way * back, way, -back, 0.0);
    let mut out = Ray { marks: vec![Mark { at, way: n, behind }], end: End::Away, nearest: None, rough: 0.0 };
    while s < ahead {
        if out.marks.len() > MOST {
            out.end = out.nearest.map_or(End::Away, |x| End::Into(x.0));
            break;
        }
        let far = |(_, m): &(usize, &Mass)| (at - place(m, s)).length().max(m.body.radius);
        let h = (STEP * all.iter().map(far).fold(back.max(ahead), f64::min))
            .min(ahead - s)
            .max(1e-12 * (back + ahead));
        let half = 0.5 * h;
        let (a, la) = look(at, n, s);
        let nb = n + a * half;
        let (b, lb) = look(at + n * half, nb, s + half);
        let nc = n + b * half;
        let (c, lc) = look(at + nb * half, nc, s + half);
        let nd = n + c * h;
        let (d, ld) = look(at + nc * h, nd, s + h);
        let from = at;
        at += (n + (nb + nc) * 2.0 + nd) * (h / 6.0);
        n = (n + (a + (b + c) * 2.0 + d) * (h / 6.0)).normalize();
        s += h;
        // It is late because it goes slower, and because its way is longer.
        let aside = n - way;
        behind += h * ((la + 2.0 * (lb + lc) + ld) / 6.0 + 0.5 * aside.length_squared());
        out.marks.push(Mark { at, way: n, behind });
        let mut deepest = [0.0f64; 2];
        for (i, m) in &all {
            // The closest point of this step.
            let r = from - place(m, s);
            let t = (-r.dot(at - from) / (at - from).length_squared()).clamp(0.0, 1.0);
            let near = (r + (at - from) * t).length();
            if out.nearest.is_none_or(|x| near < x.1) {
                out.nearest = Some((*i, near));
            }
            let x = deep(m) / near;
            deepest = if x > deepest[0] { [x, deepest[0]] } else { [deepest[0], deepest[1].max(x)] };
            if m.body.kind == Kind::Hole {
                if bends && near < CIRCLE * deep(m) || !bends && near < m.body.radius {
                    out.end = End::Into(*i);
                }
            } else if near < m.body.radius {
                // It ends at the surface.
                let step = at - from;
                let (p, q) =
                    (r.dot(step) / step.length_squared(), r.length_squared() - m.body.radius * m.body.radius);
                let root = (p * p - q / step.length_squared()).max(0.0).sqrt();
                let mark = out.marks.last_mut().expect("just made");
                mark.at = from + step * (-p - root).clamp(0.0, 1.0);
                out.end = End::On(*i);
            }
        }
        out.rough = out.rough.max(4.0 * (deepest[0] * deepest[1]).sqrt().min(deepest[1]));
        if out.end != End::Away {
            break;
        }
    }
    out
}
