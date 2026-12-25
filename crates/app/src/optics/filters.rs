//! Light through a row of polarising filters, in three dimensions.

use super::boxed;
use crate::camera::Camera;
use crate::camera3::Camera3;
use crate::fields::picture::{Picture, blend};
use crate::fields::steer;
use crate::format::number;
use crate::icons::{Icon, button_in};
use crate::lab::{Edit, Lab};
use crate::theme;
use crate::waves::slide;
use eframe::egui::{Color32, Painter, PointerButton, Rect, Response, Ui};
use fs_core::math::{TAU, atan2, cos, sin};
use fs_core::{Id, V3, v3};
use fs_laws::{Verdict, check_row};
use fs_optics::{Filter, Row};
use std::cell::RefCell;
use std::rc::Rc;

const WAVE: f64 = 0.5e-6;
/// Drawn from here to there.
const REACH: f64 = 2.6e-6;
const RADIUS: f64 = 0.62e-6;
const MOST: usize = 5;
const DEGREE: f64 = TAU / 360.0;

struct View {
    camera: Camera3,
    held: Option<usize>,
    fresh: bool,
}

#[derive(Clone)]
pub struct Filters {
    row: Row,
    picked: usize,
    view: Rc<RefCell<View>>,
}

pub fn filters() -> Box<dyn Lab> {
    let mut camera = Camera3::over(Id(0).into(), V3::ZERO, 2.05e-6);
    (camera.yaw, camera.pitch) = (-0.62, 0.3);
    let filters = vec![Filter { at: -1.0e-6, angle: 0.0 }, Filter { at: 1.0e-6, angle: 60.0 * DEGREE }];
    boxed(Filters {
        row: Row::new(WAVE, None, filters, 40),
        picked: 1,
        view: Rc::new(RefCell::new(View { camera, held: None, fresh: false })),
    })
}

impl Filters {
    /// Space the filters evenly.
    fn spread(&mut self) {
        let n = self.row.filters.len() as f64;
        for (i, f) in self.row.filters.iter_mut().enumerate() {
            f.at = 1.6e-6 * (2.0 * (i as f64 + 0.5) / n - 1.0) * if n > 2.0 { 1.15 } else { 1.25 };
        }
    }

    /// The filter under a point of the view, nearest to the eye first.
    fn find(&self, camera: &Camera3, p: [f64; 2]) -> Option<usize> {
        let eye = camera.eye();
        let hit = |(i, f): (usize, &Filter)| {
            let r = camera.on_plane(p, V3::X * f.at, V3::X)?;
            ((r - V3::X * f.at).length() < 1.1 * RADIUS).then(|| ((r - eye).length(), i))
        };
        self.row.filters.iter().enumerate().filter_map(hit).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }
}

impl Lab for Filters {
    fn about(&self) -> &str {
        "Light from a lamp swings every way at once. A filter lets through only the part that swings along \
         its lines. Turn the filters, and put a third between two that stop everything."
    }

    fn step(&mut self) {
        self.row.step();
    }

    fn step_size(&self) -> f64 {
        self.row.step_size()
    }

    fn step_number(&self) -> u64 {
        self.row.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_row(&self.row)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        const NAMES: [&str; MOST] =
            ["After filter 1", "After filter 2", "After filter 3", "After filter 4", "After filter 5"];
        let means = self.row.means();
        let one = |(i, name): (usize, &'static str)| {
            (name, means.get(i + 1).map_or(f64::NAN, |m: &fs_optics::Mean| 100.0 * m.total()), "%")
        };
        NAMES.into_iter().enumerate().map(one).collect()
    }

    fn view(&self) -> (V3, f64) {
        (V3::ZERO, 3e-6)
    }

    fn speed(&self) -> f64 {
        1.2e-15
    }

    fn observer(&self) -> &str {
        "Filters"
    }

    fn hint(&self, _: &Camera) -> Option<([f64; 2], &'static str)> {
        let view = self.view.borrow();
        let f = self.row.filters.get(self.picked)?;
        let at = V3::X * f.at + v3(0.0, cos(f.angle), sin(f.angle)) * RADIUS;
        Some((
            view.camera.to_screen(at)?.0,
            "Drag around the disc to turn it. When does no light get through?",
        ))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, _: &Camera) {
        let mut view = self.view.borrow_mut();
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        let mut p = Picture::new(&view.camera, rect);
        let light = Color32::from_rgb(0xC2, 0x57, 0x1A);
        p.path(&[V3::X * -REACH, V3::X * REACH], 1.2, theme::SOFT_INK);
        // The field at many places, and the wave that joins the tips.
        const N: i32 = 520;
        let size = 0.36 * RADIUS;
        let mut line = vec![];
        for i in 0..=N {
            let x = REACH * (2.0 * f64::from(i) / f64::from(N) - 1.0);
            let e = self.row.field(x) * size;
            let at = V3::X * x;
            // A filter cuts the wave.
            let before = x - 2.0 * REACH / f64::from(N);
            if self.row.filters.iter().any(|f| f.at >= before && f.at < x) {
                p.path(&line, 2.4, light);
                line.clear();
            }
            line.push(at + e);
            if i % 6 == 0 && e.length() > 0.02 * size {
                p.path(&[at, at + e], 1.2, blend(light, theme::ink(theme::PAPER), 0.35));
            }
        }
        p.path(&line, 2.4, light);
        let means = self.row.means();
        for (i, f) in self.row.filters.iter().enumerate() {
            let at = V3::X * f.at;
            let picked = i == self.picked;
            let ink = if picked { theme::GREEN } else { theme::INK };
            let glass = Color32::from_rgba_unmultiplied(0x5E, 0x7C, 0x76, 46);
            let round = |k: i32| {
                let t = TAU * f64::from(k) / 48.0;
                at + v3(0.0, cos(t), sin(t)) * RADIUS
            };
            p.face(&(0..48).map(round).collect::<Vec<_>>(), glass);
            p.circle(at, V3::Y * RADIUS, V3::Z * RADIUS, if picked { 3.2 } else { 2.2 }, ink);
            let along = v3(0.0, cos(f.angle), sin(f.angle));
            let across = V3::X.cross(along);
            for k in -3..=3 {
                let off = f64::from(k) / 4.0;
                let half = (1.0 - off * off).sqrt() * RADIUS;
                let middle = at + across * (off * RADIUS);
                let thin = if k == 0 { 2.4 } else { 1.1 };
                p.path(&[middle - along * half, middle, middle + along * half], thin, ink);
            }
            p.ball(at + along * RADIUS, 0.05e-6, ink, 0.0);
            let angle = (f.angle / DEGREE).rem_euclid(180.0).round() % 180.0;
            p.words(at + V3::Y * (1.18 * RADIUS), 6.0, format!("{angle:.0}°"), ink);
        }
        for (i, m) in means.iter().enumerate() {
            let from = if i == 0 { -REACH } else { self.row.filters[i - 1].at };
            let to = self.row.filters.get(i).map_or(REACH, |f| f.at);
            let share = 100.0 * m.total();
            let text = if share < 0.05 {
                "0%".into()
            } else {
                format!("{}%", number((share * 10.0).round() / 10.0))
            };
            p.words(v3((from + to) / 2.0, -0.95 * RADIUS, 0.0), 0.0, text, theme::INK);
        }
        p.paint(painter);
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        vec![(Icon::Filter, "Another filter")]
    }

    /// It goes in between the two filters around the picked place.
    fn place(&mut self, _: usize, at: [f64; 2], _: &Camera) -> Edit {
        if self.row.filters.len() >= MOST {
            return Edit::None;
        }
        let place = self.view.borrow().camera.on_plane(at, V3::ZERO, V3::Z).map_or(0.0, |r| r.x);
        let i = self.row.filters.iter().filter(|f| f.at < place).count();
        self.row.filters.insert(i, Filter { at: place, angle: 45.0 * DEGREE });
        self.picked = i;
        self.spread();
        Edit::New
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal_wrapped(|ui| {
            for (laser, label) in [(None, "Lamp"), (Some(0.0), "Laser")] {
                let on = self.row.laser == laser;
                if ui.selectable_label(on, label).clicked() && !on {
                    (self.row.laser, edit) = (laser, Edit::New);
                }
            }
            let Some(f) = self.row.filters.get_mut(self.picked) else { return };
            let mut angle = (f.angle / DEGREE).rem_euclid(180.0);
            let slid = slide(ui, Icon::Turn, "Turn this filter", &mut angle, 0.0..=180.0, "°");
            if slid != Edit::None {
                (f.angle, edit) = (angle.round() * DEGREE, slid);
            }
            if button_in(ui, Icon::Bin, "Remove this filter", theme::INK, true).clicked() {
                self.row.filters.remove(self.picked);
                self.picked = self.picked.min(self.row.filters.len().saturating_sub(1));
                self.spread();
                edit = Edit::New;
            }
        });
        edit
    }

    fn pointer(&mut self, ui: &Ui, response: &Response, rect: Rect) -> Option<Edit> {
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        steer(ui, response, rect, &mut view.camera);
        let local = |p: eframe::egui::Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
        let press = ui.input(|i| i.pointer.press_origin()).or(response.interact_pointer_pos());
        if (response.drag_started() || response.clicked())
            && let Some(p) = press
        {
            view.held = self.find(&view.camera, local(p));
            view.fresh = true;
            if let Some(i) = view.held {
                self.picked = i;
            }
        }
        if response.dragged() && ui.input(|i| i.multi_touch().is_none()) {
            let d = response.drag_delta();
            let (dx, dy) = (f64::from(d.x), f64::from(d.y));
            if let (Some(i), Some(p)) = (view.held, response.interact_pointer_pos()) {
                let f = &mut self.row.filters[i];
                let from = [local(p)[0] - dx, local(p)[1] - dy];
                let angle = |p| {
                    let r = view.camera.on_plane(p, V3::X * f.at, V3::X)?;
                    (r.length() > 0.0).then(|| atan2(r.z, r.y))
                };
                if let (Some(a), Some(b)) = (angle(from), angle(local(p)))
                    && a != b
                {
                    f.angle += fs_optics::bench::wrapped(b - a);
                    let fresh = std::mem::take(&mut view.fresh);
                    return Some(if fresh { Edit::New } else { Edit::More });
                }
            } else if response.dragged_by(PointerButton::Primary) && !ui.input(|i| i.modifiers.shift) {
                view.camera.orbit(dx, dy);
            } else {
                view.camera.pan(dx, dy);
            }
        }
        if response.drag_stopped() || response.clicked() {
            view.held = None;
        }
        Some(Edit::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_third_filter_lets_light_through_again() {
        let mut lab = filters();
        let camera = Camera {
            observer: Id(0).into(),
            sight: Default::default(),
            centre: V3::ZERO,
            scale: 1.0,
            size: [800.0, 600.0],
        };
        assert!((lab.readings()[1].1 - 12.5).abs() < 1e-9);
        assert_eq!(lab.place(0, [0.5, 0.5], &camera), Edit::New);
        assert_eq!(lab.readings().iter().filter(|r| r.1.is_finite()).count(), 3);
    }
}
