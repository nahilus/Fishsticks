//! Muons from the sky, which live too short to get here, unless their clocks
//! run slow.

use super::{BAD, GOOD, HALF, HIGH, Hand, SUN, big};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, words};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, FontId, Mesh, Painter, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::constants::NATURE;
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_shower};
use fs_nuclei::Shower;
use fs_nuclei::shower::{LIFE, State};

const HEIGHT: f64 = 10_000.0;
const STEP: f64 = 2e-7;
/// The sky: left, right, ground, top.
const SKY: [f64; 4] = [-3.2, 3.0, -3.3, 3.9];

#[derive(Clone)]
pub struct Muons {
    shower: Shower,
    from_muon: bool,
    hand: Hand<()>,
}

pub fn muons() -> Box<dyn Lab> {
    let shower = Shower::new(HEIGHT, 0.994, 1.1e6, STEP, 1941);
    Box::new(Muons { shower, from_muon: false, hand: Hand::default() })
}

fn high(metres: f64) -> f64 {
    SKY[2] + (SKY[3] - SKY[2]) * metres / HEIGHT
}

impl Muons {
    fn draw_sky(&self, painter: &Painter, onto: Rect) {
        let mut mesh = Mesh::default();
        let (up, down) = (Color32::from_rgb(0x12, 0x1B, 0x33), Color32::from_rgb(0x4D, 0x7C, 0xA8));
        mesh.colored_vertex(onto.left_top(), up);
        mesh.colored_vertex(onto.right_top(), up);
        mesh.colored_vertex(onto.left_bottom(), down);
        mesh.colored_vertex(onto.right_bottom(), down);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(1, 2, 3);
        painter.add(Shape::mesh(mesh));
    }

    /// The air as someone on the ground has it, with muons on their way down.
    fn draw_ground(&self, p: &Paper, painter: &Painter) {
        let [left, right, ground, top] = SKY;
        self.draw_sky(painter, Rect::from_two_pos(p.at(v3(left, top, 0.0)), p.at(v3(right, ground, 0.0))));
        for m in self.shower.muons() {
            let x = left + 0.2 + (right - left - 0.4) * m.place;
            let at = p.at(v3(x, high(HEIGHT - m.speed * NATURE.c * m.age).max(ground), 0.0));
            let from = p.at(v3(x, high(HEIGHT), 0.0));
            let ink = match m.state {
                State::Flying => SUN,
                State::Landed => GOOD,
                State::Decayed => BAD,
            };
            painter.line_segment([from, at], Stroke::new(1.2, ink.gamma_multiply(0.35)));
            match m.state {
                State::Flying => drop(painter.circle_filled(at, 4.0, ink)),
                State::Landed => drop(painter.circle_filled(at, 3.0, ink)),
                State::Decayed => {
                    for d in [Vec2::new(3.5, 3.5), Vec2::new(3.5, -3.5)] {
                        painter.line_segment([at - d, at + d], Stroke::new(1.8, ink));
                    }
                }
            }
        }
        for km in [0.0, 5.0, 10.0] {
            let at = p.at(v3(left, high(1000.0 * km), 0.0)) - Vec2::new(6.0, 0.0);
            words(painter, at, Align2::RIGHT_CENTER, format!("{km:.0} km"), FAINT);
        }
    }

    /// The same air as the latest muon has it: thin, and rushing up.
    fn draw_muon(&self, p: &Paper, painter: &Painter) {
        let [left, right, ground, top] = SKY;
        let thick = (top - ground) / self.shower.gamma();
        // The latest that is on its way, or the last that was.
        let all = self.shower.muons();
        let m = all.iter().rev().find(|m| m.state == State::Flying).or(all.last());
        let Some(m) = m else { return };
        let middle = 0.8;
        // On its own clock, the ground comes at the same speed over a shorter way.
        let gone = m.own * m.speed * NATURE.c * (top - ground) / HEIGHT;
        let air = Rect::from_two_pos(
            p.at(v3(left, middle + gone, 0.0)),
            p.at(v3(right, middle + gone - thick, 0.0)),
        );
        self.draw_sky(painter, air);
        let earth = Rect::from_two_pos(
            air.left_bottom(),
            air.right_bottom() + Vec2::new(0.0, 0.35 * p.camera.scale as f32),
        );
        painter.rect_filled(earth, 0.0, Color32::from_rgb(0x4F, 0x7A, 0x4C));
        let at = p.at(v3(0.5 * (left + right), middle, 0.0));
        painter.circle(at, 9.0, SUN, Stroke::new(1.6, Color32::WHITE));
        words(painter, at + Vec2::new(15.0, 0.0), Align2::LEFT_CENTER, "A muon, at rest", CHALK);
        let text = format!("{:.2} µs old. It lives {:.1} µs on average", m.own * 1e6, LIFE * 1e6);
        words(painter, at - Vec2::new(0.0, 16.0), Align2::CENTER_BOTTOM, text, SUN);
        let metres = HEIGHT / self.shower.gamma();
        let text = format!("All of the air, {metres:.0} m thick, rushes up");
        let under = p.at(v3(0.5 * (left + right), -2.6, 0.0));
        big(painter, under, Align2::CENTER_CENTER, text, 14.0, CHALK);
    }
}

impl Lab for Muons {
    fn about(&self) -> &str {
        "Rays from space make muons high in the air, and one goes through your hand each second. They live \
         2 µs on average, far too short to come this far. But moving clocks run slow, so many arrive. \
         Change their speed, or look from a muon."
    }

    fn step(&mut self) {
        self.shower.step();
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.shower.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_shower(&self.shower)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let (ended, landed) = self.shower.ended();
        vec![
            ("Reached the ground", 100.0 * landed as f64 / ended.max(1) as f64, "%"),
            ("Seconds here for one of theirs, γ", self.shower.gamma(), ""),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        1.2e-5
    }

    fn observer(&self) -> &str {
        if self.from_muon { "Muon" } else { "Ground" }
    }

    fn observers(&self) -> Vec<String> {
        vec!["Ground".into(), "Muon".into()]
    }

    fn look_from(&mut self, index: usize) {
        self.from_muon = index == 1;
    }

    fn stage(&mut self, step: &fs_session::Step) {
        if let Some(view) = &step.view {
            self.from_muon = view == "Muon";
        }
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(v3(4.75, 1.2, 0.0)), "Drag this up and down to change their speed"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        if self.from_muon {
            self.draw_muon(&p, &inside);
        } else {
            let ground = Rect::from_two_pos(p.at(v3(-HALF.x, SKY[2], 0.0)), p.at(v3(HALF.x, -HALF.y, 0.0)));
            inside.rect_filled(ground, 0.0, Color32::from_rgb(0x35, 0x52, 0x36));
            self.draw_ground(&p, &inside);
        }
        // Speed, big enough to grab.
        let at = p.at(v3(4.75, 1.2, 0.0));
        crate::optics::handle(&inside, at);
        let up = at - Vec2::new(0.0, 14.0);
        big(&inside, up, Align2::CENTER_BOTTOM, format!("{:.4} c", self.shower.speed), 18.0, SUN);
        let text = format!("Their clocks run {:.1} times slower", self.shower.gamma());
        let galley = inside.layout(
            text,
            FontId::proportional(13.0 * crate::optics::letters(&inside)),
            CHALK,
            3.3 * camera.scale as f32,
        );
        inside.galley(at + Vec2::new(-galley.size().x / 2.0, 14.0), galley, CHALK);
        let (ended, landed) = self.shower.ended();
        let part = if ended > 0 { 100.0 * landed as f64 / ended as f64 } else { 0.0 };
        let at = p.at(v3(4.75, -1.0, 0.0));
        big(&inside, at, Align2::CENTER_BOTTOM, format!("{part:.0} %"), 26.0, GOOD);
        words(&inside, at, Align2::CENTER_TOP, "reach the ground", CHALK);
        let bare = 100.0 * self.shower.chance_without();
        let text = if bare < 0.001 { "almost none".into() } else { format!("{bare:.2} %") };
        let at = at + Vec2::new(0.0, 24.0);
        words(&inside, at, Align2::CENTER_TOP, format!("If clocks never slowed:\n{text}"), BAD);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            // As γ, since everything happens close to c.
            let mut gamma = self.shower.gamma();
            let edit =
                slide(ui, Icon::Energy, "How much slower their clocks run, γ", &mut gamma, 1.2..=30.0, "×");
            if edit != Edit::None {
                self.go(gamma);
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let off = touch.at - v3(4.75, 1.2, 0.0);
                self.hand.down((off.x.abs() < 1.2 && off.y.abs() < 0.7 + touch.reach).then_some(()))
            }
            Phase::Move => {
                self.hand.held?;
                let part = ((touch.at.y + 1.0) / 4.4).clamp(0.0, 1.0);
                self.go(1.2 * fs_core::math::pow(25.0, part));
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}

impl Muons {
    fn go(&mut self, gamma: f64) {
        self.shower.speed = (1.0 - 1.0 / (gamma * gamma)).sqrt();
        self.shower.afresh();
    }
}
