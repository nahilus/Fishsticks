//! Two that walk straight ahead, side by side, on a surface that is bent.

use super::{BLUE, Hand, SUN, choose};
use crate::camera::Camera;
use crate::camera3::Camera3;
use crate::fields::picture::{Picture, blend};
use crate::fields::steer;
use crate::lab::{Edit, Lab};
use crate::theme;
use eframe::egui::{Color32, Painter, Rect, Response, Ui};
use fs_core::constants::NATURE;
use fs_core::math::{TAU, cos, sin};
use fs_core::{Id, V3, v3};
use fs_curved::{Clock, Frame, Path, Space, Surface};
use fs_laws::Verdict;
use fs_laws::curved::check_neighbours;
use std::cell::RefCell;
use std::rc::Rc;

const STEP: f64 = 0.02;
/// Metres that they walk in a second, and how far in all before they start again.
const PACE: f64 = 0.4;
const FAR: f64 = 6.0;
/// Steps that they stand at the end.
const REST: u64 = 60;
/// Metres between the two at the start, and between a pair of which nobody sees
/// anything, for the law of neighbours.
const APART: f64 = 0.36;
const CLOSE: f64 = 0.01;
/// How much nearer than the surface things on it count, in metres.
const NEAR: f64 = 0.16;

const KINDS: [(Surface, &str); 4] = [
    (Surface::Ball(1.0), "Ball"),
    (Surface::Tube(0.8), "Tube"),
    (Surface::Saddle(1.1), "Saddle"),
    (Surface::Ring(1.0, 0.45), "Ring"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Held {
    Start,
    Way,
    View,
}

#[derive(Clone)]
pub struct Straight {
    on: Surface,
    from: V3,
    ahead: V3,
    /// The two, and the close pair.
    pairs: [[Path; 2]; 2],
    trails: [Rc<Vec<V3>>; 2],
    /// Metres walked.
    gone: f64,
    /// What the curvature says about the close pair: how far apart, how fast that
    /// changes, and how far apart they began.
    says: [f64; 3],
    rests: u64,
    step: u64,
    camera: Rc<RefCell<Camera3>>,
    hand: Hand<Held>,
}

pub fn straight() -> Box<dyn Lab> {
    let on = Surface::Ball(1.0);
    let camera = Camera3::over(Id(0).into(), V3::ZERO, 1.35);
    let pairs = [side_by_side(on, V3::X, V3::Y, APART), side_by_side(on, V3::X, V3::Y, CLOSE)];
    let mut lab = Straight {
        on,
        from: V3::X,
        ahead: V3::Y,
        pairs,
        trails: [Rc::default(), Rc::default()],
        gone: 0.0,
        says: [0.0; 3],
        rests: 0,
        step: 0,
        camera: Rc::new(RefCell::new(camera)),
        hand: Hand::default(),
    };
    lab.put(on);
    Box::new(lab)
}

/// Two at either side of `from`, both with `ahead` before them.
fn side_by_side(on: Surface, from: V3, ahead: V3, apart: f64) -> [Path; 2] {
    let side = on.normal(from).cross(ahead).normalize();
    [-0.5, 0.5].map(|s| {
        let r = on.onto(from + side * (s * apart));
        let n = on.normal(r);
        let at = [0.0, r.x, r.y, r.z];
        let here = Frame::moving(Space::Surface(on), at, [1.0, 0.0, 0.0, 0.0]);
        let mut p = Path::sent(&here, here.flash(ahead - n * ahead.dot(n)), true);
        (p.clock, p.fine) = (Clock::Map, 0.03);
        p
    })
}

impl Straight {
    /// A surface, with a good place to begin.
    fn put(&mut self, on: Surface) {
        self.on = on;
        (self.from, self.ahead) = match on {
            Surface::Ball(a) => (v3(a * 0.92, -0.38 * a, 0.0), v3(0.38, 0.92, 0.0)),
            Surface::Tube(a) => (v3(0.0, -a, -0.9), v3(1.0, 0.0, 0.55)),
            Surface::Saddle(_) => (v3(-1.1, 0.0, 0.0), V3::X),
            Surface::Ring(far, thick) => (v3(0.0, -(far + thick), 0.0), v3(1.0, 0.0, 0.35)),
            Surface::Sheet => (V3::ZERO, V3::X),
        };
        // Look at where they will walk.
        let mut camera = self.camera.borrow_mut();
        let (yaw, pitch, size) = match on {
            Surface::Ball(_) => (0.35, 0.3, 1.35),
            Surface::Tube(_) => (-0.75, 0.35, 1.9),
            Surface::Saddle(_) => (1.15, 0.55, 1.9),
            Surface::Ring(..) => (-0.8, 0.5, 1.6),
            Surface::Sheet => (0.35, 1.0, 1.6),
        };
        let screen = camera.size;
        *camera = Camera3::over(Id(0).into(), V3::ZERO, size);
        (camera.yaw, camera.pitch, camera.size) = (yaw, pitch, screen);
        drop(camera);
        self.start();
    }

    fn start(&mut self) {
        self.from = self.on.onto(self.from);
        let n = self.on.normal(self.from);
        self.ahead = (self.ahead - n * self.ahead.dot(n)).normalize_or(n.cross(V3::Z).normalize_or(V3::X));
        self.pairs = [APART, CLOSE].map(|a| side_by_side(self.on, self.from, self.ahead, a));
        self.trails = [0, 1].map(|i| Rc::new(vec![self.pairs[0][i].r()]));
        let begun = self.apart(1);
        self.says = [begun, 0.0, begun];
        (self.gone, self.rests) = (0.0, 0);
    }

    fn apart(&self, pair: usize) -> f64 {
        let [a, b] = &self.pairs[pair];
        (a.r() - b.r()).length()
    }

    /// Have they come to the edge of what is drawn, or walked far enough?
    fn done(&self) -> bool {
        let off = |r: V3| match self.on {
            Surface::Tube(_) => r.z.abs() > 1.15,
            Surface::Saddle(_) => r.x.abs() > 1.2 || r.y.abs() > 1.2,
            _ => false,
        };
        self.gone > FAR
            || self.pairs[0].iter().any(|p| off(p.r()))
            || (self.gone > 0.5 && self.apart(0) < 0.03)
    }

    /// The surface in pieces, each with its corners.
    fn pieces(&self) -> Vec<[V3; 4]> {
        let (nu, nv) = (36, 18);
        let at = |i: usize, k: usize| {
            let (u, v) = (i as f64 / nu as f64, k as f64 / nv as f64);
            let round = v3(cos(TAU * u), sin(TAU * u), 0.0);
            match self.on {
                Surface::Ball(a) => {
                    let up = TAU / 2.0 * (v - 0.5);
                    (round * cos(up) + V3::Z * sin(up)) * a
                }
                Surface::Tube(a) => round * a + V3::Z * (2.4 * v - 1.2),
                Surface::Saddle(_) | Surface::Sheet => self.on.onto(v3(2.5 * u - 1.25, 2.5 * v - 1.25, 0.0)),
                Surface::Ring(far, thick) => {
                    round * (far + thick * cos(TAU * v)) + V3::Z * (thick * sin(TAU * v))
                }
            }
        };
        let one = |i: usize, k: usize| [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
        (0..nu).flat_map(|i| (0..nv).map(move |k| (i, k))).map(|(i, k)| one(i, k)).collect()
    }

    /// From the axes of the surface, z up, to those of the camera, y up.
    fn shown(r: V3) -> V3 {
        v3(r.y, r.z, r.x)
    }

    /// Where a point of the screen lies on the surface, on the side that is seen.
    fn under(&self, camera: &Camera3, p: [f64; 2]) -> Option<V3> {
        let (eye, way) = camera.ray(p);
        let back = |r: V3| v3(r.z, r.x, r.y);
        let (eye, way) = (back(eye), back(way));
        let above = |r: V3| (r - self.on.onto(r)).dot(self.on.normal(self.on.onto(r)));
        let reach = 3.2;
        let near = (camera.distance - reach).max(0.0);
        let mut last = (near, above(eye + way * near));
        for i in 1..=200 {
            let s = near + 2.0 * reach * f64::from(i) / 200.0;
            let now = above(eye + way * s);
            if last.1 > 0.0 && now <= 0.0 && last.1 < 0.5 {
                let s = last.0 + (s - last.0) * last.1 / (last.1 - now);
                let r = self.on.onto(eye + way * s);
                let inside = match self.on {
                    Surface::Tube(_) => r.z.abs() < 1.1,
                    Surface::Saddle(_) => r.x.abs() < 1.15 && r.y.abs() < 1.15,
                    _ => true,
                };
                return inside.then_some(r);
            }
            last = (s, now);
        }
        None
    }

    fn tip(&self) -> V3 {
        self.on.onto(self.from + self.ahead * 0.45)
    }
}

impl Lab for Straight {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            if let Some((on, _)) = KINDS.iter().find(|k| k.1.eq_ignore_ascii_case(s)) {
                self.put(*on);
            }
        }
    }

    fn about(&self) -> &str {
        "Two beetles start side by side and walk straight ahead. Neither ever turns. On a ball they meet, on a \
         saddle they part, and on a tube they stay side by side, because a tube is only a rolled up sheet. \
         Einstein found that gravity works like this: things go straight ahead, in space and time that are bent."
    }

    fn step(&mut self) {
        self.step += 1;
        if self.done() {
            self.rests += 1;
            if self.rests > REST {
                self.start();
            }
            return;
        }
        let far = PACE * STEP;
        let bend = |s: &Self| s.on.curvature((s.pairs[1][0].r() + s.pairs[1][1].r()) * 0.5);
        self.says[1] -= 0.5 * far * bend(self) * self.says[0];
        self.says[0] += far * self.says[1];
        for p in self.pairs.iter_mut().flatten() {
            p.advance(far / NATURE.c);
        }
        self.says[1] -= 0.5 * far * bend(self) * self.says[0];
        self.gone += far;
        for (trail, p) in self.trails.iter_mut().zip(&self.pairs[0]) {
            Rc::make_mut(trail).push(p.r());
        }
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.step
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        vec![check_neighbours(self.apart(1), self.says[0].abs(), self.says[2], self.on.size(), self.gone)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let middle = (self.pairs[1][0].r() + self.pairs[1][1].r()) * 0.5;
        vec![
            ("Between them", self.apart(0), "m"),
            ("Walked", self.gone, "m"),
            ("Curvature here", self.on.curvature(middle), "1/m²"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (V3::ZERO, 2.0)
    }

    fn observer(&self) -> &str {
        "The surface"
    }

    fn hint(&self, _: &Camera) -> Option<([f64; 2], &'static str)> {
        let camera = self.camera.borrow();
        let (at, _) = camera.to_screen(Self::shown(self.from))?;
        Some((at, "Drag the start. Will they still meet?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, _: &Camera) {
        let mut camera = self.camera.borrow_mut();
        camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        let mut p = Picture::new(&camera, rect);
        let eye = {
            let e = camera.eye();
            v3(e.z, e.x, e.y)
        };
        let light = (camera.back() + V3::Y * 0.8).normalize();
        for c in self.pieces() {
            let middle = (c[0] + c[1] + c[2] + c[3]) * 0.25;
            let r = self.on.onto(middle);
            let mut n = self.on.normal(r);
            if n.dot(eye - r) < 0.0 {
                n = -n;
            }
            let lit = Self::shown(n).dot(light).max(0.0);
            // Warm where neighbours meet, cool where they part.
            let bent = self.on.curvature(r);
            let tint = if bent > 0.05 {
                Color32::from_rgb(0xF3, 0xDC, 0xB4)
            } else if bent < -0.05 {
                Color32::from_rgb(0xBF, 0xD8, 0xF0)
            } else {
                Color32::from_rgb(0xE4, 0xE8, 0xE2)
            };
            p.face(&c.map(Self::shown), blend(blend(tint, Color32::BLACK, 0.30), tint, lit));
        }
        // On a closed surface, only the outside is walked on.
        let closed = !matches!(self.on, Surface::Saddle(_) | Surface::Sheet);
        let seen = |r: V3| !closed || self.on.normal(r).dot(eye - r) > 0.0;
        let near = |r: V3| if seen(r) { NEAR } else { -NEAR };
        // Lines and beetles stand a little above, on the side that is seen.
        let lift = |r: V3| {
            let n = self.on.normal(r);
            let up = if n.dot(eye - r) > 0.0 { n } else { -n };
            Self::shown(r + if closed { n } else { up } * 0.02)
        };
        for (trail, ink) in self.trails.iter().zip([BLUE, Color32::from_rgb(0xE2, 0x57, 0x4C)]) {
            let gap = trail.len() / 150 + 1;
            let line: Vec<V3> = trail.iter().step_by(gap).chain(trail.last()).copied().collect();
            for w in line.windows(2) {
                p.near = near(w[0]);
                p.path(
                    &w.iter().map(|r| lift(*r)).collect::<Vec<_>>(),
                    3.2,
                    blend(ink, Color32::BLACK, 0.15),
                );
            }
        }
        let [a, b] = &self.pairs[0];
        p.near = near(a.r());
        p.path(&[lift(a.r()), lift(b.r())], 1.6, SUN);
        for (q, ink) in [a, b].into_iter().zip([BLUE, Color32::from_rgb(0xE2, 0x57, 0x4C)]) {
            p.near = near(q.r());
            p.ball(lift(q.r()), 0.045, ink, 0.0);
        }
        p.near = near(self.from);
        p.arrow(lift(self.from), lift(self.tip()), 3.0, theme::INK);
        p.ball(lift(self.from), 0.04, theme::YELLOW, 0.0);
        p.ball(lift(self.tip()), 0.03, theme::YELLOW, 0.0);
        let text = format!("{:.0} cm apart", 100.0 * self.apart(0));
        p.words(lift((a.r() + b.r()) * 0.5), 26.0, text, theme::INK);
        p.paint(painter);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut on = self.on;
            let edit = choose(ui, &mut on, &KINDS);
            if edit != Edit::None {
                self.put(on);
            }
            edit
        })
        .inner
    }

    fn pointer(&mut self, ui: &Ui, response: &Response, rect: Rect) -> Option<Edit> {
        let shared = self.camera.clone();
        let mut camera = shared.borrow_mut();
        camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        steer(ui, response, rect, &mut camera);
        let local = |p: eframe::egui::Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
        if response.drag_started()
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
        {
            let p = local(p);
            let near = |r: V3| {
                camera
                    .to_screen(Self::shown(r))
                    .is_some_and(|([x, y], _)| v3(x - p[0], y - p[1], 0.0).length() < 24.0)
            };
            let what = if near(self.tip()) {
                Held::Way
            } else if near(self.from) {
                Held::Start
            } else {
                Held::View
            };
            self.hand.down(Some(what));
        }
        let mut edit = Edit::None;
        if response.dragged() {
            let d = response.drag_delta();
            let to = response.interact_pointer_pos().and_then(|p| self.under(&camera, local(p)));
            match (self.hand.held, to) {
                (Some(Held::View), _) if ui.input(|i| i.multi_touch().is_none()) => {
                    camera.orbit(f64::from(d.x), f64::from(d.y));
                }
                (Some(Held::Start), Some(r)) => {
                    self.from = r;
                    self.start();
                    edit = self.hand.edit()?;
                }
                (Some(Held::Way), Some(r)) if (r - self.from).length() > 0.05 => {
                    self.ahead = r - self.from;
                    self.start();
                    edit = self.hand.edit()?;
                }
                _ => {}
            }
        }
        if response.drag_stopped() {
            self.hand.up();
        }
        Some(edit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_meet_on_a_ball_and_part_on_a_saddle() {
        for (on, name) in KINDS {
            let mut lab = straight();
            lab.stage(&fs_session::Step { show: vec![name.into()], ..Default::default() });
            let mut ends = vec![];
            for _ in 0..180 {
                lab.step();
                ends.push(lab.readings()[0].1);
                for v in lab.laws(1e-3) {
                    assert_eq!(v.state(), fs_laws::State::Holds, "{name}: {v:?}");
                }
            }
            let (first, last) = (ends[0], *ends.last().unwrap());
            match on {
                Surface::Ball(_) => assert!(last < 0.3 * first, "{name} {last}"),
                Surface::Tube(_) => assert!((last / first - 1.0).abs() < 1e-3, "{name} {first} {last}"),
                Surface::Saddle(_) => assert!(last > 1.4 * first, "{name} {last}"),
                _ => {}
            }
        }
    }
}
