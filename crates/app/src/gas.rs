//! A box of molecules with a piston, warm walls and a divider.
//! See docs/laws/heat-gases.md.

use crate::camera::Camera;
use crate::format;
use crate::icons::{Icon, button_in};
use crate::lab::{Edit, Lab, Phase, Touch, slide};
use crate::theme;
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_gas};
use fs_particles::{ARGON, Gas, Kind, Setup, Watch};

const NM: f64 = 1e-9;
const ROOM: f64 = 300.0;
/// Piston speeds in units of √(kT/m).
const SLOW: f64 = 0.08;
const QUICK: f64 = 2.0;

#[derive(Clone)]
pub struct GasLab {
    about: &'static str,
    gas: Gas,
    watch: Watch,
    /// The divider goes at this step.
    opens: Option<u64>,
    quick: bool,
    /// Temperature of the walls, if they are warm.
    walls: Option<f64>,
    holding: bool,
    from_train: bool,
    colour_by_side: bool,
}

fn lab(about: &'static str, gas: Gas) -> GasLab {
    GasLab {
        about,
        watch: Watch::open(&gas),
        gas,
        opens: None,
        quick: false,
        walls: None,
        holding: false,
        from_train: false,
        colour_by_side: false,
    }
}

pub fn piston() -> Box<dyn Lab> {
    let gas = Setup::argon([40.0 * NM, 24.0 * NM, 0.0], 260, ROOM).build();
    Box::new(lab(
        "Argon in a box, each molecule drawn to scale. Drag the piston. Fast molecules are red, slow ones blue.",
        gas,
    ))
}

pub fn mixing() -> Box<dyn Lab> {
    let half = |from, to| Kind::new(ARGON, 130).within(from, to);
    let mut setup = Setup::of([40.0 * NM, 24.0 * NM, 0.0], vec![half(0.0, 0.5), half(0.5, 1.0)], ROOM);
    setup.seed = 2;
    let mut gas = setup.build();
    gas.divide(Some(20.0 * NM));
    let mut lab = lab(
        "Two gases, and a wall between them that soon goes. Tap the wall to take it away or put it back.",
        gas,
    );
    (lab.opens, lab.colour_by_side) = (Some(4000), true);
    Box::new(lab)
}

impl GasLab {
    fn thermal(&self) -> f64 {
        (self.gas.boltzmann() * self.gas.temperature() / ARGON).sqrt()
    }

    fn by(&self) -> V3 {
        if self.from_train { v3(-100.0, 0.0, 0.0) } else { V3::ZERO }
    }

    fn changed(&mut self, edit: Edit) -> Edit {
        if edit != Edit::None {
            self.watch = Watch::open(&self.gas);
        }
        edit
    }

    /// How the molecules' speeds are spread, against Maxwell and Boltzmann.
    fn spread(&self, painter: &Painter, corner: Pos2) {
        const BARS: usize = 16;
        let gas = &self.gas;
        let unit = self.thermal();
        let (mut bars, step) = ([0.0f64; BARS], 0.25);
        for i in 0..gas.len() {
            let v = gas.velocity(i).length() / unit;
            bars[((v / step) as usize).min(BARS - 1)] += 1.0 / gas.len() as f64;
        }
        let frame = Rect::from_min_size(corner - Vec2::new(180.0, 0.0), Vec2::new(180.0, 92.0));
        painter.rect(frame, 9.0, theme::CARD, Stroke::new(1.0, theme::EDGE), StrokeKind::Inside);
        let plot = frame.shrink2(Vec2::new(10.0, 8.0)).with_max_y(frame.bottom() - 18.0);
        let tall = |share: f64| plot.bottom() - (share / 0.24).min(1.0) as f32 * plot.height();
        let wide = plot.width() / BARS as f32;
        for (i, &b) in bars.iter().enumerate() {
            let x = plot.left() + i as f32 * wide;
            let bar =
                Rect::from_min_max(Pos2::new(x + 0.5, tall(b)), Pos2::new(x + wide - 0.5, plot.bottom()));
            painter.rect_filled(bar, 1.0, heat_colour((i as f64 + 0.5) * step / 2.6));
        }
        let mut curve = vec![];
        for i in 0..=BARS * 4 {
            let v = i as f64 / 4.0 * step;
            let share = v * fs_core::math::exp(-v * v / 2.0) * step;
            curve.push(Pos2::new(plot.left() + i as f32 / 4.0 * wide, tall(share)));
        }
        painter.line(curve, Stroke::new(1.6, theme::INK));
        let foot = Pos2::new(frame.center().x, frame.bottom() - 3.0);
        painter.text(foot, Align2::CENTER_BOTTOM, "speed", FontId::proportional(11.0), theme::SOFT_INK);
    }
}

/// Blue for 0, through violet, to red for 1.
pub fn heat_colour(x: f64) -> Color32 {
    let x = x.clamp(0.0, 1.0) as f32;
    let blend = |a: f32, b: f32| (a + (b - a) * x).round() as u8;
    Color32::from_rgb(blend(58.0, 226.0), blend(120.0, 74.0), blend(214.0, 62.0))
}

impl Lab for GasLab {
    fn about(&self) -> &str {
        self.about
    }

    fn step(&mut self) {
        if self.opens == Some(self.gas.step_number()) {
            self.gas.divide(None);
            self.opens = None;
        }
        self.gas.step();
        self.watch.enter(&self.gas);
    }

    fn step_size(&self) -> f64 {
        self.gas.step_size()
    }

    fn step_number(&self) -> u64 {
        self.gas.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        check_gas(&self.watch, &self.gas, self.by(), accuracy)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let k = self.gas.boltzmann();
        vec![
            ("Temperature", self.gas.temperature(), "K"),
            ("Piston", self.gas.side(0) / NM, "nm"),
            ("Entropy, up to a constant", self.gas.disorder(8, 4) * k, "J/K"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (v3(23.0, 13.0, 0.0) * NM, 40.0 * NM)
    }

    fn speed(&self) -> f64 {
        1e-10
    }

    fn observer(&self) -> &str {
        if self.from_train { "Someone passing at 100 m/s" } else { "Box" }
    }

    fn observers(&self) -> Vec<String> {
        vec!["Box".into(), "Someone passing at 100 m/s".into()]
    }

    fn look_from(&mut self, index: usize) {
        self.from_train = index == 1;
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let at = |r: V3| {
            let [x, y] = camera.to_screen(r);
            rect.min + Vec2::new(x as f32, y as f32)
        };
        let gas = &self.gas;
        let (long, high) = (gas.side(0), gas.side(1));
        let inside = Rect::from_two_pos(at(V3::ZERO), at(v3(long, high, 0.0)));
        painter.rect_filled(inside, 0.0, theme::CARD);
        let size = (gas.diameter() / 2.0 * camera.scale) as f32;
        let unit = (gas.boltzmann() * ROOM / ARGON).sqrt();
        for i in 0..gas.len() {
            let colour = if self.colour_by_side {
                if gas.kind(i) == 0 { theme::GREEN } else { Color32::from_rgb(0x9B, 0x5D, 0xE5) }
            } else {
                heat_colour(gas.velocity(i).length() / unit / 2.6)
            };
            painter.circle_filled(at(gas.place(i)), size.max(1.5), colour);
        }
        let wall = match self.walls {
            Some(t) => heat_colour((t - 100.0) / 700.0),
            None => theme::INK,
        };
        let edge = Stroke::new(4.0, wall);
        let (far, up) = (at(v3(long + 5.0 * NM, 0.0, 0.0)).x, Vec2::new(0.0, -2.0));
        painter.line(
            vec![
                Pos2::new(far, inside.top()) + up,
                inside.left_top() + Vec2::new(-2.0, -2.0),
                inside.left_bottom() + Vec2::new(-2.0, 2.0),
                Pos2::new(far, inside.bottom()) - up,
            ],
            edge,
        );
        let thick = (1.4 * NM * camera.scale) as f32;
        let head = Rect::from_min_size(inside.right_top(), Vec2::new(thick, inside.height()));
        let rod = Rect::from_min_size(
            Pos2::new(head.right(), head.center().y - thick / 2.0),
            Vec2::new(4.0 * thick, thick),
        );
        for part in [rod, head] {
            let held = if self.holding { theme::YELLOW } else { theme::GREEN };
            painter.rect(part, 3.0, held, Stroke::new(1.4, theme::INK), StrokeKind::Inside);
        }
        if let Some(x) = gas.divider() {
            painter.line_segment([at(v3(x, 0.0, 0.0)), at(v3(x, high, 0.0))], Stroke::new(4.0, theme::INK));
        }
        let mut text = format!("{:.0} K", gas.temperature());
        let pressure = &self.watch.pressure;
        if pressure.error() < 0.1 * pressure.get() {
            // Force per length of wall, in the plane.
            text += &format!("     {}", format::quantity(pressure.get() * 1e3, "mN/m"));
        }
        let foot = inside.left_bottom() + Vec2::new(4.0, 12.0);
        painter.text(foot, Align2::LEFT_TOP, text, FontId::proportional(17.0), theme::INK);
        let corner = inside.right_bottom() + Vec2::new(0.0, 14.0);
        if inside.width() > 420.0 && corner.y + 170.0 < rect.bottom() && !self.colour_by_side {
            self.spread(painter, corner);
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal(|ui| {
            let hint = if self.quick { "Piston moves suddenly" } else { "Piston moves slowly" };
            let ink = if self.quick { theme::RED } else { theme::INK };
            if button_in(ui, Icon::Forward, hint, ink, true).clicked() {
                self.quick = !self.quick;
            }
            let on = self.walls.is_some();
            let ink = if on { theme::RED } else { theme::INK };
            let hint = if on { "Stop heat at the walls" } else { "Let the walls give and take heat" };
            if button_in(ui, Icon::Flame, hint, ink, true).clicked() {
                self.walls = if on { None } else { Some(ROOM) };
                edit = Edit::New;
            }
            if let Some(t) = &mut self.walls {
                let new = slide(ui, t, 100.0..=800.0, " K");
                if new != Edit::None {
                    edit = new;
                }
            }
        });
        if edit != Edit::None {
            self.gas.warm_all(self.walls);
        }
        self.changed(edit)
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let (long, high) = (self.gas.side(0), self.gas.side(1));
        let beside = touch.at.y > -touch.reach && touch.at.y < high + touch.reach;
        match touch.phase {
            Phase::Down => {
                let on_divider = |x: f64| beside && (touch.at.x - x).abs() < touch.reach;
                if self.colour_by_side && on_divider(self.gas.divider().unwrap_or(long / 2.0)) {
                    let to = if self.gas.divider().is_some() { None } else { Some(long / 2.0) };
                    self.gas.divide(to);
                    self.opens = None;
                    return Some(self.changed(Edit::New));
                }
                let over = touch.at.x - long;
                self.holding = beside && over > -touch.reach && over < 7.0 * NM + touch.reach;
                self.holding.then_some(Edit::None)
            }
            Phase::Move if self.holding => {
                let first = self.gas.piston_speed() == 0.0;
                let speed = self.thermal() * if self.quick { QUICK } else { SLOW };
                self.gas.move_piston(touch.at.x.clamp(0.0, 80.0 * NM), speed);
                Some(self.changed(if first { Edit::New } else { Edit::More }))
            }
            Phase::Move => None,
            Phase::Up => {
                let held = std::mem::take(&mut self.holding);
                held.then_some(Edit::None)
            }
        }
    }
}
