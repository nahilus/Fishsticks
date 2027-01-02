//! Light knocks electrons out of metal, if its colour is right.

use super::{BAD, BLUE, GOOD, HALF, HIGH, Hand, big, choose, either, new_row_if_narrow};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::colour::{name, pure, shown};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use crate::theme;
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::constants::EV;
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_tube};
use fs_quantum::Tube;
use fs_quantum::tube::METALS;

/// Plates in the drawing: 1 cm apart in the tube.
const PLATES: [f64; 2] = [-4.6, 1.8];
const SCALE: f64 = (PLATES[1] - PLATES[0]) / 0.01;
const MIDDLE: f64 = 0.15;
const LAMP: V3 = v3(-0.9, 3.3, 0.0);
/// The strip of colours: left, right, height.
const STRIP: [f64; 3] = [-6.2, 6.2, -3.55];
const WAVES: [f64; 2] = [150e-9, 750e-9];
/// Bars of energy: left, foot, and eV for each unit.
const BARS: [f64; 3] = [4.0, -1.9, 1.9];

#[derive(Clone)]
pub struct Metal {
    tube: Tube,
    hand: Hand<()>,
}

pub fn metal() -> Box<dyn Lab> {
    Box::new(Metal { tube: Tube::new(METALS[1], 650e-9, 39), hand: Hand::default() })
}

fn across(wave: f64) -> f64 {
    STRIP[1] - (STRIP[1] - STRIP[0]) * (wave - WAVES[0]) / (WAVES[1] - WAVES[0])
}

fn tint(wave: f64) -> Color32 {
    // Ultraviolet cannot be seen, so it is shown as a pale violet.
    if wave < 385e-9 { Color32::from_rgb(0xB9, 0xA2, 0xF2) } else { shown(pure(wave), 1.0) }
}

impl Metal {
    fn place(r: V3) -> V3 {
        v3(PLATES[0] + r.x * SCALE, MIDDLE + r.y * SCALE, 0.0)
    }

    fn draw_bars(&self, p: &Paper, painter: &Painter) {
        let [left, foot, unit] = BARS;
        let bar = |x: f64, from: f64, to: f64| {
            let (a, b) = (foot + from / unit, foot + to / unit);
            Rect::from_two_pos(p.at(v3(x, a, 0.0)), p.at(v3(x + 0.75, b, 0.0)))
        };
        let (photon, frees) = (self.tube.photon() / EV, self.tube.metal.frees);
        painter.rect_filled(bar(left, 0.0, photon), 2.0, tint(self.tube.wave));
        painter.rect_filled(bar(left + 1.1, 0.0, frees), 2.0, Color32::from_rgb(0x8A, 0x94, 0x90));
        if photon > frees {
            painter.rect_filled(bar(left + 1.1, frees, photon), 2.0, BLUE);
            let at = bar(left + 1.1, frees, photon).center_top() - Vec2::new(0.0, 4.0);
            words(painter, at, Align2::CENTER_BOTTOM, format!("{:.2} eV left", photon - frees), BLUE);
        }
        let line = p.at(v3(left - 0.2, foot + frees / unit, 0.0));
        let to = p.at(v3(left + 2.05, foot + frees / unit, 0.0));
        crate::optics::dashes(painter, line, to, Stroke::new(1.4, CHALK));
        let name = |x: f64, k: f32, text: String, ink| {
            let at = p.at(v3(x + 0.375, foot, 0.0)) + Vec2::new(0.0, 4.0 + 15.0 * k);
            words(painter, at, Align2::CENTER_TOP, text, ink);
        };
        name(left, 0.0, "Has".into(), CHALK);
        name(left, 1.0, format!("{photon:.2} eV"), FAINT);
        name(left + 1.1, 0.0, "Needs".into(), CHALK);
        name(left + 1.1, 1.0, format!("{frees:.2} eV"), FAINT);
    }
}

impl Lab for Metal {
    fn about(&self) -> &str {
        "Light comes in packets, called photons. One packet can free one electron from the metal, if it has \
         enough energy. A red packet has too little, however bright the lamp. Drag the colour."
    }

    fn step(&mut self) {
        self.tube.step();
    }

    fn step_size(&self) -> f64 {
        self.tube.step_size()
    }

    fn step_number(&self) -> u64 {
        self.tube.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_tube(&self.tube).into_iter().collect()
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Energy of a photon", self.tube.photon() / EV, "eV"),
            ("Most energy of an electron", self.tube.left_over().max(0.0) / EV, "eV"),
            ("Current", self.tube.current() * 1e12, "pA"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        8e-9
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "red" => self.tube.wave = 650e-9,
                "blue" => self.tube.wave = 440e-9,
                "dim" => self.tube.bright = 1.5e9,
                "twice" => self.tube.bright = 3e9,
                "bright" => self.tube.bright = 6e9,
                _ => continue,
            }
            self.tube.afresh();
        }
    }

    fn observer(&self) -> &str {
        "Metal"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = v3(across(self.tube.wave), STRIP[2], 0.0);
        Some((camera.to_screen(at), "Drag me to blue. What does the metal do?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let ink = tint(self.tube.wave);
        let tall = 1.75;
        // The beam, and packets that arrived just now.
        let lit = self.tube.lit * SCALE;
        let foot = |y: f64| p.at(v3(PLATES[0], MIDDLE + y, 0.0));
        let strength = (self.tube.bright / 6e9).sqrt() as f32;
        inside.add(eframe::egui::Shape::convex_polygon(
            vec![p.at(LAMP), foot(lit), foot(-lit)],
            ink.gamma_multiply(0.05 + 0.16 * strength),
            Stroke::NONE,
        ));
        for h in self.tube.hits() {
            let age = (self.tube.step_number() - h.step) as f32 / 60.0;
            if age < 0.5 {
                let way = foot(h.y * SCALE);
                inside.line_segment([p.at(LAMP), way], Stroke::new(1.6, ink.gamma_multiply(0.8 - 1.6 * age)));
                let spark = if h.freed { Color32::WHITE } else { ink };
                inside.circle_stroke(
                    way,
                    3.0 + 12.0 * age,
                    Stroke::new(1.6, spark.gamma_multiply(1.0 - 2.0 * age)),
                );
            }
        }
        inside.circle(p.at(LAMP), 13.0, ink, Stroke::new(2.0, CHALK));
        // The two plates.
        for (k, x) in PLATES.iter().enumerate() {
            let out = if k == 0 { x - 0.28 } else { x + 0.28 };
            let plate =
                Rect::from_two_pos(p.at(v3(*x, MIDDLE - tall, 0.0)), p.at(v3(out, MIDDLE + tall, 0.0)));
            inside.rect_filled(plate, 2.0, Color32::from_rgb(0xA9, 0xB1, 0xAD));
            let text = if k == 0 { self.tube.metal.name } else { "Collector" };
            words(&inside, plate.center_bottom() + Vec2::new(0.0, 5.0), Align2::CENTER_TOP, text, CHALK);
        }
        for e in self.tube.electrons() {
            inside.circle_filled(p.at(Self::place(e.r)), 3.6, BLUE);
        }
        let none = self.tube.left_over() <= 0.0;
        let current = self.tube.current() * 1e12;
        let (text, colour) = if none {
            ("No electrons come out".to_owned(), BAD)
        } else if current == 0.0 && self.tube.count() > 3 {
            ("None get across".into(), theme::YELLOW)
        } else {
            (format!("Current {current:.0} pA"), GOOD)
        };
        let at = p.at(v3((PLATES[0] + PLATES[1]) / 2.0, -2.35, 0.0));
        big(&inside, at, Align2::CENTER_CENTER, text, 15.0, colour);
        self.draw_bars(&p, &inside);
        // Colours to choose from.
        const N: i32 = 120;
        for i in 0..N {
            let edge = |k: i32| STRIP[0] + (STRIP[1] - STRIP[0]) * f64::from(k) / f64::from(N);
            let wave = WAVES[1] - (WAVES[1] - WAVES[0]) * (f64::from(i) + 0.5) / f64::from(N);
            let one = Rect::from_two_pos(
                p.at(v3(edge(i), STRIP[2] - 0.17, 0.0)),
                p.at(v3(edge(i + 1), STRIP[2] + 0.17, 0.0)),
            );
            inside.rect_filled(one.expand2(Vec2::new(0.4, 0.0)), 0.0, tint(wave).gamma_multiply(0.75));
        }
        let at = p.at(v3(across(self.tube.wave), STRIP[2], 0.0));
        handle(&inside, at);
        let nm = self.tube.wave * 1e9;
        let edge = p.at(v3(0.0, STRIP[2] - 0.24, 0.0));
        let text = format!("{nm:.0} nm, {}", name(self.tube.wave));
        words(
            &inside,
            eframe::egui::pos2(
                at.x.clamp(edge.x - 0.38 * rect.width(), edge.x + 0.38 * rect.width()),
                edge.y,
            ),
            Align2::CENTER_TOP,
            text,
            CHALK,
        );
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut metal = self.tube.metal.name;
            let mut edit = choose(ui, &mut metal, &METALS.map(|m| (m.name, m.name)));
            if edit != Edit::None {
                self.tube.metal = *METALS.iter().find(|m| m.name == metal).expect("one of them");
                self.tube.afresh();
            }
            new_row_if_narrow(ui);
            let mut bright = self.tube.bright / 1e9;
            let slid = slide(ui, Icon::Bulb, "Brightness: photons each ns", &mut bright, 0.2..=6.0, "/ns");
            if slid != Edit::None {
                self.tube.bright = bright * 1e9;
            }
            edit = either(edit, slid);
            let slid = slide(
                ui,
                Icon::Electromagnet,
                "Voltage of the collector",
                &mut self.tube.volts,
                -4.0..=4.0,
                "V",
            );
            either(edit, slid)
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => self.hand.down(((touch.at.y - STRIP[2]).abs() < 0.35 + touch.reach).then_some(())),
            Phase::Move => {
                self.hand.held?;
                let part = ((STRIP[1] - touch.at.x) / (STRIP[1] - STRIP[0])).clamp(0.0, 1.0);
                self.tube.wave = WAVES[0] + (WAVES[1] - WAVES[0]) * part;
                self.tube.afresh();
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
