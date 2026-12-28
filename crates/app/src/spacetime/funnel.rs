//! How a star bends space, and how much of the bending of light comes from
//! that. The other half comes from slow clocks.

use super::{BLUE, Hand, SUN, choose, either};
use crate::camera::Camera;
use crate::camera3::Camera3;
use crate::fields::picture::{Picture, blend};
use crate::fields::steer;
use crate::icons::Icon;
use crate::lab::{Edit, Lab};
use crate::theme;
use crate::waves::slide;
use eframe::egui::{Color32, Painter, Rect, Response, Stroke, Ui, Vec2};
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::{TAU, atan2, cos, sin};
use fs_core::{Id, V3, v3};
use fs_curved::{Hole, Path, Space, Star};
use fs_laws::curved::check_light;
use fs_laws::{Verdict, check_bend};
use std::cell::RefCell;
use std::rc::Rc;

const C: f64 = NATURE.c;
const MASS: f64 = 1.4 * SUN_MASS;
const HOLE: Hole = Hole::round(MASS);
/// The rim of the picture, in radii of a black hole of this mass, and how many of
/// them make a unit of the drawing.
const RIM: f64 = 14.0;
const UNIT: f64 = 7.0;
const STEP: f64 = 1.0 / 60.0;
/// Light takes this many seconds of watching to cross.
const CROSS: f64 = 4.0;
/// Clocks at rest, in the same radii. The first is on the star.
const CLOCKS: [f64; 2] = [6.0, 13.0];

#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    Both,
    Space,
    Time,
}

#[derive(Clone)]
pub struct Funnel {
    /// Radius of the star, in kilometres.
    radius: f64,
    what: What,
    /// How far aside of the middle the light is aimed.
    aside: f64,
    ray: Rc<Vec<V3>>,
    /// The way it leaves the picture, in radians from the way it came. `None` if it
    /// hits the star.
    bends: Option<f64>,
    step: u64,
    camera: Rc<RefCell<Camera3>>,
    hand: Hand<bool>,
}

pub fn funnel() -> Box<dyn Lab> {
    let mut camera = Camera3::over(Id(0).into(), v3(0.0, -0.35, 0.0), 1.75);
    // The hand on the light is in front, clear of the cards at the top.
    (camera.yaw, camera.pitch) = (-1.45, 0.62);
    let mut lab = Funnel {
        radius: 12.0,
        what: What::Both,
        aside: 4.6,
        ray: Rc::default(),
        bends: None,
        step: 0,
        camera: Rc::new(RefCell::new(camera)),
        hand: Hand::default(),
    };
    lab.shine();
    Box::new(lab)
}

impl Funnel {
    fn star(&self) -> Star {
        Star {
            slows: self.what != What::Space,
            stretches: self.what != What::Time,
            ..Star::new(MASS, 1000.0 * self.radius)
        }
    }

    /// Follow the light, from one rim to the other.
    fn shine(&mut self) {
        let edge = HOLE.edge();
        let from = v3(-(RIM * RIM - self.aside * self.aside).sqrt(), self.aside, 0.0);
        let mut p = Path::flash(Space::Star(self.star()), from * edge, V3::X);
        p.fine = 0.02;
        let mut ray = vec![from];
        self.bends = None;
        for _ in 0..2000 {
            p.advance(0.1 * edge / C);
            let r = p.r() / edge;
            ray.push(r);
            if r.length() < self.radius * 1000.0 / edge {
                break;
            }
            if r.length() > RIM {
                let w = p.w();
                self.bends = Some(atan2(-w.y, w.x));
                break;
            }
        }
        self.ray = Rc::new(ray);
    }

    /// From radii on the map to the drawing. Space is one that lies flat, bent down
    /// just as much as rulers say.
    fn shown(&self, r: V3) -> V3 {
        let edge = HOLE.edge();
        let star = self.star();
        let depth = (star.depth(RIM * edge) - star.depth(r.length() * edge)) / edge;
        v3(r.x, -depth, -r.y) / UNIT
    }

    /// Kilometres from the middle to the rim: on the map, and along a ruler.
    fn lengths(&self) -> [f64; 2] {
        let (edge, star) = (HOLE.edge(), self.star());
        let n = 400;
        let far = RIM * edge;
        let sum: f64 = (0..n).map(|i| star.stretch(far * (f64::from(i) + 0.5) / f64::from(n))).sum();
        [far / 1000.0, far * sum / f64::from(n) / 1000.0]
    }

    /// How fast a clock at rest runs, as a part of a far one's rate.
    fn rate(&self, r: f64) -> f64 {
        1.0 - self.star().behind(V3::X * (r * HOLE.edge()), V3::ZERO)
    }
}

impl Lab for Funnel {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "wide" => (self.radius, self.what) = (30.0, What::Both),
                "pressed" => (self.radius, self.what) = (6.0, What::Both),
                "space" => self.what = What::Space,
                "time" => self.what = What::Time,
                "both" => self.what = What::Both,
                _ => {}
            }
            self.shine();
        }
    }

    fn about(&self) -> &str {
        "This sheet is a slice through space, bent just as much as rulers would find it. The more tightly the \
         star is packed, the deeper space bends, and the slower clocks run beside it. Light goes as straight as \
         it can. Half of its turn comes from bent space, and half from slow clocks. Drag the light."
    }

    fn step(&mut self) {
        self.step += 1;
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
        let (edge, star) = (HOLE.edge(), Space::Star(self.star()));
        let out = v3(0.0, self.radius * 1000.0, 0.0);
        let mut laws: Vec<Verdict> = check_light(star, out, V3::X, v3(0.6, 0.2, 0.0)).into_iter().collect();
        // Outside of a round star, space is that of a black hole of the same mass.
        let aside = (self.aside.max(3.2) * edge).max(2500.0 * self.radius);
        if self.what == What::Both {
            let far = 4000.0 * aside;
            let mut p = Path::flash(star, v3(-far, aside, 0.0), V3::X);
            p.advance(2.0 * far / C);
            let w = p.w();
            laws.extend(check_bend(HOLE, aside, atan2(-w.y, w.x).rem_euclid(TAU)));
        }
        laws
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let [map, ruler] = self.lengths();
        vec![
            ("The light turns by", self.bends.unwrap_or(0.0) * 360.0 / TAU, "°"),
            ("Clock on the star, of a far one", 100.0 * self.rate(self.radius * 1000.0 / HOLE.edge()), "%"),
            ("Extra length on a ruler", ruler - map, "km"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (V3::ZERO, 2.0)
    }

    fn observer(&self) -> &str {
        "Star, by far clocks"
    }

    fn hint(&self, _: &Camera) -> Option<([f64; 2], &'static str)> {
        let camera = self.camera.borrow();
        let (at, _) = camera.to_screen(self.shown(self.ray[0]))?;
        Some((at, "Drag the light nearer to the star"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, _: &Camera) {
        let mut camera = self.camera.borrow_mut();
        camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        let mut p = Picture::new(&camera, rect);
        let size = self.radius * 1000.0 / HOLE.edge();
        // Rings at even distances on the map, and lines outwards.
        let around = 48;
        // One is the rim of the star, which is a round patch of the sheet.
        let mut rings: Vec<f64> = (0..=28).map(|i| f64::from(i) * 0.5).collect();
        rings.retain(|r| (r - size).abs() > 0.1);
        rings.insert(rings.partition_point(|r| *r < size), size);
        let on = |r: f64, k: usize| {
            let a = TAU * k as f64 / around as f64;
            self.shown(v3(r * cos(a), r * sin(a), 0.0))
        };
        let light = (camera.back() + v3(0.4, 1.2, 0.2)).normalize();
        for w in rings.windows(2) {
            let slow = self.rate(0.5 * (w[0] + w[1]));
            for k in 0..around {
                let c = [on(w[0], k), on(w[1], k), on(w[1], k + 1), on(w[0], k + 1)];
                let n = (c[1] - c[0]).cross(c[3] - c[1]).normalize_or(V3::Y);
                let n = if n.y < 0.0 { -n } else { n };
                // Blue where clocks run slow.
                let calm = Color32::from_rgb(0xEC, 0xEF, 0xE8);
                if w[1] <= size {
                    p.face(&c, Color32::from_rgb(0xFF, 0xC2, 0x4A));
                    continue;
                }
                let tint = blend(calm, Color32::from_rgb(0x52, 0x74, 0xC4), 1.8 * (1.0 - slow));
                let lit = 0.72 + 0.28 * n.dot(light).max(0.0);
                p.face(&c, blend(Color32::BLACK, tint, lit));
            }
        }
        let grid = Color32::from_rgb(0x7D, 0x8C, 0x99);
        let lift = |r: V3| r + V3::Y * 0.012;
        p.near = 0.12;
        for r in (1..=14).map(f64::from).filter(|r| *r > size) {
            let ring: Vec<V3> = (0..=around).map(|k| lift(on(r, k))).collect();
            p.path(&ring, 0.9, grid);
        }
        for k in (0..around).step_by(4) {
            let line: Vec<V3> = rings.iter().filter(|r| **r >= size).map(|r| lift(on(*r, k))).collect();
            p.path(&line, 0.9, grid);
        }
        let ball: Vec<V3> = (0..=around).map(|k| on(size, k) + V3::Y * 0.02).collect();
        p.path(&ball, 2.0, Color32::from_rgb(0xD9, 0x8A, 0x1E));
        p.near = 0.2;
        // How it would go if nothing were bent.
        let straight: Vec<V3> = (0..=40)
            .map(|i| {
                let x = self.ray[0].x * (1.0 - f64::from(i) / 20.0);
                self.shown(v3(x, self.aside, 0.0)) + V3::Y * 0.02
            })
            .collect();
        for w in straight.as_chunks::<2>().0 {
            p.path(w, 1.4, theme::SOFT_INK);
        }
        let ray: Vec<V3> = self.ray.iter().map(|r| self.shown(*r) + V3::Y * 0.025).collect();
        p.path(&ray, 3.4, Color32::from_rgb(0xE8, 0x9A, 0x00));
        let along = (self.step as f64 * STEP / CROSS).fract() * (ray.len() - 1) as f64;
        p.ball(ray[along as usize], 0.03, SUN, 0.0);
        p.ball(ray[0], 0.045, theme::YELLOW, 0.0);
        let clocks: Vec<(V3, f64)> = [size, CLOCKS[0].max(size + 2.0), CLOCKS[1]]
            .into_iter()
            .map(|r| (self.shown(turned(r)) + V3::Y * 0.04, self.rate(r)))
            .collect();
        if let Some(bends) = self.bends {
            let last = *ray.last().expect("a ray has places");
            p.words(last, 18.0, format!("turned by {:.1}°", bends * 360.0 / TAU), theme::INK);
        } else if let Some(last) = ray.last() {
            p.words(*last, 26.0, "hits the star", theme::INK);
        }
        p.paint(painter);
        for (at, rate) in clocks {
            let Some(([x, y], _)) = camera.to_screen(at) else { continue };
            let at = rect.min + Vec2::new(x as f32, y as f32);
            super::clock(painter, at, 11.0, rate * self.step as f64 * STEP / 3.0, BLUE);
            let text = format!("{:.0} %", 100.0 * rate);
            let laid = painter.layout_no_wrap(text, eframe::egui::FontId::proportional(12.0), theme::INK);
            let spot = Rect::from_center_size(at + Vec2::new(0.0, 22.0), laid.size());
            painter.rect_filled(spot.expand(3.0), 4.0, theme::CARD.gamma_multiply(0.85));
            painter.galley(spot.min, laid, theme::INK);
        }
        let [map, ruler] = self.lengths();
        let text = if self.what == What::Time {
            "Only clocks are changed here, so the sheet is flat".to_owned()
        } else {
            format!("From the middle to the rim: {map:.0} km on the map, {ruler:.1} km along a ruler")
        };
        let laid =
            painter.layout(text, eframe::egui::FontId::proportional(14.0), theme::INK, rect.width() - 150.0);
        // On a phone, the top is taken.
        let down = if rect.width() < 500.0 { 0.66 * rect.height() } else { 24.0 };
        let at = rect.center_top() + Vec2::new(-0.5 * laid.size().x, down);
        let back = Rect::from_min_size(at, laid.size()).expand2(Vec2::new(9.0, 5.0));
        painter.rect(back, 8.0, theme::CARD, Stroke::NONE, eframe::egui::StrokeKind::Outside);
        painter.galley(at, laid, theme::INK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut radius = self.radius;
            // Smaller than this, nothing can hold a star up.
            let least = (1000.0 * 1.2 * HOLE.edge() / 1e6).ceil();
            let hint = "Radius of the star. Its mass stays";
            let pressed = slide(ui, Icon::Press, hint, &mut radius, least..=35.0, "km");
            super::new_row_if_narrow(ui);
            let all =
                [(What::Both, "Space and time"), (What::Space, "Only space"), (What::Time, "Only time")];
            let chosen = choose(ui, &mut self.what, &all);
            let edit = either(pressed, chosen);
            if edit != Edit::None {
                self.radius = radius;
                self.shine();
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
            // The light can be taken anywhere on its way.
            let p = local(p);
            let near = self.ray.iter().any(|r| {
                camera
                    .to_screen(self.shown(*r))
                    .is_some_and(|([x, y], _)| v3(x - p[0], y - p[1], 0.0).length() < 18.0)
            });
            self.hand.down(Some(near));
        }
        let mut edit = Edit::None;
        if response.dragged() {
            let d = response.drag_delta();
            match self.hand.held {
                Some(false) if ui.input(|i| i.multi_touch().is_none()) => {
                    camera.orbit(f64::from(d.x), f64::from(d.y));
                }
                Some(true) if d != Vec2::ZERO => {
                    let on = |p| camera.on_plane(local(p), V3::ZERO, V3::Y);
                    let to = response.interact_pointer_pos();
                    if let (Some(a), Some(b)) = (to.and_then(on), to.and_then(|p| on(p - d))) {
                        self.aside = (self.aside - (a.z - b.z) * UNIT).clamp(-11.0, 11.0);
                        self.shine();
                        edit = self.hand.edit()?;
                    }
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

/// Clocks stand in a row, towards the front and to the right.
fn turned(r: f64) -> V3 {
    fs_core::math::turn(V3::X * r, -0.95)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_and_time_each_do_about_half() {
        let mut bends = vec![];
        for what in ["both", "space", "time"] {
            let mut lab = funnel();
            lab.stage(&fs_session::Step { show: vec![what.into()], ..Default::default() });
            bends.push(lab.readings()[0].1);
            for v in lab.laws(1e-3) {
                assert_ne!(v.state(), fs_laws::State::Broken, "{v:?}");
            }
        }
        // Together a little more, since gravity is strong here.
        assert!(bends[0] > 1.0 && (bends[1] / bends[2] - 1.0).abs() < 0.35, "{bends:?}");
        assert!(bends[1] + bends[2] < bends[0] * 1.05, "{bends:?}");
    }
}
