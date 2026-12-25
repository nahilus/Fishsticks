//! Maxwell's equations in a box, seen as coloured sheets through its middle.

use super::picture::{BLUE, Picture, RED, blend};
use super::{ELECTRIC, MAGNETIC, steer};
use crate::camera::Camera;
use crate::camera3::Camera3;
use crate::icons::{self, Icon};
use crate::lab::{Edit, Lab};
use crate::theme;
use eframe::egui::{Color32, Painter, PointerButton, Rect, Response, Ui};
use fs_core::{Id, V3, v3};
use fs_fields::maxwell::{Edge, Grid};
use fs_fields::presets::Light;
use fs_laws::{Verdict, check_light};
use std::cell::RefCell;
use std::rc::Rc;

struct View {
    camera: Camera3,
    electric: bool,
    magnetic: bool,
}

/// The grid is large, so copies share it until one of them steps.
#[derive(Clone)]
pub struct LightLab {
    grid: Rc<Grid>,
    about: &'static str,
    speed: f64,
    view: Rc<RefCell<View>>,
}

impl LightLab {
    pub fn boxed(build: fn() -> Light) -> Box<dyn Lab> {
        let s = build();
        let size = s.grid.size();
        let mut camera = Camera3::over(Id(0).into(), V3::ZERO, size.length() * 0.36);
        camera.yaw = 0.6;
        let view = View { camera, electric: true, magnetic: false };
        Box::new(Self {
            grid: Rc::new(s.grid),
            about: s.about,
            speed: s.speed,
            view: Rc::new(RefCell::new(view)),
        })
    }

    /// Cells at each side that only soak up light, and are not shown.
    fn margin(&self) -> usize {
        if let Edge::Fades(n) = self.grid.edge() { n } else { 0 }
    }

    /// A sheet of one part of a field, split in two so that sheets can cross.
    fn sheet(&self, p: &mut Picture, flat: usize, magnetic: bool) {
        let (grid, m) = (&self.grid, self.margin());
        let n = grid.cells();
        let d = grid.side();
        let (a, b) = if flat == 1 { (0, 2) } else { (0, 1) };
        // E lies in the upright sheet and B crosses the level one, so the part
        // that shows is the one along y for E and the one across for B.
        let which = match (magnetic, flat) {
            (false, _) => 1,
            (true, 1) => 3 + 2,
            (true, _) => 3 + 2,
        };
        let c = grid.nature().c;
        let (wide, high) = (n[a] - 2 * m, n[b] - 2 * m);
        let value = |i: usize, j: usize| {
            let mut cell = [0; 3];
            (cell[a], cell[b], cell[flat]) = (i + m, j + m, n[flat] / 2);
            grid.part(which, cell) * if magnetic { c } else { 1.0 }
        };
        let mut values = Vec::with_capacity((wide + 1) * (high + 1));
        for j in 0..=high {
            values.extend((0..=wide).map(|i| value(i, j)));
        }
        let mean = values.iter().map(|v| v.abs()).sum::<f64>() / values.len() as f64;
        let ink = if magnetic { MAGNETIC } else { ELECTRIC };
        let other =
            if magnetic { Color32::from_rgb(0x6B, 0x4A, 0xA8) } else { Color32::from_rgb(0x2E, 0x8B, 0x74) };
        let paper = Color32::from_rgb(0xF1, 0xF3, 0xEE);
        let colour = |v: f64| {
            // Strong near the source and weak far away, so it levels off.
            let x = v / (v.abs() + 2.0 * mean).max(f64::MIN_POSITIVE);
            blend(paper, if x > 0.0 { ink } else { other }, 1.3 * x.abs()).gamma_multiply(0.94)
        };
        let unit = |axis: usize| [V3::X, V3::Y, V3::Z][axis];
        let middle = grid.size() / 2.0;
        let corner = |i: usize, j: usize| {
            unit(a) * ((i + m) as f64 * d) + unit(b) * ((j + m) as f64 * d) + unit(flat) * middle[flat]
                - middle
        };
        let half = high / 2;
        for (from, rows) in [(0, half), (half, high - half)] {
            let (wa, wb) = (unit(a) * (wide as f64 * d), unit(b) * (rows as f64 * d));
            p.tiles(corner(0, from), wa, wb, [wide, rows], |i, j| {
                colour(values[i + (wide + 1) * (from + j)])
            });
        }
    }
}

impl Lab for LightLab {
    fn about(&self) -> &str {
        self.about
    }

    fn step(&mut self) {
        Rc::make_mut(&mut self.grid).step();
    }

    fn step_size(&self) -> f64 {
        self.grid.step_size()
    }

    fn step_number(&self) -> u64 {
        self.grid.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_light(&self.grid)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let g = &self.grid;
        let mut all = vec![("Energy in the fields", g.field_energy(), "J")];
        if g.clouds().is_empty() {
            all.extend([("Energy put in", g.driven(), "J"), ("Energy that left", g.soaked(), "J")]);
        } else {
            all.extend([
                ("Kinetic energy", g.kinetic(), "J"),
                ("Momentum of the charges", g.cloud_momentum().x, "kg·m/s"),
                ("Momentum of the light", g.field_momentum().x, "kg·m/s"),
            ]);
        }
        all
    }

    fn view(&self) -> (V3, f64) {
        (V3::ZERO, self.grid.size().y)
    }

    fn speed(&self) -> f64 {
        self.speed
    }

    fn observer(&self) -> &str {
        "Box"
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, _: &Camera) {
        let mut view = self.view.borrow_mut();
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        let mut p = Picture::new(&view.camera, rect);
        if view.electric {
            self.sheet(&mut p, 2, false);
        }
        if view.magnetic {
            self.sheet(&mut p, 1, true);
        }
        let size = self.grid.size() - V3::ONE * (2.0 * self.margin() as f64 * self.grid.side());
        let edge = theme::ink(theme::GRID);
        for i in 0..4 {
            let (s, t) = (f64::from(i % 2) - 0.5, f64::from(i / 2) - 0.5);
            for (from, to) in [
                (v3(-0.5, s, t), v3(0.5, s, t)),
                (v3(s, -0.5, t), v3(s, 0.5, t)),
                (v3(s, t, -0.5), v3(s, t, 0.5)),
            ] {
                p.path(&[from * size, to * size], 1.2, edge);
            }
        }
        let middle = self.grid.size() / 2.0;
        for q in self.grid.clouds() {
            let fill = if q.charge > 0.0 { RED } else { BLUE };
            p.ball(q.at() - middle, q.width * 0.4, fill, q.charge);
        }
        for a in self.grid.antennas() {
            let at = a.at - middle;
            let half = a.axis * (a.width * 1.4);
            p.path(&[at - half, at, at + half], 5.0, theme::INK);
        }
        p.paint(painter);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut view = self.view.borrow_mut();
        ui.horizontal(|ui| {
            let faint = theme::SOFT_INK.gamma_multiply(0.55);
            let ink = if view.electric { ELECTRIC } else { faint };
            if icons::button_in(ui, Icon::ElectricLines, "Electric field, up or down", ink, true).clicked() {
                view.electric = !view.electric;
            }
            let ink = if view.magnetic { MAGNETIC } else { faint };
            if icons::button_in(ui, Icon::MagneticLines, "Magnetic field, across", ink, true).clicked() {
                view.magnetic = !view.magnetic;
            }
        });
        Edit::None
    }

    fn pointer(&mut self, ui: &Ui, response: &Response, rect: Rect) -> Option<Edit> {
        let mut view = self.view.borrow_mut();
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        steer(ui, response, rect, &mut view.camera);
        if response.dragged() && ui.input(|i| i.multi_touch().is_none()) {
            let d = response.drag_delta();
            let (dx, dy) = (f64::from(d.x), f64::from(d.y));
            if response.dragged_by(PointerButton::Primary) && !ui.input(|i| i.modifiers.shift) {
                view.camera.orbit(dx, dy);
            } else {
                view.camera.pan(dx, dy);
            }
        }
        Some(Edit::None)
    }
}
