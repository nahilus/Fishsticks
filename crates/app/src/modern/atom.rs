//! Hydrogen: an electron falls from step to step, and each fall is a colour.

use super::{BLUE, HALF, HIGH, Hand, choose};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::colour::{name, pure, shown};
use crate::optics::{CHALK, FAINT, Paper, Slide, words};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::constants::EV;
use fs_core::math::{PI, atan2, sin};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_atom};
use fs_quantum::atom::HYDROGEN;
use std::rc::Rc;

const TOP: u32 = 6;
const STEP: f64 = 1e-10;
/// The cloud: middle, half its width, and dots across.
const CLOUD: V3 = v3(-2.7, 0.35, 0.0);
const SIZE: f64 = 2.65;
const DOTS: usize = 120;
/// The steps: left, right, foot, top.
const LADDER: [f64; 4] = [1.6, 5.2, -1.9, 3.9];
/// The strip of colours: left, right, middle.
const STRIP: [f64; 3] = [-6.2, 6.2, -3.4];
/// Steps that it waits above the lowest level, and then below.
const WAIT: u64 = 24;
/// Another atom of the tube shines after so many steps.
const OTHERS: u64 = 12;
/// A flash is seen for so many steps.
const LASTS: u64 = 26;

#[derive(Clone, Copy)]
struct Flash {
    high: u32,
    low: u32,
    step: u64,
}

#[derive(Clone)]
pub struct Atom {
    n: u32,
    /// Which shape of cloud is asked for: l, as far as n allows.
    shape: u32,
    step: u64,
    /// When it last changed, or was put somewhere.
    since: u64,
    /// Sparks lift it again and again. A hand stops that.
    sparks: bool,
    dice: Random,
    flash: Option<Flash>,
    /// Falls to each level from each other one.
    seen: Rc<Vec<[u32; 2]>>,
    /// n = 1 to 3 solved on points, once.
    solved: Rc<Vec<Verdict>>,
    /// The dots of the cloud, for this n and l.
    drawn: Option<([u32; 2], Rc<Vec<Color32>>)>,
    picture: Slide,
    hand: Hand<f64>,
}

pub fn atom() -> Box<dyn Lab> {
    let solved = (1..=3).map(|n| check_atom(HYDROGEN.energy(n), HYDROGEN.solved(n, 0)));
    let worst = solved.max_by(|a, b| (a.residual() / a.tolerance).total_cmp(&(b.residual() / b.tolerance)));
    Box::new(Atom {
        n: 1,
        shape: 0,
        step: 0,
        since: 0,
        sparks: true,
        dice: Random::new(1885),
        flash: None,
        seen: Rc::default(),
        solved: Rc::new(worst.into_iter().collect()),
        drawn: None,
        picture: Slide::default(),
        hand: Hand::default(),
    })
}

/// Drawn heights are not to scale, or the upper steps would touch.
fn high(n: u32) -> f64 {
    let part = [0.0, 0.52, 0.72, 0.84, 0.92, 0.98][n as usize - 1];
    LADDER[2] + (LADDER[3] - LADDER[2]) * part
}

fn across(wave: f64) -> f64 {
    STRIP[0] + (STRIP[1] - STRIP[0]) * (wave * 1e9 - 380.0) / 320.0
}

fn tint(wave: f64) -> Color32 {
    match wave * 1e9 {
        w if w < 380.0 => Color32::from_rgb(0xB9, 0xA2, 0xF2),
        w if w > 750.0 => Color32::from_rgb(0xA8, 0x5C, 0x52),
        _ => shown(pure(wave), 1.0),
    }
}

impl Atom {
    fn fall(&mut self, low: u32) {
        let high = self.n;
        self.flash = Some(Flash { high, low, step: self.step });
        self.note([high, low]);
        (self.n, self.since) = (low, self.step);
    }

    /// Keep a colour on the strip.
    fn note(&mut self, fall: [u32; 2]) {
        if !self.seen.contains(&fall) {
            Rc::make_mut(&mut self.seen).push(fall);
        }
    }

    /// A tube is full of atoms. Now and then another one does the same as this one.
    fn others(&mut self) {
        let mut n = self.dice.range(2.0, f64::from(TOP) + 0.999) as u32;
        while n > 1 {
            let low = self.dice.range(1.0, f64::from(n)) as u32;
            self.note([n, low]);
            n = low;
        }
    }

    fn cloud(&self) -> Vec<Color32> {
        let l = self.shape.min(self.n - 1);
        // Wide enough for nearly all of it.
        let wide = HYDROGEN.radius() * [6.0, 16.0, 33.0, 55.0, 82.0, 114.0][self.n as usize - 1];
        let part: Vec<f64> = (0..DOTS * DOTS)
            .map(|i| {
                let x = wide * (2.0 * ((i % DOTS) as f64 + 0.5) / DOTS as f64 - 1.0);
                let y = wide * (1.0 - 2.0 * ((i / DOTS) as f64 + 0.5) / DOTS as f64);
                let r = (x * x + y * y).sqrt();
                // Times r, so that the outer parts show beside the bright middle.
                HYDROGEN.density([self.n, l, 0], r, atan2(x.abs(), y)) * r
            })
            .collect();
        let most = part.iter().copied().fold(0.0, f64::max);
        let shade = |x: &f64| {
            let b = fs_core::math::pow(x / most, 0.6);
            let mix = |a: f64, z: f64| (a + (z - a) * b) as u8;
            Color32::from_rgb(mix(20.0, 130.0), mix(26.0, 215.0), mix(28.0, 255.0))
        };
        part.iter().map(shade).collect()
    }
}

impl Lab for Atom {
    fn about(&self) -> &str {
        "The electron of an atom can only be on certain steps. When it falls from one to another, the energy \
         leaves as light of one exact colour. Those colours tell what a lamp, or a star, is made of. Drag \
         the electron up and let go."
    }

    fn step(&mut self) {
        self.step += 1;
        if self.hand.held.is_some() {
            self.since = self.step;
            return;
        }
        if self.sparks && self.step.is_multiple_of(OTHERS) {
            self.others();
        }
        let waited = self.step - self.since;
        if self.n > 1 && waited >= WAIT {
            let low = self.dice.range(1.0, f64::from(self.n)) as u32;
            self.fall(low);
        } else if self.n == 1 && self.sparks && waited >= 2 * WAIT {
            self.n = self.dice.range(2.0, f64::from(TOP) + 0.999) as u32;
            self.since = self.step;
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
        self.solved.to_vec()
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Step of the electron, n", f64::from(self.n), ""),
            ("Its energy", HYDROGEN.energy(self.n) / EV, "eV"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        2e-9
    }

    fn observer(&self) -> &str {
        "Nucleus"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = v3((LADDER[0] + LADDER[1]) / 2.0, high(self.n), 0.0);
        Some((camera.to_screen(at), "Drag the electron up, and let go"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let key = [self.n, self.shape.min(self.n - 1)];
        let half = v3(SIZE, SIZE, 0.0);
        let onto = Rect::from_two_pos(p.at(CLOUD - half), p.at(CLOUD + half));
        let dots = match &self.drawn {
            Some((of, dots)) if *of == key => dots.clone(),
            _ => Rc::new(self.cloud()),
        };
        self.drawn = Some((key, dots.clone()));
        self.picture.show(&inside, onto, [DOTS, DOTS], dots.to_vec());
        inside.circle_filled(p.at(CLOUD), 3.0, Color32::from_rgb(0xFF, 0x7B, 0x72));
        let nm = [0.32, 0.85, 1.7, 2.9, 4.3, 6.0][self.n as usize - 1];
        let at = onto.center_bottom() + Vec2::new(0.0, 4.0);
        let text = format!("Where the electron may be. {nm:.1} nm to each side");
        words(&inside, at, Align2::CENTER_TOP, text, FAINT);
        // The steps.
        let [left, right, ..] = LADDER;
        let held = self.hand.held;
        for n in 1..=TOP {
            let y = high(n);
            let ink = if n == self.n { CHALK } else { FAINT };
            inside.line_segment([p.at(v3(left, y, 0.0)), p.at(v3(right, y, 0.0))], Stroke::new(2.0, ink));
            let at = p.at(v3(right + 0.12, y, 0.0));
            let text = format!("{:.2} eV", HYDROGEN.energy(n) / EV).replace('-', "−");
            if n < 6 || camera.scale > 40.0 {
                words(&inside, at, Align2::LEFT_CENTER, text, ink);
            }
        }
        if let Some(f) = self.flash.filter(|f| self.step - f.step < LASTS) {
            let age = (self.step - f.step) as f64 / LASTS as f64;
            let wave = HYDROGEN.light(f.high, f.low);
            let ink = tint(wave).gamma_multiply(1.0 - 0.6 * age as f32);
            let x = left + 0.35;
            let (a, b) = (p.at(v3(x, high(f.high), 0.0)), p.at(v3(x, high(f.low), 0.0)));
            inside.arrow(a, b - a, Stroke::new(3.0, ink));
            // The packet of light flies off to the left, past the cloud.
            let from = v3(x - 0.3 - 7.0 * age, 0.5 * (high(f.high) + high(f.low)), 0.0);
            let spot = |i: i32| {
                let k = f64::from(i) / 50.0;
                p.at(from + v3(-1.6 * k, 0.16 * sin(36.0 * k) * sin(PI * k), 0.0))
            };
            inside.line((0..=50).map(spot).collect(), Stroke::new(2.6, ink));
            let text = format!("{:.0} nm, {}", wave * 1e9, name(wave));
            let at = p.at(v3(0.5 * (left + right), high(1) - 0.25, 0.0));
            words(&inside, at, Align2::CENTER_TOP, text, tint(wave));
        }
        let y = held.unwrap_or(high(self.n));
        let at = p.at(v3(0.5 * (left + right), y, 0.0));
        inside.circle(at, 9.0, BLUE, Stroke::new(2.0, Color32::WHITE));
        // Every colour seen so far, as a prism would show them.
        let strip = Rect::from_two_pos(
            p.at(v3(STRIP[0], STRIP[2] - 0.42, 0.0)),
            p.at(v3(STRIP[1], STRIP[2] + 0.42, 0.0)),
        );
        inside.rect(strip, 3.0, Color32::BLACK, Stroke::new(1.2, FAINT), eframe::egui::StrokeKind::Outside);
        let (mut short, mut long) = (0, 0);
        for [high, low] in self.seen.iter() {
            let wave = HYDROGEN.light(*high, *low);
            match wave * 1e9 {
                w if w < 380.0 => short += 1,
                w if w > 700.0 => long += 1,
                _ => {
                    let x = p.at(v3(across(wave), 0.0, 0.0)).x;
                    let line = [eframe::egui::pos2(x, strip.top()), eframe::egui::pos2(x, strip.bottom())];
                    inside.line_segment(line, Stroke::new(3.0, tint(wave)));
                }
            }
        }
        let under = strip.center_bottom() + Vec2::new(0.0, 4.0);
        let whose = if self.sparks { "From a tube full of atoms: colours" } else { "Colours" };
        let mut text = format!("{whose} that you can see");
        if short + long > 0 {
            text += &format!(", and {} that you cannot", short + long);
        }
        words(&inside, under, Align2::CENTER_TOP, text, FAINT);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let edit = choose(ui, &mut self.sparks, &[(true, "Sparks"), (false, "By hand")]);
            ui.separator();
            let mut shape = self.shape.min(self.n - 1);
            let old = shape;
            choose(ui, &mut shape, &[(0, "Round"), (1, "Two lobes"), (2, "Four lobes")]);
            if shape == old {
                return edit;
            }
            // A step only has room for so many shapes.
            self.shape = shape;
            if self.n <= shape {
                (self.n, self.since) = (shape + 1, self.step);
            }
            Edit::New
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let [left, right, ..] = LADDER;
                let on = (left - 0.2..right + 0.2).contains(&touch.at.x)
                    && (high(1) - 0.4..high(TOP) + 0.4).contains(&touch.at.y);
                // It falls by itself, so any step may be touched to catch it.
                self.hand.down(on.then_some(touch.at.y))?;
                self.touch(Touch { phase: Phase::Move, ..touch })
            }
            Phase::Move => {
                self.hand.held?;
                let y = touch.at.y.clamp(high(1), high(TOP));
                self.hand.held = Some(y);
                let off = |n: &u32| (high(*n) - y).abs();
                let near = (1..=TOP).min_by(|a, b| off(a).total_cmp(&off(b))).expect("six steps");
                (self.n, self.sparks) = (near, false);
                self.hand.edit()
            }
            Phase::Up => {
                self.since = self.step;
                self.hand.up()
            }
        }
    }
}
