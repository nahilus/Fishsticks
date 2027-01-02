//! Why the Moon changes shape, and why it is not dark each month.

use super::{
    Align2, BLUE, CHALK, Color32, FAINT, GOOD, HALF, HIGH, Hand, Paper, SUN, Stroke, Vec2, arrow, backdrop,
    big, choose, globe, halo, handle, round, words, wrapped,
};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::Slide;
use eframe::egui::{Painter, Rect, Ui};
use fs_core::constants::EARTH_RADIUS;
use fs_core::math::{PI, TAU, atan2};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_moon};
use fs_stars::near::{Eclipse, LEAN, MONTH, MOON_FAR, MOON_RADIUS, Near};
use fs_stars::{AU, SUN_RADIUS};

const STEP: f64 = MONTH / 600.0;
/// Days until the Moon's path crosses the line to the Sun in the same way.
const CROSSES: f64 = 346.62 * 86_400.0;
/// From above: the Earth, and how large the path of the Moon is drawn.
const EARTH: V3 = v3(-3.35, 0.25, 0.0);
const PATH: f64 = 2.35;
/// What we see.
const SEEN: V3 = v3(3.6, 1.05, 0.0);
const LARGE: f64 = 1.75;
/// From the side, with true heights: the Earth, and units for its radius.
const SIDE: V3 = v3(3.6, -2.85, 0.0);
const RADIUS: f64 = 0.13;
const LONG: f64 = 2.5;

#[derive(Clone)]
pub struct Moon {
    near: Near,
    step: u64,
    pictures: [Slide; 2],
    hand: Hand<f64>,
}

pub fn moon() -> Box<dyn Lab> {
    // In balance between two seasons of eclipses.
    let near = Near::new(0.7, PI / 2.0 + 0.6);
    Box::new(Moon { near, step: 0, pictures: Default::default(), hand: Hand::default() })
}

/// The name of a shape of the Moon.
fn name(angle: f64) -> &'static str {
    match (angle / TAU * 8.0).round() as i32 % 8 {
        0 => "New moon",
        1 => "Crescent, growing",
        2 => "Half moon, growing",
        3 => "Nearly full, growing",
        4 => "Full moon",
        5 => "Nearly full, shrinking",
        6 => "Half moon, shrinking",
        _ => "Crescent, shrinking",
    }
}

impl Moon {
    /// The ways to the right, up and towards us, of someone in the north who
    /// looks at the Moon.
    fn sight(&self) -> [V3; 3] {
        let out = self.near.moon().normalize();
        let right = out.cross(V3::Z).normalize();
        [right, right.cross(out), -out]
    }

    fn draw_above(&mut self, p: &Paper, painter: &Painter) {
        let unit = p.camera.scale;
        let at = p.at(EARTH);
        for i in -2..=2 {
            let y = 1.35 * f64::from(i) + EARTH.y;
            let (a, b) = (p.at(v3(0.55, y, 0.0)), p.at(v3(-0.05, y, 0.0)));
            arrow(painter, a, b, Stroke::new(2.2, SUN));
        }
        words(painter, p.at(v3(0.3, 3.35, 0.0)), Align2::CENTER_BOTTOM, "Sunlight", SUN);
        painter.circle_stroke(at, (PATH * unit) as f32, Stroke::new(1.0, FAINT));
        // Where the path crosses that of the Earth.
        if self.near.lean > 0.0 {
            let way = round(self.near.node);
            let (a, b) = (EARTH - way * (PATH + 0.15), EARTH + way * (PATH + 0.15));
            super::dashes(painter, p.at(a), p.at(b), Stroke::new(1.0, BLUE.gamma_multiply(0.6)));
        }
        let turn = self.step as f64 * STEP / 86_400.0 * TAU;
        // From above the north pole. Its days are shown slower than they are.
        let spin = 0.05 * turn;
        let axes = [round(spin), round(spin + TAU / 4.0), V3::Z];
        globe::earth(&mut self.pictures[0], painter, at, (0.42 * unit) as f32, axes, V3::X);
        let moon = p.at(EARTH + round(self.near.angle) * PATH);
        globe::small_moon(painter, moon, (0.25 * unit) as f32, Vec2::X);
        painter.circle_stroke(moon, (0.25 * unit) as f32 + 6.0, Stroke::new(1.6, super::SUN));
        let foot = p.at(EARTH - V3::Y * (PATH + 0.75));
        words(painter, foot, Align2::CENTER_CENTER, "From above, not to scale", FAINT);
    }

    fn draw_seen(&mut self, p: &Paper, painter: &Painter) {
        let r = (LARGE * p.camera.scale) as f32;
        let at = p.at(SEEN);
        let [right, up, back] = self.sight();
        let moon = self.near.moon();
        let to_sun = (self.near.sun() - moon).normalize();
        let sun = v3(to_sun.dot(right), to_sun.dot(up), to_sun.dot(back));
        let eclipse = self.near.eclipse();
        let near_sun = matches!(eclipse, Eclipse::Sun { .. });
        if let Eclipse::Sun { covers, .. } = eclipse {
            // The Sun looks as large as the Moon. From the best place on the
            // Earth, this is how far apart they stand.
            let wide = SUN_RADIUS / AU / (MOON_RADIUS / MOON_FAR);
            let side = if atan2(moon.y, moon.x) > 0.0 { 1.0 } else { -1.0 };
            let off = (1.0 - covers) * 2.0 * wide * f64::from(r);
            let there = at + Vec2::new((side * off) as f32, 0.0);
            halo(painter, there, r * 0.9, r * 1.35, CHALK.gamma_multiply(0.5));
            painter.circle_filled(there, r * wide as f32, SUN);
        }
        // The shadow of the Earth, as it falls on the Moon.
        let along = -moon.x;
        let edge = EARTH_RADIUS - along * (SUN_RADIUS - EARTH_RADIUS) / AU;
        let half = EARTH_RADIUS + along * (SUN_RADIUS + EARTH_RADIUS) / AU;
        let behind = along > 0.0;
        let shadow = |x: f64, y: f64| {
            if !behind {
                return 0.0;
            }
            let r = moon + (right * x + up * y) * MOON_RADIUS;
            let off = (r.y * r.y + r.z * r.z).sqrt();
            ((half - off) / (half - edge)).clamp(0.0, 1.0)
        };
        globe::moon(&mut self.pictures[1], painter, at, r, sun, shadow);
        let lit = 100.0 * self.near.lit();
        let (text, ink) = match eclipse {
            Eclipse::Moon { inside } if inside >= 0.999 => ("The Moon is in our shadow", SUN),
            Eclipse::Moon { .. } => ("Our shadow falls on the Moon", SUN),
            Eclipse::Sun { covers, .. } if covers > 0.98 => ("The Moon hides the Sun", SUN),
            _ if near_sun => ("The Moon hides a part of the Sun", SUN),
            _ => (name(self.near.angle), CHALK),
        };
        big(painter, p.at(SEEN + V3::Y * (LARGE + 0.85)), Align2::CENTER_CENTER, text, 18.0, ink);
        let foot = p.at(SEEN - V3::Y * (LARGE + 0.35));
        let text = format!("In your sky: {lit:.0} % of it is lit");
        words(painter, foot, Align2::CENTER_CENTER, text, FAINT);
    }

    /// From the side, all heights are true, and the distance is shortened.
    fn draw_side(&self, p: &Paper, painter: &Painter) {
        let moon = self.near.moon();
        let unit = p.camera.scale;
        let place = |x: f64, z: f64| SIDE + v3(x / MOON_FAR * LONG, z / EARTH_RADIUS * RADIUS, 0.0);
        // The full shadow of the Earth, on the left.
        let far = -1.12 * MOON_FAR;
        let edge = EARTH_RADIUS + far * (SUN_RADIUS - EARTH_RADIUS) / AU;
        let shape = [(0.0, EARTH_RADIUS), (far, edge), (far, -edge), (0.0, -EARTH_RADIUS)];
        let shape = shape.map(|(x, z)| p.at(place(x, z))).to_vec();
        painter.add(super::Shape::convex_polygon(shape, Color32::BLACK, Stroke::new(1.0, FAINT)));
        painter.circle_filled(p.at(SIDE), (RADIUS * unit) as f32, BLUE);
        let lean = self.near.lean;
        if lean > 0.0 {
            // How high its path takes it.
            let line = (0..=80).map(|i| {
                let m = Near { angle: TAU * f64::from(i) / 80.0, ..self.near }.moon();
                p.at(place(m.x, m.z))
            });
            painter.line(line.collect(), Stroke::new(1.0, FAINT.gamma_multiply(0.7)));
        }
        let at = p.at(place(moon.x, moon.z));
        globe::small_moon(painter, at, (0.27 * RADIUS * unit).max(3.5) as f32, Vec2::X);
        let top = p.at(SIDE + v3(-LONG - 0.4, 0.95, 0.0));
        words(painter, top, Align2::LEFT_CENTER, "From the side: does it meet our shadow?", FAINT);
    }
}

impl Lab for Moon {
    fn about(&self) -> &str {
        "The Sun always lights one half of the Moon. We go round with it and see that half from the front, from \
         the side or from behind. The shadow of the Earth has nothing to do with it, except in an eclipse."
    }

    fn step(&mut self) {
        self.step += 1;
        if self.hand.held.is_none() {
            self.near.angle = wrapped(self.near.angle + TAU * STEP / MONTH);
        }
        self.near.node = wrapped(self.near.node - TAU * STEP / CROSSES);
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
        vec![check_moon(&self.near)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Part of the Moon that we see lit", 100.0 * self.near.lit(), "%"),
            ("Its height over the Earth's path", self.near.moon().z / 1e6, "thousand km"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        60.0 * STEP
    }

    fn observer(&self) -> &str {
        "Earth"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = EARTH + round(self.near.angle) * PATH;
        Some((camera.to_screen(at), "Take me round the Earth"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "new" => self.near.angle = 0.0,
                "half" => self.near.angle = PI / 2.0,
                "full" => self.near.angle = PI,
                "eclipse" => self.eclipse(),
                "leaning" => self.near = Near::new(self.near.angle, PI / 2.0),
                _ => {}
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        backdrop(&inside, room, 120);
        self.draw_above(&p, &inside);
        self.draw_seen(&p, &inside);
        self.draw_side(&p, &inside);
        if self.hand.held.is_some() {
            handle(&inside, p.at(EARTH + round(self.near.angle) * PATH));
        }
        if !matches!(self.near.eclipse(), Eclipse::None) {
            let at = p.at(SIDE + v3(LONG + 0.4, -0.95, 0.0));
            words(&inside, at, Align2::RIGHT_CENTER, "All three in one line", GOOD);
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let all = [(LEAN, "Real path, tilted by 5°"), (0.0, "Flat path")];
            let edit = choose(ui, &mut self.near.lean, &all);
            super::new_row_if_narrow(ui);
            if ui.button("To the next eclipse").clicked() {
                self.eclipse();
                return Edit::New;
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let off = touch.at - EARTH;
        let turn = wrapped(atan2(off.y, off.x));
        match touch.phase {
            Phase::Down => {
                let moon = EARTH + round(self.near.angle) * PATH;
                let near = (touch.at - moon).length() < 0.5 + touch.reach;
                let on = near || (off.length() - PATH).abs() < 0.2 + touch.reach;
                self.hand.down(on.then_some(if near { self.near.angle - turn } else { 0.0 }))
            }
            Phase::Move => {
                let gap = self.hand.held?;
                self.near.angle = wrapped(turn + gap);
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}

impl Moon {
    /// Shortly before the next time that all three stand in line.
    fn eclipse(&mut self) {
        let full = wrapped(self.near.angle) < PI - 0.2;
        let at = if full { PI } else { TAU };
        self.near.angle = at - 0.12;
        // It crosses the line to the Sun just then.
        self.near.node = at + 0.004;
    }
}
