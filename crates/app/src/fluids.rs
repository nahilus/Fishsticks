//! Things that float in a tank, and liquid that flows through a channel.
//! See docs/laws/fluids.md.

use crate::camera::Camera;
use crate::format;
use crate::gas::heat_colour;
use crate::icons::{Icon, button_in};
use crate::lab::{Edit, Lab, Phase, Touch, slide};
use crate::theme;
use eframe::egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Shape as Painted, Stroke, StrokeKind, Ui, Vec2,
};
use fs_core::{V3, v3};
use fs_fluids::{Float, Flow, Pump, Shape, Tank};
use fs_laws::{Verdict, check_flow, check_path, check_tank};

const WATER: Color32 = Color32::from_rgb(0x8E, 0xC5, 0xE8);

// ---------------------------------------------------------------- a tank

#[derive(Clone)]
pub struct TankLab {
    tank: Tank,
    /// What is held, and where it was taken.
    held: Option<(usize, V3)>,
}

/// Length and depth of the tank, from front to back.
const LONG: f64 = 0.6;
const BACK: f64 = 0.2;
/// The iron ball, and how dense a hollow hull of the same iron is as a whole.
const IRON: f64 = 7870.0;
const HULL: Shape = Shape::Block { side: 0.14, high: 0.07 };
const BALL: f64 = 0.03;
const HOLLOW: f64 = IRON * 4.0 / 3.0 * std::f64::consts::PI * BALL * BALL * BALL / (0.14 * 0.14 * 0.07);
const THINGS: [(Icon, &str, Shape, f64); 5] = [
    (Icon::Wood, "Wood", Shape::Block { side: 0.1, high: 0.1 }, 600.0),
    (Icon::Ice, "Ice", Shape::Ball { radius: 0.05 }, 917.0),
    (Icon::Disc, "Ball of iron", Shape::Ball { radius: BALL }, IRON),
    (Icon::Boat, "Boat, made of as much iron as the ball", HULL, HOLLOW),
    (Icon::Ball, "Beach ball", Shape::Ball { radius: 0.06 }, 40.0),
];

pub fn floating() -> Box<dyn Lab> {
    let mut tank = Tank::new(LONG * BACK, 0.25, 1000.0, 1e-3);
    for (i, x) in [(0, 0.1), (3, 0.27), (2, 0.45)] {
        let (_, _, shape, density) = THINGS[i];
        tank.floats.push(Float::new(shape, density, x, 0.28));
    }
    Box::new(TankLab { tank, held: None })
}

impl TankLab {
    fn middle(f: &Float) -> V3 {
        v3(f.x, f.y + f.shape.height() / 2.0, 0.0)
    }

    /// Keep things in the tank and beside each other.
    fn free(&self, i: usize, x: f64) -> f64 {
        let half = self.tank.floats[i].shape.width() / 2.0;
        let mut x = x.clamp(half, LONG - half);
        for (j, f) in self.tank.floats.iter().enumerate() {
            let apart = half + f.shape.width() / 2.0;
            if j != i && (f.x - x).abs() < apart {
                x = if x < f.x { f.x - apart } else { f.x + apart };
            }
        }
        x.clamp(half, LONG - half)
    }

    fn overlaps(&self, i: usize) -> bool {
        let a = &self.tank.floats[i];
        let near = |f: &Float| (f.x - a.x).abs() < (a.shape.width() + f.shape.width()) / 2.0 - 1e-9;
        self.tank.floats.iter().enumerate().any(|(j, f)| j != i && near(f))
    }
}

impl Lab for TankLab {
    fn about(&self) -> &str {
        "The ball and the boat are made of the same amount of iron. Lift them, push them under, and let go. Green is the push of the water and red is weight. The water moves aside at once, without inertia of its own; Plots shows how much that matters."
    }

    fn step(&mut self) {
        self.tank.step();
    }

    fn step_size(&self) -> f64 {
        self.tank.step_size()
    }

    fn step_number(&self) -> u64 {
        self.tank.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        check_tank(&self.tank, accuracy)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![
            ("Water level", self.tank.level() * 100.0, "cm"),
            ("Scale", self.tank.scale(), "N"),
            ("Error of ignoring the water's own inertia", self.tank.quiet_liquid().error * 100.0, "%"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (v3(LONG / 2.0, 0.19, 0.0), 0.58)
    }

    fn observer(&self) -> &str {
        "Tank"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let boat = self.tank.floats.iter().find(|f| f.shape == HULL)?;
        Some((camera.to_screen(Self::middle(boat)), "Push me under, then let go. Then lift the ball."))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let at = |x: f64, y: f64| {
            let [x, y] = camera.to_screen(v3(x, y, 0.0));
            rect.min + Vec2::new(x as f32, y as f32)
        };
        let t = &self.tank;
        let level = t.level();
        let ink = Stroke::new(1.6, theme::INK);
        painter.rect_filled(
            Rect::from_two_pos(at(0.0, 0.0), at(LONG, level)),
            0.0,
            WATER.gamma_multiply(0.55),
        );
        for (i, f) in t.floats.iter().enumerate() {
            let c = Self::middle(f);
            let c = at(c.x, c.y);
            let size = |m: f64| (m * camera.scale) as f32;
            match f.shape {
                Shape::Block { side, high } if f.shape == HULL => {
                    // A closed hull: thin iron all round, with air inside.
                    let r = Rect::from_center_size(c, Vec2::new(size(side), size(high)));
                    let iron = Stroke::new(size(0.006), Color32::from_rgb(0x6A, 0x73, 0x77));
                    painter.rect(r, 6.0, theme::CARD, iron, StrokeKind::Inside);
                    painter.rect_stroke(r, 6.0, ink, StrokeKind::Outside);
                    let mast = r.center_top();
                    painter.line_segment([mast, mast - Vec2::new(0.0, size(0.05))], ink);
                    let flag = [(0.0, 0.05), (0.03, 0.04), (0.0, 0.03)];
                    let flag = flag.map(|(x, y)| mast + Vec2::new(size(x), -size(y))).to_vec();
                    painter.add(Painted::convex_polygon(flag, theme::YELLOW, ink));
                }
                Shape::Block { side, high } => {
                    let r = Rect::from_center_size(c, Vec2::new(size(side), size(high)));
                    painter.rect(r, 3.0, Color32::from_rgb(0xC4, 0x93, 0x5A), ink, StrokeKind::Inside);
                }
                Shape::Ball { radius } => {
                    let look = match f.density {
                        d if d > 5000.0 => Color32::from_rgb(0x6A, 0x73, 0x77),
                        d if d > 500.0 => Color32::from_rgb(0xDF, 0xF1, 0xFA),
                        _ => theme::YELLOW,
                    };
                    painter.circle(c, size(radius), look, ink);
                }
            }
            // Buoyancy up and weight down, on one scale.
            let (up, down) = (t.buoyancy(i, level), f.mass() * t.felt());
            let long = |n: f64| (n / 12.0 * 60.0).min(110.0) as f32;
            for (n, way, colour) in [(up, -1.0, theme::GREEN), (down, 1.0, theme::RED)] {
                if long(n) > 3.0 {
                    let side = Vec2::new(way * 4.0, 0.0);
                    painter.arrow(c + side, Vec2::new(0.0, way * long(n)), Stroke::new(3.0, colour));
                }
            }
        }
        painter.rect_filled(
            Rect::from_two_pos(at(0.0, 0.0), at(LONG, level)),
            0.0,
            WATER.gamma_multiply(0.18),
        );
        painter.line_segment([at(0.0, level), at(LONG, level)], Stroke::new(1.6, WATER));
        let glass = Stroke::new(4.0, theme::INK);
        painter.line(vec![at(0.0, 0.4), at(0.0, 0.0), at(LONG, 0.0), at(LONG, 0.4)], glass);
        let plate = Rect::from_two_pos(at(0.1, -0.008), at(LONG - 0.1, -0.05));
        painter.rect(plate, 6.0, theme::DARK, Stroke::NONE, StrokeKind::Inside);
        let reading = format!("{:.1} N", t.scale());
        painter.text(
            plate.center(),
            Align2::CENTER_CENTER,
            reading,
            FontId::proportional(17.0),
            Color32::WHITE,
        );
        // A gauge at the pointer: pressure grows with depth.
        if let Some(q) = painter.ctx().pointer_hover_pos()
            && self.held.is_none()
        {
            let r = camera.world_at([f64::from(q.x - rect.left()), f64::from(q.y - rect.top())]);
            if (0.0..LONG).contains(&r.x) && r.y > 0.0 && r.y < level {
                let extra = (t.pressure(r.y, level) - t.air) / 1e3;
                let text = format!("+{} kPa", format::number(extra));
                painter.text(
                    q + Vec2::new(12.0, -12.0),
                    Align2::LEFT_BOTTOM,
                    text,
                    FontId::proportional(14.0),
                    theme::INK,
                );
            }
        }
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        THINGS.iter().map(|t| (t.0, t.1)).collect()
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        let (_, _, shape, density) = THINGS[slot];
        let r = camera.world_at(at);
        let y = (r.y - shape.height() / 2.0).max(0.0);
        self.tank.floats.push(Float::new(shape, density, r.x, y));
        let i = self.tank.floats.len() - 1;
        // The nearest free place, looking further and further away.
        for k in 0..60 {
            let off = f64::from(k / 2 + k % 2) * 0.02 * if k % 2 == 0 { 1.0 } else { -1.0 };
            self.tank.floats[i].x = self.free(i, r.x + off);
            if !self.overlaps(i) {
                return Edit::New;
            }
        }
        self.tank.floats.pop();
        Edit::None
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let on = self.tank.lift != 0.0;
        let hint = if on { "Stop the lift" } else { "Put it in a lift that speeds up" };
        let ink = if on { theme::RED } else { theme::INK };
        if button_in(ui, Icon::Lift, hint, ink, true).clicked() {
            self.tank.lift = if on { 0.0 } else { 3.0 };
            return Edit::New;
        }
        Edit::None
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let on = |f: &Float| {
                    let d = touch.at - Self::middle(f);
                    let half = f.shape.width().max(f.shape.height()) / 2.0;
                    d.x.abs() < half + touch.reach / 3.0 && d.y.abs() < half + touch.reach / 3.0
                };
                let i = self.tank.floats.iter().rposition(on)?;
                self.held = Some((i, touch.at - Self::middle(&self.tank.floats[i])));
                self.tank.floats[i].held = true;
                Some(Edit::New)
            }
            Phase::Move => {
                let (i, grip) = self.held?;
                let to = touch.at - grip;
                let x = self.free(i, to.x);
                let f = &mut self.tank.floats[i];
                let was = f.x;
                (f.x, f.y) = (x, (to.y - f.shape.height() / 2.0).clamp(0.0, 0.5));
                if self.overlaps(i) {
                    self.tank.floats[i].x = was;
                }
                Some(Edit::More)
            }
            Phase::Up => {
                let (i, _) = self.held.take()?;
                self.tank.floats[i].held = false;
                // Dropped beside the tank, it is gone.
                if !(-0.05..LONG + 0.05).contains(&touch.at.x) {
                    self.tank.floats.remove(i);
                }
                Some(Edit::More)
            }
        }
    }
}

// ---------------------------------------------------------------- a channel

#[derive(Clone, Copy, PartialEq)]
struct Rock {
    at: V3,
    /// Half its height. It is a disc, or a wing if `wing`.
    size: f64,
    wing: bool,
}

#[derive(Clone)]
pub struct FlowLab {
    flow: Flow,
    rocks: Vec<Rock>,
    held: Option<(usize, V3)>,
    /// Half the height by which the walls close in.
    narrow: f64,
    /// Drops of dye, carried along.
    dye: Vec<V3>,
    from_boat: bool,
}

/// Cells of 1 mm: a channel of 12 cm by 3 cm.
const GRID: [usize; 2] = [120, 30];
const CELL: f64 = 1e-3;
const WIDE: f64 = GRID[0] as f64 * CELL;
const HIGH: f64 = GRID[1] as f64 * CELL;
const NECK: f64 = 0.055;
/// The two cross-sections that are compared.
const GATES: [usize; 2] = [22, 55];

pub fn channel() -> Box<dyn Lab> {
    let mut flow = Flow::new(GRID, CELL, 900.0, 0.04, 1e-3);
    flow.set_pump(Some(Pump { from: 0, to: 10, rise: 5.0 }));
    let dye = (0..420)
        .map(|i| v3((i % 42) as f64 / 42.0 * WIDE, ((i / 42) as f64 + 0.5) / 10.0 * HIGH, 0.0))
        .collect();
    let mut lab = FlowLab { flow, rocks: vec![], held: None, narrow: 0.007, dye, from_boat: false };
    lab.build();
    Box::new(lab)
}

impl FlowLab {
    fn build(&mut self) {
        let (rocks, narrow) = (self.rocks.clone(), self.narrow);
        self.flow.set_solids(|x, y| {
            let wall = neck(narrow, x);
            if y < wall || y > HIGH - wall {
                return 1;
            }
            let hit = |r: &Rock| {
                let (dx, dy) = (x - r.at.x, y - r.at.y);
                if r.wing {
                    let (along, across) = (0.94 * dx - 0.34 * dy, 0.34 * dx + 0.94 * dy);
                    along.abs() < 2.0 * r.size && across.abs() < 0.4 * r.size
                } else {
                    dx * dx + dy * dy < r.size * r.size
                }
            };
            rocks.iter().position(hit).map_or(0, |i| i as u8 + 2)
        });
    }

    fn by(&self) -> V3 {
        if self.from_boat { V3::X * 0.05 } else { V3::ZERO }
    }

    fn carry(&mut self) {
        let h = self.flow.step_size();
        for (i, d) in self.dye.iter_mut().enumerate() {
            *d += self.flow.velocity_at(*d) * h;
            if d.x >= WIDE {
                d.x -= WIDE;
            }
            if !self.flow.is_liquid(*d) {
                // Caught by a rock that was put on it: begin again upstream.
                *d = v3(0.001, ((i % 29) as f64 + 0.7) / 30.0 * HIGH, 0.0);
            }
        }
    }
}

fn neck(narrow: f64, x: f64) -> f64 {
    let along = ((x - NECK) / 0.022).abs().min(1.0);
    narrow * (1.0 - along * along) * (1.0 - along * along)
}

impl Lab for FlowLab {
    fn about(&self) -> &str {
        "Oil runs through a soft hose. Squeeze it, and look at the speeds and at the thin tubes, which show the pressure below them. Red drops are fast. The oil here can be squeezed a little; Plots shows how much that matters."
    }

    fn step(&mut self) {
        self.flow.step();
        self.carry();
    }

    fn step_size(&self) -> f64 {
        self.flow.step_size()
    }

    fn step_number(&self) -> u64 {
        self.flow.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        let mut out = check_flow(&self.flow, GATES[0], GATES[1], accuracy);
        // Along the middle, from before the narrow part into it.
        let start = v3(GATES[0] as f64 * CELL, HIGH / 2.0, 0.0);
        let path = self.flow.follow(start, NECK - start.x, self.by());
        out.extend(check_path(&self.flow, &path, self.by(), accuracy));
        out
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let s = self.flow.between(GATES[0], GATES[1]);
        let mean = |i: usize| s.volume[i] / s.open[i] * 100.0;
        vec![
            ("Mean speed before the narrow part", mean(0), "cm/s"),
            ("Mean speed in the narrow part", mean(1), "cm/s"),
            ("Pressure before the narrow part", self.flow.pressure(GATES[0], GRID[1] / 2), "Pa"),
            ("Pressure in the narrow part", self.flow.pressure(GATES[1], GRID[1] / 2), "Pa"),
            ("Error of letting the oil be squeezed", self.flow.squeeze().error * 100.0, "%"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (v3(WIDE / 2.0, 0.022, 0.0), 0.078)
    }

    fn speed(&self) -> f64 {
        0.5
    }

    fn observer(&self) -> &str {
        if self.from_boat { "Boat" } else { "Hose" }
    }

    fn observers(&self) -> Vec<String> {
        vec!["Hose".into(), "Boat".into()]
    }

    fn look_from(&mut self, index: usize) {
        self.from_boat = index == 1;
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let grip = v3(NECK, HIGH - self.narrow, 0.0);
        Some((camera.to_screen(grip), "Squeeze the hose here, and let it open again."))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let at = |x: f64, y: f64| {
            let [x, y] = camera.to_screen(v3(x, y, 0.0));
            rect.min + Vec2::new(x as f32, y as f32)
        };
        let ink = Stroke::new(1.6, theme::INK);
        painter.rect_filled(Rect::from_two_pos(at(0.0, 0.0), at(WIDE, HIGH)), 0.0, theme::CARD);
        let fastest = self.flow.fastest().max(1e-3);
        for d in &self.dye {
            let v = self.flow.velocity_at(*d) - self.by();
            let colour = heat_colour(v.length() / fastest);
            let (head, tail) = (at(d.x, d.y), *d - v * 0.02);
            painter.line_segment([head, at(tail.x, tail.y)], Stroke::new(2.0, colour.gamma_multiply(0.5)));
            painter.circle_filled(head, 2.4, colour);
        }
        // Walls, with the narrow part.
        let points = 60;
        for (edge, way) in [(0.0, 1.0), (HIGH, -1.0)] {
            for i in 0..points {
                let x = |i: usize| i as f64 / points as f64 * WIDE;
                let (a, b) = (x(i), x(i + 1));
                let y = |x: f64| edge + way * neck(self.narrow, x);
                let out = edge - way * 0.0025;
                // A little over its neighbour, so that no seam shows.
                let over = Vec2::new(1.0, 0.0);
                let part = vec![at(a, out), at(a, y(a)), at(b, y(b)) + over, at(b, out) + over];
                painter.add(Painted::convex_polygon(part, theme::SOFT_INK, Stroke::NONE));
            }
        }
        // The narrow part can be pulled here.
        let grip = at(NECK, HIGH - self.narrow);
        painter.circle(grip, 9.0, theme::YELLOW, ink);
        for way in [-1.0, 1.0] {
            let from = grip + Vec2::new(0.0, way * 11.0);
            painter.arrow(from, Vec2::new(0.0, way * 11.0), Stroke::new(2.0, theme::INK));
        }
        // How fast it is at the two places that are compared.
        let s = self.flow.between(GATES[0], GATES[1]);
        for (i, gate) in GATES.into_iter().enumerate() {
            let text = format!("{:.1} cm/s", s.volume[i] / s.open[i] * 100.0);
            let foot = at((gate as f64 + 0.5) * CELL, -0.004);
            painter.text(foot, Align2::CENTER_TOP, text, FontId::proportional(16.0), theme::INK);
        }
        for (i, r) in self.rocks.iter().enumerate() {
            if r.wing {
                let corner = |a: f64, b: f64| {
                    let (a, b) = (a * 2.0 * r.size, b * 0.4 * r.size);
                    at(r.at.x + 0.94 * a + 0.34 * b, r.at.y - 0.34 * a + 0.94 * b)
                };
                let shape = vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
                painter.add(Painted::convex_polygon(shape, theme::GREEN, ink));
            } else {
                painter.circle(at(r.at.x, r.at.y), (r.size * camera.scale) as f32, theme::GREEN, ink);
            }
            let force = self.flow.force_on(i as u8 + 2);
            let long = force.length();
            if long > 1e-4 {
                let way = Vec2::new(force.x as f32, -force.y as f32) * (400.0f64.min(90.0 / long) as f32);
                painter.arrow(at(r.at.x, r.at.y), way, Stroke::new(3.0, theme::RED));
            }
        }
        // Pressure as the height of liquid in thin tubes, above the channel.
        let low = self.flow.pressure(GATES[1], GRID[1] / 2).min(self.flow.pressure(100, GRID[1] / 2));
        let tall = (self.flow.pump().map_or(1.0, |p| p.rise)).max(0.5) * 1.3;
        for x in [GATES[0], GATES[1], 90] {
            let middle = (x as f64 + 0.5) * CELL;
            let p = self.flow.pressure(x, GRID[1] / 2) - low;
            let foot = at(middle, HIGH + 0.0025);
            let full = 0.014 * camera.scale;
            let up = ((p / tall + 0.12).clamp(0.02, 1.0) * full) as f32;
            let tube = Rect::from_min_max(foot - Vec2::new(5.0, full as f32), foot + Vec2::new(5.0, 0.0));
            painter.rect_filled(tube.with_min_y(foot.y - up), 0.0, WATER);
            painter.line(
                vec![tube.left_top(), tube.left_bottom(), tube.right_bottom(), tube.right_top()],
                Stroke::new(1.4, theme::INK),
            );
        }
        let pump = Rect::from_two_pos(at(0.0, 0.0), at(10.0 * CELL, HIGH));
        painter.rect_filled(pump, 0.0, theme::GREEN.gamma_multiply(0.12));
        let label = Pos2::new(pump.center().x, pump.bottom() + 0.004 * camera.scale as f32);
        painter.text(label, Align2::CENTER_TOP, "Pump", FontId::proportional(13.0), theme::SOFT_INK);
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        vec![(Icon::Ball, "Post"), (Icon::Wing, "Wing")]
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        let r = camera.world_at(at);
        if !self.flow.is_liquid(r) || self.rocks.len() > 8 {
            return Edit::None;
        }
        let wing = slot == 1;
        self.rocks.push(Rock { at: r, size: if wing { 0.004 } else { 0.003 }, wing });
        self.build();
        Edit::New
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal(|ui| {
            let mut pump = self.flow.pump().expect("the channel has a pump");
            let mut thick = self.flow.viscosity() * 1e3;
            edit = slide(ui, &mut pump.rise, 0.0..=8.0, " Pa pump");
            if edit != Edit::None {
                self.flow.set_pump(Some(pump));
            }
            let new = slide(ui, &mut thick, 15.0..=200.0, " mPa·s thick");
            if new != Edit::None {
                self.flow.set_viscosity(thick / 1e3);
                edit = new;
            }
        });
        edit
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let near = |r: &Rock| (r.at - touch.at).length() < r.size + touch.reach / 2.0;
                if let Some(i) = self.rocks.iter().rposition(near) {
                    self.held = Some((i, touch.at - self.rocks[i].at));
                    return Some(Edit::New);
                }
                let grip = v3(NECK, HIGH - self.narrow, 0.0);
                if (touch.at - grip).length() < 1.5 * touch.reach {
                    self.held = Some((usize::MAX, V3::ZERO));
                    return Some(Edit::New);
                }
                None
            }
            Phase::Move => {
                let (i, grip) = self.held?;
                if i == usize::MAX {
                    self.narrow = (HIGH - touch.at.y).clamp(0.0, 0.011);
                } else {
                    self.rocks[i].at = touch.at - grip;
                }
                self.build();
                Some(Edit::More)
            }
            Phase::Up => {
                let (i, _) = self.held.take()?;
                // Dropped outside the channel, it is gone.
                if i != usize::MAX && !(0.0..HIGH).contains(&self.rocks[i].at.y) {
                    self.rocks.remove(i);
                    self.build();
                }
                Some(Edit::More)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::camera::Camera;
    use crate::lab::{Edit, LABS, Phase, Touch};
    use fs_core::{V3, v3};
    use fs_laws::State;

    /// Do what an impatient student does, and see that every law still agrees.
    #[test]
    fn rough_handling_breaks_no_law() {
        let waves = ["resonance", "pulse", "joined", "harmonics", "pipe", "siren"];
        for id in ["floating", "channel", "bar", "gas", "mixing", "engine"].into_iter().chain(waves) {
            let entry = LABS.iter().find(|e| e.id == id).unwrap();
            let mut lab = (entry.build)();
            let (centre, height) = lab.view();
            let camera = Camera {
                observer: fs_bodies::World::START.into(),
                sight: Default::default(),
                centre,
                scale: 700.0 / height,
                size: [1200.0, 700.0],
            };
            let mut r = fs_core::Random::new(7);
            let mut somewhere = || v3(r.range(-0.6, 0.6), r.range(-0.35, 0.35), 0.0) * height;
            for round in 0..12 {
                let (a, b): (V3, V3) = (centre + somewhere(), centre + somewhere());
                let slots = lab.slots().len();
                if slots > 0 && round < 6 {
                    lab.place(round % slots, camera.to_screen(a), &camera);
                }
                let reach = 14.0 / camera.scale;
                let mut tell = |phase, at| lab.touch(Touch { phase, at, reach });
                if tell(Phase::Down, a).is_some_and(|e| e != Edit::None) {
                    tell(Phase::Move, b);
                    tell(Phase::Up, b);
                }
                for _ in 0..60 {
                    (0..10).for_each(|_| lab.step());
                    for v in lab.laws(1e-3) {
                        assert_ne!(v.state(), State::Broken, "{id}, round {round}: {v:?}");
                    }
                }
            }
        }
    }

    /// The strongest pump on the thinnest oil the controls allow.
    #[test]
    fn the_channel_survives_its_own_controls() {
        let mut flow = super::Flow::new(super::GRID, super::CELL, 900.0, 0.015, 1e-3);
        flow.set_pump(Some(super::Pump { from: 0, to: 10, rise: 8.0 }));
        flow.set_solids(|x, y| {
            let wall = super::neck(0.011, x);
            u8::from(y < wall || y > super::HIGH - wall)
        });
        flow.run(40_000);
        assert!(flow.fastest() < 0.35 * flow.cell() / flow.step_size(), "{}", flow.fastest());
    }
}
