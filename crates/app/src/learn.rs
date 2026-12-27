//! Lessons: predict, run, compare. See docs/app/lessons.md.

use crate::app::Fishsticks;
use crate::panels::ACCURACY;
use crate::{format, theme};
use eframe::egui::{self, Color32, RichText, Stroke, Ui, Vec2};
use fs_core::{Id, Observer, System, Topic};
use fs_laws::State;
use fs_session::{Lesson, lessons, note};

pub struct Running {
    lesson: Lesson,
    step: usize,
    chosen: Option<usize>,
}

pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    if app.lesson.is_some() { play(app, ui) } else { list(app, ui) }
}

fn list(app: &mut Fishsticks, ui: &mut Ui) {
    ui.heading("Learn");
    ui.label(RichText::new("Predict what will happen, run it, and compare.").color(theme::SOFT_INK));
    ui.add_space(6.0);
    let here = app.topic();
    let mut picked = None;
    let mut all = lessons();
    for topic in Topic::ALL {
        let (these, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|l| l.topic == topic);
        all = rest;
        crate::panels::topic_section(ui, "lessons", topic, here == Some(topic), None, |ui| {
            for l in these {
                let button = egui::Button::new(&l.title)
                    .fill(theme::PICKED.gamma_multiply(0.6))
                    .min_size(Vec2::new(ui.available_width(), 30.0));
                if ui.add(button).clicked() {
                    picked = Some(l);
                }
            }
        });
    }
    if let Some(l) = picked {
        start(app, l);
    }
}

fn start(app: &mut Fishsticks, lesson: Lesson) {
    if let Some(p) = fs_scene::preset(&lesson.scene) {
        app.open((p.build)());
    } else if let Some(l) = crate::lab::find(&lesson.scene) {
        app.open_lab(l);
        app.clock().play(false);
    }
    app.lesson = Some(Running { lesson, step: 0, chosen: None });
    enter(app);
}

/// Look from where the step asks, at the system it asks about.
fn enter(app: &mut Fishsticks) {
    let Some(run) = &app.lesson else { return };
    let step = run.lesson.steps[run.step].clone();
    if let Some(bench) = &mut app.lab {
        bench.lab_mut().stage(&step);
        if step.ask.is_none() {
            run_on(app);
        }
        return;
    }
    let world = app.session.world();
    let ids: Vec<Id> = step.system.iter().filter_map(|n| world.find(n)).collect();
    let view = step.view.as_ref().and_then(|n| world.find(n));
    let look = app.session.scene().looks.iter().find(|l| Some(&l.name) == step.look.as_ref()).cloned();
    if let Some(look) = look {
        app.show_look(&look);
    }
    if let Some(id) = view {
        app.look_from(if step.turning { Observer::turning_with(id) } else { Observer::at(id) });
    }
    if !ids.is_empty() {
        app.set_system(System::new(ids));
    }
    if !step.show.is_empty() {
        let on = |name: &str| step.show.iter().any(|s| s == name);
        let s = &mut app.shown;
        (s.velocity, s.momentum, s.acceleration, s.forces) =
            (on("velocity"), on("momentum"), on("acceleration"), on("forces"));
    }
    if step.ask.is_none() {
        run_on(app);
    }
}

/// Play to the moment the step is about.
fn run_on(app: &mut Fishsticks) {
    if let Some(to) = target(app)
        && app.clock().step_number() < to
    {
        app.clock().play_until(to);
    }
}

fn target(app: &mut Fishsticks) -> Option<u64> {
    let run = app.lesson.as_ref()?;
    let until = run.lesson.steps[run.step].until?;
    Some((until / app.clock().step_size()).round() as u64)
}

fn play(app: &mut Fishsticks, ui: &mut Ui) {
    let Some(run) = &app.lesson else { return };
    let (lesson, at, chosen) = (&run.lesson, run.step, run.chosen);
    let step = lesson.steps[at].clone();
    let last = at + 1 == lesson.steps.len();
    ui.heading(&lesson.title);
    let where_ = format!("{}. Step {} of {}", lesson.topic.name(), at + 1, lesson.steps.len());
    ui.label(RichText::new(where_).small().color(theme::SOFT_INK));
    ui.add_space(10.0);

    let mut pick = None;
    if let Some(say) = &step.say {
        ui.label(RichText::new(say).size(15.0));
    }
    if let Some(ask) = &step.ask {
        ui.label(RichText::new(ask).size(15.0).strong());
        ui.add_space(6.0);
        for (i, option) in step.options.iter().enumerate() {
            let fill = match chosen {
                Some(_) if i == step.answer => Color32::from_rgb(0xCB, 0xE8, 0xD6),
                Some(c) if i == c => Color32::from_rgb(0xF6, 0xD9, 0xD6),
                _ => Color32::from_rgb(0xF1, 0xF4, 0xEF),
            };
            let button = egui::Button::new(option)
                .wrap()
                .fill(fill)
                .stroke(Stroke::new(1.0, Color32::from_rgb(0xD3, 0xDB, 0xD3)))
                .min_size(Vec2::new(ui.available_width(), 34.0));
            if ui.add(button).clicked() && chosen.is_none() {
                pick = Some(i);
            }
        }
    }
    let there = target(app).is_none_or(|to| app.clock().step_number() >= to);
    if chosen.is_some() && !there {
        ui.add_space(8.0);
        ui.label("Watch what happens.");
        if !app.clock().playing() && ui.button("Continue").clicked() {
            run_on(app);
        }
    }
    if let (Some(c), true, Some(because)) = (chosen, there, &step.because) {
        ui.add_space(8.0);
        let verdict = if c == step.answer { "That is right." } else { "Not quite." };
        ui.label(RichText::new(verdict).strong());
        ui.label(because);
    }
    if (step.ask.is_none() || chosen.is_some())
        && there
        && let Some(id) = &step.law
        && let Some(v) = app.laws(ACCURACY).into_iter().find(|v| v.law.id == id)
    {
        ui.add_space(8.0);
        let found = match v.state() {
            State::Holds => format!("{}: holds.", v.law.name),
            State::FailsAsPredicted => format!(
                "{}: does not apply. The change is {}, as predicted.",
                v.law.name,
                format::quantity(v.failure(), v.unit)
            ),
            State::Broken => format!("{}: broken. This is a bug in Fishsticks.", v.law.name),
        };
        egui::Frame::new().fill(Color32::from_rgb(0xF1, 0xF4, 0xEF)).corner_radius(8).inner_margin(10).show(
            ui,
            |ui| {
                ui.label(RichText::new("What the engine measures").small().color(theme::SOFT_INK));
                ui.label(found);
            },
        );
    }

    // The formula would give the answer away before.
    if (step.ask.is_none() || chosen.is_some())
        && there
        && let Some(n) = step.note.as_ref().or(step.law.as_ref()).and_then(|n| note(n))
    {
        ui.add_space(8.0);
        crate::notebook::short(app, ui, n);
    }

    ui.add_space(14.0);
    let ready = there && (step.ask.is_none() || chosen.is_some());
    let mut go = None;
    ui.horizontal(|ui| {
        if at > 0 && ui.button("Back").clicked() {
            go = Some(at - 1);
        }
        let next =
            egui::Button::new(RichText::new(if last { "Finish" } else { "Next" }).color(Color32::WHITE))
                .fill(theme::GREEN);
        if ui.add_enabled(ready, next).clicked() {
            go = Some(at + 1);
        }
        if ui.button("Leave lesson").clicked() {
            go = Some(usize::MAX);
        }
    });
    if let Some(i) = pick {
        app.lesson.as_mut().unwrap().chosen = Some(i);
        run_on(app);
    }
    if let Some(to) = go {
        let run = app.lesson.as_mut().unwrap();
        if to >= run.lesson.steps.len() {
            app.lesson = None;
        } else {
            (run.step, run.chosen) = (to, None);
            enter(app);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Panel;
    use crate::panels::tests::past;

    #[test]
    fn no_step_of_a_lesson_is_cut_off() {
        let mut app = Fishsticks::start(None);
        for lesson in lessons() {
            let (title, steps) = (lesson.title.clone(), lesson.steps.len());
            start(&mut app, lesson);
            for step in 0..steps {
                app.lesson.as_mut().unwrap().step = step;
                enter(&mut app);
                assert!(past(&mut app, Panel::Learn) < 0.5, "{title}, step {step}");
                app.lesson.as_mut().unwrap().chosen = Some(0);
                if let Some(to) = target(&mut app) {
                    app.clock().seek(to);
                }
                assert!(past(&mut app, Panel::Learn) < 0.5, "{title}, step {step}, answered");
                app.lesson.as_mut().unwrap().chosen = None;
            }
        }
    }
}
