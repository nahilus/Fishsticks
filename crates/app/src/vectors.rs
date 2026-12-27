//! Vectors a person defines by formula: the list under the arrows button, and
//! what of them can be seen now. See docs/app/measuring.md.

use crate::app::Fishsticks;
use crate::icons::{self, Icon};
use crate::sight::Eye;
use crate::{format, theme};
use eframe::egui::{self, Color32, RichText, Ui};
use fs_core::{Anchor, Id, V3};
use fs_render::Colour;
use fs_scene::command::{Dim, Quantity, View};
use fs_scene::trembles;

/// None of these is the colour of a built-in arrow.
const COLOURS: [u32; 6] = [0xB03A78, 0x2B6CC4, 0x8A7410, 0x0E8A9A, 0x7A4B2A, 0x55606E];

/// Behind what can be typed in or tapped, since menus draw no frames.
const FIELD: Color32 = Color32::from_rgb(0xEE, 0xF1, 0xEC);

/// What to begin with, one tap away.
const EXAMPLES: [&str; 5] = ["v.x", "v.y", "p = m*v", "F = m*a", "r"];

pub fn colour(index: usize) -> Colour {
    Colour::rgb(COLOURS[index % COLOURS.len()])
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

/// Every vector for every object in `chosen`, as the camera's observer measures.
pub fn seen(eye: &Eye, chosen: &[Id]) -> Vec<Seen> {
    let session = eye.session;
    let (world, by) = (session.world(), &eye.camera.observer);
    let vectors = &session.scene().vectors;
    let mut out = vec![];
    for (i, v) in vectors.iter().enumerate().filter(|v| v.1.shown) {
        for selected in vectors.over(i, chosen) {
            let view = View { world, system: session.books().system(), observer: by, selected };
            let Ok(drawn) = vectors.draw(i, &view) else { continue };
            let Some(value) = drawn.value.as_vector().filter(|v| v.is_finite()) else { continue };
            let mass = selected.filter(|&id| world.is_body(id)).map_or(0.0, |id| world.mass(id));
            if trembles(value, drawn.value.dim, mass, eye.camera.scale, session.speed) {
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

impl Fishsticks {
    fn define(&mut self, text: &str, old: Option<usize>) -> Result<(), String> {
        let mut vectors = self.session.scene().vectors.clone();
        let on = old.and_then(|i| vectors.iter().nth(i)).and_then(|v| v.on);
        vectors.define(text, on, old, &self.view()).map_err(|e| e.message)?;
        self.session.keep_for_undo();
        self.session.restyle(|s| s.vectors = vectors);
        Ok(())
    }

    fn view(&self) -> View<'_> {
        View {
            world: self.session.world(),
            system: self.session.books().system(),
            observer: &self.camera.observer,
            selected: self.selected.first().copied(),
        }
    }

    /// How large vector `i` is now, or why it cannot be drawn. Nothing if it
    /// differs between objects and none is selected.
    fn reading(&self, i: usize) -> Option<Result<String, String>> {
        let vectors = &self.session.scene().vectors;
        let bodies: Vec<Id> = self.session.world().body_ids().collect();
        let over = vectors.over(i, if self.selected.is_empty() { &bodies } else { &self.selected });
        let draw = |selected| vectors.draw(i, &View { selected, ..self.view() });
        if over.len() != 1 {
            let mut all = over.into_iter().map(draw);
            let first = all.next()?.err()?;
            return all.all(|d| d.is_err()).then_some(Err(first.message));
        }
        Some(match draw(over[0]) {
            Ok(d) => {
                let v = d.value.as_vector().unwrap_or_default();
                let out = if v.x == 0.0 && v.y == 0.0 && v.z != 0.0 {
                    if v.z > 0.0 { ", out of the page" } else { ", into the page" }
                } else {
                    ""
                };
                if !v.is_finite() {
                    return Some(Ok("has no direction now".into()));
                }
                let unit = if d.value.dim.is_none() { String::new() } else { d.value.dim.to_string() };
                Ok(format::quantity(v.length(), &unit).trim_end().to_owned() + out)
            }
            Err(e) => Err(e.message),
        })
    }
}

/// The list of vectors, and the field that adds one.
pub fn menu(app: &mut Fishsticks, ui: &mut Ui) {
    ui.label(RichText::new("Your own vectors").small().color(theme::SOFT_INK));
    let world = app.session.world();
    let all = app.session.scene().vectors.iter().enumerate();
    let rows: Vec<_> = all
        .map(|(i, v)| {
            let on = v.on.map(|id| format!(" on {}", world.name(id))).unwrap_or_default();
            (i, v.definition(world), on, v.shown, colour(v.colour), app.reading(i))
        })
        .collect();
    let mut doomed = None;
    for (i, definition, on, mut shown, colour, reading) in rows {
        let small = |text: &str| RichText::new(text).small().color(theme::SOFT_INK);
        ui.horizontal(|ui| {
            // As high as the button at its end, so that all of it lines up.
            ui.set_min_height(32.0);
            if ui.checkbox(&mut shown, "").on_hover_text("Show it").changed() {
                app.session.restyle(|s| {
                    if let Some(v) = s.vectors.get_mut(i) {
                        v.shown = shown;
                    }
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icons::button(ui, Icon::Bin, "Remove").clicked() {
                    doomed = Some(i);
                }
                if let Some(Ok(size)) = &reading {
                    ui.label(small(size));
                }
                let text = RichText::new(format!("{definition}{on}")).color(theme::ink(colour)).strong();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let row = egui::Button::new(text).frame(false).truncate();
                    if ui.add(row).on_hover_text("Click to change it").clicked() {
                        app.draft = Draft { text: definition, wrong: None, old: Some(i) };
                    }
                });
            });
        });
        if let Some(Err(wrong)) = reading {
            ui.add(egui::Label::new(small(&wrong)).wrap());
        }
    }
    if let Some(i) = doomed {
        let mut vectors = app.session.scene().vectors.clone();
        match vectors.remove(i, &app.view()) {
            Ok(()) => {
                app.session.keep_for_undo();
                app.session.restyle(|s| s.vectors = vectors);
                app.draft = Draft::default();
            }
            Err(e) => app.draft.wrong = Some(e.message),
        }
    }

    let mut ask = false;
    ui.spacing_mut().button_padding = [9.0, 5.0].into();
    ui.horizontal(|ui| {
        let changing = app.draft.old.is_some();
        let field = egui::TextEdit::singleline(&mut app.draft.text)
            .hint_text("p = m*v")
            .background_color(FIELD)
            .margin(egui::Margin::symmetric(8, 6))
            .desired_width(ui.available_width() - 62.0);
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
        let wrong = RichText::new(wrong).small().color(theme::RED);
        ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
            ui.add(egui::Label::new(wrong).wrap());
        });
    }
    let world = app.session.world();
    let there: Vec<String> = app.session.scene().vectors.iter().map(|v| v.definition(world)).collect();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = [4.0, 4.0].into();
        for example in EXAMPLES.into_iter().filter(|e| there.iter().all(|t| t != e)) {
            if ui.add(egui::Button::new(example).fill(FIELD)).on_hover_text("Add this one").clicked() {
                app.draft = Draft::default();
                app.draft.wrong = app.define(example, None).err();
            }
        }
    });
    let world = app.session.world();
    let who = world.anchors().find(|&id| world.name(id) == "Ground").or(world.anchors().next());
    let who = who.map_or(String::new(), |id| format!(", v @ {}", world.name(id)));
    let letters = format!(
        "r position, v velocity, a acceleration, p momentum, F net force, m mass, q charge. You can also write \
         2*v, (3, 4) m/s{who}, or the names of your own vectors."
    );
    let letters = RichText::new(letters).small().color(theme::SOFT_INK);
    ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
        ui.add(egui::Label::new(letters).wrap());
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_core::System;

    #[test]
    fn every_example_can_be_drawn() {
        let scene = (fs_scene::preset("truck").expect("the first scene").build)();
        let system = System::default();
        let view = View { world: &scene.world, system: &system, observer: &scene.view, selected: None };
        let mut vectors = fs_scene::Vectors::default();
        for text in EXAMPLES {
            vectors.define(text, None, None, &view).unwrap_or_else(|e| panic!("{text}: {e}"));
        }
        assert_eq!(vectors.iter().count(), EXAMPLES.len());
    }
}
