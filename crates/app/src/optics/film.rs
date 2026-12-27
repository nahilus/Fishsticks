//! A soap film that drains, and the colours that it throws back.

use super::colour::{mixed, pure, shown};
use super::{CHALK, FAINT, Paper, Slide, boxed, words};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::theme;
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Mesh, Painter, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{TAU, cos};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_film};
use fs_optics::Film;
use fs_optics::film::drained;

/// The film, in metres. Its top is at y = 0.
const WIDE: f64 = 0.035;
const TALL: f64 = 0.05;
/// Soapy water.
const SOAP: f64 = 1.34;
const VISCOSITY: f64 = 1.0e-3;
const DENSITY: f64 = 1000.0;
const G: f64 = 9.80;
/// It has drained for this long when the scene starts.
const AGE: f64 = 9000.0;
const STEP: f64 = 2.0;
const GREEN: f64 = 550e-9;
/// A film throws back little light, so it is shown this much brighter.
const LIFT: f64 = 11.0;
const ROWS: usize = 240;

#[derive(Clone)]
pub struct Soap {
    film: Film,
    /// Between the way to the eye and the line square to the film.
    angle: f64,
    /// How far down the film the chart is for.
    down: f64,
    step: u64,
    picture: Slide,
    held: bool,
    fresh: bool,
}

pub fn soap() -> Box<dyn Lab> {
    boxed(Soap {
        film: Film { above: 1.0, film: SOAP, below: 1.0 },
        angle: 0.0,
        down: 0.024,
        step: 0,
        picture: Slide::default(),
        held: false,
        fresh: false,
    })
}

impl Soap {
    fn thick(&self, down: f64) -> f64 {
        drained(down.max(0.0), AGE + self.step as f64 * STEP, VISCOSITY, DENSITY, G)
    }

    fn back(&self, thick: f64, wave: f64) -> f64 {
        self.film.reflected(thick, wave, cos(self.angle * TAU / 360.0))
    }

    fn colour(&self, thick: f64) -> Color32 {
        shown(mixed(|w| self.back(thick, w)), LIFT)
    }

    /// Part of each colour that comes back, from violet to red.
    fn draw_chart(&self, p: &Paper, painter: &Painter) {
        let (left, right, foot, top) = (0.046, 0.094, -0.044, -0.009);
        let most = 0.10;
        let thick = self.thick(self.down);
        let mut mesh = Mesh::default();
        let mut line = vec![];
        const N: u32 = 150;
        for i in 0..=N {
            let part = f64::from(i) / f64::from(N);
            let wave = (400.0 + 300.0 * part) * 1e-9;
            let x = left + (right - left) * part;
            let y = foot + (top - foot) * (self.back(thick, wave) / most).min(1.0);
            let tint = shown(pure(wave), 0.85);
            mesh.colored_vertex(p.at(v3(x, foot, 0.0)), tint);
            mesh.colored_vertex(p.at(v3(x, y, 0.0)), tint);
            line.push(p.at(v3(x, y, 0.0)));
            if i > 0 {
                let k = 2 * i;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
        painter.line(line, Stroke::new(1.6, Color32::WHITE));
        painter
            .line_segment([p.at(v3(left, foot, 0.0)), p.at(v3(right, foot, 0.0))], Stroke::new(1.4, CHALK));
        for nm in [400.0, 500.0, 600.0, 700.0] {
            let at = p.at(v3(left + (right - left) * (nm - 400.0) / 300.0, foot, 0.0));
            words(painter, at + Vec2::new(0.0, 4.0), Align2::CENTER_TOP, format!("{nm:.0}"), FAINT);
        }
        let frame = Rect::from_two_pos(p.at(v3(left, top, 0.0)), p.at(v3(right, foot, 0.0)));
        crate::plots::reading(painter, "film", frame, Color32::WHITE, |q| {
            let part = f64::from((q.x - frame.left()) / frame.width()).clamp(0.0, 1.0);
            let nm = 400.0 + 300.0 * part;
            let back = self.back(thick, nm * 1e-9);
            let dot =
                p.at(v3(left + (right - left) * part, foot + (top - foot) * (back / most).min(1.0), 0.0));
            Some((dot, [format!("{:.1} % comes back", 100.0 * back), format!("at {nm:.0} nm")]))
        });
        let title = p.at(v3((left + right) / 2.0, top, 0.0)) - Vec2::new(0.0, 10.0);
        words(painter, title, Align2::CENTER_BOTTOM, "Colours thrown back at the line", CHALK);
        let under = p.at(v3((left + right) / 2.0, foot, 0.0)) + Vec2::new(0.0, 20.0);
        words(painter, under, Align2::CENTER_TOP, "Wavelength (nm)", FAINT);
    }
}

impl Lab for Soap {
    fn about(&self) -> &str {
        "A soap film hangs in a frame, and its water sinks slowly. Light from its front and its back adds up \
         for some colours and cancels for others. Drag the line to see which."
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
        vec![check_film(&self.film, GREEN)]
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let thick = self.thick(self.down);
        vec![
            ("Thickness at the line", thick * 1e9, "nm"),
            ("Green light thrown back", 100.0 * self.back(thick, GREEN), "%"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (v3(0.040, -0.024, 0.0), 0.080)
    }

    fn speed(&self) -> f64 {
        600.0
    }

    fn observer(&self) -> &str {
        "Frame"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(v3(WIDE, -self.down, 0.0)), "Drag this line. Which colours come back?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let room = p.night(v3(-0.022, 0.005, 0.0), v3(0.102, -0.057, 0.0));
        let inside = p.within(room);
        let dots = (0..ROWS).flat_map(|i| {
            let colour = self.colour(self.thick(TALL * (i as f64 + 0.5) / ROWS as f64));
            [colour; 2]
        });
        let dots = dots.collect();
        let all = Rect::from_two_pos(p.at(V3::ZERO), p.at(v3(WIDE, -TALL, 0.0)));
        self.picture.show(&inside, all, [2, ROWS], dots);
        let frame = Stroke::new(4.0, if self.film.below > 1.1 { theme::PICKED } else { theme::YELLOW });
        inside.rect_stroke(all, 3.0, frame, eframe::egui::StrokeKind::Outside);
        let end = |x: f64| p.at(v3(x, -self.down, 0.0));
        for (width, ink) in [(3.6, Color32::BLACK), (1.6, Color32::WHITE)] {
            inside.line_segment([end(0.0), end(WIDE + 0.001)], Stroke::new(width, ink));
        }
        inside.circle(end(WIDE + 0.0015), 6.0, Color32::WHITE, Stroke::new(1.4, theme::INK));
        let text = format!("{:.0} nm", self.thick(self.down) * 1e9);
        words(&inside, end(WIDE + 0.0015) + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, text, CHALK);
        self.draw_chart(&p, &inside);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal_wrapped(|ui| {
            for (below, label) in [(1.0, "Air behind"), (1.52, "Glass behind")] {
                let on = self.film.below == below;
                if ui.selectable_label(on, label).clicked() && !on {
                    (self.film.below, edit) = (below, Edit::New);
                }
            }
            let slid = slide(ui, Icon::Angle, "Look at it from the side", &mut self.angle, 0.0..=75.0, "°");
            if slid != Edit::None {
                edit = slid;
            }
        });
        edit
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let near = (touch.at.y + self.down).abs() < 1.5 * touch.reach;
                self.held = near && touch.at.x > -touch.reach && touch.at.x < WIDE + 2.0 * touch.reach;
                self.fresh = true;
                self.held.then_some(Edit::None)
            }
            Phase::Move => {
                if !self.held {
                    return None;
                }
                self.down = (-touch.at.y).clamp(0.0, TALL);
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Up => std::mem::take(&mut self.held).then_some(Edit::None),
        }
    }
}
