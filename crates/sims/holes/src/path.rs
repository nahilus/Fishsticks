//! Following something that falls freely, or a flash of light.
//!
//! In the time of its own clock, a falling thing obeys
//! d²r/dτ² = −(GM/r² + 3GM·L²/c²r⁴), with L = r²dφ/dτ. That is exact, and holds
//! for light too once the first term is left out. What is stepped here is the
//! time t of clocks far away, with dτ/dt = (1 − r_s/r)/E.

use fs_core::V3;
use fs_core::constants::NATURE;
use fs_core::math::{TAU, acos, atan2, cos};

#[cfg(feature = "sabotage")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sabotage {
    /// Newton's gravity, without the term that only Einstein has.
    Newton,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub mass: f64,
}

impl Hole {
    pub fn pull(&self) -> f64 {
        NATURE.g * self.mass
    }

    /// r_s = 2GM/c². Inside, nothing can come back.
    pub fn edge(&self) -> f64 {
        2.0 * self.pull() / (NATURE.c * NATURE.c)
    }

    /// 1 − r_s/r.
    pub fn slow(&self, r: f64) -> f64 {
        1.0 - self.edge() / r
    }
}

/// A thing that falls freely, or a flash of light.
#[derive(Clone, Copy, Debug)]
pub struct Path {
    pub hole: Hole,
    pub r: V3,
    /// dr/dτ: metres for each second of its own clock. For light, only its size
    /// against `keep` means something.
    pub w: V3,
    pub light: bool,
    /// Energy for each kilogram, in units of c². It never changes.
    keep: f64,
    /// Seconds of clocks far away, and how many of them its own clock missed.
    pub t: f64,
    pub behind: f64,
    /// Angle swept in all.
    pub turned: f64,
    /// Closest approaches: how many, and the angles of the first and the last.
    nearest: (u32, f64, f64),
    /// Largest part of a turn, in radians, that one inner step may take.
    pub fine: f64,
    #[cfg(feature = "sabotage")]
    pub sabotage: Option<Sabotage>,
}

/// Closer to the edge than this, far clocks see it stand still.
const FROZEN: f64 = 1e-6;

impl Path {
    /// Something thrown from `r`, with velocity `v` as measured by someone who
    /// hovers there.
    pub fn thrown(hole: Hole, r: V3, v: V3) -> Self {
        let slow = hole.slow(r.length()).sqrt();
        let up = r.normalize();
        let gamma = 1.0 / (1.0 - v.length_squared() / (NATURE.c * NATURE.c)).sqrt();
        let out = up * v.dot(up);
        // Along r, a metre on the map is less than a metre on a ruler.
        Self::new(hole, r, (out * slow + (v - out)) * gamma, false, gamma * slow)
    }

    /// A flash of light that leaves `r` in the direction `way`, as seen there.
    pub fn flash(hole: Hole, r: V3, way: V3) -> Self {
        let slow = hole.slow(r.length()).sqrt();
        let up = r.normalize();
        let way = way.normalize() * NATURE.c;
        let out = up * way.dot(up);
        Self::new(hole, r, out * slow + (way - out), true, slow)
    }

    fn new(hole: Hole, r: V3, w: V3, light: bool, keep: f64) -> Self {
        Self {
            hole,
            r,
            w,
            light,
            keep,
            t: 0.0,
            behind: 0.0,
            turned: 0.0,
            nearest: (0, 0.0, 0.0),
            fine: 0.02,
            #[cfg(feature = "sabotage")]
            sabotage: None,
        }
    }

    /// Seconds on its own clock.
    pub fn own(&self) -> f64 {
        self.t - self.behind
    }

    /// L, r²dφ/dτ.
    pub fn spin(&self) -> f64 {
        self.r.cross(self.w).z
    }

    /// Velocity as measured by someone who hovers where it is.
    pub fn speed_here(&self) -> V3 {
        let slow = self.hole.slow(self.r.length()).sqrt();
        let up = self.r.normalize();
        let out = up * self.w.dot(up);
        (out / slow + (self.w - out)) * (slow / self.keep)
    }

    /// Has it reached the edge, as far as anyone outside can tell?
    pub fn fallen(&self) -> bool {
        self.hole.slow(self.r.length()) < FROZEN
    }

    /// The energy that r and w say it has, over the one it began with, less 1.
    pub fn energy_error(&self) -> f64 {
        let (r, c2) = (self.r.length(), NATURE.c * NATURE.c);
        let out = self.w.dot(self.r) / r;
        let across = self.spin() / r;
        let rest = if self.light { 0.0 } else { 1.0 };
        let now = out * out / c2 + self.hole.slow(r) * (rest + across * across / c2);
        now / (self.keep * self.keep) - 1.0
    }

    /// dr/dt, dw/dt, and how fast its clock falls behind.
    fn change(&self, r: V3, w: V3) -> (V3, V3, f64) {
        let far = r.length();
        // Seconds of its own for each second of far clocks.
        let rate = self.hole.slow(far) / self.keep;
        let spin = r.cross(w).z / (far * NATURE.c);
        let rest = if self.light { 0.0 } else { 1.0 };
        let more = 3.0 * spin * spin;
        #[cfg(feature = "sabotage")]
        let more = if self.sabotage == Some(Sabotage::Newton) { 0.0 } else { more };
        let pull = self.hole.pull() / (far * far * far) * (rest + more);
        (w * rate, r * (-pull * rate), 1.0 - rate)
    }

    /// One step of the usual fourth-order kind (Runge–Kutta).
    fn moved(&self, h: f64) -> (V3, V3, f64) {
        let (r, w) = (self.r, self.w);
        let a = self.change(r, w);
        let b = self.change(r + a.0 * (h / 2.0), w + a.1 * (h / 2.0));
        let c = self.change(r + b.0 * (h / 2.0), w + b.1 * (h / 2.0));
        let d = self.change(r + c.0 * h, w + c.1 * h);
        (
            r + (a.0 + (b.0 + c.0) * 2.0 + d.0) * (h / 6.0),
            w + (a.1 + (b.1 + c.1) * 2.0 + d.1) * (h / 6.0),
            self.behind + (a.2 + (b.2 + c.2) * 2.0 + d.2) * (h / 6.0),
        )
    }

    /// How long a step may be here.
    fn reach(&self) -> f64 {
        let far = self.r.length();
        let rate = self.hole.slow(far) / self.keep;
        let rest = if self.light { 0.0 } else { 1.0 };
        let swing = (rest * self.hole.pull() / (far * far * far)).sqrt();
        // Near the edge, 1 − r_s/r itself changes quickly.
        let sink = self.hole.edge() * self.w.dot(self.r).abs() / (far * far * far * self.keep);
        self.fine / (rate * (self.w.length() / far + swing) + sink)
    }

    /// Go on by `dt` seconds of far clocks.
    pub fn advance(&mut self, dt: f64) {
        let mut left = dt;
        while left > 0.0 {
            if self.fallen() {
                self.t += left;
                self.behind += left;
                return;
            }
            let h = self.reach().min(left);
            let (r, w, behind) = self.moved(h);
            let angle = |b: V3| atan2(self.r.cross(b).z, self.r.dot(b));
            if self.r.dot(self.w) < 0.0 && r.dot(w) >= 0.0 {
                // Find where it stopped coming closer.
                let (mut a, mut b) = (0.0, h);
                for _ in 0..50 {
                    let middle = 0.5 * (a + b);
                    let (r, w, _) = self.moved(middle);
                    if r.dot(w) < 0.0 { a = middle } else { b = middle }
                }
                let at = self.turned + angle(self.moved(b).0);
                let first = if self.nearest.0 == 0 { at } else { self.nearest.1 };
                self.nearest = (self.nearest.0 + 1, first, at);
            }
            self.turned += angle(r);
            (self.r, self.w, self.behind) = (r, w, behind);
            self.t += h;
            left -= h;
        }
    }

    /// How much further than a full turn it goes from one closest approach to
    /// the next, on average. `None` before the second.
    pub fn shift(&self) -> Option<f64> {
        let (count, first, last) = self.nearest;
        (count > 1).then(|| (last - first).abs() / f64::from(count - 1) - TAU)
    }

    /// The closest and the furthest it gets, from its energy and spin. `None`
    /// if it falls in or never comes back.
    pub fn ends(&self) -> Option<[f64; 2]> {
        let (edge, c) = (self.hole.edge(), NATURE.c);
        let spin = self.spin() / c;
        // E² − (1 − r_s·u)(1 + L²u²) = 0, with u = 1/r. Its three roots add up
        // to 1/r_s.
        let (a2, a1) = (-1.0 / edge, 1.0 / (spin * spin));
        let a0 = (self.keep * self.keep - 1.0) / (edge * spin * spin);
        let (q, p) = (a1 - a2 * a2 / 3.0, a2 * (2.0 * a2 * a2 - 9.0 * a1) / 27.0 + a0);
        if q >= 0.0 || self.light {
            return None;
        }
        let size = 2.0 * (-q / 3.0).sqrt();
        let part = 3.0 * p / (q * size);
        if part.abs() > 1.0 {
            return None;
        }
        let root = |k: f64| size * cos((acos(part) - k * TAU) / 3.0) - a2 / 3.0;
        let mut all = [root(0.0), root(1.0), root(2.0)];
        all.sort_by(f64::total_cmp);
        let u = 1.0 / self.r.length();
        (all[0] > 0.0 && u < all[1] * (1.0 + 1e-6)).then(|| [1.0 / all[1], 1.0 / all[0]])
    }
}
