//! Why hot things glow, from a hand to a blue star.

use super::{HALF, HIGH, Hand, SUN, big};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::colour::{mixed, name, pure, shown};
use crate::optics::{CHALK, FAINT, Paper, dashes, handle, words};
use eframe::egui::{Align2, Color32, Mesh, Painter, Rect, Shape, Stroke, Vec2};
use fs_core::constants::NATURE;
use fs_core::math::{TAU, cos, ln, pow, sin};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_glow};
use fs_quantum::glow;

const COLD: f64 = 280.0;
const HOT: f64 = 12_000.0;
/// The thermometer, in the drawing.
const TUBE: [f64; 3] = [-1.75, -3.3, 2.7];
const BALL: V3 = v3(-4.4, -0.8, 0.0);
const RADIUS: f64 = 1.15;
/// The chart: left, right, foot, top.
const CHART: [f64; 4] = [-0.2, 6.3, -2.6, 2.6];
const WAVES: [f64; 2] = [1e-7, 3e-5];
const STEP: f64 = 0.02;
/// One packet of light leaves every so many steps, and is seen for so long.
const EVERY: u64 = 5;
const LASTS: u64 = 70;

const THINGS: [(f64, &str); 8] = [
    (310.0, "Your hand"),
    (520.0, "Hot oven"),
    (1000.0, "Stove ring"),
    (1500.0, "Melting steel"),
    (2700.0, "Warm light bulb"),
    (5772.0, "The Sun"),
    (9900.0, "Sirius, a white star"),
    (12_000.0, "Rigel, a blue star"),
];

#[derive(Clone)]
pub struct Glow {
    hot: f64,
    step: u64,
    hand: Hand<()>,
}

pub fn glow() -> Box<dyn Lab> {
    Box::new(Glow { hot: 1000.0, step: 0, hand: Hand::default() })
}

fn level(t: f64) -> f64 {
    TUBE[1] + (TUBE[2] - TUBE[1]) * ln(t / COLD) / ln(HOT / COLD)
}

fn across(wave: f64) -> f64 {
    CHART[0] + (CHART[1] - CHART[0]) * ln(wave / WAVES[0]) / ln(WAVES[1] / WAVES[0])
}

fn wave_at(part: f64) -> f64 {
    WAVES[0] * pow(WAVES[1] / WAVES[0], part)
}

impl Glow {
    /// The colour an eye sees, and how much of it, on a scale that spans the
    /// huge range from a dull red to a star.
    fn colour(&self) -> Color32 {
        let most = glow::glow(glow::brightest(self.hot).clamp(4e-7, 7e-7), self.hot);
        let tint = mixed(|w| glow::glow(w, self.hot) / most);
        let top = tint.iter().copied().fold(1e-12, f64::max);
        // Watts of visible light from each square metre.
        let light = glow::seen(self.hot) * glow::power(self.hot);
        let bright = (0.12 * ln(light / 0.02)).clamp(0.0, 1.0);
        shown(tint.map(|x| x / top), bright * bright)
    }

    /// A packet that left at this step: its direction and wavelength, picked
    /// with the chances that Planck's curve gives.
    fn packet(&self, born: u64) -> (f64, f64) {
        let mut dice = Random::new(born);
        let angle = dice.range(0.0, TAU);
        // Packets in each stretch of ln λ: power × λ, times λ for their number.
        let often = |w: f64| glow::glow(w, self.hot) * w * w;
        // That is most at hc/λkT = 3 or so.
        let most = 1.05 * often(NATURE.h * NATURE.c / (2.82 * NATURE.k_b * self.hot));
        for _ in 0..200 {
            let wave = wave_at(dice.range(0.0, 1.0));
            if dice.range(0.0, most) < often(wave) {
                return (angle, wave);
            }
        }
        (angle, glow::brightest(self.hot))
    }

    fn draw_chart(&self, p: &Paper, painter: &Painter) {
        let [left, right, foot, top] = CHART;
        let peak = glow::brightest(self.hot);
        let most = glow::glow(peak, self.hot);
        let spot = |part: f64| {
            let wave = wave_at(part);
            let high = (glow::glow(wave, self.hot) / most).min(1.0);
            (wave, v3(left + (right - left) * part, foot + (top - foot) * high, 0.0))
        };
        let mut mesh = Mesh::default();
        let mut line = vec![];
        const N: u32 = 260;
        for i in 0..=N {
            let (wave, r) = spot(f64::from(i) / f64::from(N));
            let seen = (380e-9..720e-9).contains(&wave);
            let tint = if seen { shown(pure(wave), 0.9) } else { Color32::from_white_alpha(18) };
            mesh.colored_vertex(p.at(v3(r.x, foot, 0.0)), tint);
            mesh.colored_vertex(p.at(r), tint);
            line.push(p.at(r));
            if i > 0 {
                mesh.add_triangle(2 * i - 2, 2 * i - 1, 2 * i);
                mesh.add_triangle(2 * i - 1, 2 * i, 2 * i + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
        painter.line(line, Stroke::new(2.0, CHALK));
        painter
            .line_segment([p.at(v3(left, foot, 0.0)), p.at(v3(right, foot, 0.0))], Stroke::new(1.4, CHALK));
        for (wave, text) in [(1e-7, "0.1"), (1e-6, "1"), (1e-5, "10 µm")] {
            let at = p.at(v3(across(wave), foot, 0.0));
            painter.line_segment([at, at + Vec2::new(0.0, 5.0)], Stroke::new(1.2, CHALK));
            words(painter, at + Vec2::new(0.0, 7.0), Align2::CENTER_TOP, text, FAINT);
        }
        // What eyes can see.
        let [a, b] = [380e-9, 720e-9].map(across);
        for i in 0..40 {
            let part = |k: i32| a + (b - a) * f64::from(k) / 40.0;
            let wave = 380e-9 * pow(720.0 / 380.0, (f64::from(i) + 0.5) / 40.0);
            let band =
                Rect::from_two_pos(p.at(v3(part(i), foot, 0.0)), p.at(v3(part(i + 1), foot - 0.14, 0.0)));
            painter.rect_filled(band, 0.0, shown(pure(wave), 0.9));
        }
        let mid = p.at(v3((left + right) / 2.0, foot - 0.75, 0.0));
        words(painter, mid, Align2::CENTER_TOP, "Wavelength of the light", FAINT);
        let tip = p.at(v3(across(peak), top, 0.0));
        dashes(painter, tip, p.at(v3(across(peak), foot, 0.0)), Stroke::new(1.4, SUN));
        let frame = Rect::from_two_pos(p.at(v3(left, top, 0.0)), p.at(v3(right, foot, 0.0)));
        crate::plots::reading(painter, "glow", frame, CHALK, |q| {
            let (wave, r) = spot(f64::from((q.x - frame.left()) / frame.width()).clamp(0.0, 1.0));
            let share = 100.0 * glow::glow(wave, self.hot) / most;
            let wave = if wave < 1e-6 {
                format!("at {:.0} nm", wave * 1e9)
            } else {
                format!("at {:.2} µm", wave * 1e6)
            };
            Some((p.at(r), [format!("{share:.0} % of the most"), wave]))
        });
        let text = match peak {
            w if w < 380e-9 => "Most is ultraviolet".into(),
            w if w > 720e-9 => "Most is infrared: heat".into(),
            w => format!("Most is {}", name(w)),
        };
        words(painter, tip - Vec2::new(0.0, 5.0), Align2::CENTER_BOTTOM, text, SUN);
    }
}

impl Lab for Glow {
    fn about(&self) -> &str {
        "Everything glows, even your hand. Its light is infrared, which eyes cannot see. Hotter things give \
         off more light, of shorter waves: first red, then white, then blue. Drag the temperature."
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
        vec![check_glow(self.hot)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Temperature", self.hot, "K"),
            ("Brightest wavelength", glow::brightest(self.hot) * 1e9, "nm"),
            ("Power from each m²", glow::power(self.hot), "W"),
            ("Part that eyes can see", 100.0 * glow::seen(self.hot), "%"),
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
        let at = v3(TUBE[0], level(self.hot), 0.0);
        Some((camera.to_screen(at), "Drag me up. When does it glow white?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let unit = camera.scale as f32;
        // Packets of light on their way out.
        for k in 0..LASTS / EVERY {
            let Some(born) = (self.step / EVERY).checked_sub(k) else { break };
            let age = (self.step - born * EVERY) as f64 / LASTS as f64;
            let (angle, wave) = self.packet(born);
            let far = RADIUS + 1.25 * age;
            let at = p.at(BALL + v3(cos(angle), sin(angle), 0.0) * far);
            let seen = (380e-9..720e-9).contains(&wave);
            let ink = if seen { shown(pure(wave), 1.0) } else { Color32::from_gray(0x70) };
            inside.circle_filled(at, if seen { 4.0 } else { 2.5 }, ink.gamma_multiply(1.0 - age as f32));
        }
        let glow = self.colour();
        for i in (1..=6).rev() {
            let wide = 1.0 + 0.09 * i as f32;
            inside.circle_filled(p.at(BALL), RADIUS as f32 * unit * wide, glow.gamma_multiply(0.07));
        }
        inside.circle(p.at(BALL), RADIUS as f32 * unit, Color32::from_rgb(0x26, 0x2B, 0x2D), Stroke::NONE);
        let [r, g, b, _] = glow.to_array();
        inside.circle(
            p.at(BALL),
            RADIUS as f32 * unit,
            Color32::from_rgba_premultiplied(r, g, b, r.max(g).max(b)),
            Stroke::new(1.4, FAINT),
        );
        let near = THINGS.iter().min_by(|a, b| {
            let off = |t: f64| ln(t / self.hot).abs();
            off(a.0).total_cmp(&off(b.0))
        });
        let under = p.at(BALL - v3(0.0, 2.35, 0.0));
        let name = near.map_or("", |t| t.1);
        words(&inside, under, Align2::CENTER_TOP, "About as hot as", FAINT);
        big(&inside, under + Vec2::new(0.0, 15.0), Align2::CENTER_TOP, name, 16.0, CHALK);
        // The thermometer.
        let tube = Rect::from_two_pos(
            p.at(v3(TUBE[0] - 0.09, TUBE[1], 0.0)),
            p.at(v3(TUBE[0] + 0.09, TUBE[2], 0.0)),
        );
        inside.rect_filled(tube, 4.0, Color32::from_white_alpha(28));
        let red = Color32::from_rgb(0xE2, 0x57, 0x4C);
        let full = Rect::from_two_pos(tube.left_bottom(), p.at(v3(TUBE[0] + 0.09, level(self.hot), 0.0)));
        inside.rect_filled(full, 4.0, red);
        inside.circle_filled(tube.center_bottom(), 0.2 * unit, red);
        for (t, _) in THINGS {
            let at = p.at(v3(TUBE[0] - 0.12, level(t), 0.0));
            inside.line_segment([at, at - Vec2::new(5.0, 0.0)], Stroke::new(1.2, FAINT));
        }
        let at = p.at(v3(TUBE[0], level(self.hot), 0.0));
        handle(&inside, at);
        let text = if self.hot < 1000.0 {
            format!("{:.0} °C", self.hot - 273.15)
        } else {
            format!("{:.0} °C", ((self.hot - 273.15) / 10.0).round() * 10.0)
        };
        big(&inside, at - Vec2::new(0.0, 13.0), Align2::CENTER_BOTTOM, text, 15.0, CHALK);
        self.draw_chart(&p, &inside);
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let on = (touch.at.x - TUBE[0]).abs() < 0.3 + touch.reach
                    && (TUBE[1] - 0.4..TUBE[2] + 0.4).contains(&touch.at.y);
                self.hand.down(on.then_some(()))
            }
            Phase::Move => {
                self.hand.held?;
                let part = ((touch.at.y - TUBE[1]) / (TUBE[2] - TUBE[1])).clamp(0.0, 1.0);
                self.hot = COLD * pow(HOT / COLD, part);
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
