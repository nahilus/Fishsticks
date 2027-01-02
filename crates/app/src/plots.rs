//! Plots of a quantity over the run. See docs/app/measuring.md.

use crate::app::Fishsticks;
use crate::icons::{self, Icon};
use crate::lab::Clock;
use crate::panels::observer_name;
use crate::{format, panels, theme};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use egui_plot::{GridInput, GridMark, Line, PlotBounds, PlotPoint, PlotPoints, VLine};
use fs_bodies::World;
use fs_core::{Id, Observer};
use fs_session::{Along, Measure, Plot, Point};
use std::borrow::Cow;
use std::sync::Arc;

const COLOURS: [Color32; 4] = [
    Color32::from_rgb(0x1F, 0x7A, 0x5C),
    Color32::from_rgb(0xC2, 0x57, 0x1A),
    Color32::from_rgb(0x7A, 0x4F, 0xB5),
    Color32::from_rgb(0x3C, 0x7D, 0xD9),
];

/// A quantity that a graph can have along either side.
pub struct Choice {
    /// Without the object or the observer, such as "Speed".
    pub name: String,
    pub unit: String,
    pub measure: Measure,
}

/// The one that is the same for every observer.
const INTERNAL: &str = "Internal energy";

/// What can be followed about an object, relative to the camera's observer.
pub fn choices(app: &Fishsticks, id: Id) -> Vec<Choice> {
    let choice = |name: &str, unit: &str, measure: fn(&World, Id, Observer) -> f64| {
        let by = app.camera.observer.clone();
        let measure: Measure = Arc::new(move |w| w.is_body(id).then(|| measure(w, id, by.clone())));
        Choice { name: name.into(), unit: unit.into(), measure }
    };
    vec![
        choice("x", "m", |w, id, by| w.position(id).by(by).value.x),
        choice("y", "m", |w, id, by| w.position(id).by(by).value.y),
        choice("Speed", "m/s", |w, id, by| w.velocity(id).by(by).value.length()),
        choice("Velocity along x", "m/s", |w, id, by| w.velocity(id).by(by).value.x),
        choice("Velocity along y", "m/s", |w, id, by| w.velocity(id).by(by).value.y),
        choice("Momentum", "kg·m/s", |w, id, by| w.momentum(id).by(by).value.length()),
        choice("Kinetic energy", "J", |w, id, by| w.kinetic_energy(id).by(by).value),
        choice(INTERNAL, "J", |w, id, _| w.internal_energy(id)),
        choice("Angular momentum", "kg·m²/s", |w, id, by| w.angular_momentum(id).by(by).value),
    ]
}

/// What it is called where nothing around it says whose it is.
fn full_name(app: &Fishsticks, choice: &Choice, id: Id) -> String {
    let (what, of) = (&choice.name, app.session.world().name(id));
    // Or it says itself whom it is measured by.
    if what == INTERNAL || what.contains(" @ ") {
        return format!("{what} of {of}");
    }
    format!("{what} of {of}, relative to {}", observer_name(app, &app.camera.observer))
}

/// Follow it over time.
pub fn add(app: &mut Fishsticks, choice: Choice, id: Id) {
    let name = full_name(app, &choice, id);
    app.session.add_plot(Plot::new(&name, &choice.unit, choice.measure).about(Some(id)));
}

/// The same, to have it along the foot of a graph.
pub fn along(app: &Fishsticks, choice: Choice, id: Id) -> Along {
    Along { name: full_name(app, &choice, id), unit: choice.unit, measure: choice.measure }
}

/// The choices for one object, as a menu.
fn menu(app: &Fishsticks, ui: &mut Ui, id: Id) -> Option<Choice> {
    let mut chosen = None;
    for c in choices(app, id) {
        if ui.button(&c.name).clicked() {
            chosen = Some(c);
        }
    }
    let own = crate::vectors::choices(app, id);
    if !own.is_empty() {
        ui.separator();
        ui.label(RichText::new("Your vectors").small().color(theme::SOFT_INK));
    }
    for c in own {
        if ui.button(&c.name).clicked() {
            chosen = Some(c);
        }
    }
    chosen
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
    let mut new = None;
    ui.horizontal_wrapped(|ui| {
        for (id, name) in bodies {
            ui.menu_button(format!("Plot {name}"), |ui| {
                ui.label(RichText::new(format!("Relative to {who}")).small().color(theme::SOFT_INK));
                // With many vectors it is taller than a phone.
                let high = ui.ctx().content_rect().height() - 200.0;
                let list = egui::ScrollArea::vertical().max_height(high).min_scrolled_height(high);
                if let Some(choice) = list.show(ui, |ui| menu(app, ui, id)).inner {
                    new = Some((choice, id));
                    ui.close();
                }
                ui.separator();
                if ui.button("Make a vector").clicked() {
                    app.open_vectors();
                    ui.close();
                }
            });
        }
    });
    if let Some((choice, id)) = new {
        add(app, choice, id);
    }
    let mut ask = false;
    ui.horizontal(|ui| {
        let field = egui::TextEdit::singleline(&mut app.formula)
            .hint_text("K(system), or v.y against v.x")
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

/// A quantity against time or against another, ready to be drawn.
struct Graph<'a> {
    /// Where it is in the list.
    index: usize,
    name: &'a str,
    unit: &'a str,
    /// The object that it is about.
    of: Option<Id>,
    /// The name and unit of what is along the foot, if not time.
    along: Option<(&'a str, &'a str)>,
    points: Cow<'a, [Point]>,
    /// Seconds in a step.
    step: f64,
    /// The step that the scene shows.
    now: u64,
    /// The lab that knows how long its steps were, if there is one.
    bench: Option<&'a crate::lab::Bench>,
}

/// What a person wants from a graph.
enum Ask {
    Go(u64),
    /// Draw it against time.
    Time,
    /// Against another reading of the lab.
    Reading(usize),
    /// Against another quantity of a body.
    Number(Along),
}

/// What a lab follows, or what a person chose to follow about bodies.
fn graphs(app: &Fishsticks) -> Vec<Graph<'_>> {
    if let Some(bench) = &app.lab {
        let (step, now) = (bench.step_size(), bench.step_number());
        let all = bench.lines();
        let graph = |(index, l): (usize, &'_ crate::lab::Line)| {
            let foot = bench.against.get(&index).map(|&i| &all[i]);
            let points = match foot {
                Some(foot) => paired(&foot.points, &l.points),
                None => l
                    .points
                    .iter()
                    .map(|&(s, value)| Point { step: s, along: bench.time_of(s as f64), value })
                    .collect(),
            };
            let along = foot.map(|f| (f.name, f.unit));
            Graph {
                index,
                name: l.name,
                unit: l.unit,
                of: None,
                along,
                points: points.into(),
                step,
                now,
                bench: Some(bench),
            }
        };
        return all.iter().enumerate().map(graph).collect();
    }
    let (step, now) = (app.session.world().step_size(), app.session.step_number());
    let plots = app.session.plots().iter().enumerate();
    let all = plots.map(|(index, p)| Graph {
        index,
        name: &p.name,
        unit: &p.unit,
        of: p.of,
        along: p.along().map(|a| (&*a.name, &*a.unit)),
        points: p.points().into(),
        step,
        now,
        bench: None,
    });
    all.collect()
}

/// Two readings at the steps that have both. Either can miss some.
fn paired(along: &[(u64, f64)], values: &[(u64, f64)]) -> Vec<Point> {
    let mut rest = along.iter().peekable();
    let pair = |&(step, value): &(u64, f64)| {
        while rest.next_if(|a| a.0 < step).is_some() {}
        rest.peek().filter(|a| a.0 == step).map(|a| Point { step, along: a.1, value })
    };
    values.iter().filter_map(pair).collect()
}

fn list(app: &mut Fishsticks, ui: &mut Ui) {
    // One whole graph has to fit in a low panel, with its name and its foot.
    let high = (ui.clip_rect().height() - 85.0).clamp(100.0, 160.0);
    let own = app.lab.is_none();
    let (mut doomed, mut ask, mut enlarge) = (None, None, None);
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
        ask = g.show(app, ui, high, "plot").map(|a| (g.index, a)).or(ask);
        ui.add_space(8.0);
    }
    if !all.is_empty() {
        let touch = ui.input(|i| i.has_touch_screen());
        let how = if touch { "Touch a graph to read it." } else { "Click a graph to go to that moment." };
        ui.label(RichText::new(how).small().color(theme::SOFT_INK));
    }
    if enlarge.is_some() {
        app.enlarged = enlarge;
    }
    if let Some((index, ask)) = ask {
        answer(app, index, ask);
    }
    if let Some(i) = doomed {
        app.session.remove_plot(i);
    }
}

fn answer(app: &mut Fishsticks, index: usize, ask: Ask) {
    match (ask, &mut app.lab) {
        (Ask::Go(step), _) => {
            let clock = app.clock();
            clock.play(false);
            clock.seek(step.min(clock.head()));
        }
        (Ask::Time, Some(bench)) => _ = bench.against.remove(&index),
        (Ask::Reading(along), Some(bench)) => _ = bench.against.insert(index, along),
        (Ask::Time, None) => app.session.plot_against(index, None),
        (Ask::Number(along), None) => app.session.plot_against(index, Some(along)),
        // A lab has no bodies, and bodies have no readings.
        (Ask::Reading(_), None) | (Ask::Number(_), Some(_)) => {}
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
            g.show(app, ui, size.y - 26.0, "enlarged")
        },
    );
    let close = close || shown.should_close();
    let ask = shown.inner;
    if close {
        app.enlarged = None;
    }
    if let Some(ask) = ask {
        answer(app, index, ask);
    }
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

/// What to call the foot of a graph under its title: without the object and the
/// observer, where the title ends with the same.
fn short<'a>(along: &'a str, title: &str) -> &'a str {
    let ends = [" of ", ", relative to "].into_iter().filter_map(|cut| along.find(cut));
    let same = ends.filter(|&i| title.ends_with(&along[i..])).min();
    same.map_or(along, |i| &along[..i])
}

impl Graph<'_> {
    fn time_of(&self, step: f64) -> f64 {
        self.bench.map_or(step * self.step, |b| b.time_of(step))
    }

    fn step_at(&self, time: f64) -> f64 {
        self.bench.map_or(time / self.step, |b| b.step_at(time))
    }

    /// The name of what is along the foot, which opens the list of what else
    /// could be there.
    fn foot(&self, app: &Fishsticks, ui: &mut Ui, unit: &str) -> Option<Ask> {
        let name = self.along.map_or("Time", |a| short(a.0, self.name));
        let words = if unit.is_empty() { format!("{name} ⏷") } else { format!("{name} ({unit}) ⏷") };
        let words = RichText::new(words).small().color(theme::SOFT_INK);
        let button = ui.vertical_centered(|ui| ui.add(egui::Button::new(words).wrap())).inner;
        let button = button.on_hover_text("Choose what is along the bottom");
        let popup = egui::Popup::menu(&button).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        let high = (0.6 * ui.ctx().content_rect().height()).min(330.0);
        let list = |ui: &mut Ui| {
            let ask = egui::ScrollArea::vertical().max_height(high).show(ui, |ui| self.others(app, ui)).inner;
            if ask.is_some() {
                ui.close();
            }
            ask
        };
        popup.show(list)?.inner
    }

    /// Everything that can be along the foot.
    fn others(&self, app: &Fishsticks, ui: &mut Ui) -> Option<Ask> {
        let mut ask = ui.selectable_label(self.along.is_none(), "Time").clicked().then_some(Ask::Time);
        if let Some(bench) = &app.lab {
            let now = bench.against.get(&self.index);
            for (i, l) in bench.lines().iter().enumerate().filter(|(i, _)| *i != self.index) {
                if ui.selectable_label(now == Some(&i), l.name).clicked() {
                    ask = Some(Ask::Reading(i));
                }
            }
            return ask;
        }
        let w = app.session.world();
        let likely = self.of.iter().chain(&app.selected).chain(&app.session.scene().traced);
        let first = likely.copied().find(|&id| w.is_body(id));
        let who = observer_name(app, &app.camera.observer);
        let who = RichText::new(format!("Relative to {who}")).small().color(theme::SOFT_INK);
        ui.separator();
        ui.label(who);
        let mut number = |ui: &mut Ui, id| {
            if let Some(choice) = menu(app, ui, id) {
                ask = Some(Ask::Number(along(app, choice, id)));
            }
        };
        if let Some(id) = first {
            ui.label(RichText::new(w.name(id)).strong());
            number(ui, id);
        }
        for id in w.body_ids().filter(|&id| Some(id) != first) {
            ui.push_id(id, |ui| ui.collapsing(w.name(id), |ui| number(ui, id)));
        }
        ask
    }

    /// Draw it. Answers with what the person wants from it, if anything.
    fn show(&self, app: &Fishsticks, ui: &mut Ui, high: f32, place: &str) -> Option<Ask> {
        let id = egui::Id::unique((place, self.index));
        let (x, y) = self.axes();
        let at = |p: &Point| [p.along / x.size, p.value / y.size];
        let line: PlotPoints = self.points.iter().map(at).collect();
        let colour = COLOURS[self.index % COLOURS.len()];
        let bounds = PlotBounds::from_min_max([x.min, y.min], [x.max, y.max]);
        let shown = egui_plot::Plot::new(id)
            .height(high)
            .y_axis_label(y.unit.as_str())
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
                if self.along.is_none() {
                    let now = VLine::new("now", self.time_of(self.now as f64) / x.size);
                    plot.vline(now.color(theme::SOFT_INK).width(1.0).allow_hover(false));
                }
            });
        let on_screen = |p: &Point| {
            let [x, y] = at(p);
            shown.transform.position_from_point(&PlotPoint::new(x, y))
        };
        let frame = *shown.transform.frame();
        let paint = ui.painter().with_clip_rect(ui.clip_rect());
        if let Some(now) = nearest(&self.points, self.now as f64).filter(|_| self.along.is_some()) {
            paint.circle(on_screen(&now), 5.0, theme::YELLOW, Stroke::new(1.5, theme::DARK));
        }
        // Where on the graph a place on the screen is, in base units.
        let on_graph = |p: Pos2| {
            let p = shown.transform.value_from_position(frame.clamp(p));
            [p.x * x.size, p.y * y.size]
        };
        let finger = ui.input(|i| i.any_touches());
        let room = frame.intersect(ui.clip_rect());
        let mine = touched(ui.ctx(), ui.layer_id(), id, room, on_graph);
        let over = shown.response.hover_pos().filter(|_| !finger).map(on_graph);
        let read = over.or(mine).and_then(|to| {
            if self.along.is_none() {
                return nearest(&self.points, self.step_at(to[0]));
            }
            let to = on_screen(&Point { step: 0, along: to[0], value: to[1] });
            let away = |p: &&Point| on_screen(p).distance_sq(to);
            self.points.iter().min_by(|a, b| away(a).total_cmp(&away(b))).copied()
        });
        if let Some(p) = read {
            let time = format::time(self.time_of(p.step as f64));
            let place = match self.along {
                Some((_, unit)) => format!("at {}, {time}", format::quantity(p.along, unit)),
                None => format!("at {time}"),
            };
            let words = [format::quantity(p.value, self.unit), place];
            read_out(&paint, frame, frame, on_screen(&p), colour, words, over.is_none());
        }
        let ask = self.foot(app, ui, &x.unit);
        let clicked = over.filter(|_| shown.response.clicked() && mine.is_none());
        let there = clicked.and_then(|to| match self.along {
            Some(_) => read.map(|p| p.step),
            None => Some(self.step_at(to[0]).max(0.0).round() as u64),
        });
        ask.or(there.map(Ask::Go))
    }

    /// Units and room for what is along the foot, and for what goes up.
    fn axes(&self) -> (Axis, Axis) {
        let x = match self.along {
            Some((_, unit)) => Axis::of(self.points.iter().map(|p| p.along), unit),
            None => {
                let first = self.points.first().map_or(0.0, |p| p.along);
                let last = self.points.last().map_or(0.0, |p| p.along);
                Axis::time(first, last.max(first + 10.0 * self.step))
            }
        };
        (x, Axis::of(self.points.iter().map(|p| p.value), self.unit))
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

/// The point closest in time.
fn nearest(points: &[Point], step: f64) -> Option<Point> {
    let after = points.partition_point(|p| (p.step as f64) < step);
    let away = |p: &&Point| (p.step as f64 - step).abs();
    let two = points[after.saturating_sub(1)..(after + 1).min(points.len())].iter();
    two.min_by(|a, b| away(a).total_cmp(&away(b))).copied()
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

/// A unit in which the numbers along an axis are short, and what fits on it.
struct Axis {
    /// The unit in base units, and its name.
    size: f64,
    unit: String,
    min: f64,
    max: f64,
}

impl Axis {
    fn time(first: f64, last: f64) -> Self {
        let (size, unit) = format::time_unit(last);
        let (from, to) = (first / size, last / size);
        let side = 0.02 * (to - from);
        Self { size, unit: unit.into(), min: from - side, max: to + side }
    }

    /// For any other quantity the unit is a power of ten.
    fn of(values: impl Iterator<Item = f64>, unit: &str) -> Self {
        let (low, high) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v), h.max(v)));
        let (low, high) = if low <= high { (low, high) } else { (0.0, 0.0) };
        let largest = low.abs().max(high.abs());
        let power = if largest == 0.0 || (1e-2..1e5).contains(&largest) {
            0
        } else {
            3 * fs_core::math::log10_floor(largest).div_euclid(3)
        };
        let size = fs_core::math::pow(10.0, f64::from(power));
        let (low, high) = (low / size, high / size);
        // A steady value is a line in the middle. Its rounding is not a change.
        let flat = high - low <= 1e-6 * low.abs().max(high.abs());
        let pad = if flat {
            (0.1 * high.abs()).max(if high == 0.0 { 1.0 } else { 0.0 })
        } else {
            0.06 * (high - low)
        };
        let unit = if power == 0 { unit.into() } else { format!("× 10{} {unit}", format::raised(power)) };
        Self { size, unit, min: low - pad, max: high + pad }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_have_short_numbers() {
        let a = Axis::of([0.0, 4.2e-21].into_iter(), "J");
        assert_eq!(a.unit, "× 10⁻²¹ J");
        assert!((a.max - 4.45).abs() < 0.01, "{}", a.max);
        assert_eq!(Axis::of([1.0, 0.5].into_iter(), "J").unit, "J");
        assert_eq!(Axis::time(0.0, 1e-9).unit, "ns");
        let a = Axis::time(0.0, 5000.0 * 3.156e7);
        assert_eq!(a.unit, "years");
        assert!(a.max < 5200.0);
    }

    #[test]
    fn a_steady_value_has_room_around_it() {
        for v in [0.0, 3.0, -2e-30, 299_792_458.0] {
            let a = Axis::of([v, v].into_iter(), "J");
            let at = v / a.size;
            assert!(a.max - at > 0.05 && at - a.min > 0.05, "{v}: {} {}", a.min, a.max);
        }
        let none = Axis::of(std::iter::empty(), "J");
        assert!(none.min < none.max);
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
        let p = [0, 10].map(|step| Point { step, along: 0.0, value: 1.0 });
        assert_eq!(nearest(&p, -5.0), Some(p[0]));
        assert_eq!(nearest(&p, 6.0), Some(p[1]));
        assert_eq!(nearest(&p, 99.0), Some(p[1]));
        assert_eq!(nearest(&[], 1.0), None);
    }

    /// A reading that had no value for a while must not shift the others.
    #[test]
    fn readings_are_paired_by_moment() {
        let along = [(0, 1.0), (2, 3.0), (3, 4.0), (5, 6.0)];
        let values = [(1, 10.0), (2, 20.0), (3, 30.0), (4, 40.0)];
        let point = |step, along, value| Point { step, along, value };
        assert_eq!(paired(&along, &values), [point(2, 3.0, 20.0), point(3, 4.0, 30.0)]);
        assert_eq!(paired(&[], &values), []);
    }

    #[test]
    fn the_foot_does_not_repeat_the_title() {
        let title = "Speed of Ball, relative to Ground";
        assert_eq!(short("x of Ball, relative to Ground", title), "x");
        assert_eq!(short("x of Truck, relative to Ground", title), "x of Truck");
        assert_eq!(short("x of Ball, relative to Truck", title), "x of Ball, relative to Truck");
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
