//! Heat spreading through a plate, and an engine that turns heat into work.
//! See docs/laws/heat-gases.md.

use crate::camera::Camera;
use crate::gas::heat_colour;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch, slide};
use crate::theme;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use fs_core::{V3, v3};
use fs_heat::{Cycle, Cylinder, Edge, Engine, Material, Pin, Plate, SOLIDS};
use fs_laws::{PlateStart, Verdict, check_cylinder, check_plate};

const COLD: f64 = 273.15;
const HOT: f64 = 373.15;
const FLAME: f64 = 900.0;

fn celsius(t: f64) -> String {
    format!("{:.0} °C", t - COLD).replace('-', "−")
}

// ---------------------------------------------------------------- a plate

#[derive(Clone)]
pub struct PlateLab {
    plate: Plate,
    start: PlateStart,
    /// The flame or ice being moved.
    held: Option<usize>,
    /// Coldest and hottest on the colour scale.
    scale: (f64, f64),
}

/// Cells of 5 mm: a bar of 30 cm by 10 cm.
const CELLS: [usize; 2] = [60, 20];

pub fn bar() -> Box<dyn Lab> {
    let mut plate = Plate::new(CELLS, 5e-3, 0.01, SOLIDS[1], 293.15, 0.5);
    plate.set_edge(0, Edge::Held(HOT));
    plate.set_edge(1, Edge::Held(COLD));
    Box::new(PlateLab { start: PlateStart::of(&plate), plate, held: None, scale: (COLD, HOT) })
}

impl PlateLab {
    fn cell_at(&self, r: V3) -> Option<[usize; 2]> {
        let c = self.plate.cell();
        let (x, y) = ((r.x / c).floor(), (r.y / c).floor());
        let inside = x >= 0.0 && y >= 0.0 && x < CELLS[0] as f64 && y < CELLS[1] as f64;
        inside.then_some([x as usize, y as usize])
    }

    fn middle(&self, cell: [usize; 2]) -> V3 {
        v3(cell[0] as f64 + 0.5, cell[1] as f64 + 0.5, 0.0) * self.plate.cell()
    }

    fn changed(&mut self, edit: Edit) -> Edit {
        self.start = PlateStart::of(&self.plate);
        edit
    }
}

fn look_of(m: Material) -> Color32 {
    match m.name {
        "Copper" => Color32::from_rgb(0xB8, 0x73, 0x33),
        "Iron" => Color32::from_rgb(0x5A, 0x62, 0x66),
        "Glass" => Color32::from_rgb(0x7F, 0xC4, 0xD8),
        "Wood" => Color32::from_rgb(0x9C, 0x6B, 0x3C),
        _ => Color32::TRANSPARENT,
    }
}

impl Lab for PlateLab {
    fn about(&self) -> &str {
        "A bar of aluminium between boiling water and ice water. Drop in flames, ice and other materials."
    }

    fn step(&mut self) {
        self.plate.step();
    }

    fn step_size(&self) -> f64 {
        self.plate.step_size()
    }

    fn step_number(&self) -> u64 {
        self.plate.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        check_plate(&self.start, &self.plate, accuracy)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let p = &self.plate;
        vec![
            ("Middle", p.temperature(CELLS[0] / 2, CELLS[1] / 2) - COLD, "°C"),
            ("Power in at the hot end", p.power(0), "W"),
            ("Power out at the cold end", -p.power(1), "W"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (v3(0.15, 0.055, 0.0), 0.21)
    }

    fn speed(&self) -> f64 {
        30.0
    }

    fn observer(&self) -> &str {
        "Bar"
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let at = |r: V3| {
            let [x, y] = camera.to_screen(r);
            rect.min + Vec2::new(x as f32, y as f32)
        };
        let p = &self.plate;
        let cell = p.cell();
        let (low, high) = self.scale;
        let shade = |t: f64| heat_colour((t - low) / (high - low));
        for y in 0..CELLS[1] {
            for x in 0..CELLS[0] {
                let low = v3(x as f64, y as f64, 0.0) * cell;
                let r = Rect::from_two_pos(at(low), at(low + v3(cell, cell, 0.0)));
                painter.rect_filled(r.expand(0.4), 0.0, shade(p.temperature(x, y)));
                let look = look_of(p.material(x, y));
                if look != Color32::TRANSPARENT {
                    // A dot of its own colour shows what each cell is made of.
                    painter.circle_filled(r.center(), r.width() * 0.22, look);
                }
            }
        }
        let size = v3(CELLS[0] as f64, CELLS[1] as f64, 0.0) * cell;
        let whole = Rect::from_two_pos(at(V3::ZERO), at(size));
        painter.rect_stroke(whole, 0.0, Stroke::new(2.0, theme::INK), StrokeKind::Outside);
        let wide = (0.012 * camera.scale) as f32;
        for (e, x) in [(0, whole.left() - wide), (1, whole.right())] {
            if let Edge::Held(t) = p.edges()[e] {
                let block = Rect::from_min_size(Pos2::new(x, whole.top()), Vec2::new(wide, whole.height()));
                painter.rect(block, 4.0, shade(t), Stroke::new(2.0, theme::INK), StrokeKind::Outside);
                let foot = block.center_bottom() + Vec2::new(0.0, 8.0);
                painter.text(foot, Align2::CENTER_TOP, celsius(t), FontId::proportional(15.0), theme::INK);
            }
        }
        for pin in p.pins() {
            let r = Rect::from_center_size(at(self.middle(pin.cell)), Vec2::splat(30.0));
            painter.circle(r.center(), 19.0, theme::CARD, Stroke::new(1.4, theme::INK));
            let (icon, fill) = if pin.temperature > 300.0 {
                (Icon::Flame, theme::YELLOW)
            } else {
                (Icon::Ice, theme::PICKED)
            };
            icon.paint(painter, r.shrink(3.0), theme::INK, fill);
        }
        if let Some(cell) = painter.ctx().pointer_hover_pos().filter(|q| whole.contains(*q)) {
            let v = camera.world_at([f64::from(cell.x - rect.left()), f64::from(cell.y - rect.top())]);
            if let Some([x, y]) = self.cell_at(v) {
                let label =
                    format!("{}, {}", celsius(p.temperature(x, y)), p.material(x, y).name.to_lowercase());
                let foot = whole.center_top() - Vec2::new(0.0, 10.0);
                painter.text(foot, Align2::CENTER_BOTTOM, label, FontId::proportional(15.0), theme::INK);
            }
        }
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        vec![
            (Icon::Flame, "Flame"),
            (Icon::Ice, "Ice"),
            (Icon::Copper, "Copper"),
            (Icon::Glass, "Glass"),
            (Icon::Wood, "Wood"),
        ]
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        let Some(cell) = self.cell_at(camera.world_at(at)) else { return Edit::None };
        match slot {
            0 | 1 => {
                let temperature = if slot == 0 { FLAME } else { COLD };
                self.plate.pins_mut().push(Pin { cell, temperature });
            }
            _ => {
                // A layer across the whole bar, six cells wide.
                let material = SOLIDS[[0, 3, 4][slot - 2]];
                let from = cell[0].saturating_sub(3).min(CELLS[0] - 6);
                for x in from..from + 6 {
                    (0..CELLS[1]).for_each(|y| self.plate.set_material(x, y, material));
                }
            }
        }
        self.scale.1 = if self.plate.pins().iter().any(|p| p.temperature > HOT) { 600.0 } else { HOT };
        self.changed(Edit::New)
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let near = |p: &Pin| (self.middle(p.cell) - touch.at).length() < 1.4 * touch.reach;
                self.held = self.plate.pins().iter().rposition(near);
                self.held?;
                Some(Edit::New)
            }
            Phase::Move => {
                let i = self.held?;
                let to = self.cell_at(touch.at)?;
                self.plate.pins_mut()[i].cell = to;
                Some(self.changed(Edit::More))
            }
            Phase::Up => {
                let i = self.held.take()?;
                // Let go outside the bar, it is gone.
                if self.cell_at(touch.at).is_none() {
                    self.plate.pins_mut().remove(i);
                    return Some(self.changed(Edit::More));
                }
                Some(Edit::None)
            }
        }
    }
}

// ---------------------------------------------------------------- an engine

const TH: f64 = 600.0;
const TC: f64 = 300.0;
const STEPS: f64 = 2000.0;

#[derive(Clone)]
pub struct EngineLab {
    engine: Cylinder,
    energy: f64,
    entropy: f64,
    /// Volume and pressure over about one turn.
    trace: Vec<[f64; 2]>,
}

pub fn engine() -> Box<dyn Lab> {
    Box::new(EngineLab::of(Engine::Carnot, 40.0))
}

impl EngineLab {
    fn of(engine: Engine, period: f64) -> Self {
        let ratio = if engine == Engine::Otto { 2.0 } else { 3.0 };
        let cycle = Cycle { engine, hot: TH, cold: TC, least: 1e-3, ratio, period };
        let c = Cylinder::new(8.314, 20.0, cycle, period / STEPS);
        Self { energy: c.energy(), entropy: c.entropy(), engine: c, trace: vec![] }
    }
}

impl Lab for EngineLab {
    fn about(&self) -> &str {
        "A mole of gas takes heat from a hot body, gives some to a cold one, and turns the rest into work. The loop on the right is its pressure against its volume."
    }

    fn step(&mut self) {
        self.engine.step();
        if self.engine.step_number().is_multiple_of(10) {
            self.trace.push([self.engine.volume(), self.engine.pressure()]);
            if self.trace.len() > (STEPS / 10.0) as usize {
                self.trace.remove(0);
            }
        }
    }

    fn step_size(&self) -> f64 {
        self.engine.step_size()
    }

    fn step_number(&self) -> u64 {
        self.engine.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        check_cylinder(&self.engine, self.energy, self.entropy, accuracy)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let e = &self.engine;
        vec![
            ("Temperature of the gas", e.temperature(), "K"),
            ("Pressure", e.pressure() / 1e6, "MPa"),
            ("Work done by the gas", -e.work() / 1e3, "kJ"),
            ("Entropy made", e.made(), "J/K"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (v3(4.8, 2.6, 0.0), 7.6)
    }

    fn speed(&self) -> f64 {
        5.0
    }

    fn observer(&self) -> &str {
        "Engine"
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let at = |x: f64, y: f64| {
            let [x, y] = camera.to_screen(v3(x, y, 0.0));
            rect.min + Vec2::new(x as f32, y as f32)
        };
        let font = |size: f32| FontId::proportional((size * camera.scale as f32 / 70.0).clamp(10.0, 22.0));
        let e = &self.engine;
        let ink = Stroke::new(2.0, theme::INK);
        let shade = |t: f64| heat_colour((t - 250.0) / 380.0);
        // The bodies slide up to the cylinder when they touch it.
        for (body, x, t) in [(0, -0.6, e.cycle.hot), (1, 3.0, e.cycle.cold)] {
            let touching = e.touching() == Some(body);
            let x = if touching { 1.2 } else { x };
            let y = if touching { 0.0 } else { -0.25 };
            let block = Rect::from_two_pos(at(x, y - 0.7), at(x + 1.6, y));
            painter.rect(block, 5.0, shade(t), ink, StrokeKind::Inside);
            let label = format!("{t:.0} K");
            painter.text(block.center(), Align2::CENTER_CENTER, label, font(16.0), Color32::WHITE);
        }
        let strokes = e.cycle.strokes(e.directions);
        let most = strokes.iter().map(|s| s.to).fold(0.0, f64::max);
        let high = 3.6 * e.volume() / most;
        let gas = Rect::from_two_pos(at(1.2, 0.0), at(2.8, high));
        painter.rect_filled(gas, 0.0, shade(e.temperature()).gamma_multiply(0.75));
        let label = format!("{:.0} K", e.temperature());
        painter.text(gas.center(), Align2::CENTER_CENTER, label, font(16.0), Color32::WHITE);
        painter
            .line(vec![at(1.2, 4.4), at(1.2, 0.0), at(2.8, 0.0), at(2.8, 4.4)], Stroke::new(4.0, theme::INK));
        let head = Rect::from_two_pos(at(1.24, high), at(2.76, high + 0.25));
        let rod = Rect::from_two_pos(at(1.9, high + 0.25), at(2.1, high + 1.4));
        for part in [rod, head] {
            painter.rect(part, 3.0, theme::GREEN, ink, StrokeKind::Inside);
        }
        // Pressure against volume.
        let (left, right, foot, top) = (5.4, 10.2, 0.0, 4.4);
        let peak = e.cycle.hot * e.amount / e.cycle.least * 1.08;
        let spot =
            |v: f64, p: f64| at(left + (right - left) * v / most / 1.05, foot + (top - foot) * p / peak);
        painter.line(vec![at(left, top), at(left, foot), at(right, foot)], ink);
        painter.text(at(left - 0.12, top), Align2::RIGHT_TOP, "P", font(17.0), theme::INK);
        painter.text(at(right, foot - 0.1), Align2::RIGHT_TOP, "V", font(17.0), theme::INK);
        // The limits: the gas at the temperature of either body.
        for t in [e.cycle.hot, e.cycle.cold] {
            let line = |i: usize| {
                let v = e.cycle.least * 0.98 + (most - e.cycle.least) * i as f64 / 40.0;
                spot(v, e.amount * t / v)
            };
            painter.line((0..=40).map(line).collect(), Stroke::new(1.2, shade(t).gamma_multiply(0.5)));
        }
        painter.line(self.trace.iter().map(|&[v, p]| spot(v, p)).collect(), Stroke::new(2.6, theme::GREEN));
        painter.circle(spot(e.volume(), e.pressure()), 6.0, theme::YELLOW, ink);
        let limit = e.cycle.carnot_limit() * 100.0;
        let text = match e.last_lap() {
            Some(lap) if lap.work < 0.0 => {
                format!("{:.1}% of the heat became work. The limit is {limit:.0}%.", lap.efficiency() * 100.0)
            }
            Some(_) => "Too fast: it takes in more work than it gives.".into(),
            None => format!("No engine between these can pass {limit:.0}%."),
        };
        painter.text(
            at((left + right) / 2.0, top + 0.25),
            Align2::CENTER_BOTTOM,
            text,
            font(15.0),
            theme::INK,
        );
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal(|ui| {
            let (mut kind, mut period) = (self.engine.cycle.engine, self.engine.cycle.period);
            for (k, name) in
                [(Engine::Carnot, "Carnot"), (Engine::Stirling, "Stirling"), (Engine::Otto, "Otto")]
            {
                if ui.selectable_label(kind == k, name).clicked() && kind != k {
                    (kind, edit) = (k, Edit::New);
                }
            }
            let new = slide(ui, &mut period, 2.0..=200.0, " s a turn");
            if new != Edit::None {
                edit = new;
            }
            if edit != Edit::None {
                // A new engine starts from rest, but the clock goes on.
                let steps = self.engine.step_number();
                *self = Self::of(kind, period);
                self.engine.set_step_number(steps);
            }
        });
        edit
    }
}
