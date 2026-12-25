//! Plots of a quantity over the run. See docs/app/measuring.md.

use crate::app::Fishsticks;
use crate::lab::Clock;
use crate::panels::observer_name;
use crate::theme;
use eframe::egui::{self, Color32, RichText, Ui};
use egui_plot::{Line, PlotPoints, VLine};
use fs_core::{Id, Observer};
use fs_session::{Measure, Plot};
use std::sync::Arc;

const COLOURS: [Color32; 4] = [
    Color32::from_rgb(0x1F, 0x7A, 0x5C),
    Color32::from_rgb(0xC2, 0x57, 0x1A),
    Color32::from_rgb(0x7A, 0x4F, 0xB5),
    Color32::from_rgb(0x3C, 0x7D, 0xD9),
];

const CHOICES: [(&str, &str); 8] = [
    ("x", "m"),
    ("y", "m"),
    ("Speed", "m/s"),
    ("Velocity along x", "m/s"),
    ("Velocity along y", "m/s"),
    ("Kinetic energy", "J"),
    ("Internal energy", "J"),
    ("Angular momentum", "kg·m²/s"),
];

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

pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    if app.lab.is_some() {
        return readings(app, ui);
    }
    ui.heading("Plots");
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
                for (kind, (what, unit)) in CHOICES.into_iter().enumerate() {
                    if ui.button(what).clicked() {
                        let title = if kind == 6 {
                            format!("{what} of {name}")
                        } else {
                            format!("{what} of {name}, relative to {who}")
                        };
                        app.session.add_plot(Plot::new(&title, unit, measure(kind, id, by.clone())));
                        ui.close();
                    }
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
    let h = app.session.world().step_size();
    let now = app.session.step_number() as f64 * h;
    let mut doomed = None;
    let mut jump = None;
    for (i, p) in app.session.plots().iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&p.name).small().strong());
            if ui.small_button("Remove").clicked() {
                doomed = Some(i);
            }
        });
        let points: PlotPoints = p.points().iter().map(|&(s, v)| [s as f64 * h, v]).collect();
        let shown = egui_plot::Plot::new(("plot", i))
            .height(150.0)
            .y_axis_label(p.unit.clone())
            .x_axis_label("s")
            .allow_scroll(false)
            .allow_drag(false)
            .show(ui, |plot| {
                plot.line(Line::new(p.name.clone(), points).color(COLOURS[i % COLOURS.len()]).width(2.0));
                plot.vline(VLine::new("now", now).color(theme::SOFT_INK).width(1.0));
                plot.pointer_coordinate()
            });
        if shown.response.clicked()
            && let Some(at) = shown.inner
        {
            jump = Some((at.x / h).max(0.0) as u64);
        }
        ui.add_space(8.0);
    }
    if let Some(i) = doomed {
        app.session.remove_plot(i);
    }
    if let Some(step) = jump {
        app.session.playing = false;
        app.session.seek(step.min(app.session.head()));
    }
    if !app.session.plots().is_empty() {
        ui.label(RichText::new("Click a plot to go to that moment.").small().color(theme::SOFT_INK));
    }
}

/// The numbers a lab follows, over the run.
fn readings(app: &mut Fishsticks, ui: &mut Ui) {
    ui.heading("Plots");
    let Some(bench) = &mut app.lab else { return };
    let h = bench.step_size();
    let mut jump = None;
    for (i, l) in bench.lines().iter().enumerate() {
        // Such as a microphone that nobody has put down yet.
        if !l.points.is_empty() && l.points.iter().all(|p| p.1.is_nan()) {
            continue;
        }
        ui.label(RichText::new(l.name).small().strong());
        let points: PlotPoints = l.points.iter().map(|&(s, v)| [s as f64 * h, v]).collect();
        let shown = egui_plot::Plot::new(("reading", i))
            .height(150.0)
            .y_axis_label(l.unit)
            .x_axis_label("s")
            .allow_scroll(false)
            .allow_drag(false)
            .show(ui, |plot| {
                plot.line(Line::new(l.name, points).color(COLOURS[i % COLOURS.len()]).width(2.0));
                plot.vline(VLine::new("now", bench.time()).color(theme::SOFT_INK).width(1.0));
                plot.pointer_coordinate()
            });
        if shown.response.clicked()
            && let Some(at) = shown.inner
        {
            jump = Some((at.x / h).max(0.0) as u64);
        }
        ui.add_space(8.0);
    }
    if let Some(step) = jump {
        bench.play(false);
        bench.seek(step.min(bench.head()));
    }
}
