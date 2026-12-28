//! Two particles that share one state, and Bell's test of whether they could
//! have agreed on their answers beforehand.

use super::{BAD, BLUE, GOOD, HALF, HIGH, Hand, SUN, big, choose, either, new_row_if_narrow};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, dashes, handle, words};
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use fs_core::math::{PI, TAU, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_pairs};
use fs_quantum::spin::{ANGLES, FLIGHT, TICK};
use fs_quantum::{Pairs, Tie};

/// The dials, their size, and where pairs come from.
const DIALS: [V3; 2] = [v3(-4.9, 2.1, 0.0), v3(4.9, 2.1, 0.0)];
const ROUND: f64 = 1.0;
/// The graph: left, right, foot, top.
const GRAPH: [f64; 4] = [-5.6, 0.4, -3.7, -0.6];
/// The scale for Bell's sum, from 0 to 4.
const SCALE: [f64; 2] = [1.9, 6.2];

#[derive(Clone)]
pub struct Bell {
    pairs: Pairs,
    hand: Hand<usize>,
}

pub fn bell() -> Box<dyn Lab> {
    Box::new(Bell { pairs: Pairs::new([0.0, 0.0]), hand: Hand::default() })
}

fn way(angle: f64) -> V3 {
    v3(sin(angle), cos(angle), 0.0)
}

impl Bell {
    fn graph(&self, p: &Paper, painter: &Painter) {
        let [left, right, foot, top] = GRAPH;
        let at = |angle: f64, part: f64| {
            p.at(v3(left + (right - left) * angle / PI, foot + (top - foot) * part, 0.0))
        };
        let room = Rect::from_two_pos(at(0.0, 0.0), at(PI, 1.0));
        painter.rect_stroke(room, 0.0, Stroke::new(1.0, FAINT), StrokeKind::Outside);
        for (tie, ink) in [(Tie::Lists, FAINT), (Tie::Shared, BLUE)] {
            let one = |k: i32| {
                let a = f64::from(k) * PI / 60.0;
                at(a, Pairs::due(tie, a))
            };
            painter.line((0..=60).map(one).collect(), Stroke::new(1.6, ink));
        }
        words(painter, at(0.55, 0.62), Align2::RIGHT_TOP, "lists", FAINT);
        words(painter, at(1.0, 0.9), Align2::LEFT_CENTER, "one shared state", BLUE);
        for (k, [opposite, all]) in self.pairs.seen.iter().enumerate() {
            if *all > 0 {
                let part = f64::from(*opposite) / f64::from(*all);
                let r = 3.0 + (f64::from(*all) / 100.0).min(1.0) * 3.0;
                painter.circle(
                    at(k as f64 * PI / (ANGLES - 1) as f64, part),
                    r as f32,
                    SUN,
                    Stroke::new(1.0, Color32::BLACK),
                );
            }
        }
        for (a, name) in [(0.0, "0°"), (0.5, "90°"), (1.0, "180°")] {
            words(painter, at(a * PI, 0.0) + Vec2::new(0.0, 4.0), Align2::CENTER_TOP, name, FAINT);
        }
        words(
            painter,
            at(0.0, 1.0) - Vec2::new(0.0, 5.0),
            Align2::LEFT_BOTTOM,
            "Opposite answers, by the angle between the dials",
            CHALK,
        );
        for (y, name) in [(0.0, "0 %"), (1.0, "100 %")] {
            words(painter, at(0.0, y) - Vec2::new(5.0, 0.0), Align2::RIGHT_CENTER, name, FAINT);
        }
    }

    /// Bell's sum on a scale, or how the pairs at these dials came out.
    fn score(&self, p: &Paper, painter: &Painter) {
        let middle = 0.5 * (SCALE[0] + SCALE[1]);
        if !self.pairs.test {
            let [same, opposite] = self.pairs.table[0][0];
            let all = same + opposite;
            if all > 0 {
                let part = 100.0 * f64::from(opposite) / f64::from(all);
                big(
                    painter,
                    p.at(v3(middle, -1.6, 0.0)),
                    Align2::CENTER_CENTER,
                    format!("{part:.0} %"),
                    30.0,
                    SUN,
                );
                let at = p.at(v3(middle, -2.2, 0.0));
                words(painter, at, Align2::CENTER_TOP, format!("opposite answers in {all} pairs"), CHALK);
            }
            return;
        }
        let at = |s: f64, y: f64| p.at(v3(SCALE[0] + (SCALE[1] - SCALE[0]) * s / 4.0, y, 0.0));
        let y = -2.6;
        painter.rect_filled(
            Rect::from_two_pos(at(0.0, y + 0.22), at(2.0, y - 0.22)),
            0.0,
            Color32::from_rgb(0x3E, 0x4C, 0x48),
        );
        painter.line_segment([at(0.0, y), at(4.0, y)], Stroke::new(1.2, FAINT));
        painter.line_segment([at(2.0, y + 0.45), at(2.0, y - 0.45)], Stroke::new(2.4, CHALK));
        words(painter, at(1.95, y - 0.5), Align2::RIGHT_TOP, "lists: 2 at most", CHALK);
        words(painter, at(0.0, y - 0.05) + Vec2::new(-5.0, 0.0), Align2::RIGHT_CENTER, "0", FAINT);
        let Some([sum, scatter, _]) = self.pairs.sum() else {
            words(painter, at(2.0, y + 0.9), Align2::CENTER_CENTER, "counting...", FAINT);
            return;
        };
        let ink = if sum - 5.0 * scatter > 2.0 { GOOD } else { SUN };
        let (a, b) = (at((sum - scatter).clamp(0.0, 4.0), y), at((sum + scatter).clamp(0.0, 4.0), y));
        painter.line_segment([a, b], Stroke::new(3.0, ink));
        painter.circle(at(sum.clamp(0.0, 4.0), y), 7.0, ink, Stroke::new(1.4, CHALK));
        big(painter, at(2.0, y + 1.35), Align2::CENTER_CENTER, format!("S = {sum:.2}"), 26.0, ink);
        let text = if sum - 5.0 * scatter > 2.0 { "No lists can do this" } else { "Lists could do this" };
        words(painter, at(2.0, y + 0.85), Align2::CENTER_CENTER, text, ink);
    }
}

impl Lab for Bell {
    fn about(&self) -> &str {
        "Pairs of particles fly apart. Whichever way you measure one, along the dial or against it is pure \
         chance. But if both dials are the same, the other one always gives the opposite answer. Did they \
         carry a list of answers with them? Turn the dials, compare, and run Bell's test."
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "turned" => {
                    self.pairs.dials = [0.0, PI / 4.0];
                    self.pairs.afresh();
                }
                "lists" => {
                    self.pairs.tie = Tie::Lists;
                    self.pairs.forget();
                }
                "shared" => {
                    self.pairs.tie = Tie::Shared;
                    self.pairs.forget();
                }
                "test" => {
                    self.pairs.dials = [0.0, PI / 4.0];
                    self.pairs.test = true;
                    self.pairs.afresh();
                }
                "many" => self.pairs.many(1000),
                _ => {}
            }
        }
    }

    fn step(&mut self) {
        self.pairs.step();
    }

    fn step_size(&self) -> f64 {
        TICK
    }

    fn step_number(&self) -> u64 {
        self.pairs.steps
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_pairs(&self.pairs)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let all: u32 = self.pairs.table.iter().flatten().flatten().sum();
        vec![("Pairs", f64::from(all), ""), ("Bell's sum S", self.pairs.sum().map_or(0.0, |s| s[0]), "")]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        55.0 * TICK
    }

    fn observer(&self) -> &str {
        "Source"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = DIALS[1] + way(self.pairs.dials[1]) * ROUND;
        Some((camera.to_screen(at), "Both answers are always opposite. Turn this dial: are they still?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let scale = camera.scale;
        let from = 0.5 * (DIALS[0] + DIALS[1]);
        dashes(&inside, p.at(DIALS[0]), p.at(DIALS[1]), Stroke::new(1.0, FAINT.gamma_multiply(0.6)));
        inside.circle(
            p.at(from),
            (0.3 * scale) as f32,
            Color32::from_rgb(0x55, 0x60, 0x5C),
            Stroke::new(1.4, CHALK),
        );
        words(&inside, p.at(from + v3(0.0, 0.42, 0.0)), Align2::CENTER_BOTTOM, "Source of pairs", FAINT);
        let gone = self.pairs.flown as f64 / FLIGHT as f64;
        if gone > 0.0 && gone < 1.0 {
            let spots = DIALS.map(|d| from + (d - from) * gone);
            if self.pairs.tie == Tie::Shared {
                inside.line_segment(spots.map(|r| p.at(r)), Stroke::new(3.0, BLUE.gamma_multiply(0.35)));
            }
            for r in spots {
                inside.circle(p.at(r), (0.14 * scale) as f32, BLUE, Stroke::new(1.2, CHALK));
                if self.pairs.tie == Tie::Lists {
                    let at = p.at(r + v3(0.0, 0.32, 0.0));
                    let card = Rect::from_center_size(at, Vec2::new(0.26, 0.34) * scale as f32);
                    inside.rect_filled(card, 1.0, CHALK);
                    for i in 1..4 {
                        let y = card.top() + card.height() * i as f32 / 4.0;
                        inside.line_segment(
                            [Pos2::new(card.left() + 2.0, y), Pos2::new(card.right() - 2.0, y)],
                            Stroke::new(1.0, FAINT),
                        );
                    }
                }
            }
        }
        let shown = self.pairs.last.filter(|_| self.pairs.flown < FLIGHT / 2 || self.pairs.flown >= FLIGHT);
        for (side, dial) in DIALS.into_iter().enumerate() {
            inside.circle(
                p.at(dial),
                (ROUND * scale) as f32,
                Color32::from_rgb(0x22, 0x2C, 0x2E),
                Stroke::new(1.4, FAINT),
            );
            // In the test, each detector picks one of two directions.
            let picks: &[usize] = if self.pairs.test { &[1, 0] } else { &[0] };
            for &pick in picks {
                let angle = self.pairs.angle(side, pick);
                let used =
                    !self.pairs.test || self.pairs.picks[side] == pick && self.pairs.flown >= FLIGHT / 2;
                let ink = if used { CHALK } else { FAINT.gamma_multiply(0.6) };
                let (a, b) = (dial - way(angle) * (0.8 * ROUND), dial + way(angle) * ROUND);
                inside.arrow(p.at(a), p.at(b) - p.at(a), Stroke::new(if used { 3.0 } else { 1.6 }, ink));
            }
            handle(&inside, p.at(dial + way(self.pairs.dials[side]) * ROUND));
            let under = p.at(dial - v3(0.0, ROUND + 0.15, 0.0));
            if let Some(r) = shown {
                let (text, ink) = if r.along[side] { ("along", GOOD) } else { ("against", BAD) };
                big(&inside, under, Align2::CENTER_TOP, text, 17.0, ink);
                let lamp = dial + v3([1.0, -1.0][side] * (ROUND + 0.4), -0.35, 0.0);
                inside.circle(p.at(lamp), (0.17 * scale) as f32, ink, Stroke::new(1.2, CHALK));
            }
            let degrees = self.pairs.dials[side].to_degrees().round();
            let at = p.at(dial + v3([1.0, -1.0][side] * (ROUND + 0.15), 0.35, 0.0));
            let anchor = [Align2::LEFT_CENTER, Align2::RIGHT_CENTER][side];
            words(&inside, at, anchor, format!("{degrees:.0}°"), CHALK);
        }
        self.graph(&p, &inside);
        self.score(&p, &inside);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let all = [(Tie::Shared, "One shared state"), (Tie::Lists, "Lists of answers")];
            let tied = choose(ui, &mut self.pairs.tie, &all);
            if tied != Edit::None {
                self.pairs.forget();
            }
            new_row_if_narrow(ui);
            let mut edit = Edit::None;
            if ui.selectable_label(self.pairs.test, "Bell's test").clicked() {
                self.pairs.test ^= true;
                if self.pairs.test && Pairs::between(self.pairs.dials[0], self.pairs.dials[1]) < 0.01 {
                    // The angles that show most.
                    self.pairs.dials[1] = self.pairs.dials[0] + PI / 4.0;
                }
                self.pairs.afresh();
                edit = Edit::New;
            }
            if ui.button("+ 1000").on_hover_text("A thousand more pairs").clicked() {
                self.pairs.many(1000);
                edit = Edit::New;
            }
            either(edit, tied)
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let near = (0..2).find(|&k| (DIALS[k] - touch.at).length() < ROUND + 0.2 + touch.reach);
                self.hand.down(near)
            }
            Phase::Move => {
                let k = self.hand.held?;
                let d = touch.at - DIALS[k];
                let step = PI / 12.0;
                let angle = ((atan2(d.x, d.y) / step).round() * step).rem_euclid(TAU);
                if (angle - self.pairs.dials[k]).abs() < 1e-9 {
                    return Some(Edit::None);
                }
                self.pairs.dials[k] = angle;
                self.pairs.afresh();
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
