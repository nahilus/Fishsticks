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
    /// The pointer holds the phone, this far from its middle.
    hold: Option<V3>,
}

/// The lamps of the scene in which light pushes, and where their flashes begin,
/// both along the box in parts of its length.
const LAMPS: [(f64, f64); 2] = [(-0.56, 0.2), (0.56, 0.8)];
/// The field of a flash, in V/m, and the signal a phone gets close to the rod.
const FLASH: f64 = 1e6;
const FULL: f64 = 900.0;

/// The grid is large, so copies share it until one of them steps.
#[derive(Clone)]
pub struct LightLab {
    grid: Rc<Grid>,
    about: &'static str,
    speed: f64,
    /// A phone that listens, from the middle of the box, and how strong its signal
    /// has been there lately.
    phone: Option<V3>,
    signal: f64,
    view: Rc<RefCell<View>>,
}

impl LightLab {
    pub fn boxed(build: fn() -> Light) -> Box<dyn Lab> {
        Box::new(Self::open(build))
    }

    fn open(build: fn() -> Light) -> Self {
        let s = build();
        let size = s.grid.size();
        // Room for the lamps, which stand outside the box.
        let part = if s.grid.antennas().is_empty() { 0.52 } else { 0.36 };
        let mut camera = Camera3::over(Id(0).into(), V3::ZERO, size.length() * part);
        camera.yaw = 0.6;
        let view = View { camera, electric: true, magnetic: false, hold: None };
        let phone = (!s.grid.antennas().is_empty()).then_some(v3(0.45, 0.35, 0.0));
        Self {
            grid: Rc::new(s.grid),
            about: s.about,
            speed: s.speed,
            phone,
            signal: 0.0,
            view: Rc::new(RefCell::new(view)),
        }
    }

    /// Cells at each side that only soak up light, and are not shown.
    fn margin(&self) -> usize {
        if let Edge::Fades(n) = self.grid.edge() { n } else { 0 }
    }

    /// What a small coil in the phone feels: the magnetic field, times c to
    /// compare it with the electric one.
    fn field_at(&self, r: V3) -> f64 {
        let (at, d) = (r + self.grid.size() / 2.0, self.grid.side());
        let cell = std::array::from_fn(|a| ((at[a] / d) as usize).min(self.grid.cells()[a] - 2));
        self.grid.field(cell).b.length() * self.grid.nature().c
    }

    /// Bars on the phone, from 0 to 4.
    fn bars(&self) -> u8 {
        let x = self.signal / FULL;
        [0.13, 0.3, 0.5, 0.75].iter().filter(|b| x >= **b).count() as u8
    }

    fn lamp(&self, i: usize) -> V3 {
        V3::X * (LAMPS[i].0 * self.grid.size().x)
    }

    /// How fast the pair of charges goes along, in parts of light speed.
    fn drift(&self) -> Option<f64> {
        let mass: f64 = self.grid.clouds().iter().map(|q| q.mass).sum();
        (mass > 0.0).then(|| self.grid.cloud_momentum().x / mass / self.grid.nature().c)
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
        if let Some(r) = self.phone {
            // It fades within about one wave.
            let fade = 1.0 - self.grid.step_size() / 1.5e-9;
            self.signal = (self.signal * fade).max(self.field_at(r));
        }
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
        let mut all = vec![];
        if self.phone.is_some() {
            all.push(("Signal at the phone", self.signal, "V/m"));
        }
        all.extend([("Energy in the fields", g.field_energy(), "J")]);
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
        if let Some(r) = self.phone {
            p.icon(r, 0.24, Icon::Phone, 0.0);
            let bars = self.bars();
            for i in 0..4u8 {
                let x = V3::X * (0.05 * (f64::from(i) - 1.5));
                let foot = r + V3::Y * 0.17 + x;
                let ink = if i < bars { theme::GREEN } else { theme::EDGE };
                p.path(&[foot, foot + V3::Y * (0.03 + 0.03 * f64::from(i))], 6.0, ink);
            }
            let words = ["No signal", "Poor signal", "Fair signal", "Good signal", "Best signal"];
            p.words(r - V3::Y * 0.2, 0.0, words[usize::from(bars)], theme::INK);
        }
        if let Some(drift) = self.drift() {
            for i in 0..2 {
                p.icon(self.lamp(i), 0.26, Icon::Bulb, 0.5);
                p.words(self.lamp(i) - V3::Y * 0.22, 0.0, "Flash", theme::INK);
            }
            let middle = self.grid.clouds().iter().map(|q| q.at() - middle).sum::<V3>() / 2.0;
            let way = match drift {
                x if x > 1e-3 => "to the right",
                x if x < -1e-3 => "to the left",
                _ => "along",
            };
            let text = format!("pushed {way} at {:.1}% of light speed", 100.0 * drift.abs());
            p.words(middle - V3::Y * 0.42, 0.0, text, theme::INK);
        }
        p.paint(painter);
    }

    fn hint(&self, _: &Camera) -> Option<([f64; 2], &'static str)> {
        let (at, words) = match self.phone {
            Some(r) => (r, "Carry the phone around. Where is there no signal at all?"),
            None => (self.lamp(1), "Tap a lamp to send a flash of light from that side."),
        };
        Some((self.view.borrow().camera.to_screen(at)?.0, words))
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
        let shared = self.view.clone();
        let mut view = shared.borrow_mut();
        view.camera.size = [f64::from(rect.width()), f64::from(rect.height())];
        steer(ui, response, rect, &mut view.camera);
        let local = |p: eframe::egui::Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
        let near = |view: &View, r: V3, p: [f64; 2]| {
            let spot = view.camera.to_screen(r);
            spot.is_some_and(|([x, y], _)| (x - p[0]).abs() < 36.0 && (y - p[1]).abs() < 36.0)
        };
        if response.clicked()
            && !self.grid.clouds().is_empty()
            && let Some(p) = response.interact_pointer_pos()
            && let Some(i) = (0..2).find(|&i| near(&view, self.lamp(i), local(p)))
        {
            let long = self.grid.size().x;
            let sign = if i == 0 { 1.0 } else { -1.0 };
            Rc::make_mut(&mut self.grid).flash(0, sign, LAMPS[i].1 * long, 0.15, 0.0, FLASH);
            return Some(Edit::New);
        }
        if response.drag_started()
            && let (Some(r), Some(p)) = (self.phone, ui.input(|i| i.pointer.press_origin()))
            && near(&view, r, local(p))
        {
            let on = view.camera.on_plane(local(p), r, V3::Z).unwrap_or(r);
            view.hold = Some(r - on);
        }
        if let (Some(off), Some(r)) = (view.hold, self.phone) {
            if response.drag_stopped() {
                view.hold = None;
            }
            let on = response.interact_pointer_pos().and_then(|p| view.camera.on_plane(local(p), r, V3::Z));
            let Some(to) = on.map(|on| on + off) else { return Some(Edit::None) };
            let half = self.grid.size() / 2.0 - V3::ONE * ((self.margin() + 1) as f64 * self.grid.side());
            let to = v3(to.x.clamp(-half.x, half.x), to.y.clamp(-half.y, half.y), 0.0);
            self.phone = Some(to);
            return Some(if response.drag_started() { Edit::New } else { Edit::More });
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use fs_fields::presets;

    fn open(build: fn() -> Light) -> LightLab {
        LightLab::open(build)
    }

    #[test]
    fn the_signal_is_best_beside_the_rod_and_gone_above_it() {
        let hear = |r: V3| {
            let mut lab = open(presets::antenna);
            lab.phone = Some(r);
            (0..160).for_each(|_| lab.step());
            println!("{r:?} {}", lab.signal);
            lab.bars()
        };
        assert_eq!(hear(v3(0.45, 0.0, 0.0)), 4);
        assert!(hear(v3(0.0, 0.45, 0.0)) <= 1);
    }

    #[test]
    fn flashes_push_away_from_their_lamp() {
        let mut lab = open(presets::light_pushes);
        (0..200).for_each(|_| lab.step());
        let after_one = lab.drift().unwrap();
        assert!(after_one > 0.0);
        for sign in [-1.0, -1.0, -1.0] {
            let from = 0.8 * lab.grid.size().x;
            Rc::make_mut(&mut lab.grid).flash(0, sign, from, 0.15, 0.0, FLASH);
            (0..100).for_each(|_| lab.step());
            for v in lab.laws(1e-3) {
                assert_ne!(v.state(), fs_laws::State::Broken, "{v:?}");
            }
        }
        assert!(lab.drift().unwrap() < after_one, "{:?} {after_one}", lab.drift());
    }
}
