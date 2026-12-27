//! Plots of a quantity over the run. See docs/app/measuring.md.

use crate::app::Fishsticks;
use crate::icons::{self, Icon};
use crate::lab::Clock;
use crate::panels::observer_name;
use crate::{format, panels, theme};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use egui_plot::{GridInput, GridMark, Line, PlotBounds, PlotPoint, PlotPoints, VLine};
use fs_core::{Id, Observer};
use fs_session::{Measure, Plot};
use std::sync::Arc;

const COLOURS: [Color32; 4] = [
    Color32::from_rgb(0x1F, 0x7A, 0x5C),
    Color32::from_rgb(0xC2, 0x57, 0x1A),
    Color32::from_rgb(0x7A, 0x4F, 0xB5),
    Color32::from_rgb(0x3C, 0x7D, 0xD9),
];

pub const CHOICES: [(&str, &str); 8] = [
    ("x", "m"),
    ("y", "m"),
    ("Speed", "m/s"),
    ("Velocity along x", "m/s"),
    ("Velocity along y", "m/s"),
    ("Kinetic energy", "J"),
    ("Internal energy", "J"),
    ("Angular momentum", "kg·m²/s"),
];

/// One thing about an object that a graph can follow.
pub struct Choice {
    /// Without the object and the observer.
    pub name: String,
    pub unit: String,
    pub measure: Measure,
}

fn measure(kind: usize, id: Id, by: Observer) -> Measure {
    Arc::new(move |w| {
        if !w.is_body(id) {
            return None;
        }
        Some(match kind {
            0 => w.position(id).by(by.clone()).value.x,
            1 => w.position(id).by(by.clone()).value.y,
            2 => w.velocity(id).by(by.clone()).value.length(),
            3 => w.velocity(id).by(by.clone()).value.x,
            4 => w.velocity(id).by(by.clone()).value.y,
            5 => w.kinetic_energy(id).by(by.clone()).value,
            6 => w.internal_energy(id),
            _ => w.angular_momentum(id).by(by.clone()).value,
        })
    })
}

/// Follow one of the choices for an object, relative to the camera's observer.
pub fn add(app: &mut Fishsticks, kind: usize, id: Id) {
    let by = app.camera.observer.clone();
    let (what, unit) = CHOICES[kind];
    let name = app.session.world().name(id);
    let title = if kind == 6 {
        format!("{what} of {name}")
    } else {
        format!("{what} of {name}, relative to {}", observer_name(app, &by))
    };
    app.session.add_plot(Plot::new(&title, unit, measure(kind, id, by)));
}

/// Follow one of a person's own vectors.
fn follow(app: &mut Fishsticks, what: &Choice, id: Id) {
    let who = observer_name(app, &app.camera.observer);
    let title = format!("{}, for {}, relative to {who}", what.name, app.session.world().name(id));
    app.session.add_plot(Plot::new(&title, &what.unit, what.measure.clone()));
}

pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    ui.heading("Plots");
    if app.lab.is_some() {
        return list(app, ui);
    }
    let by = app.camera.observer.clone();
    let who = observer_name(app, &by);
    let w = app.session.world();
    let ids = if app.selected.is_empty() { app.session.scene().traced.clone() } else { app.selected.clone() };
    let bodies: Vec<(Id, String)> =
        ids.into_iter().filter(|&i| w.is_body(i)).map(|i| (i, w.name(i).to_owned())).collect();
    if bodies.is_empty() {
        ui.label("Select an object to plot something about it.");
    }
    ui.horizontal_wrapped(|ui| {
        for (id, name) in bodies {
            ui.menu_button(format!("Plot {name}"), |ui| {
                ui.label(RichText::new(format!("Relative to {who}")).small().color(theme::SOFT_INK));
                for (kind, (what, _)) in CHOICES.into_iter().enumerate() {
                    if ui.button(what).clicked() {
                        add(app, kind, id);
                        ui.close();
                    }
                }
                ui.separator();
                ui.label(RichText::new("Your vectors").small().color(theme::SOFT_INK));
                for what in crate::vectors::choices(app, id) {
                    if ui.button(&what.name).clicked() {
                        follow(app, &what, id);
                        ui.close();
                    }
                }
                if ui.button("Make a vector").clicked() {
                    app.open_vectors();
                    ui.close();
                }
            });
        }
    });
    let mut ask = false;
    ui.horizontal(|ui| {
        let field = egui::TextEdit::singleline(&mut app.formula)
            .hint_text("K(system), or abs(v) @ Ground")
            .desired_width(ui.available_width() - 60.0);
        let entered = ui.add(field).lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ask = ui.button("Plot").clicked() || entered;
    });
    if ask && !app.formula.trim().is_empty() {
        app.formula_wrong = app.command(&format!("plot {}", app.formula)).err().map(|e| e.0);
    }
    if let Some(wrong) = &app.formula_wrong {
        ui.label(RichText::new(wrong).small());
    }
    ui.separator();
    list(app, ui);
}

/// A quantity over the run, ready to be drawn.
struct Graph<'a> {
    /// Where it is in the list.
    index: usize,
    name: &'a str,
    unit: &'a str,
    /// Step number and value.
    points: &'a [(u64, f64)],
    /// Seconds in a step.
    step: f64,
    /// The moment that the scene shows, in seconds.
    now: f64,
}

/// What a lab follows, or what a person chose to follow about bodies.
fn graphs(app: &Fishsticks) -> Vec<Graph<'_>> {
    if let Some(bench) = &app.lab {
        let (step, now) = (bench.step_size(), bench.step_number() as f64 * bench.step_size());
        let lines = bench.lines().iter().enumerate();
        // Such as a listener that nobody has put down yet.
        let lines = lines.filter(|(_, l)| l.points.is_empty() || !l.points.iter().all(|p| p.1.is_nan()));
        return lines
            .map(|(index, l)| Graph { index, name: l.name, unit: l.unit, points: &l.points, step, now })
            .collect();
    }
    let step = app.session.world().step_size();
    let now = app.session.step_number() as f64 * step;
    let plots = app.session.plots().iter().enumerate();
    plots
        .map(|(index, p)| Graph { index, name: &p.name, unit: &p.unit, points: p.points(), step, now })
        .collect()
}

fn list(app: &mut Fishsticks, ui: &mut Ui) {
    // One whole graph has to fit in a low panel, with its name.
    let high = (ui.clip_rect().height() - 75.0).clamp(110.0, 170.0);
    let own = app.lab.is_none();
    let (mut doomed, mut jump, mut enlarge) = (None, None, None);
    let all = graphs(app);
    for g in &all {
        panels::row(
            ui,
            |ui| {
                if own && icons::button(ui, Icon::Close, "Remove").clicked() {
                    doomed = Some(g.index);
                }
                if icons::button(ui, Icon::Enlarge, "Enlarge").clicked() {
                    enlarge = Some(g.index);
                }
            },
            RichText::new(g.name).small().strong(),
        );
        jump = jump.or(g.show(ui, high, "plot"));
        ui.add_space(8.0);
    }
    if !all.is_empty() {
        let touch = ui.input(|i| i.has_touch_screen());
        let how = if touch { "Touch a graph to read it." } else { "Click a graph to go to that moment." };
        ui.label(RichText::new(how).small().color(theme::SOFT_INK));
    }
    if let Some(i) = doomed {
        app.session.remove_plot(i);
    }
    if enlarge.is_some() {
        app.enlarged = enlarge;
    }
    go(app, jump);
}

/// Go to a moment of the run, in steps.
fn go(app: &mut Fishsticks, to: Option<u64>) {
    if let Some(step) = to {
        let clock = app.clock();
        clock.play(false);
        clock.seek(step.min(clock.head()));
    }
}

/// One graph over everything else, as large as the window allows.
pub fn enlarged(app: &mut Fishsticks, ctx: &egui::Context) {
    let Some(index) = app.enlarged else { return };
    let all = graphs(app);
    let Some(g) = all.iter().find(|g| g.index == index) else {
        app.enlarged = None;
        return;
    };
    let room = ctx.content_rect().size() - Vec2::new(24.0 + 26.0, 24.0 + 20.0);
    let size = Vec2::new(room.x.min(1100.0), (room.y - 44.0).min(620.0).min(room.x * 1.2));
    let mut close = false;
    let shown = egui::Modal::new(egui::Id::unique("enlarged")).frame(panels::card().fill(theme::CARD)).show(
        ctx,
        |ui| {
            ui.set_width(size.x);
            panels::row(
                ui,
                |ui| close = icons::button(ui, Icon::Close, "Close (Esc)").clicked(),
                RichText::new(g.name).strong(),
            );
            g.show(ui, size.y, "enlarged")
        },
    );
    let (jump, close) = (shown.inner, close || shown.should_close());
    if close {
        app.enlarged = None;
    }
    go(app, jump);
}

/// The graph that a finger last touched, where it touched, and the pass in which
/// the graph was last drawn. It stays readable after the finger is gone.
type Touched = Option<(egui::Id, [f64; 2], u64)>;

fn memory() -> egui::Id {
    egui::Id::unique("touched graph")
}

/// Where a finger reads this graph, or did last. `place` says where a point of
/// the screen is on the graph, so that the reading moves along with it.
fn touched(
    ctx: &egui::Context,
    layer: egui::LayerId,
    id: egui::Id,
    room: Rect,
    place: impl Fn(Pos2) -> [f64; 2],
) -> Option<[f64; 2]> {
    let old: Touched = ctx.data(|d| d.get_temp(memory())).flatten();
    let mine = old.filter(|t| t.0 == id).map(|t| t.1);
    let (pressed, finger, from, to) = ctx.input(|i| {
        let p = &i.pointer;
        (p.any_pressed(), i.any_touches(), p.press_origin(), p.interact_pos())
    });
    let on_this = |p: Pos2| room.contains(p) && ctx.layer_id_at(p) == Some(layer);
    let new = match (from, to) {
        // Also while the panel scrolls under the finger.
        (Some(from), Some(to)) if finger && if pressed { on_this(from) } else { mine.is_some() } => {
            Some(place(to))
        }
        _ if pressed => None,
        _ => mine,
    };
    if new.is_some() || mine.is_some() {
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(memory(), new.map(|at| (id, at, pass))));
    }
    new
}

/// Whether a finger reads a graph, or did last, so that nothing else should
/// cover it or move it away. A graph that is no longer drawn does not count.
pub fn being_read(ctx: &egui::Context) -> bool {
    let touched: Touched = ctx.data(|d| d.get_temp(memory())).flatten();
    touched.is_some_and(|t| ctx.cumulative_pass_nr() <= t.2 + 1)
}

/// The numbers of a graph that a scene draws itself, where the pointer is or a
/// finger was. `at` finds the point to read near a place on the screen, and says
/// what it is in two short lines.
pub fn reading(
    painter: &egui::Painter,
    name: &str,
    frame: Rect,
    colour: Color32,
    at: impl FnOnce(Pos2) -> Option<(Pos2, [String; 2])>,
) {
    let (ctx, layer) = (painter.ctx(), painter.layer_id());
    let room = frame.intersect(painter.clip_rect());
    let part = |p: Pos2| {
        let p = (frame.clamp(p) - frame.min) / frame.size();
        [p.x.into(), p.y.into()]
    };
    let id = egui::Id::unique(("scene graph", name));
    let mine = touched(ctx, layer, id, room, part);
    let mine = mine.map(|[x, y]| frame.lerp_inside(Vec2::new(x as f32, y as f32)));
    let hover = ctx.input(|i| i.pointer.hover_pos().filter(|_| !i.any_touches()));
    let over = hover.filter(|&p| mine.is_none() && room.contains(p) && ctx.layer_id_at(p) == Some(layer));
    if let Some((dot, words)) = over.or(mine).and_then(at) {
        // A small graph would be covered by its own numbers.
        let above = over.is_none() || frame.height() < 100.0;
        // The scene goes on to draw words, which should not run through these.
        let top = egui::LayerId::new(egui::Order::Tooltip, id);
        let over_it = painter.clone().with_layer_id(top);
        read_out(&over_it, frame, painter.clip_rect(), dot, colour, words, above);
    }
}

impl Graph<'_> {
    /// Draw it. Answers with a step if the person wants to go there.
    fn show(&self, ui: &mut Ui, high: f32, place: &str) -> Option<u64> {
        let id = egui::Id::unique((place, self.index));
        let scale = Scale::of(self);
        let line = self.points.iter().map(|&(s, v)| [s as f64 * self.step / scale.time.0, v / scale.value]);
        let line: PlotPoints = line.collect();
        let colour = COLOURS[self.index % COLOURS.len()];
        let now = self.now / scale.time.0;
        let bounds = PlotBounds::from_min_max(scale.min, scale.max);
        let shown = egui_plot::Plot::new(id)
            .height(high)
            .y_axis_label(scale.unit(self.unit))
            .x_axis_label(scale.time.1)
            .x_grid_spacer(|i| marks(&i, 80.0))
            .y_grid_spacer(|i| marks(&i, 32.0))
            .x_axis_formatter(|m, _| tick(m))
            .y_axis_formatter(|m, _| tick(m))
            // A finger that moves up or down scrolls the panel.
            .sense(Sense::click())
            .allow_scroll(false)
            .allow_drag(false)
            .allow_zoom(false)
            .allow_axis_zoom_drag(false)
            .allow_boxed_zoom(false)
            .allow_double_click_reset(false)
            .show_x(false)
            .show_y(false)
            .show_crosshair(false)
            .grid_color(theme::ink(theme::GRID))
            .show(ui, |plot| {
                plot.set_plot_bounds(bounds);
                plot.line(Line::new(self.name, line).color(colour).width(2.0).allow_hover(false));
                plot.vline(VLine::new("now", now).color(theme::SOFT_INK).width(1.0).allow_hover(false));
            });
        let (frame, at) = (*shown.transform.frame(), &shown.response);
        let time = |p: Pos2| {
            let x = p.x.clamp(frame.left(), frame.right());
            shown.transform.value_from_position(Pos2::new(x, p.y)).x * scale.time.0
        };
        let finger = ui.input(|i| i.any_touches());
        let room = frame.intersect(ui.clip_rect());
        let mine = touched(ui.ctx(), ui.layer_id(), id, room, |p| [time(p), 0.0]).map(|t| t[0]);
        let over = at.hover_pos().filter(|_| !finger).map(time);
        if let Some((step, value)) = over.or(mine).and_then(|t| nearest(self.points, t / self.step)) {
            let t = step as f64 * self.step;
            let point = PlotPoint::new(t / scale.time.0, value / scale.value);
            let dot = shown.transform.position_from_point(&point);
            let words = [format::quantity(value, self.unit), format!("at {}", format::time(t))];
            let paint = ui.painter().with_clip_rect(ui.clip_rect());
            read_out(&paint, frame, frame, dot, colour, words, over.is_none());
        }
        let there = over.filter(|_| at.clicked() && mine.is_none())?;
        Some((there / self.step).max(0.0).round() as u64)
    }
}

/// Lines at round numbers, at least so many points apart that each has room for
/// its number.
fn marks(input: &GridInput, apart: f64) -> Vec<GridMark> {
    // The input counts a step as eight points.
    let least = input.base_step_size * apart / 8.0;
    let ten = fs_core::math::pow(10.0, fs_core::math::log10_floor(least).into());
    let step_size = [1.0, 2.0, 5.0, 10.0].map(|m| m * ten).into_iter().find(|s| *s >= least).unwrap_or(least);
    let (from, to) =
        ((input.bounds.0 / step_size).ceil() as i64, (input.bounds.1 / step_size).floor() as i64);
    (from..=to).map(|i| GridMark { value: i as f64 * step_size, step_size }).collect()
}

/// The number at a line, with as many decimals as tell it from the next.
fn tick(m: GridMark) -> String {
    let decimals = (-fs_core::math::log10_floor(m.step_size * 1.001)).clamp(0, 9) as usize;
    format!("{:.decimals$}", m.value).replace('-', "−")
}

/// The point closest in time that has a value.
fn nearest(points: &[(u64, f64)], step: f64) -> Option<(u64, f64)> {
    let after = points.partition_point(|p| (p.0 as f64) < step);
    let away = |p: &&(u64, f64)| (p.0 as f64 - step).abs();
    let two = points[after.saturating_sub(1)..(after + 1).min(points.len())].iter();
    two.min_by(|a, b| away(a).total_cmp(&away(b))).copied().filter(|p| p.1.is_finite())
}

/// The numbers of one point, in a box beside it that stays in `room`. A finger
/// would cover that, so for a finger the box is above the graph.
fn read_out(
    paint: &egui::Painter,
    frame: Rect,
    room: Rect,
    dot: Pos2,
    colour: Color32,
    words: [String; 2],
    above: bool,
) {
    let line = Stroke::new(1.0, colour.gamma_multiply(0.6));
    // A graph that stands on its side is read across.
    if frame.height() > 2.0 * frame.width() {
        paint.hline(frame.x_range(), dot.y, line);
    } else {
        paint.vline(dot.x, frame.y_range(), line);
    }
    paint.circle(dot, 4.5, colour, Stroke::new(1.5, Color32::WHITE));
    let [value, time] = words;
    let value = paint.layout_no_wrap(value, FontId::proportional(14.0), theme::INK);
    let time = paint.layout_no_wrap(time, FontId::proportional(11.5), theme::SOFT_INK);
    let size = Vec2::new(value.size().x.max(time.size().x), value.size().y + time.size().y);
    let whole = size + Vec2::new(16.0, 8.0);
    let gap = 10.0;
    let right = dot.x + gap + whole.x <= room.right();
    let x = if right { dot.x + gap } else { dot.x - gap - whole.x };
    let y = if above { frame.top() - whole.y - 4.0 } else { dot.y - whole.y / 2.0 };
    let x = x.max(room.left());
    let y = y.min(room.bottom() - whole.y).max(room.top());
    let card = Rect::from_min_size(Pos2::new(x, y), whole);
    paint.rect(card, 6.0, theme::CARD, Stroke::new(1.0, theme::EDGE), egui::StrokeKind::Inside);
    let below = value.size().y;
    paint.galley(card.min + Vec2::new(8.0, 4.0), value, theme::INK);
    paint.galley(card.min + Vec2::new(8.0, 4.0 + below), time, theme::SOFT_INK);
}

/// Units in which the numbers along both axes are short, and what fits.
struct Scale {
    /// Seconds in the unit of time, and its name.
    time: (f64, &'static str),
    /// A power of ten.
    value: f64,
    power: i32,
    min: [f64; 2],
    max: [f64; 2],
}

impl Scale {
    fn of(g: &Graph<'_>) -> Self {
        let first = g.points.first().map_or(0.0, |p| p.0 as f64 * g.step);
        let last = g.points.last().map_or(0.0, |p| p.0 as f64 * g.step).max(first + 10.0 * g.step);
        let time = format::time_unit(last);
        let values = g.points.iter().map(|p| p.1).filter(|v| v.is_finite());
        let (low, high) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v), h.max(v)));
        let (low, high) = if low <= high { (low, high) } else { (0.0, 0.0) };
        let largest = low.abs().max(high.abs());
        let power = if largest == 0.0 || (1e-2..1e5).contains(&largest) {
            0
        } else {
            3 * fs_core::math::log10_floor(largest).div_euclid(3)
        };
        let value = fs_core::math::pow(10.0, f64::from(power));
        let (low, high) = (low / value, high / value);
        // A steady value is a line in the middle. Its rounding is not a change.
        let flat = high - low <= 1e-6 * low.abs().max(high.abs());
        let pad = if flat {
            (0.1 * high.abs()).max(if high == 0.0 { 1.0 } else { 0.0 })
        } else {
            0.06 * (high - low)
        };
        let (from, to) = (first / time.0, last / time.0);
        let side = 0.02 * (to - from);
        Self { time, value, power, min: [from - side, low - pad], max: [to + side, high + pad] }
    }

    fn unit(&self, unit: &str) -> String {
        if self.power == 0 { unit.into() } else { format!("× 10{} {unit}", format::raised(self.power)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(points: &[(u64, f64)], step: f64) -> Graph<'_> {
        Graph { index: 0, name: "", unit: "J", points, step, now: 0.0 }
    }

    #[test]
    fn axes_have_short_numbers() {
        let s = Scale::of(&graph(&[(0, 0.0), (1000, 4.2e-21)], 1e-12));
        assert_eq!((s.time.1, s.unit("J")), ("ns", "× 10⁻²¹ J".into()));
        assert!((s.max[1] - 4.45).abs() < 0.01, "{}", s.max[1]);
        let s = Scale::of(&graph(&[(0, 1.0), (5000, 0.5)], 3.156e7));
        assert_eq!((s.time.1, s.power), ("years", 0));
        assert!(s.max[0] < 5200.0);
    }

    #[test]
    fn a_steady_value_has_room_around_it() {
        for v in [0.0, 3.0, -2e-30, 299_792_458.0] {
            let s = Scale::of(&graph(&[(0, v), (9, v)], 1e-11));
            let at = v / s.value;
            assert!(s.max[1] - at > 0.05 && at - s.min[1] > 0.05, "{v}: {:?} {:?}", s.min, s.max);
        }
        Scale::of(&graph(&[], 0.01));
    }

    #[test]
    fn lines_are_at_round_numbers() {
        let at = |low, high, points: f64| {
            let input = GridInput { bounds: (low, high), base_step_size: (high - low) / points * 8.0 };
            marks(&input, 32.0).into_iter().map(tick).collect::<Vec<_>>()
        };
        assert_eq!(at(-3.0, 73.0, 130.0), ["0", "20", "40", "60"]);
        assert_eq!(at(-0.6, 0.6, 130.0), ["−0.5", "0.0", "0.5"]);
        assert_eq!(at(299.79245, 299.79247, 130.0)[..2], ["299.792450", "299.792455"]);
    }

    #[test]
    fn the_nearest_point_is_read() {
        let p = [(0, 1.0), (10, 2.0), (20, f64::NAN)];
        assert_eq!(nearest(&p, -5.0), Some((0, 1.0)));
        assert_eq!(nearest(&p, 6.0), Some((10, 2.0)));
        assert_eq!(nearest(&p, 14.0), Some((10, 2.0)));
        assert_eq!(nearest(&p, 99.0), None);
        assert_eq!(nearest(&[], 1.0), None);
    }

    /// Otherwise the view could no longer be moved.
    #[test]
    fn a_graph_that_is_gone_is_not_being_read() {
        let ctx = egui::Context::default();
        let frame = Rect::from_min_size(Pos2::ZERO, Vec2::splat(200.0));
        let pass = |events: Vec<egui::Event>, there: bool| {
            let mut read = false;
            let input = egui::RawInput { screen_rect: Some(frame), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                if there {
                    reading(ui.painter(), "test", frame, Color32::WHITE, |p| Some((p, Default::default())));
                }
                read = being_read(ui.ctx());
            });
            out.textures_delta.clear();
            read
        };
        let touch = |phase, pressed| {
            let pos = Pos2::new(100.0, 100.0);
            let (device_id, id) = (egui::TouchDeviceId(0), egui::TouchId(0));
            let button = egui::PointerButton::Primary;
            vec![
                egui::Event::Touch { device_id, id, phase, pos, force: None },
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() },
            ]
        };
        pass(vec![], true);
        assert!(pass(touch(egui::TouchPhase::Start, true), true));
        // It stays readable after the finger is gone, until the graph is too.
        assert!(pass(touch(egui::TouchPhase::End, false), true));
        assert!(pass(vec![], true));
        pass(vec![], false);
        assert!(!pass(vec![], false));
    }
}
