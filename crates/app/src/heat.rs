//! Heat spreading through a plate, and an engine that turns heat into work.
//! See docs/laws/heat-gases.md.

use crate::camera::Camera;
use crate::gas::heat_colour;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch, slide};
use crate::theme;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use fs_core::{V3, v3};
use fs_heat::{AIR, Cycle, Cylinder, Edge, Engine, Material, Pin, Plate, SOLIDS};
use fs_laws::{PlateStart, Verdict, check_cylinder, check_plate};

const COLD: f64 = 273.15;
const HOT: f64 = 373.15;
const FLAME: f64 = 900.0;

fn celsius(t: f64) -> String {
    format!("{:.0} °C", t - COLD).replace('-', "−")
}

// ---------------------------------------------------------------- three bars

#[derive(Clone)]
pub struct PlateLab {
    plate: Plate,
    start: PlateStart,
    /// The material of each bar.
    bars: [Material; 3],
    /// Joules that each bar has carried into the ice.
    carried: [f64; 3],
    held: Held,
    /// Coldest and hottest on the colour scale.
    scale: (f64, f64),
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Nothing,
    /// A flame or a piece of ice.
    Pin(usize),
    /// A finger on a bar, and whether it has moved.
    Finger(V3, bool),
}

/// Cells of 5 mm: 30 cm from the hot end to the ice.
const CELLS: [usize; 2] = [60, 20];
/// The rows of each bar, from the top. Air lies between them.
const BARS: [[usize; 2]; 3] = [[15, 19], [8, 12], [1, 5]];
/// Heat that melts a gram of ice, in joules, and what a cup holds, in grams.
const MELT: f64 = 334.0;
const CUP: f64 = 60.0;

pub fn bar() -> Box<dyn Lab> {
    let mut plate = Plate::new(CELLS, 5e-3, 0.01, AIR, 293.15, 0.5);
    plate.set_edge(0, Edge::Held(HOT));
    plate.set_edge(1, Edge::Held(COLD));
    let bars = [SOLIDS[0], SOLIDS[2], SOLIDS[4]];
    let start = PlateStart::of(&plate);
    let mut lab = PlateLab { start, plate, bars, carried: [0.0; 3], held: Held::Nothing, scale: (COLD, HOT) };
    (0..3).for_each(|i| lab.lay(i, bars[i]));
    lab.changed(Edit::New);
    Box::new(lab)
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

    fn bar_of(cell: [usize; 2]) -> Option<usize> {
        BARS.iter().position(|b| (b[0]..b[1]).contains(&cell[1]))
    }

    /// Put in a new bar, at the temperature of the room, with an empty cup.
    fn lay(&mut self, bar: usize, material: Material) {
        for y in BARS[bar][0]..BARS[bar][1] {
            for x in 0..CELLS[0] {
                self.plate.set_material(x, y, material);
                self.plate.set_temperature(x, y, 293.15);
            }
        }
        (self.bars[bar], self.carried[bar]) = (material, 0.0);
    }

    fn changed(&mut self, edit: Edit) -> Edit {
        self.start = PlateStart::of(&self.plate);
        self.scale.1 = if self.plate.pins().iter().any(|p| p.temperature > HOT) { 600.0 } else { HOT };
        edit
    }

    fn finger(&self, r: V3) -> Option<[usize; 2]> {
        self.cell_at(r).filter(|c| Self::bar_of(*c).is_some())
    }
}

impl Lab for PlateLab {
    fn about(&self) -> &str {
        "Three bars reach from boiling water to a block of ice. The heat that gets through melts ice, and the water runs into a cup. Tap a bar to try another material, or rub along it to feel how warm it is."
    }

    fn step(&mut self) {
        self.plate.step();
        let h = self.plate.step_size();
        for (rows, joules) in BARS.iter().zip(&mut self.carried) {
            let out: f64 = (rows[0]..rows[1]).map(|y| -self.plate.power_at(1, y)).sum();
            // Ice at its melting point only takes heat in.
            *joules += h * out.max(0.0);
        }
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
        vec![
            ("Ice melted by the top bar", self.carried[0] / MELT, "g"),
            ("Ice melted by the middle bar", self.carried[1] / MELT, "g"),
            ("Ice melted by the bottom bar", self.carried[2] / MELT, "g"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (v3(0.168, 0.045, 0.0), 0.262)
    }

    fn speed(&self) -> f64 {
        40.0
    }

    fn observer(&self) -> &str {
        "Bars"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = self.middle([30, BARS[0][0] + 1]);
        Some((camera.to_screen(at), "Tap a bar to change what it is made of. Which cup fills first?"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let at = |r: V3| {
            let [x, y] = camera.to_screen(r);
            rect.min + Vec2::new(x as f32, y as f32)
        };
        let size = |m: f64| (m * camera.scale) as f32;
        let p = &self.plate;
        let cell = p.cell();
        let (low, high) = self.scale;
        let shade = |t: f64| heat_colour((t - low) / (high - low));
        let ink = Stroke::new(2.0, theme::INK);
        let long = CELLS[0] as f64 * cell;
        let words = |at: Pos2, side: Align2, text: String, colour: Color32| {
            let font = FontId::proportional(size(0.0085).clamp(11.0, 17.0));
            painter.text(at, side, text, font, colour);
        };
        // The pot and the ice, both taller than the bars.
        let (foot, top) = (-0.006, CELLS[1] as f64 * cell + 0.006);
        let pot = Rect::from_two_pos(at(v3(-0.03, foot, 0.0)), at(v3(0.0, top, 0.0)));
        painter.rect(pot, 5.0, shade(HOT), ink, StrokeKind::Outside);
        let ice = Rect::from_two_pos(at(v3(long, foot, 0.0)), at(v3(long + 0.02, top, 0.0)));
        painter.rect(ice, 5.0, Color32::from_rgb(0xD6, 0xEE, 0xF8), ink, StrokeKind::Outside);
        words(pot.center_bottom() + Vec2::new(0.0, 8.0), Align2::CENTER_TOP, "boiling".into(), theme::INK);
        words(ice.center_bottom() + Vec2::new(0.0, 8.0), Align2::CENTER_TOP, "ice".into(), theme::INK);
        for (i, rows) in BARS.iter().enumerate() {
            for x in 0..CELLS[0] {
                for y in rows[0]..rows[1] {
                    let low = v3(x as f64, y as f64, 0.0) * cell;
                    let r = Rect::from_two_pos(at(low), at(low + v3(cell, cell, 0.0)));
                    painter.rect_filled(r.expand(0.4), 0.0, shade(p.temperature(x, y)));
                }
            }
            let (low, high) = (rows[0] as f64 * cell, rows[1] as f64 * cell);
            let whole = Rect::from_two_pos(at(v3(0.0, low, 0.0)), at(v3(long, high, 0.0)));
            painter.rect_stroke(whole, 0.0, ink, StrokeKind::Outside);
            words(whole.center(), Align2::CENTER_CENTER, self.bars[i].name.into(), Color32::WHITE);
            // A cup, with the water that has run into it.
            let grams = self.carried[i] / MELT;
            let cup = Rect::from_two_pos(
                at(v3(long + 0.028, low - 0.002, 0.0)),
                at(v3(long + 0.052, high + 0.002, 0.0)),
            );
            let full = (grams / CUP).min(1.0) as f32;
            let water = cup.with_min_y(cup.bottom() - full * cup.height());
            painter.rect_filled(water, 0.0, Color32::from_rgb(0x6F, 0xB4, 0xE4));
            painter.line(vec![cup.left_top(), cup.left_bottom(), cup.right_bottom(), cup.right_top()], ink);
            let text = if grams < 10.0 { format!("{grams:.1} g") } else { format!("{grams:.0} g") };
            words(cup.center(), Align2::CENTER_CENTER, text, theme::INK);
            if full < 1.0 && p.power_at(1, rows[0] + 1) < -0.2 {
                // Drops fall faster where more ice melts.
                let fall = (painter.ctx().input(|i| i.time) * 1.5).fract() as f32;
                let from = Pos2::new(cup.left() - size(0.004), cup.top());
                let drop = from + Vec2::new(size(0.006) * fall, size(0.012) * fall);
                painter.circle_filled(drop, size(0.0014).max(2.0), Color32::from_rgb(0x6F, 0xB4, 0xE4));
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
        // How warm it is under the finger, or under the mouse.
        let hover = painter
            .ctx()
            .pointer_hover_pos()
            .filter(|q| rect.contains(*q))
            .map(|q| camera.world_at([f64::from(q.x - rect.left()), f64::from(q.y - rect.top())]));
        let touched = if let Held::Finger(r, _) = self.held { Some(r) } else { hover };
        if let Some([x, y]) = touched.and_then(|r| self.finger(r)) {
            let spot = at(self.middle([x, y]));
            painter.circle(spot, 7.0, theme::YELLOW, Stroke::new(1.5, theme::INK));
            let text = celsius(p.temperature(x, y));
            let laid = painter.layout_no_wrap(text, FontId::proportional(17.0), theme::INK);
            let card = Align2::CENTER_BOTTOM.anchor_size(spot - Vec2::new(0.0, 20.0), laid.size());
            painter.rect(
                card.expand2(Vec2::new(8.0, 4.0)),
                7.0,
                theme::CARD,
                Stroke::new(1.0, theme::EDGE),
                StrokeKind::Middle,
            );
            painter.galley(card.min, laid, theme::INK);
        }
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        vec![
            (Icon::Flame, "Flame"),
            (Icon::Ice, "Ice"),
            (Icon::Copper, "Copper bar"),
            (Icon::Glass, "Glass bar"),
            (Icon::Wood, "Wooden bar"),
        ]
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        let Some(cell) = self.cell_at(camera.world_at(at)) else { return Edit::None };
        // Dropped between two bars, it goes to the nearer one.
        let off = |b: &[usize; 2]| ((b[0] + b[1]) as f64 / 2.0 - cell[1] as f64 - 0.5).abs();
        let bar = (0..3).min_by(|a, b| off(&BARS[*a]).total_cmp(&off(&BARS[*b]))).expect("three bars");
        match slot {
            0 | 1 => {
                let temperature = if slot == 0 { FLAME } else { COLD };
                let cell = [cell[0], cell[1].clamp(BARS[bar][0], BARS[bar][1] - 1)];
                self.plate.pins_mut().push(Pin { cell, temperature });
            }
            _ => self.lay(bar, SOLIDS[[0, 3, 4][slot - 2]]),
        }
        self.changed(Edit::New)
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let near = |p: &Pin| (self.middle(p.cell) - touch.at).length() < 1.4 * touch.reach;
                self.held = if let Some(i) = self.plate.pins().iter().rposition(near) {
                    Held::Pin(i)
                } else if self.finger(touch.at).is_some() {
                    Held::Finger(touch.at, false)
                } else {
                    Held::Nothing
                };
                match self.held {
                    Held::Nothing => None,
                    Held::Pin(_) => Some(Edit::New),
                    Held::Finger(..) => Some(Edit::None),
                }
            }
            Phase::Move => match self.held {
                Held::Nothing => None,
                Held::Pin(i) => {
                    let Some(to) = self.cell_at(touch.at) else { return Some(Edit::None) };
                    self.plate.pins_mut()[i].cell = to;
                    Some(self.changed(Edit::More))
                }
                Held::Finger(..) => {
                    self.held = Held::Finger(touch.at, true);
                    Some(Edit::None)
                }
            },
            Phase::Up => match std::mem::replace(&mut self.held, Held::Nothing) {
                Held::Nothing => None,
                // Let go outside the bars, it is gone.
                Held::Pin(i) if self.cell_at(touch.at).is_none() => {
                    self.plate.pins_mut().remove(i);
                    Some(self.changed(Edit::More))
                }
                Held::Finger(r, false) => {
                    let bar = self.cell_at(r).and_then(Self::bar_of)?;
                    let now = SOLIDS.iter().position(|m| m.name == self.bars[bar].name).unwrap_or(0);
                    self.lay(bar, SOLIDS[(now + 1) % SOLIDS.len()]);
                    Some(self.changed(Edit::New))
                }
                _ => Some(Edit::None),
            },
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
    /// Where on the wheel a hand holds it, and where that hand wants it, in turns.
    grip: Option<(f64, f64)>,
}

/// The middle of the wheel that the piston drives, and its radius.
const WHEEL: V3 = v3(-0.75, 3.1, 0.0);
const RIM: f64 = 1.25;
/// The fastest a hand can turn it, against its usual pace.
const WHIRL: f64 = 8.0;

pub fn engine() -> Box<dyn Lab> {
    Box::new(EngineLab::of(Engine::Carnot, 40.0, TH))
}

impl EngineLab {
    fn of(engine: Engine, period: f64, hot: f64) -> Self {
        let ratio = if engine == Engine::Otto { 2.0 } else { 3.0 };
        let cycle = Cycle { engine, hot, cold: TC, least: 1e-3, ratio, period };
        let c = Cylinder::new(8.314, 20.0, cycle, period / STEPS);
        Self { energy: c.energy(), entropy: c.entropy(), engine: c, trace: vec![], grip: None }
    }
}

impl Lab for EngineLab {
    fn about(&self) -> &str {
        "Gas pushes a piston, and the piston turns a wheel. The gas takes heat from a hot body, gives some to a cold one, and turns the rest into work. Turn the wheel yourself. Backwards, it is a refrigerator."
    }

    fn step(&mut self) {
        let c = &mut self.engine;
        let pace = match self.grip {
            // After the hand, by the shorter way round.
            Some((on, to)) => {
                let off = (to - on - c.turned() + 0.5).rem_euclid(1.0) - 0.5;
                (off * c.cycle.period / 1.2).clamp(-WHIRL, WHIRL)
            }
            // Let go, it runs on the way it was turned.
            None if c.pace() < 0.0 => -1.0,
            None => 1.0,
        };
        c.set_pace(pace);
        c.step();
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
        (v3(4.1, 2.3, 0.0), 8.0)
    }

    fn speed(&self) -> f64 {
        5.0
    }

    fn observer(&self) -> &str {
        "Engine"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = WHEEL + self.knob(self.engine.turned());
        Some((camera.to_screen(at), "Turn me by hand. Then try it backwards."))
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
        // The wheel. Its rim shows which body the gas touches in each part of a turn.
        let hub = at(WHEEL.x, WHEEL.y);
        let turned = e.turned();
        let spot = |part: f64, r: f64| {
            let k = Self::way(part) * r;
            at(WHEEL.x + k.x, WHEEL.y + k.y)
        };
        let round = |from: f64, to: f64| {
            (0..=24).map(|i| spot(from + (to - from) * f64::from(i) / 24.0, RIM)).collect()
        };
        painter.circle(hub, (RIM * camera.scale) as f32, theme::CARD, Stroke::NONE);
        let mut from = 0.0;
        for s in &strokes {
            let colour = match s.touch {
                Some(0) => shade(e.cycle.hot),
                Some(_) => shade(e.cycle.cold),
                None => theme::EDGE,
            };
            painter.line(round(from, from + s.part), Stroke::new((0.16 * camera.scale) as f32, colour));
            from += s.part;
        }
        for i in 0..6 {
            painter.line_segment(
                [hub, spot(turned + f64::from(i) / 6.0, 0.93 * RIM)],
                Stroke::new(1.5, theme::SOFT_INK),
            );
        }
        let knob = spot(turned, 0.8 * RIM);
        painter.line_segment([hub, knob], Stroke::new(5.0, theme::INK));
        painter.circle(knob, (0.2 * camera.scale) as f32, theme::YELLOW, ink);
        painter.circle_filled(hub, 5.0, theme::INK);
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
        let frame = Rect::from_two_pos(at(left, top), at(right, foot));
        crate::plots::reading(painter, "engine", frame, theme::GREEN, |p| {
            // The loop passes each volume more than once, so the nearest point counts.
            let points = self.trace.iter().map(|&[v, p]| (spot(v, p), v, p));
            let (dot, v, pressure) =
                points.min_by(|a, b| a.0.distance_sq(p).total_cmp(&b.0.distance_sq(p)))?;
            let volume = crate::format::quantity(v * 1e3, "litres");
            Some((dot, [crate::format::quantity(pressure / 1e6, "MPa"), format!("at {volume}")]))
        });
        let limit = e.cycle.carnot_limit() * 100.0;
        let text = match e.last_lap() {
            Some(lap) if lap.work < 0.0 => {
                format!("{:.1}% of the heat became work. The limit is {limit:.0}%.", lap.efficiency() * 100.0)
            }
            Some(lap) if lap.heat[1] > 0.0 => {
                format!(
                    "Backwards it is a refrigerator: each joule of work takes {:.1} J out of the cold body.",
                    lap.heat[1] / lap.work
                )
            }
            Some(_) => "Too fast: it takes in more work than it gives.".into(),
            None => format!("No engine between these can pass {limit:.0}%."),
        };
        let wide = ((right - left + 0.6) * camera.scale) as f32;
        let laid = painter.layout(text, font(15.0), theme::INK, wide);
        let spot = Align2::CENTER_BOTTOM.anchor_size(at((left + right) / 2.0, top + 0.2), laid.size());
        painter.galley(spot.min, laid, theme::INK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal_wrapped(|ui| {
            let c = &self.engine.cycle;
            let (mut kind, mut period, mut hot) = (c.engine, c.period, c.hot);
            for (k, name) in
                [(Engine::Carnot, "Carnot"), (Engine::Stirling, "Stirling"), (Engine::Otto, "Otto")]
            {
                if ui.selectable_label(kind == k, name).clicked() && kind != k {
                    (kind, edit) = (k, Edit::New);
                }
            }
            if ui.ctx().content_rect().width() < 500.0 {
                ui.end_row();
            }
            for new in [
                slide(ui, &mut hot, 350.0..=900.0, " K hot"),
                slide(ui, &mut period, 2.0..=200.0, " s a turn"),
            ] {
                if new != Edit::None {
                    edit = new;
                }
            }
            if edit != Edit::None {
                // A new engine starts from rest, but the clock goes on.
                let steps = self.engine.step_number();
                *self = Self::of(kind, period, hot);
                self.engine.set_step_number(steps);
            }
        });
        edit
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let r = touch.at - WHEEL;
        // Clockwise from the top, in turns.
        let angle = fs_core::math::atan2(r.x, r.y) / fs_core::math::TAU;
        match touch.phase {
            Phase::Down => {
                if r.length() > RIM + touch.reach {
                    return None;
                }
                let on = angle - self.engine.turned();
                self.grip = Some((on, angle));
                Some(Edit::New)
            }
            Phase::Move => {
                let (on, _) = self.grip?;
                self.grip = Some((on, angle));
                Some(Edit::More)
            }
            Phase::Up => self.grip.take().map(|_| Edit::More),
        }
    }
}

impl EngineLab {
    /// The direction from the hub after this part of a turn, clockwise from the top.
    fn way(part: f64) -> V3 {
        let a = part * fs_core::math::TAU;
        v3(fs_core::math::sin(a), fs_core::math::cos(a), 0.0)
    }

    fn knob(&self, part: f64) -> V3 {
        Self::way(part) * (0.8 * RIM)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copper_fills_its_cup_first() {
        let mut lab = bar();
        (0..1400).for_each(|_| lab.step());
        let grams: Vec<f64> = lab.readings().iter().map(|r| r.1).collect();
        assert!(grams[0] > 40.0 && grams[0] > 3.0 * grams[1] && grams[2] < 0.5, "{grams:?}");
        // One bar of iron, tapped, is glass from then on, and starts again.
        for phase in [Phase::Down, Phase::Up] {
            lab.touch(Touch { phase, at: v3(0.1, 0.05, 0.0), reach: 0.003 });
        }
        assert_eq!(lab.readings()[1].1, 0.0);
    }

    #[test]
    fn a_wheel_turned_backwards_is_a_refrigerator() {
        let mut lab = EngineLab::of(Engine::Carnot, 40.0, TH);
        let touch = |phase, part: f64| Touch { phase, at: WHEEL + EngineLab::way(part), reach: 0.1 };
        lab.touch(touch(Phase::Down, 0.0));
        let frames = 60 * 24;
        for i in 1..=frames {
            // Three turns the wrong way.
            lab.touch(touch(Phase::Move, -3.0 * f64::from(i) / f64::from(frames)));
            (0..4).for_each(|_| lab.step());
            assert!(
                lab.laws(1e-3).iter().all(|v| v.state() != fs_laws::State::Broken),
                "{:?}",
                lab.laws(1e-3)
            );
        }
        lab.touch(touch(Phase::Up, 0.0));
        (0..4000).for_each(|_| lab.step());
        let lap = lab.engine.last_lap().expect("it went round");
        assert!(lap.heat[1] > 0.0 && lap.heat[0] < 0.0 && lap.work > 0.0, "{lap:?}");
        assert!(lab.laws(1e-3).iter().all(|v| v.state() != fs_laws::State::Broken), "{:?}", lab.laws(1e-3));
    }
}
