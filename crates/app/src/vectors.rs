//! Vectors a person defines by formula. They are made in the notebook, kept by
//! the app from one visit to the next, and then chosen for each object and each
//! graph. See docs/app/measuring.md.

use crate::app::{Fishsticks, Panel};
use crate::icons::{self, Icon};
use crate::plots::Choice;
use crate::sight::Eye;
use crate::{format, theme};
use eframe::egui::{self, Color32, RichText, Ui};
use fs_core::{Anchor, Id, V3};
use fs_render::Colour;
use fs_scene::command::{Dim, Quantity, View, read_script};
use fs_scene::{Scene, Vector, Vectors, trembles};
use std::sync::{Arc, OnceLock};

/// None of these is the colour of a built-in arrow.
const COLOURS: [u32; 6] = [0xB03A78, 0x2B6CC4, 0x8A7410, 0x0E8A9A, 0x7A4B2A, 0x55606E];

/// Behind what can be typed in or tapped, where nothing else shows that.
const FIELD: Color32 = Color32::from_rgb(0xEE, 0xF1, 0xEC);

/// What to begin with, one tap away.
const EXAMPLES: [&str; 5] = ["v.x", "v.y", "p = m*v", "F = m*a", "r"];

const STORED: &str = "vectors";

pub fn colour(index: usize) -> Colour {
    Colour::rgb(COLOURS[index % COLOURS.len()])
}

/// The list that an earlier visit left.
pub fn stored(storage: Option<&dyn eframe::Storage>) -> Vectors {
    Vectors::stored(&storage.and_then(|s| s.get_string(STORED)).unwrap_or_default())
}

pub fn store(shelf: &Vectors, storage: &mut dyn eframe::Storage) {
    storage.set_string(STORED, shelf.store());
}

/// What is typed for a vector, and what is wrong with it.
#[derive(Default)]
pub struct Draft {
    text: String,
    wrong: Option<String>,
    /// The one that is being changed.
    old: Option<usize>,
}

/// One arrow that is there now.
pub struct Seen {
    pub from: V3,
    pub value: V3,
    pub dim: Dim,
    pub colour: Colour,
    pub label: String,
}

/// Every vector that was chosen for an object, as the camera's observer measures.
pub fn seen(eye: &Eye, vectors: &Vectors) -> Vec<Seen> {
    let session = eye.session;
    let (world, by) = (session.world(), &eye.camera.observer);
    let mut out = vec![];
    for (i, v) in vectors.iter().enumerate() {
        let on = session.scene().arrows.iter().filter(|a| a.0 == v.key()).map(|a| a.1);
        let mut on = on.filter(|&id| world.is_body(id)).peekable();
        if on.peek().is_none() {
            continue;
        }
        let Ok(arrow) = vectors.arrow(i) else { continue };
        for id in on.take(if arrow.is_shared() { 1 } else { usize::MAX }) {
            let view = View { world, system: session.books().system(), observer: by, selected: Some(id) };
            let Ok(drawn) = arrow.draw(&view) else { continue };
            let Some(value) = drawn.value.as_vector().filter(|v| v.is_finite()) else { continue };
            if trembles(value, drawn.value.dim, world.mass(id), eye.camera.scale, session.speed) {
                continue;
            }
            let from = match &drawn.from {
                Anchor::At(id) => eye.place(*id),
                group => world.position(group.clone()).by(by.clone()).value,
            };
            let (dim, colour, label) = (drawn.value.dim, colour(v.colour), v.label(world));
            out.push(Seen { from, value, dim, colour, label });
        }
    }
    out
}

pub fn is_place(dim: Dim) -> bool {
    dim == Quantity::Position.dim()
}

/// As the rest of the app writes units.
fn unit(dim: Dim) -> String {
    if dim.is_none() {
        return String::new();
    }
    dim.to_string().replace(' ', "·").replace("^2", "²").replace("^3", "³")
}

/// Something that moves, to try a definition on when no scene is needed.
fn trial() -> &'static Scene {
    static TRIAL: OnceLock<Scene> = OnceLock::new();
    TRIAL.get_or_init(|| {
        let text = "scene \"Trial\"\ncreate ball Ball at (1, 2) m -v (3, 4) m/s -m 2 kg -r 0.1 m";
        read_script(text).expect("a scene of one ball")
    })
}

impl Fishsticks {
    /// The vectors of the app and those of the scene, for the open scene.
    pub fn vectors(&self) -> Vectors {
        self.session.scene().vectors.with(&self.shelf, self.session.world())
    }

    fn view(&self) -> View<'_> {
        View {
            world: self.session.world(),
            system: self.session.books().system(),
            observer: &self.camera.observer,
            selected: self.selected.first().copied(),
        }
    }

    /// Put a vector in the list that the app keeps.
    pub fn define(&mut self, text: &str, old: Option<usize>) -> Result<(), String> {
        let mut shelf = self.shelf.clone();
        let trial = trial();
        let view = if Vectors::text_names_objects(text) && self.lab.is_none() {
            self.view()
        } else {
            View { world: &trial.world, system: &trial.system, observer: &trial.view, selected: None }
        };
        shelf.define(text, old, &view).map_err(|e| e.message)?;
        let changed = old.unwrap_or(shelf.iter().count() - 1);
        let new = shelf.iter().nth(changed).map(|v| v.key().to_owned()).unwrap_or_default();
        if let Some(was) = old.and_then(|i| self.shelf.iter().nth(i)).map(|v| v.key().to_owned())
            && was != new
        {
            // It stays where it was shown, under its new name.
            self.session.restyle(|s| {
                s.arrows.iter_mut().filter(|a| a.0 == was).for_each(|a| a.0.clone_from(&new));
            });
        }
        self.shelf = shelf;
        Ok(())
    }

    /// Show a vector on the selected objects, or stop showing it.
    fn show_on_selected(&mut self, key: &str, shared: bool, on: bool) {
        let ids = self.selected.clone();
        self.session.keep_for_undo();
        self.session.restyle(|s| {
            // One that is the same on every object is there once.
            s.arrows.retain(|a| a.0 != key || !(shared || ids.contains(&a.1)));
            if on {
                s.arrows.extend(ids.iter().map(|&id| (key.to_owned(), id)));
            }
        });
    }

    /// Open the notebook where vectors are made.
    pub fn open_vectors(&mut self) {
        if self.panel != Some(Panel::Notebook) {
            self.notebook.back = self.panel;
        }
        (self.panel, self.notebook.vectors) = (Some(Panel::Notebook), true);
    }
}

/// What a graph can follow of a person's own vectors, for one object.
pub fn choices(app: &Fishsticks, id: Id) -> Vec<Choice> {
    let (vectors, view) = (app.vectors(), app.view());
    let mut out = vec![];
    for (i, v) in vectors.iter().enumerate() {
        let Ok(arrow) = vectors.arrow(i) else { continue };
        let now = View { selected: Some(id), ..view };
        if !arrow.suits(id, &now) {
            continue;
        }
        let Ok(drawn) = arrow.draw(&now) else { continue };
        let (label, part) = (v.label(view.world), arrow.part(&now));
        let arrow = Arc::new(arrow);
        let mut offer = |name: String, read: fn(V3) -> f64| {
            let (arrow, system, by) = (arrow.clone(), view.system.clone(), view.observer.clone());
            let measure = move |world: &fs_bodies::World| {
                if !world.is_body(id) {
                    return None;
                }
                let view = View { world, system: &system, observer: &by, selected: Some(id) };
                arrow.draw(&view).ok()?.value.as_vector().map(read).filter(|x| x.is_finite())
            };
            out.push(Choice { name, unit: unit(drawn.value.dim), measure: Arc::new(measure) });
        };
        match part {
            Some(0) => offer(label, |v| v.x),
            Some(1) => offer(label, |v| v.y),
            Some(_) => offer(label, |v| v.z),
            None => {
                offer(format!("{label} (size)"), |v| v.length());
                offer(format!("{label} (along x)"), |v| v.x);
                offer(format!("{label} (along y)"), |v| v.y);
            }
        }
    }
    out
}

/// How large it is, for the list.
fn size(v: V3, dim: Dim) -> String {
    let out = match v.z {
        z if v.x != 0.0 || v.y != 0.0 || z == 0.0 => "",
        z if z > 0.0 => ", out of the page",
        _ => ", into the page",
    };
    if !v.is_finite() {
        return "no direction".into();
    }
    format::quantity(v.length(), &unit(dim)).trim_end().to_owned() + out
}

/// A tick for every vector that suits what is selected.
pub fn ticks(app: &mut Fishsticks, ui: &mut Ui) {
    let vectors = app.vectors();
    let ids = app.selected.clone();
    let mut any = false;
    for (i, v) in vectors.iter().enumerate() {
        let Ok(arrow) = vectors.arrow(i) else { continue };
        let view = app.view();
        if ids.is_empty() || !ids.iter().all(|&id| arrow.suits(id, &view)) {
            continue;
        }
        any = true;
        let shared = arrow.is_shared();
        let there =
            |id: Id| app.session.scene().arrows.iter().any(|a| a.0 == v.key() && (shared || a.1 == id));
        let mut on = ids.iter().all(|&id| there(id));
        let now = if let &[id] = ids.as_slice() {
            arrow.draw(&View { selected: Some(id), ..view }).ok()
        } else {
            None
        };
        let now = now.map(|d| size(d.value.as_vector().unwrap_or_default(), d.value.dim));
        let name = RichText::new(v.definition(view.world)).color(theme::ink(colour(v.colour)));
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(now) = now {
                    ui.label(RichText::new(now).small().color(theme::SOFT_INK));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    // Cut short if there is no room, rather than pushing the rest out.
                    let tick = egui::Checkbox::new(&mut on, (name, ()));
                    let tick = ui.scope(|ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        ui.add(tick)
                    });
                    if tick.inner.changed() {
                        app.show_on_selected(v.key(), shared, on);
                    }
                });
            });
        });
    }
    // Not on the page where they are made.
    if app.panel == Some(Panel::Notebook) && app.notebook.vectors {
        return;
    }
    let what = if any { "Make another vector" } else { "Make a vector, such as p = m*v" };
    if ui.add(egui::Button::new(what).fill(FIELD)).clicked() {
        app.open_vectors();
        ui.close();
    }
}

/// The page of the notebook where vectors are made.
pub fn page(app: &mut Fishsticks, ui: &mut Ui) {
    let small = |text: &str| RichText::new(text).small().color(theme::SOFT_INK);
    let wrapped = |ui: &mut Ui, text: RichText| ui.add(egui::Label::new(text).wrap());
    wrapped(
        ui,
        small("Make a vector once, and use it on any object and in any graph. The app remembers it."),
    );
    field(app, ui);
    examples(app, ui);
    ui.add_space(4.0);

    let mut doomed = None;
    let rows: Vec<_> = app.shelf.iter().map(|v| (v.typed(), colour(v.colour))).collect();
    for (i, (text, colour)) in rows.into_iter().enumerate() {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::button(ui, Icon::Bin, "Remove").clicked() {
                    doomed = Some(i);
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let shown = RichText::new(&text).color(theme::ink(colour)).strong();
                    let row = egui::Button::new(shown).frame(false).truncate();
                    if ui.add(row).on_hover_text("Click to change it").clicked() {
                        app.draft = Draft { text, wrong: None, old: Some(i) };
                    }
                });
            });
        });
    }
    if let Some(i) = doomed {
        app.remove_vector(i);
    }

    // Such as those in a scene that someone else made.
    let world = app.session.world();
    let theirs = |v: &&Vector| app.shelf.at(v.key()).is_none();
    let theirs = app.session.scene().vectors.iter().filter(theirs);
    let theirs: Vec<_> = theirs.map(|v| (v.definition(world), colour(v.colour))).collect();
    if app.lab.is_none() && !theirs.is_empty() {
        ui.separator();
        wrapped(ui, small("Only in this scene"));
        for (text, colour) in theirs {
            let mut keep = false;
            crate::panels::row(
                ui,
                |ui| keep = ui.add(egui::Button::new("Keep").fill(theme::PICKED)).clicked(),
                RichText::new(&text).color(theme::ink(colour)),
            );
            if keep {
                app.draft = Draft { wrong: app.define(&text, None).err(), ..Draft::default() };
            }
        }
    }

    if app.shelf.is_empty() && app.vectors().is_empty() {
        return;
    }
    ui.separator();
    if app.lab.is_some() {
        wrapped(ui, small("Vectors can be shown in scenes made of objects. This scene has none."));
    } else if app.selected.is_empty() {
        wrapped(ui, small("Select an object in the scene to show vectors on it."));
    } else {
        let name = match app.selected.as_slice() {
            &[id] => app.session.world().name(id).to_owned(),
            all => format!("{} objects", all.len()),
        };
        ui.add(egui::Label::new(RichText::new(format!("Show on {name}")).strong()).wrap());
        ticks(app, ui);
    }
}

impl Fishsticks {
    fn remove_vector(&mut self, i: usize) {
        let mut shelf = self.shelf.clone();
        let Some(key) = shelf.iter().nth(i).map(|v| v.key().to_owned()) else { return };
        let trial = trial();
        let view = View { world: &trial.world, system: &trial.system, observer: &trial.view, selected: None };
        match shelf.remove(i, &view) {
            Ok(()) => {
                (self.shelf, self.draft) = (shelf, Draft::default());
                if self.session.scene().vectors.at(&key).is_none() {
                    self.session.restyle(|s| s.arrows.retain(|a| a.0 != key));
                }
            }
            Err(e) => self.draft.wrong = Some(e.message),
        }
    }
}

/// Where a vector is typed.
fn field(app: &mut Fishsticks, ui: &mut Ui) {
    let mut ask = false;
    ui.horizontal(|ui| {
        let changing = app.draft.old.is_some();
        let field = egui::TextEdit::singleline(&mut app.draft.text)
            .hint_text("p = m*v")
            .background_color(FIELD)
            .margin(egui::Margin::symmetric(8, 6))
            .desired_width(ui.available_width() - 72.0);
        let field = ui.add(field);
        if field.changed() {
            app.draft.wrong = None;
        }
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let add = egui::Button::new(if changing { "Save" } else { "Add" }).fill(theme::PICKED);
        ask = ui.add(add).clicked() || entered;
    });
    if ask && app.draft.text.trim().is_empty() {
        app.draft = Draft::default();
    } else if ask {
        let (text, old) = (app.draft.text.clone(), app.draft.old);
        match app.define(&text, old) {
            Ok(()) => app.draft = Draft::default(),
            Err(wrong) => app.draft.wrong = Some(wrong),
        }
    }
    if let Some(wrong) = &app.draft.wrong {
        ui.add(egui::Label::new(RichText::new(wrong).small().color(theme::RED)).wrap());
    }
}

fn examples(app: &mut Fishsticks, ui: &mut Ui) {
    let there: Vec<String> = app.shelf.iter().map(Vector::typed).collect();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = [4.0, 4.0].into();
        for example in EXAMPLES.into_iter().filter(|e| there.iter().all(|t| t != e)) {
            if ui.add(egui::Button::new(example).fill(FIELD)).on_hover_text("Add this one").clicked() {
                app.draft = Draft { wrong: app.define(example, None).err(), ..Draft::default() };
            }
        }
    });
    let letters = "r position, v velocity, a acceleration, p momentum, F net force, m mass, q charge. You can \
                   also write 2*v, (3, 4) m/s, v(Ball), v @ Ground, r(Ball, Truck), or the names of your own \
                   vectors.";
    ui.add(egui::Label::new(RichText::new(letters).small().color(theme::SOFT_INK)).wrap());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> Fishsticks {
        let mut app = Fishsticks::start(Some("truck"));
        app.selected = vec![app.session.world().find("Ball").expect("a ball")];
        app
    }

    #[test]
    fn every_example_can_be_made() {
        let mut app = app();
        for text in EXAMPLES {
            app.define(text, None).unwrap_or_else(|e| panic!("{text}: {e}"));
        }
        assert_eq!(app.shelf.iter().count(), EXAMPLES.len());
    }

    #[test]
    fn a_vector_is_shown_only_where_it_was_chosen() {
        let mut app = app();
        app.define("p = m*v", None).unwrap();
        app.define("gap = r(Ball, Truck)", None).unwrap();
        let count = |app: &Fishsticks| {
            let eye = Eye { session: &app.session, camera: &app.camera };
            seen(&eye, &app.vectors()).len()
        };
        assert_eq!(count(&app), 0);
        app.show_on_selected("p", false, true);
        assert_eq!(count(&app), 1);
        // Still there under another name, and in no other scene.
        app.define("push = m*v", Some(0)).unwrap();
        assert_eq!(count(&app), 1);
        app.undo();
        assert_eq!(count(&app), 0);
        assert_eq!(app.shelf.iter().count(), 2);
        app.open((fs_scene::preset("drop").unwrap().build)());
        assert_eq!((count(&app), app.shelf.iter().count()), (0, 2));
        app.selected = vec![app.session.world().find("Ball").unwrap()];
        // There is no truck here to measure a gap from.
        let ball = app.selected[0];
        let names: Vec<_> = choices(&app, ball).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["push (size)", "push (along x)", "push (along y)"]);
    }

    #[test]
    fn a_saved_scene_brings_its_own_vectors() {
        let mut app = app();
        app.define("fast = 2*v", None).unwrap();
        app.show_on_selected("fast", false, true);
        let script = fs_scene::command::write_script(&app.scene_now()).unwrap();
        let mut other = Fishsticks::start(None);
        other.define("fast = 3*v", None).unwrap();
        other.open_script(&script);
        let there: Vec<_> = other.vectors().iter().map(Vector::typed).collect();
        assert_eq!(there, ["fast = 2*v"]);
        assert_eq!(other.session.scene().arrows.len(), 1);
        assert_eq!(other.shelf.iter().next().unwrap().typed(), "fast = 3*v");
    }

    #[test]
    fn a_command_adds_to_the_same_list() {
        let mut app = app();
        app.define("a1 = v.x", None).unwrap();
        app.command("vector b1 = 2*a1").unwrap();
        app.command("arrow Ball b1").unwrap();
        app.command("vector a1 = v.y").unwrap();
        let typed: Vec<_> = app.shelf.iter().map(Vector::typed).collect();
        assert_eq!(typed, ["a1 = v.y", "b1 = 2*a1"]);
        assert!(app.session.scene().vectors.is_empty());
        assert_eq!(app.session.scene().arrows.len(), 1);
    }

    #[test]
    fn a_graph_follows_a_vector() {
        let app = app();
        let ball = app.selected[0];
        let mut app = app;
        app.define("p = m*v", None).unwrap();
        app.define("v.x @ Ground", None).unwrap();
        let all = choices(&app, ball);
        let w = app.session.world();
        let p = w.momentum(ball).by(app.camera.observer.clone()).value;
        let read: Vec<_> = all.iter().map(|c| (c.name.as_str(), (c.measure)(w).unwrap())).collect();
        let ground = w.find("Ground").unwrap();
        let along = w.velocity(ball).by(ground).value.x;
        let same = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} {b}");
        same(read[0].1, p.length());
        same(read[2].1, p.y);
        assert_eq!((read.len(), read[3].0), (4, "v.x @ Ground"));
        same(read[3].1, along);
        assert_eq!(all[0].unit, "kg·m/s");
    }

    /// Nothing here may be wider than the narrowest panel.
    #[test]
    fn nothing_is_cut_off() {
        let mut app = app();
        app.define("a_name_that_is_much_too_long_for_the_panel = 2*v + 3*v - 4*v + 5*v - 6*v", None).unwrap();
        app.define("q1 = ", None).unwrap_err();
        app.draft.wrong = Some("A long explanation of what is wrong with it. ".repeat(4));
        app.notebook.vectors = true;
        for panel in [Panel::Notebook, Panel::Object, Panel::Plots] {
            let past = crate::panels::tests::past(&mut app, panel);
            assert!(past < 0.5, "{panel:?}: {past}");
        }
    }
}
