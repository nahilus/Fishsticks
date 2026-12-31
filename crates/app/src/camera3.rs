//! A camera in three dimensions. Like the flat one it is an observer with a
//! zoom: everything it is given is relative to its anchor. See docs/app/camera.md.

use fs_core::math::{cos, exp, sin};
use fs_core::{Observer, V3, v3};

#[derive(Clone, Debug, PartialEq)]
pub struct Camera3 {
    pub observer: Observer,
    /// What it looks at, relative to the anchor, in the observer's axes.
    pub centre: V3,
    /// Around the upright axis, in radians. At 0 the eye is on the z side.
    pub yaw: f64,
    /// Above the level, in radians, and never quite straight up or down.
    pub pitch: f64,
    /// Metres from the eye to `centre`.
    pub distance: f64,
    /// Tangent of half the view's height.
    pub lens: f64,
    /// Without perspective, so that a plane that is seen from above is a map.
    pub flat: bool,
    /// Size of the view in points.
    pub size: [f64; 2],
}

const STEEPEST: f64 = 1.55;

impl Camera3 {
    /// Look at everything within `reach` of `centre`.
    pub fn over(observer: Observer, centre: V3, reach: f64) -> Self {
        let lens = 0.35;
        let distance = reach * 1.05 / lens;
        Self { observer, centre, yaw: 0.45, pitch: 0.3, distance, lens, flat: false, size: [1.0, 1.0] }
    }

    /// Towards the eye, to the right, and up.
    fn axes(&self) -> (V3, V3, V3) {
        let (level, up) = (cos(self.pitch), sin(self.pitch));
        let back = v3(level * sin(self.yaw), up, level * cos(self.yaw));
        let right = v3(cos(self.yaw), 0.0, -sin(self.yaw));
        (back, right, back.cross(right))
    }

    pub fn eye(&self) -> V3 {
        self.centre + self.axes().0 * self.distance
    }

    /// The direction from what it looks at to the eye.
    pub fn back(&self) -> V3 {
        self.axes().0
    }

    /// To the right in the picture.
    pub fn right(&self) -> V3 {
        self.axes().1
    }

    /// Points on screen for one unit of slope. A narrow view zooms out so that
    /// what fits its height would also fit its width.
    fn scale(&self) -> f64 {
        self.size[1].min(self.size[0] * 1.15) / 2.0 / self.lens
    }

    /// The middle of what the controls leave free.
    fn middle(&self) -> [f64; 2] {
        [self.size[0] / 2.0, self.size[1] * 0.46]
    }

    /// A place on screen, from the corner of the view, and its depth. `None` for
    /// what is behind the eye.
    pub fn to_screen(&self, r: V3) -> Option<([f64; 2], f64)> {
        let (back, right, up) = self.axes();
        let d = r - self.centre;
        let depth = self.distance - d.dot(back);
        if depth < self.distance * 0.02 && !self.flat {
            return None;
        }
        let (k, [x, y]) = (self.points(depth), self.middle());
        Some(([x + d.dot(right) * k, y - d.dot(up) * k], depth))
    }

    /// How large a metre looks at this depth, in points.
    pub fn points(&self, depth: f64) -> f64 {
        self.scale() / if self.flat { self.distance } else { depth }
    }

    /// Where the eye is, and the direction in which it sees a point on screen.
    pub fn ray(&self, p: [f64; 2]) -> (V3, V3) {
        let (back, right, up) = self.axes();
        let (k, [x, y]) = (self.scale(), self.middle());
        let aside = right * ((p[0] - x) / k) - up * ((p[1] - y) / k);
        if self.flat {
            return (self.eye() + aside * self.distance, -back);
        }
        let way = aside - back;
        (self.eye(), way.normalize())
    }

    /// Where a point on screen meets a plane. This is how things are dragged.
    pub fn on_plane(&self, p: [f64; 2], through: V3, normal: V3) -> Option<V3> {
        let (eye, way) = self.ray(p);
        let slope = way.dot(normal);
        let far = (through - eye).dot(normal) / slope;
        (slope.abs() > 1e-6 && far > 0.0).then(|| eye + way * far)
    }

    /// Turn around what it looks at, by a drag in points.
    pub fn orbit(&mut self, dx: f64, dy: f64) {
        if self.flat {
            return self.pan(dx, dy);
        }
        self.yaw = (self.yaw - dx * 0.008) % fs_core::math::TAU;
        self.pitch = (self.pitch + dy * 0.008).clamp(-STEEPEST, STEEPEST);
    }

    pub fn pan(&mut self, dx: f64, dy: f64) {
        let (_, right, up) = self.axes();
        self.centre += (up * dy - right * dx) * (self.distance / self.scale());
    }

    /// Come closer by a factor, towards what is under `p`.
    pub fn zoom(&mut self, factor: f64, p: [f64; 2]) {
        let held = self.on_plane(p, self.centre, self.back());
        self.distance = (self.distance / factor).clamp(1e-12, 1e14);
        if let (Some(a), Some(b)) = (held, self.on_plane(p, self.centre, self.back())) {
            self.centre += a - b;
        }
    }

    /// Zoom for a turn of the wheel.
    pub fn wheel(scroll: f64) -> f64 {
        exp(scroll * 0.004)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camera() -> Camera3 {
        let mut c = Camera3::over(fs_core::Id(0).into(), v3(1.0, 2.0, 3.0), 2.0);
        c.size = [800.0, 600.0];
        c
    }

    #[test]
    fn a_ray_goes_back_to_where_it_came_from() {
        let c = camera();
        let r = v3(1.7, 1.2, 3.4);
        let (p, depth) = c.to_screen(r).unwrap();
        let (eye, way) = c.ray(p);
        let near = eye + way * (r - eye).length();
        assert!((near - r).length() < 1e-12 && depth > 0.0);
        assert!((c.on_plane(p, r, V3::Y).unwrap() - r).length() < 1e-9);
    }

    #[test]
    fn up_is_up_and_right_is_right() {
        let c = camera();
        let at = |r: V3| c.to_screen(c.centre + r).unwrap().0;
        assert!(at(V3::Y * 0.1)[1] < at(V3::ZERO)[1]);
        let right = v3(cos(c.yaw), 0.0, -sin(c.yaw));
        assert!(at(right * 0.1)[0] > at(V3::ZERO)[0]);
    }

    #[test]
    fn zoom_holds_what_is_under_the_pointer_and_pan_follows_it() {
        let mut c = camera();
        let p = [610.0, 170.0];
        let held = c.on_plane(p, c.centre, c.back()).unwrap();
        c.zoom(2.5, p);
        let (q, _) = c.to_screen(held).unwrap();
        assert!((q[0] - p[0]).abs() < 1e-6 && (q[1] - p[1]).abs() < 1e-6);
        c.pan(12.0, -7.0);
        let (q, _) = c.to_screen(held).unwrap();
        assert!((q[0] - p[0] - 12.0).abs() < 1e-6 && (q[1] - p[1] + 7.0).abs() < 1e-6);
    }
}
