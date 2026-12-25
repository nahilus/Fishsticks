//! The panels: camera and scene at the top left, tools at the bottom, and laws,
//! energy and object details on the right. See docs/app/measuring.md.

use crate::app::{Fishsticks, Panel};
use crate::make::{self, Tool};
use crate::{format, theme};
use eframe::egui::{self, Align2, Color32, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use fs_bodies::Sight;
use fs_core::{Anchor, Axes, Id, Observer, Spacetime, System};
use fs_laws::{Scope, State, Tolerance};
use fs_scene::PRESETS;

/// Laws that hold only as well as the time step allows must be this close.
pub const ACCURACY: f64 = 1e-3;

fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::CARD.gamma_multiply(0.96))
        .corner_radius(12)
        .stroke(Stroke::new(1.0, Color32::from_rgb(0xDD, 0xE2, 0xDC)))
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

/// Floating controls over the canvas.
pub fn floating(app: &mut Fishsticks, ctx: &egui::Context, canvas: egui::Rect) {
    let inside = canvas.shrink(12.0);
    let area = |id: &'static str, at: Align2| {
        egui::Area::new(egui::Id::unique(id)).pivot(at).fixed_pos(at.pos_in_rect(&inside))
    };
    let narrow = canvas.width() < 620.0;
    area("camera", Align2::LEFT_TOP).show(ctx, |ui| {
        card().show(ui, |ui| {
            ui.set_max_width(if narrow { 230.0 } else { 300.0 });
            scene_menu(app, ui);
            if let Some(notice) = app.notice.clone() {
                ui.label(RichText::new(notice).small());
                if ui.small_button("Close").clicked() {
                    app.notice = None;
                }
            }
            camera_menu(app, ui);
            sight_picker(app, ui);
            // During a lesson this would give the answer away.
            if !narrow && app.lesson.is_none() {
                ui.add(egui::Label::new(
                    RichText::new(&app.session.scene().about).small().color(theme::SOFT_INK),
                ));
            }
        });
    });
    area("tools", Align2::CENTER_BOTTOM).show(ctx, |ui| {
        if app.line.open {
            card().show(ui, |ui| {
                ui.set_width((canvas.width() - 60.0).min(620.0));
                crate::console::show(app, ui);
            });
            ui.add_space(6.0);
        }
        card().show(ui, |ui| {
            if let Some(hint) = app.tool.hint(app.grip.is_some()) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(app.tool.name()).strong());
                    ui.label(RichText::new(hint).small());
                    if ui.small_button("Cancel").clicked() {
                        (app.tool, app.grip) = (Tool::Select, None);
                    }
                });
            }
            ui.horizontal(|ui| {
                make::menu(app, ui);
                ui.separator();
                ui.menu_button("Show", |ui| shown_menu(app, ui));
                if ui.add_enabled(app.session.can_undo(), egui::Button::new("Undo")).clicked() {
                    app.session.undo();
                    app.forget_missing();
                }
                if ui.add_enabled(app.session.can_redo(), egui::Button::new("Redo")).clicked() {
                    app.session.redo();
                    app.forget_missing();
                }
            });
        });
    });
    area("rounds", Align2::RIGHT_TOP).show(ctx, |ui| {
        for (panel, name, colour) in [
            (Panel::Learn, "Learn", theme::YELLOW),
            (Panel::Laws, "Laws", theme::GREEN),
            (Panel::Energy, "Energy", theme::YELLOW),
            (Panel::Plots, "Plots", theme::GREEN),
            (Panel::Object, "Object", theme::YELLOW),
        ] {
            let open = app.panel == Some(panel);
            if round_button(ui, name, colour, open).clicked() {
                app.panel = if open { None } else { Some(panel) };
            }
        }
    });
}

fn round_button(ui: &mut Ui, name: &str, colour: Color32, open: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::click());
    let paint = ui.painter();
    let radius = if response.hovered() { 26.0 } else { 25.0 };
    let (fill, ink) = if open {
        (colour, if colour == theme::YELLOW { theme::INK } else { Color32::WHITE })
    } else {
        (theme::CARD, theme::INK)
    };
    paint.circle(rect.center(), radius, fill, Stroke::new(2.5, colour));
    paint.text(rect.center(), Align2::CENTER_CENTER, name, egui::FontId::proportional(12.0), ink);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn scene_menu(app: &mut Fishsticks, ui: &mut Ui) {
    let title = app.session.scene().title.clone();
    ui.menu_button(RichText::new(title).strong(), |ui| {
        app.file_menu(ui);
        ui.separator();
        let tallest = (ui.ctx().content_rect().height() - 300.0).max(150.0);
        ScrollArea::vertical().max_height(tallest).show(ui, |ui| {
            for p in PRESETS {
                if ui.button(format!("{}  ·  chapter {}", p.title, p.chapter)).clicked() {
                    app.lesson = None;
                    app.open((p.build)());
                    ui.close();
                }
            }
        });
    });
}

fn camera_menu(app: &mut Fishsticks, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Relative to").color(theme::SOFT_INK));
        let name = observer_name(app, &app.camera.observer);
        ui.menu_button(name, |ui| {
            let first = app.session.scene().observers.clone();
            let w = app.session.world();
            let rest: Vec<Id> = w.anchors().filter(|i| !first.contains(i)).collect();
            let mut pick = None;
            for id in first.into_iter().chain(rest) {
                if ui.button(app.session.world().name(id)).clicked() {
                    pick = Some(Observer::at(id));
                }
            }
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
    let mut doomed = None;
    for (i, a) in app.arrows.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(format!("{} on {}", a.text, app.session.world().name(a.on)));
            if ui.small_button("Remove").clicked() {
                doomed = Some(i);
            }
        });
    }
    doomed.map(|i| app.arrows.remove(i));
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
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match panel {
            Panel::Learn => crate::learn::show(app, ui),
            Panel::Laws => laws(app, ui),
            Panel::Energy => energy(app, ui),
            Panel::Plots => crate::plots::show(app, ui),
            Panel::Object => object(app, ui),
        });
    };
    if ui.available_width() < 700.0 {
        egui::Panel::bottom("side").frame(frame).exact_size(250.0).show(ui, |ui| fill(ui));
    } else {
        egui::Panel::right("side").frame(frame).exact_size(330.0).show(ui, |ui| fill(ui));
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
    if untested {
        ui.label(RichText::new("Nothing has happened yet. Press Play to test these.").color(theme::SOFT_INK));
    }
    let mut verdicts = app.session.laws(ACCURACY);
    verdicts.extend(contact_laws(app));
    for v in verdicts {
        if untested {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                ui.painter().circle_stroke(rect.center(), 4.5, Stroke::new(1.5, theme::SOFT_INK));
                ui.label(v.law.name);
            });
            continue;
        }
        let (colour, state) = match v.state() {
            State::Holds => (theme::GREEN, "holds"),
            State::FailsAsPredicted => (theme::YELLOW, "does not apply"),
            State::Broken => (theme::RED, "broken"),
        };
        let numbers = match (&v.scope, v.state()) {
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
                format!("{reason}: {}, as predicted", format::quantity(size, v.unit))
            }
        };
        let open = app.open_law == Some(v.law.id);
        let row = ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 5.0, colour);
            ui.add(egui::Label::new(RichText::new(v.law.name).strong()).sense(Sense::click())).clicked()
        });
        if row.inner {
            app.open_law = if open { None } else { Some(v.law.id) };
        }
        ui.indent(v.law.id, |ui| {
            ui.label(RichText::new(numbers).small().color(theme::SOFT_INK));
            if open {
                ui.label(RichText::new(v.law.equation).monospace());
                let note = format!("{} {state}. {}. Section {}.", v.law.id, v.law.holds_when, v.law.section);
                ui.label(RichText::new(note).small());
            }
        });
    }
    if !untested {
        ui.label(
            RichText::new("Click a law for its equation and conditions.").small().color(theme::SOFT_INK),
        );
    }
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
        ui.horizontal(|ui| {
            ui.label(RichText::new(name).small());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format::quantity(value, "J")).small().strong());
            });
        });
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
        ui.label("Click an object to see its details. Double-click one to anchor the camera to it.");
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
        if ui.add(egui::DragValue::new(&mut mass).speed(speed).range(1e-30..=1e40).suffix(" kg")).changed() {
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
            ui.horizontal(|ui| {
                ui.label(name);
                let unit = format!(" {unit}");
                let a = ui.add(
                    egui::DragValue::new(&mut v.x)
                        .speed(step)
                        .suffix(unit.clone())
                        .max_decimals(3)
                        .custom_formatter(crate::format::field),
                );
                let b = ui.add(
                    egui::DragValue::new(&mut v.y)
                        .speed(step)
                        .suffix(unit)
                        .max_decimals(3)
                        .custom_formatter(crate::format::field),
                );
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
            app.session.edit(|w| w.set_velocity(id, anchor.unwrap(), speed));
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
    make::joins(app, ui, id);
    ui.separator();
    ui.horizontal(|ui| {
        if ui.button("View from here").clicked() {
            app.look_from(id.into());
        }
        if ui.button("Remove").clicked() {
            app.selected = vec![id];
            app.delete_selected();
        }
    });
}
