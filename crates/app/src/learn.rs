//! Lessons: predict, run, compare. See docs/app/lessons.md.

use crate::app::Fishsticks;
use crate::panels::ACCURACY;
use crate::{format, formula, notebook, theme};
use eframe::egui::{self, Color32, RichText, Sense, Stroke, Ui, Vec2, vec2};
use fs_core::{Id, Observer, System, v3};
use fs_laws::State;
use fs_session::{Lesson, Step, course, lesson, lessons, note};
use std::collections::BTreeSet;

pub struct Running {
    lesson: &'static Lesson,
    /// After the last step comes what to remember.
    step: usize,
    chosen: Option<usize>,
    /// Whether the answer has been brought into view, which a small screen needs.
    told: bool,
}

impl Running {
    /// Which lesson, and which step of it.
    pub fn page(&self) -> (&'static str, usize) {
        (&self.lesson.id, self.step)
    }

    fn now(&self) -> Option<&'static Step> {
        self.lesson.steps.get(self.step)
    }
}

const STORED: &str = "learnt";

/// IDs of the lessons that were finished on an earlier visit.
pub fn stored(storage: Option<&dyn eframe::Storage>) -> BTreeSet<String> {
    let text = storage.and_then(|s| s.get_string(STORED)).unwrap_or_default();
    text.split_whitespace().map(str::to_owned).collect()
}

pub fn store(learnt: &BTreeSet<String>, storage: &mut dyn eframe::Storage) {
    let all: Vec<_> = learnt.iter().map(String::as_str).collect();
    storage.set_string(STORED, all.join(" "));
}

/// IDs of the core course, in order.
fn all() -> impl Iterator<Item = &'static String> {
    course().iter().flat_map(|u| &u.lessons)
}

pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    let Some(run) = &app.lesson else { return list(app, ui) };
    if run.now().is_some() { play(app, ui) } else { recap(app, ui) }
}

fn list(app: &mut Fishsticks, ui: &mut Ui) {
    let count = all().count();
    let done = all().filter(|id| app.learnt.contains(*id)).count();
    let next = all().find(|id| !app.learnt.contains(*id));
    ui.heading("Learn");
    let about = format!(
        "The most important ideas of physics in {count} short lessons. Guess what will happen, watch it, and find \
         out why."
    );
    ui.label(RichText::new(about).color(theme::SOFT_INK));
    let mut picked = None;
    ui.add_space(6.0);
    if done > 0 {
        let bar = egui::ProgressBar::new(done as f32 / count as f32).fill(theme::GREEN).desired_height(8.0);
        ui.add(bar);
        ui.label(RichText::new(format!("{done} of {count} done")).small().color(theme::SOFT_INK));
    }
    if let Some(l) = next.and_then(|id| lesson(id)) {
        let words =
            if done == 0 { "Start with the first lesson".into() } else { format!("Next: {}", l.title) };
        if green(ui, &words, true).clicked() {
            picked = Some(l);
        }
    }
    let open = app.scene_id();
    let extra: Vec<_> =
        lessons().iter().filter(|l| Some(l.scene.as_str()) == open && !all().any(|id| *id == l.id)).collect();
    if !extra.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new("Questions about the open scene").strong());
        for l in extra {
            if row(ui, "", l, app.learnt.contains(&l.id)) {
                picked = Some(l);
            }
        }
    }
    ui.add_space(8.0);
    let mut number = 0;
    for (i, unit) in course().iter().enumerate() {
        let first = number;
        number += unit.lessons.len();
        let learnt = unit.lessons.iter().filter(|id| app.learnt.contains(*id)).count();
        let mut title = format!("{}. {}", i + 1, unit.name);
        if learnt > 0 {
            title += &format!("  ({learnt} of {})", unit.lessons.len());
        }
        egui::CollapsingHeader::new(RichText::new(title).strong())
            .id_salt(("unit", i))
            .default_open(next.is_some_and(|id| unit.lessons.contains(id)))
            .show_unindented(ui, |ui| {
                ui.label(RichText::new(&unit.about).small().color(theme::SOFT_INK));
                for (k, id) in unit.lessons.iter().enumerate() {
                    let l = lesson(id).expect("the course names lessons that exist");
                    if row(ui, &(first + k + 1).to_string(), l, app.learnt.contains(id)) {
                        picked = Some(l);
                    }
                }
                ui.add_space(4.0);
            });
    }
    ui.add_space(6.0);
    let more = "Many more scenes to play with are under Scenes. Every formula is in the Notebook.";
    ui.label(RichText::new(more).small().color(theme::SOFT_INK));
    if let Some(l) = picked {
        start(app, l);
    }
}

/// A lesson in the list: its number, or a tick once it is done, its title and
/// what it is about. Says whether it was clicked.
fn row(ui: &mut Ui, number: &str, l: &Lesson, done: bool) -> bool {
    notebook::entry(ui, &l.title, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal_top(|ui| {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
            let (at, paint) = (rect.center(), ui.painter());
            if done {
                paint.circle_filled(at, 11.0, theme::GREEN);
                let tick = [vec2(-4.5, 0.5), vec2(-1.5, 3.5), vec2(5.0, -3.5)].map(|v| at + v);
                paint.line(tick.to_vec(), Stroke::new(2.0, Color32::WHITE));
            } else {
                paint.circle(at, 11.0, theme::PICKED, Stroke::new(1.0, theme::EDGE));
                let font = egui::FontId::proportional(11.5);
                paint.text(at, egui::Align2::CENTER_CENTER, number, font, theme::INK);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.add(egui::Label::new(RichText::new(&l.title).strong()).wrap());
                if !l.idea.is_empty() {
                    ui.add(egui::Label::new(RichText::new(&l.idea).small().color(theme::SOFT_INK)).wrap());
                }
            });
        });
    })
}

fn green(ui: &mut Ui, words: &str, ready: bool) -> egui::Response {
    let button = egui::Button::new(RichText::new(words).color(Color32::WHITE)).wrap().fill(theme::GREEN);
    ui.add_enabled(ready, button)
}

fn start(app: &mut Fishsticks, lesson: &'static Lesson) {
    app.open_scene(&lesson.scene);
    if app.lab.is_some() {
        app.clock().play(false);
    }
    app.lesson = Some(Running { lesson, step: 0, chosen: None, told: false });
    enter(app);
}

/// Look from where the step asks, at the system it asks about.
fn enter(app: &mut Fishsticks) {
    let Some(run) = &app.lesson else { return };
    let Some(step) = run.now() else {
        // Now it is time to try things. A lab is set up as it was at first, and
        // runs, so that it answers the hand.
        let first = &run.lesson.steps[0];
        if let Some(bench) = &mut app.lab {
            if first.view.is_some() || !first.show.is_empty() {
                bench.stage(first);
            }
            app.clock().play(true);
        }
        return;
    };
    if let Some(bench) = &mut app.lab {
        bench.stage(step);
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
    if let Some([x, y, high]) = step.see {
        app.frame(v3(x, y, 0.0), high);
    }
    if !ids.is_empty() {
        app.set_system(System::new(ids));
    }
    if !step.show.is_empty() {
        let on = |name: &str| step.show.iter().any(|s| s == name);
        let s = &mut app.shown;
        (s.velocity, s.momentum, s.acceleration, s.forces) =
            (on("velocity"), on("momentum"), on("acceleration"), on("forces"));
        s.fictitious &= s.acceleration;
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
    let until = app.lesson.as_ref()?.now()?.until?;
    Some((until / app.clock().step_size()).round() as u64)
}

fn play(app: &mut Fishsticks, ui: &mut Ui) {
    let Some(run) = &app.lesson else { return };
    let (at, chosen, told) = (run.step, run.chosen, run.told);
    let Some(step) = run.now() else { return };
    top(ui, run);

    let (mut pick, mut tell) = (None, false);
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
        let verdict = ui.label(RichText::new(verdict).strong());
        ui.label(because);
        if !told {
            verdict.scroll_to_me(Some(egui::Align::TOP));
            tell = true;
        }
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
                "{}: does not apply here. {} The change is {}, as predicted.",
                v.law.name,
                match &v.scope {
                    fs_laws::Scope::DoesNotApply { reason } => reason,
                    fs_laws::Scope::Applies => "",
                },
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
        notebook::short(app, ui, n);
    }

    ui.add_space(14.0);
    let ready = there && (step.ask.is_none() || chosen.is_some());
    let mut go = None;
    ui.horizontal(|ui| {
        if at > 0 && ui.button("Back").clicked() {
            go = Some(at - 1);
        }
        if green(ui, "Next", ready).clicked() {
            go = Some(at + 1);
        }
        if ui.button("Leave lesson").clicked() {
            go = Some(usize::MAX);
        }
    });
    if tell && let Some(run) = &mut app.lesson {
        run.told = true;
    }
    if let Some(i) = pick {
        choose(app, i);
    }
    if let Some(to) = go {
        turn_to(app, to);
    }
}

fn choose(app: &mut Fishsticks, option: usize) {
    let Some(run) = &mut app.lesson else { return };
    run.chosen = Some(option);
    if let (Some(step), Some(bench)) = (run.now(), &mut app.lab) {
        bench.answer(step);
    }
    run_on(app);
}

/// Go to a step, or to what to remember, or leave the lesson.
fn turn_to(app: &mut Fishsticks, to: usize) {
    let Some(run) = &mut app.lesson else { return };
    if to > run.lesson.steps.len() {
        app.lesson = None;
        return;
    }
    (run.step, run.chosen, run.told) = (to, None, false);
    if run.now().is_none() {
        app.learnt.insert(run.lesson.id.clone());
    }
    enter(app);
}

/// The title of the lesson, its place in the course, and how far it has come.
fn top(ui: &mut Ui, run: &Running) {
    let l = run.lesson;
    let place = match all().position(|id| *id == l.id) {
        Some(i) => format!("Lesson {} of {}", i + 1, all().count()),
        None => l.topic.name().to_owned(),
    };
    ui.label(RichText::new(place).small().color(theme::SOFT_INK));
    ui.heading(&l.title);
    if !l.idea.is_empty() {
        ui.label(RichText::new(&l.idea).color(theme::SOFT_INK));
    }
    let pages = l.steps.len() + 1;
    let (rect, bar) = ui.allocate_exact_size(vec2(ui.available_width(), 12.0), Sense::hover());
    bar.widget_info(|| {
        let words = format!("Step {} of {pages}", run.step + 1);
        egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, words)
    });
    let wide = (rect.width() + 4.0) / pages as f32;
    for i in 0..pages {
        let from = rect.left() + wide * i as f32;
        let y = rect.center().y;
        let piece = egui::Rect::from_x_y_ranges(from..=from + wide - 4.0, y - 2.5..=y + 2.5);
        ui.painter().rect_filled(piece, 2.5, if i <= run.step { theme::GREEN } else { theme::EDGE });
    }
    ui.add_space(8.0);
}

/// The end of a lesson: what to remember, with numbers and formulas, and
/// something to try.
fn recap(app: &mut Fishsticks, ui: &mut Ui) {
    let Some(run) = &app.lesson else { return };
    let l = run.lesson;
    top(ui, run);
    let title = |ui: &mut Ui, words: &str| {
        ui.add_space(6.0);
        ui.label(RichText::new(words).strong().color(theme::GREEN));
    };
    if !l.remember.is_empty() {
        title(ui, "Remember");
        for point in &l.remember {
            ui.horizontal_top(|ui| {
                ui.label("•");
                ui.add(egui::Label::new(RichText::new(point).size(15.0)).wrap());
            });
        }
    }
    if let Some(example) = &l.example {
        title(ui, "With numbers");
        ui.label(example);
    }
    if !l.formulas.is_empty() {
        title(ui, "Formulas");
        let mut open = None;
        for n in l.formulas.iter().filter_map(|n| note(n)) {
            if notebook::entry(ui, &n.name, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new(&n.name).small().color(theme::SOFT_INK));
                formula::show(ui, &n.formulas[0], 16.0);
            }) {
                open = Some(n);
            }
        }
        ui.label(RichText::new("Click one to read more about it.").small().color(theme::SOFT_INK));
        if let Some(n) = open {
            app.open_note(&n.name);
        }
    }
    if let Some(challenge) = &l.challenge {
        title(ui, "Now you");
        ui.label(challenge);
    }
    ui.add_space(14.0);
    let place = all().position(|id| *id == l.id);
    let next = place.and_then(|i| all().nth(i + 1)).and_then(|id| lesson(id));
    if place.is_some() && next.is_none() {
        ui.label(RichText::new("This was the last lesson of the course.").strong());
    }
    if let Some(next) = next
        && green(ui, &format!("Next lesson: {}", next.title), true).clicked()
    {
        return start(app, next);
    }
    ui.horizontal(|ui| {
        if ui.button("Back").clicked() {
            turn_to(app, l.steps.len() - 1);
        }
        if ui.button("All lessons").clicked() {
            app.lesson = None;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Panel;
    use crate::panels::tests::past;

    #[test]
    fn no_page_of_a_lesson_is_cut_off() {
        let mut app = Fishsticks::start(None);
        for lesson in lessons() {
            let title = &lesson.title;
            start(&mut app, lesson);
            for step in 0..lesson.steps.len() {
                turn_to(&mut app, step);
                assert!(past(&mut app, Panel::Learn) < 0.5, "{title}, step {step}");
                choose(&mut app, 0);
                if let Some(to) = target(&mut app) {
                    app.clock().seek(to);
                }
                assert!(past(&mut app, Panel::Learn) < 0.5, "{title}, step {step}, answered");
            }
            turn_to(&mut app, lesson.steps.len());
            assert!(past(&mut app, Panel::Learn) < 0.5, "{title}, what to remember");
        }
        // Now with every lesson ticked.
        app.lesson = None;
        assert!(past(&mut app, Panel::Learn) < 0.5, "the list");
    }
}
