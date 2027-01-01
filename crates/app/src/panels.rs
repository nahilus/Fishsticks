//! The panels: camera, scene and the way to all scenes at the top left, tools at the bottom, and laws,
//! energy and object details on the right. See docs/app/measuring.md.

use crate::app::{Fishsticks, Panel};
use crate::icons::{self, Icon};
use crate::lab::Clock;
use crate::learn::Running;
use crate::{format, formula, make, theme};
use eframe::egui::{self, Align2, Color32, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use fs_bodies::Sight;
use fs_core::{Anchor, Axes, Id, Observer, Spacetime, System, Topic};
use fs_laws::{Scope, State, Tolerance};
use fs_session::note;

/// Laws that hold only as well as the time step allows must be this close.
pub const ACCURACY: f64 = 1e-3;

pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::CARD.gamma_multiply(0.96))
        .corner_radius(12)
        .stroke(Stroke::new(1.0, theme::EDGE))
        .inner_margin(egui::Margin::symmetric(12, 9))
}

pub fn observer_name(app: &Fishsticks, o: &Observer) -> String {
    let w = app.session.world();
    let name = match &o.anchor {
        Anchor::At(id) => w.name(*id).to_owned(),
        Anchor::CentreOfMass(s) if s.ids().len() == w.body_ids().count() => "Centre of mass".into(),
        Anchor::CentreOfMass(s) => {
            let names: Vec<_> = s.ids().iter().map(|&i| w.name(i)).collect();
            format!("Centre of mass of {}", names.join(" and "))
        }
    };
    if o.axes == Axes::Turning { format!("{name}, turning with it") } else { name }
}

/// Floating controls over the canvas: the scene and the observer on the left,
/// and what to look into on the right.
pub fn floating(app: &mut Fishsticks, ctx: &egui::Context, canvas: egui::Rect) {
    let inside = canvas.shrink(10.0);
    let area = |id: &'static str, at: Align2| {
        egui::Area::new(egui::Id::unique(id)).pivot(at).fixed_pos(at.pos_in_rect(&inside))
    };
    let widest = (canvas.width() - 88.0).min(330.0);
    let corner = area("camera", Align2::LEFT_TOP).show(ctx, |ui| {
        card().inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
            ui.set_max_width(widest);
            let (title, about) = match &app.lab {
                Some(b) => (b.title.to_owned(), b.lab().about().to_owned()),
                None => (app.session.scene().title.clone(), app.session.scene().about.clone()),
            };
            ui.spacing_mut().item_spacing = [2.0, 2.0].into();
            ui.horizontal(|ui| {
                let menu = icons::button(ui, Icon::Menu, "New scene, and saving");
                let title = RichText::new(title).strong();
                ui.add(egui::Label::new(title).truncate());
                egui::Popup::menu(&menu)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| scene_menu(app, ui));
            });
            ui.horizontal(|ui| {
                camera_menu(app, ui);
            });
            ui.horizontal(|ui| {
                let (undo, redo) = (app.clock().can_undo(), app.clock().can_redo());
                if icons::button_in(ui, Icon::Undo, "Undo (Ctrl Z)", theme::INK, undo).clicked() {
                    app.undo();
                }
                if icons::button_in(ui, Icon::Redo, "Redo (Ctrl Shift Z)", theme::INK, redo).clicked() {
                    app.redo();
                }
                if app.lab.is_none() {
                    let show = icons::button(ui, Icon::Arrows, "Arrows, paths and names");
                    egui::Popup::menu(&show)
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| {
                            ui.set_width(270.0);
                            let tallest = (ui.ctx().content_rect().height() - 120.0).max(150.0);
                            let list =
                                ScrollArea::vertical().max_height(tallest).min_scrolled_height(tallest);
                            list.show(ui, |ui| shown_menu(app, ui));
                        });
                }
                // During a lesson this would give the answer away.
                if app.lesson.is_none() && !about.is_empty() {
                    let ink = if app.about { theme::GREEN } else { theme::INK };
                    if icons::button_in(ui, Icon::Info, "About this scene", ink, true).clicked() {
                        app.about = !app.about;
                    }
                }
            });
            looks(app, ui);
            if app.about && app.lesson.is_none() && !about.is_empty() {
                let about = RichText::new(about).small().color(theme::SOFT_INK);
                ui.add(egui::Label::new(about).wrap());
            }
            if app.lesson.is_none() {
                crate::notebook::card(app, ui);
            }
            if app.lab.is_none() {
                sight_picker(app, ui);
            }
        });
    });
    let under = corner.response.rect.left_bottom() + Vec2::new(0.0, 8.0);
    egui::Area::new(egui::Id::unique("scenes")).fixed_pos(under).show(ctx, |ui| {
        if round_button(ui, "Scenes", Icon::Scenes, theme::GREEN, (false, ROUND)).clicked() {
            app.catalog.show();
        }
    });
    area("rounds", Align2::RIGHT_TOP).show(ctx, |ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        let all = [
            (Panel::Question, "Question", Icon::Copy, theme::YELLOW),
            (Panel::Effects, "Effects", Icon::Effects, theme::GREEN),
            (Panel::Object, "Objects", Icon::Box, theme::YELLOW),
            (Panel::Learn, "Learn", Icon::Learn, theme::YELLOW),
            (Panel::Laws, "Laws", Icon::Laws, theme::GREEN),
            (Panel::Notebook, "Notebook", Icon::Notebook, theme::YELLOW),
            (Panel::Ask, "Ask", Icon::Ask, theme::GREEN),
            (Panel::Energy, "Energy", Icon::Energy, theme::GREEN),
            (Panel::Plots, "Plots", Icon::Plots, theme::YELLOW),
        ];
        let lab = app.lab.as_ref().map(|b| b.lab());
        let shown = all.into_iter().filter(|x| match x.0 {
            // Bodies have their own energy account. A lab lists its laws and plots.
            Panel::Energy => lab.is_none(),
            Panel::Effects => lab.is_some_and(|l| l.has_effects()),
            Panel::Question => lab.is_some_and(|l| l.has_question()),
            Panel::Object => lab.is_some_and(|l| l.has_objects()),
            _ => true,
        });
        let shown: Vec<_> = shown.collect();
        let (size, rows) = fit_rounds(shown.len(), canvas.height() - 20.0);
        // The first ones are at the edge.
        ui.horizontal_top(|ui| {
            for column in shown.chunks(rows).rev() {
                ui.vertical(|ui| {
                    for &(panel, name, icon, colour) in column {
                        let open = app.panel == Some(panel);
                        if round_button(ui, name, icon, colour, (open, size)).clicked() {
                            app.panel = if open { None } else { Some(panel) };
                            app.notebook.back = None;
                        }
                    }
                });
            }
        });
    });
}

/// How large a round button is, and the room between two, in points.
const ROUND: f32 = 54.0;
const GAP: f32 = 5.0;

/// How large so many round buttons can be in this height, and how many go in a column.
/// They get a little smaller first, and then a second column.
fn fit_rounds(count: usize, high: f32) -> (f32, usize) {
    let size = ((high + GAP) / count.max(1) as f32 - GAP).min(ROUND);
    if size >= 44.0 {
        (size, count.max(1))
    } else {
        (ROUND, (((high + GAP) / (ROUND + GAP)) as usize).max(1))
    }
}

/// Views the scene offers, for sizes that do not fit in one picture.
fn looks(app: &mut Fishsticks, ui: &mut Ui) {
    if app.lab.is_some() || app.session.scene().looks.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = [4.0, 4.0].into();
        for look in app.session.scene().looks.clone() {
            let here = app.camera.observer == look.view && app.session.scene().speed == look.speed;
            let fill = if here { theme::PICKED } else { Color32::from_rgb(0xF1, 0xF4, 0xEF) };
            if ui.add(egui::Button::new(RichText::new(&look.name).small()).fill(fill)).clicked() {
                app.show_look(&look);
            }
        }
    });
}

fn round_button(
    ui: &mut Ui,
    name: &str,
    icon: Icon,
    colour: Color32,
    (open, size): (bool, f32),
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let paint = ui.painter();
    let radius = size / 2.0 - if response.hovered() { 1.0 } else { 2.0 };
    let (fill, ink) = if open {
        (colour, if colour == theme::YELLOW { theme::INK } else { Color32::WHITE })
    } else {
        (theme::CARD, theme::INK)
    };
    paint.circle(rect.center(), radius, fill, Stroke::new(2.5, colour));
    let part = size / ROUND;
    let middle = rect.center() - Vec2::new(0.0, 5.0 * part);
    icon.paint(paint, egui::Rect::from_center_size(middle, Vec2::splat(22.0 * part)), ink, fill);
    let at = rect.center() + Vec2::new(0.0, 13.0 * part);
    let letters = if name.len() > 7 { 9.0 } else { 10.0 } * part.max(0.88);
    paint.text(at, Align2::CENTER_CENTER, name, egui::FontId::proportional(letters), ink);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The name of a topic that opens to show what is in it.
pub fn topic_section(
    ui: &mut Ui,
    list: &str,
    topic: Topic,
    open: bool,
    force: Option<bool>,
    inside: impl FnOnce(&mut Ui),
) {
    egui::CollapsingHeader::new(RichText::new(topic.name()).strong())
        .id_salt((list, topic))
        .default_open(open)
        .open(force)
        .show(ui, inside);
}

/// What a person does with scenes of their own. The rest are in the catalog.
fn scene_menu(app: &mut Fishsticks, ui: &mut Ui) {
    app.new_menu(ui);
    // A script can hold bodies only.
    if app.lab.is_none() {
        ui.separator();
        ui.menu_button("Save, open and share", |ui| app.file_menu(ui));
    }
}

fn camera_menu(app: &mut Fishsticks, ui: &mut Ui) {
    if let Some(bench) = &mut app.lab {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
        Icon::Eye.paint(ui.painter(), rect.shrink(6.5), theme::INK, theme::INK);
        ui.label(RichText::new("Relative to").color(theme::SOFT_INK));
        let name = RichText::new(bench.lab().observer()).strong();
        let others = bench.lab().observers();
        if others.is_empty() {
            ui.label(name);
            return;
        }
        let name = ui.add(egui::Button::new(name).truncate().fill(theme::PICKED));
        egui::Popup::menu(&name).show(|ui| {
            for (i, other) in others.iter().enumerate() {
                if ui.button(other).clicked() {
                    bench.lab_mut().look_from(i);
                    ui.close();
                }
            }
        });
        return;
    }
    let open = icons::button(ui, Icon::Eye, "Whose view this is");
    let name = observer_name(app, &app.camera.observer);
    ui.label(RichText::new("Relative to").color(theme::SOFT_INK));
    let name = ui.add(egui::Button::new(RichText::new(name).strong()).truncate().fill(theme::PICKED));
    egui::Popup::menu(&name).open_memory(open.clicked().then_some(egui::SetOpenCommand::Toggle)).show(|ui| {
        let first = app.session.scene().observers.clone();
        let w = app.session.world();
        let rest: Vec<Id> = w.anchors().filter(|i| !first.contains(i)).collect();
        let mut pick = None;
        let tallest = (ui.ctx().content_rect().height() - 260.0).max(150.0);
        ScrollArea::vertical().max_height(tallest).show(ui, |ui| {
            for id in first.into_iter().chain(rest) {
                if ui.button(app.session.world().name(id)).clicked() {
                    pick = Some(Observer::at(id));
                }
            }
        });
        ui.separator();
        let limited = app.session.world().spacetime() != Spacetime::Galilean;
        if !limited && ui.button("Centre of mass of everything").clicked() {
            pick = Some(Observer::centre_of_mass(app.session.world().everything()));
        }
        if let Anchor::At(id) = app.camera.observer.anchor
            && !limited
            && app.session.world().owner(id).is_some()
        {
            let mut turning = app.camera.observer.axes == Axes::Turning;
            if ui.checkbox(&mut turning, "Turn with it").changed() {
                pick = Some(if turning { Observer::turning_with(id) } else { Observer::at(id) });
            }
        }
        if let Some(o) = pick {
            app.look_from(o);
            ui.close();
        }
    });
}

/// Only for scenes with a speed limit, where the two differ.
fn sight_picker(app: &mut Fishsticks, ui: &mut Ui) {
    if app.session.world().spacetime() == Spacetime::Galilean {
        return;
    }
    ui.horizontal(|ui| {
        let sight = &mut app.camera.sight;
        ui.selectable_value(sight, Sight::Now, "Happening now")
            .on_hover_text("Where everything is at this moment of this observer's time");
        ui.selectable_value(sight, Sight::Seen, "Seen now")
            .on_hover_text("What reaches this observer's eye, after the time light takes");
    });
}

fn shown_menu(app: &mut Fishsticks, ui: &mut Ui) {
    let who = observer_name(app, &app.camera.observer);
    let s = &mut app.shown;
    ui.label(RichText::new(format!("Arrows, relative to {who}")).small().color(theme::SOFT_INK));
    ui.checkbox(&mut s.velocity, RichText::new("Velocity").color(theme::ink(theme::VELOCITY)));
    ui.checkbox(&mut s.momentum, RichText::new("Momentum").color(theme::ink(theme::MOMENTUM)));
    ui.checkbox(&mut s.acceleration, RichText::new("Acceleration").color(theme::ink(theme::ACCELERATION)));
    ui.checkbox(&mut s.forces, RichText::new("Forces").color(theme::ink(theme::FORCE)));
    ui.checkbox(&mut s.fictitious, "Effects of the observer's own motion (dashed)");
    ui.separator();
    if ui.button("Your own vectors, such as p = m*v").clicked() {
        app.open_vectors();
        ui.close();
    }
    let s = &mut app.shown;
    ui.separator();
    ui.checkbox(&mut s.paths, "Paths");
    ui.checkbox(&mut s.names, "Names");
    ui.checkbox(&mut s.clocks, "Clocks, in scenes with a speed limit");
    ui.checkbox(&mut s.grid, "Grid");
}

/// The panel on the right, or at the bottom of a narrow window.
pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    let Some(panel) = app.panel else { return };
    let frame = egui::Frame::new().fill(theme::CARD).inner_margin(egui::Margin::same(14));
    let mut fill = |ui: &mut Ui| {
        if panel == Panel::Notebook {
            crate::notebook::top(app, ui);
        }
        if panel == Panel::Ask {
            crate::ask::top(app, ui);
        }
        // Each page of a lesson and each answer starts at its top.
        let page = app.lesson.as_ref().filter(|_| panel == Panel::Learn).map(Running::page);
        ScrollArea::vertical()
            .id_salt((page, app.ask.asked().filter(|_| panel == Panel::Ask)))
            .auto_shrink([false, false])
            .show(ui, |ui| inside(app, ui, panel));
    };
    // Its edge can be dragged, to give more room to it or to the scene.
    let room = ui.available_size();
    if room.x < 700.0 {
        let panel = egui::Panel::bottom("below").frame(frame).resizable(true);
        let high = (0.42 * room.y).max(220.0);
        panel.default_size(high).size_range(150.0..=(0.7 * room.y).max(high)).show(ui, |ui| {
            let grip = egui::Rect::from_center_size(ui.max_rect().center_top(), Vec2::new(36.0, 4.0));
            ui.painter().rect_filled(grip.translate(Vec2::new(0.0, -7.0)), 2.0, theme::EDGE);
            fill(ui);
        });
    } else {
        let panel = egui::Panel::right("side").frame(frame).resizable(true);
        panel.default_size(330.0).size_range(300.0..=(0.6 * room.x).min(700.0)).show(ui, |ui| fill(ui));
    }
}

/// Words on the left, on as many lines as they need, beside what stands on the
/// right.
pub fn row(ui: &mut Ui, right: impl FnOnce(&mut Ui), words: RichText) {
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            right(ui);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(words).wrap());
            });
        });
    });
}

/// What a panel holds. Nothing in it may be wider than the room it is given:
/// that would push everything after it out of sight.
fn inside(app: &mut Fishsticks, ui: &mut Ui, panel: Panel) {
    match panel {
        Panel::Learn => crate::learn::show(app, ui),
        Panel::Effects => {
            if let Some(bench) = &mut app.lab {
                bench.alter(true, |l| ((), l.effects(ui).unwrap_or(crate::lab::Edit::None)));
            }
        }
        Panel::Question => {
            if let Some(bench) = &mut app.lab {
                bench.alter(true, |l| ((), l.question(ui).unwrap_or(crate::lab::Edit::None)));
            }
        }
        Panel::Laws => laws(app, ui),
        Panel::Notebook => crate::notebook::show(app, ui),
        Panel::Energy => energy(app, ui),
        Panel::Ask => crate::ask::show(app, ui),
        Panel::Plots => crate::plots::show(app, ui),
        Panel::Object => match &mut app.lab {
            Some(bench) => bench.alter(true, |l| ((), l.objects(ui).unwrap_or(crate::lab::Edit::None))),
            None => object(app, ui),
        },
    }
}

fn system_picker(app: &mut Fishsticks, ui: &mut Ui) {
    let w = app.session.world();
    let system = app.session.books().system().clone();
    let mut ids: Vec<Id> = system.ids().to_vec();
    let all: Vec<(Id, String)> = w.body_ids().map(|i| (i, w.name(i).to_owned())).collect();
    ui.label(RichText::new("System").strong());
    ui.horizontal_wrapped(|ui| {
        for (id, name) in &all {
            let mut on = ids.contains(id);
            if ui.checkbox(&mut on, name).changed() {
                if on { ids.push(*id) } else { ids.retain(|i| i != id) }
            }
        }
    });
    let new = System::new(ids);
    if new != system && !new.is_empty() {
        app.set_system(new);
    }
}

fn since(app: &Fishsticks) -> String {
    let b = app.session.books();
    let t = b.steps() as f64 * app.session.world().step_size();
    format!("Over the last {}, relative to {}", format::time(t), observer_name(app, b.observer()))
}

fn laws(app: &mut Fishsticks, ui: &mut Ui) {
    ui.heading("Laws");
    if let Some(bench) = &app.lab {
        let untested = bench.step_number() == bench.edits().last().copied().unwrap_or(bench.first());
        let verdicts = bench.lab().laws(ACCURACY);
        verdict_list(app, ui, verdicts, untested);
        return;
    }
    ui.label(RichText::new(since(app)).small().color(theme::SOFT_INK));
    ui.add_space(4.0);
    system_picker(app, ui);
    ui.separator();
    if !app.session.books().readable() {
        ui.label(
            "This observer has accelerated. With a speed limit, they then have no single \"now\" over which to \
             add up a system. Choose one that moves steadily.",
        );
    }
    let untested = app.session.books().steps() == 0;
    let mut verdicts = app.session.laws(ACCURACY);
    verdicts.extend(contact_laws(app));
    verdict_list(app, ui, verdicts, untested);
    ui.separator();
    ui.label(RichText::new("Approximations in use").strong());
    let w = app.session.world();
    let list = w.approximations();
    if list.is_empty() {
        ui.label(RichText::new("None").small());
    }
    for a in list {
        let text = format!("{} instead of {}: off by about {}", a.name, a.replaces, format::number(a.error));
        ui.label(RichText::new(text).small());
    }
}

fn verdict_list(app: &mut Fishsticks, ui: &mut Ui, mut verdicts: Vec<fs_laws::Verdict>, untested: bool) {
    if untested {
        ui.label(RichText::new("Nothing has happened yet. Press Play to test these.").color(theme::SOFT_INK));
    }
    // What went wrong comes first, and what says nothing about this scene last.
    let rank = |v: &fs_laws::Verdict| match v.state() {
        _ if untested => 0,
        State::Broken => 0,
        State::Holds => 1,
        State::FailsAsPredicted => 2,
    };
    verdicts.sort_by_key(rank);
    let apart = verdicts.iter().position(|v| rank(v) == 2);
    for (i, v) in verdicts.into_iter().enumerate() {
        if apart == Some(i) {
            ui.add_space(6.0);
            ui.separator();
            ui.label(RichText::new("Does not apply here").strong());
            let note = "Nothing is wrong. Each of these laws needs something that is not so in this scene.";
            ui.label(RichText::new(note).small().color(theme::SOFT_INK));
            ui.add_space(2.0);
        }
        let (colour, state) = match v.state() {
            _ if untested => (None, String::new()),
            State::Holds => (Some(theme::GREEN), "holds".into()),
            State::FailsAsPredicted => (None, String::new()),
            State::Broken => (Some(theme::RED), "broken".into()),
        };
        let mut why = (String::new(), String::new());
        let numbers = match (&v.scope, v.state()) {
            _ if untested => String::new(),
            (_, State::Broken) => {
                format!("Off by {}. This is a bug in Fishsticks.", format::quantity(v.residual(), v.unit))
            }
            (Scope::Applies, _) if v.law.kind == Tolerance::Rounding => {
                format!("Zero, to within rounding (± {})", format::quantity(v.tolerance, v.unit))
            }
            (Scope::Applies, _) if v.residual() == 0.0 => "Exact".into(),
            (Scope::Applies, _) => {
                let share = v.residual() / (v.tolerance / ACCURACY);
                let off = format::quantity(v.residual(), v.unit);
                format!("Off by {off}, {} of what moved", format::number(share))
            }
            (Scope::DoesNotApply { reason }, _) => {
                let size = v.expected.iter().map(|x| x * x).sum::<f64>().sqrt();
                // What the law needs, and what is different here, each on a line.
                let (needs, here) = reason.split_once(" Here ").unwrap_or(("", reason));
                why = (needs.to_owned(), format!("Here {here}"));
                format!("Used here anyway, it would be off by {}.", format::quantity(size, v.unit))
            }
        };
        let opened = crate::notebook::entry(ui, v.law.name, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                // The heading says it for those that do not apply.
                if apart.is_none_or(|a| i < a) {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                    match colour {
                        Some(c) => ui.painter().circle_filled(rect.center(), 5.0, c),
                        None => {
                            ui.painter().circle_stroke(rect.center(), 4.5, Stroke::new(1.5, theme::SOFT_INK))
                        }
                    };
                }
                ui.label(RichText::new(v.law.name).strong());
                ui.label(RichText::new(state).small().color(theme::SOFT_INK));
            });
            if let Some(f) = note(v.law.id).and_then(|n| n.formulas.first()) {
                formula::show(ui, f, 14.0);
            }
            if !why.1.is_empty() {
                ui.label(RichText::new(why.0).color(theme::SOFT_INK));
                ui.label(why.1);
            }
            if !numbers.is_empty() {
                ui.label(RichText::new(numbers).small().color(theme::SOFT_INK));
            }
        });
        if app.find_law == Some(v.law.id) {
            ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
            app.find_law = None;
        }
        if opened {
            app.open_note(v.law.id);
        }
    }
    ui.label(RichText::new("Click a law to read about it in the notebook.").small().color(theme::SOFT_INK));
}

/// Laws of the surfaces that touch right now, each at the place it does worst.
fn contact_laws(app: &Fishsticks) -> Vec<fs_laws::Verdict> {
    let mut worst: Vec<fs_laws::Verdict> = vec![];
    for v in fs_laws::check_contact(app.session.world()) {
        let share = |v: &fs_laws::Verdict| (v.state() == State::Broken, v.residual());
        match worst.iter_mut().find(|w| w.law.id == v.law.id) {
            Some(w) if share(&v) > share(w) => *w = v,
            Some(_) => {}
            None => worst.push(v),
        }
    }
    worst
}

fn energy(app: &mut Fishsticks, ui: &mut Ui) {
    ui.heading("Energy");
    ui.label(RichText::new(since(app)).small().color(theme::SOFT_INK));
    ui.add_space(4.0);
    system_picker(app, ui);
    ui.separator();
    let b = app.session.books();
    let mut rows: Vec<(String, f64, Color32)> = vec![
        ("Change in kinetic energy".into(), b.kinetic.get(), theme::ink(theme::VELOCITY)),
        ("Change in internal energy".into(), b.internal.get(), theme::ink(theme::ACCELERATION)),
    ];
    for c in &b.causes {
        if c.potential.get() != 0.0 {
            rows.push((
                format!("Change in energy stored by {}", c.name.to_lowercase()),
                c.potential.get(),
                theme::ink(theme::MOMENTUM),
            ));
        }
    }
    for c in &b.causes {
        if c.work.get() != 0.0 {
            rows.push((
                format!("Work from outside by {}", c.name.to_lowercase()),
                c.work.get(),
                theme::SOFT_INK,
            ));
        }
    }
    if b.heat_in.get() != 0.0 {
        rows.push(("Heat from outside".into(), b.heat_in.get(), theme::ink(theme::ACCELERATION)));
    }
    if b.fictitious_work.get() != 0.0 {
        rows.push(("Because this observer accelerates".into(), b.fictitious_work.get(), theme::SOFT_INK));
    }
    let largest = rows.iter().map(|r| r.1.abs()).fold(1e-300, f64::max);
    for (name, value, colour) in rows {
        let size = RichText::new(format::quantity(value, "J")).small().strong();
        row(ui, |ui| drop(ui.label(size)), RichText::new(name).small());
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
        let mid = rect.center().x;
        let end = mid + (value / largest) as f32 * rect.width() / 2.0;
        ui.painter().rect_filled(rect, 3.0, Color32::from_rgb(0xEE, 0xF1, 0xEC));
        let bar = egui::Rect::from_x_y_ranges(mid.min(end)..=mid.max(end), rect.y_range());
        ui.painter().rect_filled(bar, 3.0, colour);
        ui.add_space(4.0);
    }
    ui.separator();
    ui.label(format!("Numerical error: {}", format::quantity(b.energy_error(), "J")));
    let note = "What is left when every line above is counted. It comes from the size of the time step, and it is \
                never hidden in another line.";
    ui.label(RichText::new(note).small().color(theme::SOFT_INK));
}

fn object(app: &mut Fishsticks, ui: &mut Ui) {
    let &[id] = app.selected.as_slice() else {
        ui.heading("Object");
        ui.label("Tap an object to see its values. Double-tap one to see everything relative to it.");
        crate::make::surfaces(app, ui);
        return;
    };
    let by = app.camera.observer.clone();
    let who = observer_name(app, &by);
    let w = app.session.world();
    let mut name = w.name(id).to_owned();
    let (r, u) = (w.position(id).by(by.clone()).value, w.velocity(id).by(by.clone()).value);
    let mut mass = w.mass(id);
    let solid = w.solid(id).clone();
    let rows = [
        ("Momentum", format::quantity(w.momentum(id).by(by.clone()).value.length(), "kg·m/s")),
        ("Kinetic energy", format::quantity(w.kinetic_energy(id).by(by.clone()).value, "J")),
        ("Acceleration", format::quantity(w.acceleration(id).by(by.clone()).value.length(), "m/s²")),
        ("Internal energy gained", format::quantity(w.internal_energy(id), "J")),
    ];
    let forces: Vec<(String, f64)> = w
        .forces_on(id)
        .iter()
        .map(|f| {
            let by = f.by.map_or(String::new(), |b| format!(" by {}", w.name(b)));
            (format!("{}{by}", f.name), f.force.length())
        })
        .collect();

    // Kept while it is typed, and used once the field is left.
    let draft = egui::Id::unique(("name", id));
    if let Some(typed) = ui.data(|d| d.get_temp::<String>(draft)) {
        name = typed;
    }
    let field = egui::TextEdit::singleline(&mut name).font(egui::TextStyle::Heading).frame(egui::Frame::NONE);
    let field = ui.add(field).on_hover_text("Click to rename");
    if field.changed() {
        ui.data_mut(|d| d.insert_temp(draft, name.clone()));
    }
    if field.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(draft));
        let name = name.trim();
        let world = app.session.world();
        if world.find(name).is_some_and(|other| other != id) {
            // They could not be told apart in formulas or in a saved file.
            app.notice = Some(format!("There is already something called {name}."));
        } else if !name.is_empty() && world.name(id) != name {
            app.session.edit(|w| w.rename(id, name));
        }
    }
    ui.horizontal(|ui| {
        ui.label("Mass");
        let speed = mass * 0.01;
        if ui.add(format::drag(&mut mass).speed(speed).range(1e-30..=1e40).suffix(" kg")).changed() {
            app.session.edit(|w| w.reshape(id, mass, solid));
        }
    });
    make::spin(app, ui, id);
    ui.label(RichText::new(format!("Relative to {who}")).small().color(theme::SOFT_INK));
    let anchor = match by.anchor {
        Anchor::At(a) if by.axes == Axes::Fixed && a != id => Some(a),
        _ => None,
    };
    let mut place = r;
    let mut speed = u;
    ui.add_enabled_ui(anchor.is_some(), |ui| {
        let row = |ui: &mut Ui, name: &str, v: &mut fs_core::V3, unit: &str, step: f64| {
            // Distances in space are long numbers.
            ui.horizontal_wrapped(|ui| {
                ui.label(name);
                let unit = format!(" {unit}");
                let a = ui.add(format::drag(&mut v.x).speed(step).suffix(unit.clone()).max_decimals(3));
                let b = ui.add(format::drag(&mut v.y).speed(step).suffix(unit).max_decimals(3));
                a.changed() || b.changed()
            })
            .inner
        };
        let step = 1.0 / app.camera.scale;
        if row(ui, "Position", &mut place, "m", step) {
            app.session.edit(|w| w.place(id, anchor.unwrap(), place));
        }
        let step = (u.length() * 0.01).max(0.01);
        if row(ui, "Velocity", &mut speed, "m/s", step) {
            app.session.edit(|w| w.throw(id, anchor.unwrap(), speed));
        }
    });
    ui.separator();
    egui::Grid::new("numbers").num_columns(2).show(ui, |ui| {
        for (name, value) in rows {
            ui.label(RichText::new(name).small());
            ui.label(RichText::new(value).small().strong());
            ui.end_row();
        }
    });
    ui.separator();
    ui.label(RichText::new("Forces on it").strong());
    if forces.is_empty() {
        ui.label(RichText::new("None").small());
    }
    for (name, size) in forces {
        ui.label(RichText::new(format!("{name}: {}", format::quantity(size, "N"))).small());
    }
    ui.separator();
    ui.label(RichText::new("Your vectors on it").strong());
    crate::vectors::ticks(app, ui);
    make::joins(app, ui, id);
    make::surfaces(app, ui);
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::lab::LABS;
    use fs_scene::PRESETS;

    /// How far a panel goes past its edge, in the narrowest window there is.
    pub fn past(app: &mut Fishsticks, panel: Panel) -> f32 {
        const ROOM: f32 = 272.0;
        let ctx = egui::Context::default();
        theme::apply(&ctx);
        let mut past = 0.0;
        // Sizes settle in the second frame.
        for _ in 0..2 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                let room = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(ROOM, 400.0));
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(room));
                inside(app, &mut ui, panel);
                past = ui.min_rect().right() - room.right();
            });
            out.textures_delta.clear();
        }
        past
    }

    /// Something too wide makes all that follows as wide, and its right side,
    /// such as the latest part of a graph, is cut off.
    #[test]
    fn round_buttons_stay_in_the_scene() {
        for (count, high) in [(8, 624.0), (8, 400.0), (8, 314.0), (5, 400.0), (6, 120.0)] {
            let (size, rows) = fit_rounds(count, high);
            assert!((44.0..=ROUND).contains(&size), "{size}");
            assert!(rows as f32 * (size + GAP) - GAP <= high + 1e-3, "{count} in {high}: {size}, {rows}");
        }
    }

    #[test]
    fn nothing_is_cut_off_at_the_side_of_a_panel() {
        use Panel::{Energy, Laws, Learn, Notebook, Object, Plots};
        let mut wide = vec![];
        let mut look = |app: &mut Fishsticks, id: &str, panels: &[Panel]| {
            for &p in panels {
                let by = past(app, p);
                if by > 0.5 {
                    wide.push(format!("{id}, {p:?}: {by}"));
                }
            }
        };
        for p in PRESETS {
            let mut app = Fishsticks::start(Some(p.id));
            (0..30).for_each(|_| app.clock().step());
            look(&mut app, p.id, &[Learn, Laws, Notebook, Energy, Object]);
            let ids: Vec<Id> = app.session.world().body_ids().collect();
            for id in ids {
                app.selected = vec![id];
                for c in crate::plots::choices(&app, id) {
                    crate::plots::add(&mut app, c, id);
                }
                look(&mut app, p.id, &[Object, Plots]);
                for (i, c) in crate::plots::choices(&app, id).into_iter().enumerate() {
                    let along = crate::plots::along(&app, c, id);
                    app.session.plot_against(i, Some(along));
                }
                look(&mut app, p.id, &[Plots]);
                (0..app.session.plots().len()).rev().for_each(|i| app.session.remove_plot(i));
            }
        }
        for l in LABS {
            let mut app = Fishsticks::start(Some(l.id));
            (0..30).for_each(|_| app.clock().step());
            look(&mut app, l.id, &[Learn, Laws, Notebook, Plots]);
            if app.lab.as_ref().unwrap().lab().has_objects() {
                look(&mut app, l.id, &[Object]);
                // What was put in last is picked, and the panel shows all that it is.
                for slot in 0..app.lab.as_ref().unwrap().lab().slots().len() {
                    let (camera, bench) = (app.camera.clone(), app.lab.as_mut().unwrap());
                    bench.lab_mut().place(slot, [300.0, 200.0], &camera);
                    look(&mut app, l.id, &[Object]);
                }
            }
            let bench = app.lab.as_mut().unwrap();
            let count = bench.lines().len();
            bench.against = (0..count).map(|i| (i, (i + 1) % count)).collect();
            look(&mut app, l.id, &[Plots]);
        }
        assert!(wide.is_empty(), "{} are too wide:\n{}", wide.len(), wide.join("\n"));
    }

    /// What the law needs, then what is different here.
    #[test]
    fn a_law_that_does_not_apply_says_why_in_whole_sentences() {
        let mut found = std::collections::BTreeSet::new();
        for id in PRESETS.iter().map(|p| p.id).chain(LABS.iter().map(|l| l.id)) {
            let mut app = Fishsticks::start(Some(id));
            for _ in 0..4 {
                let to = app.clock().step_number() + 100;
                app.clock().seek(to);
                for v in app.laws(ACCURACY).into_iter().chain(contact_laws(&app)) {
                    if let Scope::DoesNotApply { reason } = v.scope {
                        found.insert((v.law.name, reason, id));
                    }
                }
            }
        }
        assert!(!found.is_empty());
        for (law, reason, id) in &found {
            println!("{id}: {law}: {reason}");
            assert!(reason.contains(". Here ") && reason.ends_with('.'), "{id}: {law}: {reason}");
        }
    }

    #[test]
    fn no_note_is_cut_off() {
        let mut app = Fishsticks::start(None);
        let names = fs_session::notes().iter().map(|n| n.name.as_str());
        let wide: Vec<_> = names
            .filter_map(|n| {
                app.open_note(n);
                app.notebook.search = n.into();
                let by = past(&mut app, Panel::Notebook);
                (by > 0.5).then(|| format!("{n}: {by}"))
            })
            .collect();
        assert!(wide.is_empty(), "{}", wide.join("\n"));
    }
}
