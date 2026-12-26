//! Images: where rays from one point meet again, and what the formula for thin
//! lenses says about it. Lengths are along the axis of the lens or mirror.

use crate::bench::{Bench, Fans, Kind, Thing, Trace};
use crate::material::{AIR, Material};
use fs_core::math::turn;
use fs_core::{V3, v3};

/// A lamp and a lens or mirror that its light reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    pub lamp: usize,
    pub glass: usize,
    /// From the lamp to the lens or mirror. Always in front.
    pub object: f64,
    /// How far the lamp is off the axis.
    pub height: f64,
    /// 1/f, by the lens maker's formula or 2/R.
    pub power: f64,
    /// Half of the height that is lit.
    pub lit: f64,
    /// The light arrives from the thing's own left.
    pub from_left: bool,
    wave: f64,
}

/// An image as the rays make it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// 1/q, below zero for an image on the side where it can only be seen, not
    /// caught on a screen.
    pub inverse: f64,
    /// Where that is on the bench.
    pub at: V3,
}

/// 1/f of a thin lens in air (the lens maker's formula).
pub fn lens_power(bends: [f64; 2], glass: Material, wave: f64) -> f64 {
    (glass.index(wave) / AIR - 1.0) * (bends[0] + bends[1])
}

/// 1/f of any lens or curved mirror, for light from its left.
pub fn power(kind: &Kind, wave: f64, from_left: bool) -> Option<f64> {
    match *kind {
        Kind::Lens { bends, glass, .. } => Some(lens_power(bends, glass, wave)),
        Kind::Mirror { bend, .. } => Some(if from_left { 2.0 * bend } else { -2.0 * bend }),
        _ => None,
    }
}

impl Bench {
    /// Every lamp that shines from one point straight onto a lens or a mirror.
    pub fn focuses(&self, trace: &Trace) -> Vec<Focus> {
        let mut all: Vec<Focus> = vec![];
        for h in &trace.hits {
            let ray = trace.rays[h.came];
            let (lamp, glass) = (&self.things[ray.lamp], &self.things[h.thing]);
            let Kind::Lamp { fan: Fans::Spread { .. }, colour, .. } = lamp.kind else { continue };
            if ray.depth > 0 {
                continue;
            }
            let own = glass.inwards(lamp.at);
            let from_left = own.x < 0.0;
            let wave = colour.waves()[colour.waves().len() / 2];
            let Some(power) = power(&glass.kind, wave, from_left) else { continue };
            // Where it would cross the middle of the lens.
            let way = turn(ray.way, -glass.angle);
            let lit = (own.y - own.x * way.y / way.x).abs();
            match all.iter_mut().find(|f| f.lamp == ray.lamp && f.glass == h.thing) {
                Some(f) => f.lit = f.lit.max(lit),
                None => all.push(Focus {
                    lamp: ray.lamp,
                    glass: h.thing,
                    object: own.x.abs(),
                    height: own.y,
                    power,
                    lit,
                    from_left,
                    wave,
                }),
            }
        }
        for f in &mut all {
            let (Kind::Lens { high, .. } | Kind::Mirror { high, .. }) = self.things[f.glass].kind else {
                continue;
            };
            f.lit = f.lit.min(high * 0.98);
        }
        all
    }

    /// Where two rays from the lamp, which cross the lens this far above and
    /// below its middle, meet again when nothing else is in the way.
    pub fn seen(&self, f: &Focus, high: f64) -> Option<Seen> {
        // Work in the lens's own axes, turned over if need be so that light
        // comes from the left.
        let glass = self.things[f.glass];
        let kind = match glass.kind {
            Kind::Lens { bends: [a, b], high, glass } if !f.from_left => {
                Kind::Lens { bends: [b, a], high, glass }
            }
            Kind::Mirror { bend, high } if !f.from_left => Kind::Mirror { bend: -bend, high },
            k => k,
        };
        let mirror = matches!(kind, Kind::Mirror { .. });
        let alone = Self { things: vec![Thing::new(kind, 0.0, 0.0)], ..self.clone() };
        let from = v3(-f.object, f.height, 0.0);
        let last = |y: f64| {
            let first = alone.pass(from, (v3(0.0, y, 0.0) - from).normalize(), f.wave, mirror)?;
            if mirror { Some(first) } else { alone.pass(first.0, first.1, f.wave, false) }
        };
        let ((a, u), (b, w)) = (last(high)?, last(-high)?);
        let (su, sw) = (u.y / u.x, w.y / w.x);
        let (ya, yb) = (a.y - a.x * su, b.y - b.x * sw);
        // 1/x where they cross, which is fine even when they run side by side.
        let inverse = -(su - sw) / (ya - yb);
        let x = 1.0 / inverse;
        let away = if f.from_left { 1.0 } else { -1.0 };
        let at = glass.outwards(v3(x * away, ya + su * x, 0.0));
        Some(Seen { inverse: if mirror { -inverse } else { inverse }, at })
    }
}

impl Focus {
    /// 1/q from 1/p + 1/q = 1/f.
    pub fn thin(&self) -> f64 {
        self.power - 1.0 / self.object
    }

    /// How much larger 1/q is for rays that cross at this height than for those
    /// near the axis: the first term that the thin formula leaves out
    /// (spherical aberration, third order).
    pub fn blur(&self, kind: &Kind, high: f64) -> f64 {
        let square = high * high;
        match *kind {
            Kind::Mirror { bend, .. } => {
                let bend = if self.from_left { bend } else { -bend };
                let gap = 1.0 / self.object - bend;
                square * bend * gap * gap
            }
            Kind::Lens { bends, glass, .. } => {
                let [a, b] = if self.from_left { bends } else { [bends[1], bends[0]] };
                let n = glass.index(self.wave) / AIR;
                // Written so that it also works where 1/f is zero.
                let (sum, turn) = (a + b, a - b);
                let p = (1.0 / self.object - self.thin()) / (n - 1.0);
                let all = (n + 2.0) / (n - 1.0) * turn * turn
                    + 4.0 * (n + 1.0) * p * turn
                    + (3.0 * n + 2.0) * (n - 1.0) * p * p
                    + n * n * n / (n - 1.0) * sum * sum;
                square * sum * (n - 1.0) * (n - 1.0) / (8.0 * n) * all
            }
            _ => 0.0,
        }
    }

    /// How much larger 1/q is than for a thin lens, near the axis, because a
    /// real lens has a thickness: one face after the other, with the way between
    /// them.
    pub fn thickness(&self, kind: &Kind) -> f64 {
        let Kind::Lens { bends, high, glass } = *kind else { return 0.0 };
        let [a, b] = if self.from_left { bends } else { [bends[1], bends[0]] };
        let [left, right] = Kind::faces([a, b], high);
        let n = glass.index(self.wave) / AIR;
        let first = (n - 1.0) * a - 1.0 / (self.object + left);
        let second = (n - 1.0) * b + first / (1.0 - (right - left) * first / n);
        second / (1.0 + right * second) - self.thin()
    }

    /// Bound on what is still missing from 1/q: higher powers of the height, and
    /// a lamp off the axis. Nothing is known about very steep light.
    pub fn doubt(&self, kind: &Kind, high: f64) -> f64 {
        let (bend, wide) = match *kind {
            Kind::Lens { bends: [a, b], high, .. } => {
                let [left, right] = Kind::faces([a, b], high);
                (a.abs().max(b.abs()), right - left)
            }
            Kind::Mirror { bend, .. } => (bend.abs(), 0.0),
            _ => (0.0, 0.0),
        };
        let p = 1.0 / self.object;
        let tilt = self.height * p;
        let steep = high * (bend + p);
        if steep > 0.32 {
            return f64::INFINITY;
        }
        let blur = self.blur(kind, high).abs();
        let known = blur + self.thickness(kind).abs();
        // Light spreads or closes in between the faces, and so meets the second
        // one at another height.
        let grown = wide * (self.power.abs() + p) * blur;
        1e-9 * p
            + 3.0 * tilt * tilt * (self.power.abs() + p)
            + 4.0 * grown
            + steep * steep * (3.2 * known + 0.3 * steep * steep * bend + 0.03 * (self.power.abs() + p))
    }
}
