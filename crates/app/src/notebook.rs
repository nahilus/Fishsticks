//! The notebook: every law and equation, sorted by topic. See docs/app/notebook.md.

use crate::app::{Fishsticks, Panel};
use crate::icons::{self, Icon};
use crate::lab::LABS;
use crate::panels::{ACCURACY, topic_section};
use crate::{formula, theme};
use eframe::egui::{self, RichText, Sense, Ui};
use fs_core::Topic;
use fs_scene::PRESETS;
use fs_session::{Note, note, notes};

#[derive(Default)]
pub struct Notebook {
    pub search: String,
    /// The note that is open, by name.
    open: Option<&'static str>,
    /// Scroll to the open note, now that it is asked for from elsewhere.
    go: bool,
    /// The page with the person's own vectors is open, instead of the laws.
    pub vectors: bool,
    /// Where the person came from.
    pub back: Option<Panel>,
}

impl Fishsticks {
    /// What the open scene is about. A scene of the person's own may not say.
    pub fn topic(&self) -> Option<Topic> {
        match &self.lab {
            Some(b) => LABS.iter().find(|l| l.title == b.title).map(|l| l.topic),
            None => self.session.scene().topic,
        }
    }

    /// Notes that go with the open scene. The one that the lab asks for comes
    /// first, or else the main one, then
    /// those of the scene's own topic.
    fn scene_notes(&self) -> Vec<&'static Note> {
        let Some(id) = self.scene_id() else {
            let mut found: Vec<&Note> = vec![];
            for n in self.laws(ACCURACY).iter().filter_map(|v| note(v.law.id)) {
                if found.iter().all(|m| m.name != n.name) {
                    found.push(n);
                }
            }
            return found;
        };
        let mut found: Vec<_> = notes().iter().filter(|n| n.scenes.iter().any(|s| s == id)).collect();
        let topic = self.topic();
        let asked = self.lab.as_ref().and_then(|b| b.lab().note());
        found.sort_by_key(|n| {
            (
                asked != Some(n.name.as_str()),
                n.main_in.iter().all(|s| s != id),
                Some(n.topic) != topic,
                n.scenes.len(),
            )
        });
        found
    }

    /// Open the notebook at the note with this name, or at the one on this law.
    pub fn open_note(&mut self, name_or_law: &str) {
        let Some(n) = note(name_or_law) else { return };
        if self.panel != Some(Panel::Notebook) {
            self.notebook.back = self.panel;
        }
        self.panel = Some(Panel::Notebook);
        self.notebook.search.clear();
        self.notebook.vectors = false;
        (self.notebook.open, self.notebook.go) = (Some(n.name.as_str()), true);
    }
}

/// Something to click that holds more than a button can. Says whether it was.
pub fn entry(ui: &mut Ui, name: &str, inside: impl FnOnce(&mut Ui)) -> bool {
    let builder = egui::UiBuilder::new().id_salt(name).sense(Sense::click());
    let response = ui
        .scope_builder(builder, |ui| {
            let over = ui.response().hovered();
            let fill = if over { theme::PICKED.gamma_multiply(0.6) } else { egui::Color32::TRANSPARENT };
            egui::Frame::new().fill(fill).corner_radius(8).inner_margin(6).show(ui, |ui| {
                ui.style_mut().interaction.selectable_labels = false;
                inside(ui);
            });
        })
        .response;
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn title(ui: &mut Ui, n: &Note) {
    ui.add(egui::Label::new(RichText::new(&n.name).strong()).wrap());
}

/// The formulas of a scene, for the card at its corner: the main one, or a few
/// while the card is open.
pub fn card(app: &mut Fishsticks, ui: &mut Ui) {
    let most = if app.about { 3 } else { 1 };
    let found = app.scene_notes();
    let mut open = None;
    for n in found.iter().take(most) {
        let name = &n.name;
        // Only as wide as it needs to be, so that it hides little of the scene.
        if entry(ui, name, |ui| {
            ui.label(RichText::new(name).small().color(theme::SOFT_INK));
            formula::show(ui, &n.formulas[0], 14.0);
        }) {
            open = Some(name);
        }
    }
    if let Some(name) = open {
        app.open_note(name);
    } else if app.about
        && found.len() > most
        && ui.link(RichText::new("More in the notebook").small()).clicked()
    {
        app.notebook = Notebook { back: app.panel, ..Default::default() };
        app.panel = Some(Panel::Notebook);
    }
}

/// One note in a box, as lessons show it.
pub fn short(app: &mut Fishsticks, ui: &mut Ui, n: &Note) {
    let mut open = false;
    egui::Frame::new().stroke(egui::Stroke::new(1.0, theme::EDGE)).corner_radius(8).inner_margin(4).show(
        ui,
        |ui| {
            open = entry(ui, &n.name, |ui| {
                ui.set_min_width(ui.available_width());
                title(ui, n);
                for f in &n.formulas {
                    formula::show(ui, f, 15.0);
                }
                ui.label(RichText::new("Open in the notebook").small().color(theme::SOFT_INK));
            });
        },
    );
    if open {
        app.open_note(&n.name);
    }
}

fn matches(n: &Note, search: &str) -> bool {
    let formulas = n.formulas.iter().map(|f| formula::plain(f));
    let text = [n.name.clone(), n.about.clone(), n.topic.name().into(), n.symbols.join(" ")];
    let all = text.into_iter().chain(formulas).collect::<Vec<_>>().join(" ").to_lowercase();
    search.to_lowercase().split_whitespace().all(|w| all.contains(w))
}

/// What stays in place while the notes scroll.
pub fn top(app: &mut Fishsticks, ui: &mut Ui) {
    ui.horizontal(|ui| {
        if let Some(back) = app.notebook.back
            && icons::button(ui, Icon::Undo, "Back").clicked()
        {
            app.panel = Some(back);
            app.notebook.back = None;
        }
        ui.heading("Notebook");
    });
    ui.horizontal(|ui| {
        for (vectors, name) in [(false, "Laws and equations"), (true, "Your vectors")] {
            let open = app.notebook.vectors == vectors;
            let text = RichText::new(name).color(if open { theme::INK } else { theme::SOFT_INK });
            let tab = egui::Button::new(text).fill(if open { theme::PICKED } else { theme::CARD });
            if ui.add(tab).clicked() {
                app.notebook.vectors = vectors;
            }
        }
    });
    ui.add_space(4.0);
    if app.notebook.vectors {
        return;
    }
    let hint = "Search, for example friction";
    ui.add(egui::TextEdit::singleline(&mut app.notebook.search).hint_text(hint).desired_width(f32::INFINITY));
    ui.add_space(4.0);
}

pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    if app.notebook.vectors {
        return crate::vectors::page(app, ui);
    }
    let search = app.notebook.search.trim().to_owned();
    if !search.is_empty() {
        let found: Vec<_> = notes().iter().filter(|n| matches(n, &search)).collect();
        if found.is_empty() {
            ui.label(RichText::new("Nothing found. Try another word.").color(theme::SOFT_INK));
        }
        found.into_iter().for_each(|n| one(app, ui, n, "found"));
        return;
    }
    let wanted = app.notebook.open.filter(|_| app.notebook.go).and_then(note);
    let here = app.scene_notes();
    if !here.is_empty() {
        let list = |ui: &mut Ui| here.iter().for_each(|n| one(app, ui, n, "here"));
        egui::CollapsingHeader::new(RichText::new("In this scene").strong())
            .default_open(true)
            .open(wanted.map(|_| false))
            .show(ui, list);
    }
    for topic in Topic::ALL {
        let force = wanted.map(|n| n.topic == topic);
        topic_section(ui, "notes", topic, false, force, |ui| {
            notes().iter().filter(|n| n.topic == topic).for_each(|n| one(app, ui, n, "all"));
        });
    }
}

/// A note in a list: its name and main formula, or all of it once it is open.
fn one(app: &mut Fishsticks, ui: &mut Ui, n: &'static Note, list: &str) {
    let open = app.notebook.open == Some(&n.name);
    let mut scene = None;
    let top = ui.push_id(list, |ui| {
        entry(ui, &n.name, |ui| {
            ui.set_min_width(ui.available_width());
            title(ui, n);
            let shown = if open { n.formulas.len() } else { 1 };
            for f in &n.formulas[..shown] {
                formula::show(ui, f, if open { 17.0 } else { 14.0 });
            }
        })
    });
    if top.inner {
        app.notebook.open = if open { None } else { Some(&n.name) };
    }
    if !open {
        return;
    }
    if list == "all" && app.notebook.go {
        top.response.scroll_to_me(Some(egui::Align::Min));
        // Sections take a moment to open, and move what is below.
        app.notebook.go = ui.ctx().will_discard() || top.response.rect.height() < 1.0;
    }
    ui.push_id((list, "rest"), |ui| {
        ui.indent("rest", |ui| {
            ui.add(egui::Label::new(&n.about).wrap());
            for s in &n.symbols {
                let (letter, meaning) = s.split_once(": ").unwrap_or((s, ""));
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    formula::show(ui, letter, 13.0);
                    ui.add(egui::Label::new(RichText::new(meaning).small()).wrap());
                });
            }
            if let Some(holds) = &n.holds {
                ui.add_space(2.0);
                ui.add(egui::Label::new(RichText::new(format!("When: {holds}.")).small().strong()).wrap());
            }
            let title = |id: &str| {
                let preset = PRESETS.iter().find(|p| p.id == id).map(|p| p.title);
                preset.or(LABS.iter().find(|l| l.id == id).map(|l| l.title))
            };
            if !n.scenes.is_empty() {
                ui.label(RichText::new("See it happen").small().color(theme::SOFT_INK));
            }
            for id in &n.scenes {
                if let Some(title) = title(id)
                    && ui.button(title).clicked()
                {
                    scene = Some(id);
                }
            }
            ui.add_space(8.0);
        });
    });
    if let Some(id) = scene {
        app.open_scene(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_and_scenes_belong_together() {
        let ids: Vec<_> = PRESETS.iter().map(|p| p.id).chain(LABS.iter().map(|l| l.id)).collect();
        for id in &ids {
            assert!(notes().iter().any(|n| n.scenes.iter().any(|s| s == id)), "no note goes with {id}");
        }
        for n in notes() {
            assert!(n.main_in.iter().all(|s| n.scenes.contains(s)), "{}", n.name);
            for s in &n.scenes {
                assert!(ids.contains(&s.as_str()), "{}: there is no scene {s}", n.name);
            }
        }
    }

    #[test]
    fn search_finds_words_formulas_and_topics() {
        let find = |s: &str| notes().iter().filter(|n| matches(n, s)).map(|n| &n.name).collect::<Vec<_>>();
        assert!(find("FRICTION").iter().any(|n| *n == "Friction"));
        assert!(find("mc^2").iter().any(|n| *n == "Mass and energy"));
        assert!(find("spring energy").iter().any(|n| *n == "Spring energy"));
        assert!(find("no such thing").is_empty());
    }

    #[test]
    fn no_law_shows_its_code() {
        for l in fs_laws::CATALOGUE {
            for text in [l.name, l.equation, l.holds_when] {
                assert!(!fs_laws::CATALOGUE.iter().any(|m| text.contains(m.id)), "{}: {text}", l.id);
            }
        }
    }
}
