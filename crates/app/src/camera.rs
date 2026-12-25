//! The camera is an observer with a zoom. See docs/app/camera.md.

use fs_bodies::Sight;
use fs_core::{Observer, V3, v3};

#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    pub observer: Observer,
    /// In Minkowski scenes: what is happening now, or what is seen now.
    pub sight: Sight,
    /// What the middle of the view looks at, relative to the anchor, in the
    /// observer's axes.
    pub centre: V3,
    /// Pixels per metre.
    pub scale: f64,
    /// Size of the view in points.
    pub size: [f64; 2],
}

impl Camera {
    pub fn to_screen(&self, r: V3) -> [f64; 2] {
        let d = (r - self.centre) * self.scale;
        [self.size[0] / 2.0 + d.x, self.size[1] / 2.0 - d.y]
    }

    pub fn from_screen(&self, p: [f64; 2]) -> V3 {
        let (x, y) = (p[0] - self.size[0] / 2.0, self.size[1] / 2.0 - p[1]);
        self.centre + v3(x, y, 0.0) / self.scale
    }

    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.centre += v3(-dx, dy, 0.0) / self.scale;
    }

    /// Zoom while keeping what is under `p` in place.
    pub fn zoom(&mut self, factor: f64, p: [f64; 2]) {
        let held = self.from_screen(p);
        self.scale = (self.scale * factor).clamp(1e-24, 1e12);
        self.centre += held - self.from_screen(p);
    }

    /// Distance between major grid lines, and how many minor ones divide it.
    pub fn grid(&self) -> (f64, f64) {
        let target = 130.0 / self.scale;
        let ten = fs_core::math::pow(10.0, f64::from(fs_core::math::log10_floor(target)));
        match target / ten {
            x if x >= 5.0 => (5.0 * ten, 5.0),
            x if x >= 2.0 => (2.0 * ten, 4.0),
            _ => (ten, 5.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_holds_the_point_under_the_pointer() {
        let mut c = Camera {
            observer: fs_core::Id(0).into(),
            sight: Sight::Now,
            centre: v3(3.0, 4.0, 0.0),
            scale: 50.0,
            size: [800.0, 600.0],
        };
        let p = [120.0, 90.0];
        let before = c.from_screen(p);
        c.zoom(3.0, p);
        assert!((c.from_screen(p) - before).length() < 1e-12);
    }
}
