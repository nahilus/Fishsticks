//! A ruby laser: a lamp lifts atoms, and light copies itself between mirrors.

use super::{GOOD, HALF, HIGH, Hand, SUN, big};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use crate::waves::{slide, toggle};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, StrokeKind, Ui, Vec2};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_laser};
use fs_quantum::Laser;
use fs_quantum::laser::{MIRROR, ROD, STEP};

/// The middle of the rod, and units for a metre.
const CENTRE: V3 = v3(-1.0, 0.7, 0.0);
const SCALE: f64 = 82.0;
/// The lamp: its ends, its height, and its brightest. It starts clear of the card
/// with the title, which covers the upper left corner.
const LAMP: [f64; 3] = [-2.6, 4.4, 3.15];
const BRIGHT: f64 = 8.0;
/// The bar that tells how many atoms are lifted.
const BAR: [f64; 3] = [-4.6, 2.6, -2.75];
const RED: Color32 = Color32::from_rgb(0xFF, 0x4A, 0x3C);
/// Steps for which a flash is seen.
const FLASH: u64 = 14;

#[derive(Clone)]
pub struct Ruby {
    laser: Laser,
    hand: Hand<()>,
}

pub fn laser() -> Box<dyn Lab> {
    Box::new(Ruby { laser: Laser::new(0.8, 0.8), hand: Hand::default() })
}

fn spot(r: V3) -> V3 {
    CENTRE + r * SCALE
}

impl Ruby {
    fn knob(&self) -> V3 {
        v3(LAMP[0] + (LAMP[1] - LAMP[0]) * self.laser.lamp / BRIGHT, LAMP[2], 0.0)
    }
}

impl Lab for Ruby {
    fn about(&self) -> &str {
        "A lamp lifts the atoms in a ruby. Light that passes a lifted atom makes it give off the same light, in \
         step and in the same direction: one becomes two. Between mirrors, two become thousands. But atoms at \
         rest swallow light, so more than half must be lifted. Turn up the lamp."
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "bright" => self.laser.lamp = 6.0,
                "dim" => self.laser.lamp = 0.8,
                "bare" => self.laser.mirrors = false,
                "mirrors" => self.laser.mirrors = true,
                _ => continue,
            }
            self.laser.afresh();
        }
    }

    fn step(&mut self) {
        self.laser.step();
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.laser.steps
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_laser(&self.laser)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let l = &self.laser;
        vec![
            ("Atoms that are lifted", 100.0 * l.lifted() as f64 / l.atoms.len() as f64, "%"),
            ("Photons between the mirrors", l.in_beam() as f64, ""),
            ("Photons out in the beam", l.power / (STEP * 1e9), "per ns"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        90.0 * STEP
    }

    fn observer(&self) -> &str {
        "Ruby"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(self.knob()), "Turn up the lamp until the beam starts"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let l = &self.laser;
        let scale = camera.scale;
        // The lamp, as a tube that is brighter the further it is turned up.
        let part = l.lamp / BRIGHT;
        let tube = Rect::from_two_pos(
            p.at(v3(LAMP[0], LAMP[2] + 0.17, 0.0)),
            p.at(v3(LAMP[1], LAMP[2] - 0.17, 0.0)),
        );
        for i in 1..=6 {
            let grown = tube.expand((0.13 * scale) as f32 * i as f32);
            inside.rect_filled(grown, 12.0, SUN.gamma_multiply(0.05 * part as f32));
        }
        let glass = Color32::from_rgb(0x3A, 0x40, 0x38)
            .lerp_to_gamma(Color32::from_rgb(0xFF, 0xF2, 0xC0), part.sqrt() as f32);
        inside.rect(tube, 8.0, glass, Stroke::new(1.4, CHALK), StrokeKind::Middle);
        handle(&inside, p.at(self.knob()));
        words(&inside, tube.right_center() + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, "Lamp", CHALK);
        // The rod with its atoms.
        let size = v3(ROD[0], ROD[1], 0.0);
        let rod = Rect::from_two_pos(p.at(spot(-size)), p.at(spot(size)));
        inside.rect(
            rod,
            4.0,
            Color32::from_rgb(0x3A, 0x1C, 0x22),
            Stroke::new(1.4, FAINT),
            StrokeKind::Outside,
        );
        for a in &l.atoms {
            let at = p.at(spot(a.at));
            let r = (0.075 * scale) as f32;
            if a.lifted {
                inside.circle_filled(at, 1.9 * r, SUN.gamma_multiply(0.25));
                inside.circle_filled(at, r, SUN);
            } else {
                inside.circle_filled(at, r, Color32::from_rgb(0x8A, 0x5A, 0x60));
            }
            let age = l.steps - a.lit;
            if a.lit > 0 && age < FLASH {
                let fade = 1.0 - age as f32 / FLASH as f32;
                inside.circle_stroke(
                    at,
                    r * (1.5 + 2.0 * (1.0 - fade)),
                    Stroke::new(1.5, RED.gamma_multiply(fade)),
                );
            }
        }
        for q in &l.light {
            let (a, b) = (p.at(spot(q.at)), p.at(spot(q.at - q.way * 0.0028)));
            let ink = if q.beam { RED } else { RED.gamma_multiply(0.6) };
            inside.line_segment([a, b], Stroke::new(if q.beam { 2.4 } else { 1.6 }, ink));
        }
        // The left mirror throws all back, the right one a part.
        if l.mirrors {
            for (s, bright) in [(-1.0, 1.0), (1.0, l.mirror)] {
                let at = spot(v3(s * MIRROR, 0.0, 0.0));
                let half = v3(0.06, ROD[1] * 1.15 * SCALE, 0.0);
                let shift = v3(s * 0.06, 0.0, 0.0);
                let pane = Rect::from_two_pos(p.at(at + shift - half), p.at(at + shift + half));
                inside.rect_filled(pane, 1.0, CHALK.gamma_multiply((0.25 + 0.7 * bright * bright) as f32));
            }
            let at = p.at(spot(v3(MIRROR, -ROD[1] * 1.15, 0.0))) + Vec2::new(0.0, 5.0);
            words(
                &inside,
                at,
                Align2::CENTER_TOP,
                format!("lets {:.0} % out", 100.0 * (1.0 - l.mirror)),
                FAINT,
            );
        }
        // The beam that has left, as wide as it is strong.
        let out = l.power / (STEP * 1e9);
        let from = spot(v3(MIRROR, 0.0, 0.0)) + V3::X * 0.12;
        if l.mirrors && out > 1.0 {
            let wide = (out / 40.0).min(1.0);
            let beam = Rect::from_two_pos(
                p.at(from + v3(0.0, 0.8 * ROD[1] * SCALE, 0.0)),
                p.at(v3(HALF.x, from.y - 0.8 * ROD[1] * SCALE, 0.0)),
            );
            inside.rect_filled(beam, 0.0, RED.gamma_multiply(0.7 * wide as f32));
        }
        big(&inside, p.at(v3(5.6, -2.4, 0.0)), Align2::CENTER_CENTER, format!("{out:.0}"), 26.0, RED);
        words(&inside, p.at(v3(5.6, -2.85, 0.0)), Align2::CENTER_TOP, "photons out\nin each ns", CHALK);
        // How many atoms are lifted, against half of them.
        let [left, right, y] = BAR;
        let at = |x: f64, up: f64| p.at(v3(left + (right - left) * x, y + up, 0.0));
        let lifted = l.lifted() as f64 / l.atoms.len() as f64;
        inside.rect_filled(
            Rect::from_two_pos(at(0.0, 0.17), at(1.0, -0.17)),
            3.0,
            Color32::from_rgb(0x2A, 0x35, 0x33),
        );
        let ink = if lifted > 0.5 { GOOD } else { SUN };
        inside.rect_filled(Rect::from_two_pos(at(0.0, 0.17), at(lifted, -0.17)), 3.0, ink);
        inside.line_segment([at(0.5, 0.34), at(0.5, -0.34)], Stroke::new(2.0, CHALK));
        words(&inside, at(0.5, -0.4), Align2::CENTER_TOP, "half", CHALK);
        words(
            &inside,
            at(0.0, 0.3),
            Align2::LEFT_BOTTOM,
            format!("Atoms that are lifted: {:.0} %", 100.0 * lifted),
            CHALK,
        );
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut edit = Edit::None;
            if toggle(ui, Icon::Mirror, "The mirrors", self.laser.mirrors) {
                self.laser.mirrors ^= true;
                edit = Edit::New;
            }
            let mut out = 100.0 * (1.0 - self.laser.mirror);
            let slid = slide(ui, Icon::Beams, "What the right mirror lets out", &mut out, 2.0..=60.0, "%");
            if slid != Edit::None {
                self.laser.mirror = 1.0 - out / 100.0;
                edit = slid;
            }
            if edit != Edit::None {
                self.laser.afresh();
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let on = (LAMP[0] - 0.4..LAMP[1] + 0.4).contains(&touch.at.x);
                self.hand.down((on && (touch.at.y - LAMP[2]).abs() < 0.35 + touch.reach).then_some(()))
            }
            Phase::Move => {
                self.hand.held?;
                let part = (touch.at.x - LAMP[0]) / (LAMP[1] - LAMP[0]);
                self.laser.lamp = (part * BRIGHT).clamp(0.0, BRIGHT);
                self.laser.afresh();
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
