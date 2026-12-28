//! Silver atoms through magnets that sort them by their spin.

use super::{BAD, BLUE, GOOD, HALF, HIGH, Hand, SUN, big};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, handle, words};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::math::{PI, TAU, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_magnets};
use fs_quantum::Row;
use fs_quantum::spin::{LONG, MAGNETS, Magnet, NEXT, STEP, offset};

/// Where the first magnet begins, and units to the next one and to a beam.
const FIRST: f64 = -4.75;
const WAY: f64 = 3.7;
const UP: f64 = 1.15;
/// Half the height of a magnet, and the dial above it.
const TALL: f64 = 0.62;
const DIAL: [f64; 2] = [1.25, 0.46];
/// Where the beam that does not go on is stopped, as a part of the way.
const STOP: f64 = 0.8;

#[derive(Clone)]
pub struct Magnets {
    row: Row,
    hand: Hand<usize>,
}

pub fn spin() -> Box<dyn Lab> {
    Box::new(Magnets { row: Row::new(&[0.0, PI / 2.0]), hand: Hand::default() })
}

/// Its direction, clockwise from upright.
fn way(angle: f64) -> V3 {
    v3(sin(angle), cos(angle), 0.0)
}

impl Magnets {
    /// The middle line of a magnet, where it begins.
    fn front(&self, stage: usize) -> V3 {
        let side = |m: &Magnet| if m.keeps { UP } else { -UP };
        let y: f64 = self.row.magnets[..stage].iter().map(side).sum();
        let left = 0.5 * WAY * (MAGNETS - self.row.magnets.len()) as f64;
        v3(FIRST + left + WAY * stage as f64, y, 0.0)
    }

    fn dial(&self, stage: usize) -> V3 {
        let m = self.row.magnets[stage];
        // On the side away from the beam that goes on.
        let up = if stage + 1 < self.row.magnets.len() && m.keeps { -1.0 } else { 1.0 };
        self.front(stage) + v3(0.5 * WAY * LONG / NEXT, up * DIAL[0], 0.0)
    }

    fn end(&self, stage: usize, along: bool) -> V3 {
        let last = stage + 1 == self.row.magnets.len();
        let goes = last || along == self.row.magnets[stage].keeps;
        let part = if goes { 1.0 } else { STOP };
        // The beams part from inside the magnet on.
        let half = 0.5 * LONG / NEXT;
        let up = UP * (part - half) / (1.0 - half) * if along { 1.0 } else { -1.0 };
        self.front(stage) + v3(WAY * part, up, 0.0)
    }

    fn change(&mut self) {
        self.row.afresh();
    }
}

impl Lab for Magnets {
    fn about(&self) -> &str {
        "Atoms of silver are tiny magnets that point anywhere. A strong magnet should push each by its own \
         amount. Yet there are only two answers: along the magnet's arrow, or against it. Turn the magnets, \
         and see what the second one makes of atoms that the first one has sorted."
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            let angles: &[f64] = match s.as_str() {
                "one" => &[0.0],
                "again" => &[0.0, 0.0],
                "sideways" => &[0.0, PI / 2.0],
                "third" => &[0.0, PI / 2.0, 0.0],
                _ => continue,
            };
            let mut row = Row::new(angles);
            row.steps = self.row.steps;
            self.row = row;
        }
    }

    fn step(&mut self) {
        self.row.step();
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.row.steps
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_magnets(&self.row).into_iter().collect()
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let last = self.row.magnets.last().map_or([0; 2], |m| m.out).map(f64::from);
        vec![
            ("Atoms through the last magnet", last[0] + last[1], ""),
            ("Along its arrow", 100.0 * last[0] / (last[0] + last[1]).max(1.0), "%"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        120.0 * STEP
    }

    fn observer(&self) -> &str {
        "Magnets"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let last = self.row.magnets.len() - 1;
        let at = self.dial(last) + way(self.row.magnets[last].angle) * DIAL[1];
        Some((camera.to_screen(at), "Turn this magnet. How many come out along its arrow?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let scale = camera.scale;
        // The oven.
        let from = self.front(0) - V3::X * (0.4 * WAY);
        let oven = Rect::from_two_pos(p.at(from + v3(-0.5, 0.5, 0.0)), p.at(from + v3(0.1, -0.5, 0.0)));
        inside.rect_filled(oven, 4.0, Color32::from_rgb(0x8A, 0x4B, 0x35));
        let at = oven.center_bottom() + Vec2::new(0.0, 5.0);
        words(&inside, at, Align2::CENTER_TOP, "Oven", FAINT);
        let faint = Stroke::new(1.2, FAINT.gamma_multiply(0.5));
        inside.line_segment([p.at(from), p.at(self.front(0))], faint);
        let count = self.row.magnets.len();
        for (k, m) in self.row.magnets.iter().enumerate() {
            let front = self.front(k);
            let half = front + v3(0.5 * WAY * LONG / NEXT, 0.0, 0.0);
            inside.line_segment([p.at(front), p.at(half)], faint);
            for along in [true, false] {
                inside.line_segment([p.at(half), p.at(self.end(k, along))], faint);
            }
            // Two poles, with the beam between them.
            for (s, tint) in [(1.0, BAD), (-1.0, BLUE)] {
                let a = front + v3(0.0, s * TALL, 0.0);
                let b = front + v3(WAY * LONG / NEXT, s * 0.36, 0.0);
                let pole = Rect::from_two_pos(p.at(a), p.at(b));
                inside.rect(
                    pole,
                    3.0,
                    tint.gamma_multiply(0.45),
                    Stroke::new(1.2, CHALK),
                    eframe::egui::StrokeKind::Inside,
                );
            }
            // The dial says how the whole magnet is turned about the beam.
            let (dial, r) = (self.dial(k), DIAL[1]);
            inside.circle(
                p.at(dial),
                (r * scale) as f32,
                Color32::from_rgb(0x22, 0x2C, 0x2E),
                Stroke::new(1.2, FAINT),
            );
            let tip = dial + way(m.angle) * r;
            inside.arrow(
                p.at(dial - way(m.angle) * (0.8 * r)),
                p.at(tip) - p.at(dial - way(m.angle) * (0.8 * r)),
                Stroke::new(2.4, CHALK),
            );
            handle(&inside, p.at(tip));
            let degrees = (m.angle.to_degrees().round() + 360.0) % 360.0;
            let at = p.at(dial + v3(r + 0.25, 0.0, 0.0));
            words(&inside, at, Align2::LEFT_CENTER, format!("{degrees:.0}°"), CHALK);
            let all = f64::from(m.out[0] + m.out[1]);
            for (i, along) in [true, false].into_iter().enumerate() {
                let end = self.end(k, along);
                let last = k + 1 == count;
                let part = 100.0 * f64::from(m.out[i]) / all.max(1.0);
                let text = if all > 0.0 { format!("{part:.0} %") } else { String::new() };
                if last {
                    let plate = Rect::from_center_size(p.at(end), Vec2::new(0.1, 0.75) * scale as f32);
                    inside.rect_filled(plate, 2.0, CHALK);
                    let glow = (all / 40.0).min(1.0) * part / 100.0;
                    inside.circle_filled(p.at(end), (0.16 * scale) as f32, GOOD.gamma_multiply(glow as f32));
                    let name = if along { "along" } else { "against" };
                    let right = end.x > 4.5;
                    let side = if right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
                    let at =
                        p.at(
                            end + v3(if right { -0.25 } else { 0.25 }, if along { 0.45 } else { -0.45 }, 0.0)
                        );
                    big(&inside, at, side, text, 19.0, GOOD);
                    let under = at + Vec2::new(0.0, if along { -19.0 } else { 19.0 });
                    words(&inside, under, side, name, FAINT);
                } else if along != m.keeps {
                    let stop = Rect::from_center_size(p.at(end), Vec2::new(0.22, 0.5) * scale as f32);
                    inside.rect(
                        stop,
                        3.0,
                        Color32::from_rgb(0x55, 0x60, 0x5C),
                        Stroke::new(1.4, CHALK),
                        eframe::egui::StrokeKind::Inside,
                    );
                    words(&inside, p.at(end + v3(0.25, 0.0, 0.0)), Align2::LEFT_CENTER, text, FAINT);
                }
            }
        }
        for f in &self.row.flyers {
            let y = f.off() / offset() * UP;
            let at = self.front(f.stage) + v3(f.gone / NEXT * WAY, y, 0.0);
            // Before the first magnet, nobody knows which way it points.
            let known = f.stage > 0 || f.gone > LONG;
            inside.circle_filled(p.at(at), (0.09 * scale) as f32, CHALK);
            if known {
                let from = if f.gone > LONG { f.stage } else { f.stage - 1 };
                let m = self.row.magnets[from];
                let along = if f.gone > LONG { f.along } else { m.keeps };
                let w = way(m.angle + if along { 0.0 } else { PI }) * 0.27;
                inside.arrow(p.at(at - w), p.at(at + w) - p.at(at - w), Stroke::new(2.0, SUN));
            }
        }
        let at = p.at(v3(-HALF.x + 0.2, -HALF.y + 0.15, 0.0));
        let text = "Each magnet is drawn upright. Its dial tells how it is turned about the beam";
        words(&inside, at, Align2::LEFT_BOTTOM, text, FAINT);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            ui.label("Magnets");
            let count = self.row.magnets.len();
            if ui.button("−").clicked() && count > 1 {
                self.row.magnets.pop();
                self.change();
                return Edit::New;
            }
            if ui.button("+").clicked() && count < MAGNETS {
                self.row.magnets.push(Magnet { angle: 0.0, keeps: true, out: [0; 2] });
                self.change();
                return Edit::New;
            }
            Edit::None
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let count = self.row.magnets.len();
                for k in 0..count - 1 {
                    // A tap on the stop puts it before the other beam.
                    let stop = self.end(k, !self.row.magnets[k].keeps);
                    if (stop - touch.at).length() < 0.35 + touch.reach {
                        self.row.magnets[k].keeps ^= true;
                        self.change();
                        self.hand.down(None);
                        return Some(Edit::New);
                    }
                }
                let off = |k: &usize| (self.dial(*k) - touch.at).length();
                let near = (0..count).min_by(|a, b| off(a).total_cmp(&off(b)));
                self.hand.down(near.filter(|k| off(k) < DIAL[1] + 0.2 + touch.reach))
            }
            Phase::Move => {
                let k = self.hand.held?;
                let d = touch.at - self.dial(k);
                let step = PI / 12.0;
                let angle = ((atan2(d.x, d.y) / step).round() * step).rem_euclid(TAU);
                if (angle - self.row.magnets[k].angle).abs() < 1e-9 {
                    return Some(Edit::None);
                }
                self.row.magnets[k].angle = angle;
                self.change();
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
