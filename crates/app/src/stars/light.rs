//! What the light of a star tells: how hot it is, what it is made of, and how
//! fast it comes or goes.

use super::{
    Align2, Axis, BLUE, CHALK, FAINT, HALF, HIGH, Hand, Paper, SUN, Stroke, Vec2, arrow, backdrop, dashes,
    digits, glow, handle, many, shine, words,
};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::Slide;
use crate::optics::colour::{pure, shown};
use eframe::egui::{Color32, Painter, Rect};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_glow, check_shift};
use fs_quantum::glow as black;
use fs_stars::sky::{Element, LINES, passes, stretch};

const STEP: f64 = 1.0 / 60.0;
/// The band of colours: left, right, foot, top. And the waves at its ends, in m.
const BAND: [f64; 4] = [-3.0, 6.35, 1.0, 2.3];
const WAVES: Axis = Axis::plain(380e-9, 700e-9);
const DOTS: usize = 760;
/// Lamps for comparison: the first row, and from one to the next.
const LAMPS: [f64; 2] = [0.25, 0.5];
/// The thermometer lies along the foot.
const TUBE: [f64; 3] = [-3.0, 6.35, -3.55];
const HEAT: Axis = Axis::times(2800.0, 32_000.0);
const STAR: V3 = v3(-5.0, 1.2, 0.0);
/// Fastest, in m/s.
const FAST: f64 = 3e7;

const KNOWN: [(f64, &str); 6] = [
    (3100.0, "Proxima Centauri"),
    (3600.0, "Betelgeuse"),
    (5772.0, "The Sun"),
    (7400.0, "Canopus"),
    (9900.0, "Sirius"),
    (25_000.0, "Spica"),
];

#[derive(Clone, Copy, Debug)]
enum Held {
    Heat,
    /// The star, from the place where it was taken, and its speed then.
    Star(f64, f64),
}

#[derive(Clone)]
pub struct Light {
    heat: f64,
    speed: f64,
    element: Option<usize>,
    step: u64,
    band: Slide,
    hand: Hand<Held>,
}

pub fn light() -> Box<dyn Lab> {
    Box::new(Light {
        heat: 5772.0,
        speed: 0.0,
        element: Some(0),
        step: 0,
        band: Slide::default(),
        hand: Hand::default(),
    })
}

fn across(wave: f64) -> f64 {
    BAND[0] + (BAND[1] - BAND[0]) * WAVES.part(wave)
}

fn row(i: usize) -> f64 {
    LAMPS[0] - LAMPS[1] * i as f64
}

impl Light {
    /// How bright the light of the star is at a wavelength, against its most.
    fn bright(&self, wave: f64) -> f64 {
        let hot = |w: f64| black::glow(w, self.heat);
        let most = hot(black::brightest(self.heat).clamp(380e-9, 700e-9));
        hot(wave) / most * passes(wave, self.heat, self.speed)
    }

    fn draw_lamps(&self, p: &Paper, painter: &Painter) {
        let unit = p.camera.scale;
        for (i, e) in Element::ALL.into_iter().enumerate() {
            let y = row(i);
            let on = self.element == Some(i);
            let high = 0.15;
            let strip =
                Rect::from_two_pos(p.at(v3(BAND[0], y + high, 0.0)), p.at(v3(BAND[1], y - high, 0.0)));
            painter.rect_filled(strip, 3.0, Color32::BLACK);
            for l in LINES.iter().filter(|l| l.0 == e) {
                let x = p.at(v3(across(l.1), 0.0, 0.0)).x;
                let line = Rect::from_center_size(
                    eframe::egui::Pos2::new(x, strip.center().y),
                    Vec2::new((0.045 * unit) as f32, strip.height()),
                );
                painter.rect_filled(line, 0.0, shown(pure(l.1), if on { 1.0 } else { 0.55 }));
                if on {
                    // The same line in the light of the star.
                    let seen = across(l.1 * stretch(self.speed));
                    let ink = Stroke::new(1.0, CHALK.gamma_multiply(0.7));
                    if (BAND[0]..BAND[1]).contains(&seen) {
                        dashes(
                            painter,
                            p.at(v3(across(l.1), y + high, 0.0)),
                            p.at(v3(seen, BAND[2], 0.0)),
                            ink,
                        );
                    }
                }
            }
            if on {
                painter.rect_stroke(strip, 3.0, Stroke::new(1.2, SUN), eframe::egui::StrokeKind::Outside);
            }
            let ink = if on { SUN } else { FAINT };
            words(painter, strip.left_center() - Vec2::new(8.0, 0.0), Align2::RIGHT_CENTER, e.name(), ink);
        }
    }

    fn draw_tube(&self, p: &Paper, painter: &Painter) {
        let [left, right, y] = TUBE;
        for i in 0..60 {
            let at = |i: i32| left + (right - left) * f64::from(i) / 60.0;
            let ink = glow(HEAT.value((f64::from(i) + 0.5) / 60.0));
            let part = Rect::from_two_pos(p.at(v3(at(i), y + 0.09, 0.0)), p.at(v3(at(i + 1), y - 0.09, 0.0)));
            painter.rect_filled(part, 0.0, ink);
        }
        let at = p.at(v3(left + (right - left) * HEAT.part(self.heat), y, 0.0));
        handle(painter, at);
        let text = format!("{} °C", many(digits(self.heat - 273.15, 2)));
        words(painter, at + Vec2::new(0.0, 11.0), Align2::CENTER_TOP, text, CHALK);
        let name = p.at(v3(left, y, 0.0)) - Vec2::new(8.0, 0.0);
        words(painter, name, Align2::RIGHT_CENTER, "How hot", FAINT);
    }
}

impl Lab for Light {
    fn about(&self) -> &str {
        "Spread the light of a star into its colours and look for the dark lines. Each kind of atom takes out \
         its own. Match them with the lamps below: that is how we know what stars are made of."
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
        vec![check_shift(self.speed), check_glow(self.heat)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Temperature of the star", self.heat, "K"),
            ("Speed away from us", self.speed / 1e3, "km/s"),
            ("Red line of hydrogen", LINES[0].1 * stretch(self.speed) * 1e9, "nm"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn observer(&self) -> &str {
        "You"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(v3(-1.0, row(4), 0.0)), "Is there sodium in this star? Tap a lamp"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "sun" => (self.heat, self.speed) = (5772.0, 0.0),
                "white" => (self.heat, self.speed) = (9900.0, 0.0),
                "away" => self.speed = 1.5e7,
                name => {
                    if let Some(i) = Element::ALL.iter().position(|e| e.name() == name) {
                        self.element = Some(i);
                    }
                }
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(-HALF, HALF);
        let inside = p.within(room);
        backdrop(&inside, room, 60);
        let unit = camera.scale;
        // The star, which moves to and fro a little as it comes or goes.
        let star = p.at(STAR);
        shine(&inside, star, (0.95 * unit) as f32, self.heat);
        let near = KNOWN.iter().min_by(|a, b| (a.0 - self.heat).abs().total_cmp(&(b.0 - self.heat).abs()));
        let under = p.at(STAR - V3::Y * 1.2);
        let name = near.filter(|k| (k.0 / self.heat - 1.0).abs() < 0.04).map_or("", |k| k.1);
        words(&inside, under, Align2::CENTER_TOP, name, CHALK);
        let long = 1.5 * self.speed / FAST;
        if long.abs() > 0.05 {
            // Away from us is into the picture, drawn to the left here.
            let from = STAR + V3::Y * 1.45;
            arrow(
                &inside,
                p.at(from + V3::X * (0.5 * long)),
                p.at(from - V3::X * (0.5 * long)),
                Stroke::new(2.6, if long > 0.0 { SUN } else { BLUE }),
            );
        }
        // Its light.
        let dot = |i: usize| {
            let wave = WAVES.value((i as f64 + 0.5) / DOTS as f64);
            shown(pure(wave), self.bright(wave))
        };
        let band = Rect::from_two_pos(p.at(v3(BAND[0], BAND[2], 0.0)), p.at(v3(BAND[1], BAND[3], 0.0)));
        self.band.show(&inside, band, [DOTS, 1], (0..DOTS).map(dot).collect());
        // And how much there is of each colour.
        let high = 1.15;
        let curve = (0..=600).map(|i| {
            let part = f64::from(i) / 600.0;
            let y = BAND[3] + 0.12 + high * self.bright(WAVES.value(part));
            p.at(v3(BAND[0] + (BAND[1] - BAND[0]) * part, y, 0.0))
        });
        inside.line(curve.collect(), Stroke::new(1.4, CHALK));
        let top = band.right_top() - Vec2::new(0.0, (1.3 * unit) as f32);
        words(&inside, top, Align2::RIGHT_BOTTOM, "How bright each colour is", FAINT);
        crate::plots::reading(&inside, "starlight", band, CHALK, |q| {
            let part = f64::from((q.x - band.left()) / band.width()).clamp(0.0, 1.0);
            let wave = WAVES.value(part);
            let line = LINES.iter().find(|l| (l.1 * stretch(self.speed) - wave).abs() < 2.0e-9);
            let what = line.map_or(crate::optics::colour::name(wave).to_owned(), |l| {
                format!("{} takes this out", l.0.name())
            });
            Some((eframe::egui::Pos2::new(q.x, band.top()), [what, format!("{:.0} nm", wave * 1e9)]))
        });
        self.draw_lamps(&p, &inside);
        self.draw_tube(&p, &inside);
        let pace = self.speed / 1e3;
        let (text, ink) = match pace {
            v if v > 50.0 => (format!("Flies away at {} km/s: all lines move to the red", many(v)), SUN),
            v if v < -50.0 => (format!("Comes at {} km/s: all lines move to the blue", many(-v)), BLUE),
            _ => ("Stands still. Drag it to the left or right".into(), FAINT),
        };
        let at = p.at(v3(-6.5, -0.55, 0.0));
        // Up to the names of the lamps, whose letters shrink less than the paper.
        let names = p.at(v3(BAND[0], 0.0, 0.0)).x - 85.0 * crate::optics::letters(&inside);
        super::lines(&inside, at, names - at.x, text, ink);
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let [left, right, y] = TUBE;
                let q = touch.at;
                if (q.y - y).abs() < 0.35 + touch.reach && (left - 0.3..right + 0.3).contains(&q.x) {
                    self.hand.down(Some(Held::Heat));
                    return self.touch(Touch { phase: Phase::Move, ..touch });
                }
                if (q - STAR).length() < 1.2 + touch.reach {
                    return self.hand.down(Some(Held::Star(q.x, self.speed)));
                }
                let lamp = (0..Element::ALL.len()).find(|&i| (q.y - row(i)).abs() < 0.5 * LAMPS[1]);
                if let Some(i) = lamp.filter(|_| q.x > -4.6 && q.x < BAND[1]) {
                    self.element = if self.element == Some(i) { None } else { Some(i) };
                    return Some(Edit::New);
                }
                None
            }
            Phase::Move => match self.hand.held {
                Some(Held::Heat) => {
                    let part = ((touch.at.x - TUBE[0]) / (TUBE[1] - TUBE[0])).clamp(0.0, 1.0);
                    self.heat = HEAT.value(part);
                    if let Some(k) = KNOWN.iter().find(|k| (k.0 / self.heat - 1.0).abs() < 0.025) {
                        self.heat = k.0;
                    }
                    self.hand.edit()
                }
                Some(Held::Star(from, speed)) => {
                    let v = speed - (touch.at.x - from) * 1.2e7;
                    self.speed = if v.abs() < 1.2e6 { 0.0 } else { v.clamp(-FAST, FAST) };
                    self.hand.edit()
                }
                None => Some(Edit::None),
            },
            Phase::Up => Some(self.hand.up().unwrap_or(Edit::None)),
        }
    }
}
