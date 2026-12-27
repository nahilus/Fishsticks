//! The command line, and carrying out what a command or script asks for.
//! See docs/app/commands.md.

use crate::app::{Fishsticks, Panel};
use crate::panels::observer_name;
use crate::{files, theme};
use eframe::egui::{self, Color32, FontId, Key, RichText, Ui};
use fs_core::{Id, Observer, System};
use fs_scene::Scene;
use fs_scene::command::{Act, COMMANDS, Console, Formula, View, play_script, write_script};
use fs_session::{Along, Measure, Plot};
use std::ops::Range;
use std::sync::Arc;

const LINES: usize = 60;

/// Places to build in.
const EMPTY: [(&str, &str); 2] = [
    (
        "Empty scene on Earth",
        "scene \"New scene on Earth\"\ncreate earth\ngravity\n\
         contact -bounce 0.3 -stick 0.6 -slide 0.5\n\
         floor on Ground -normal (0, 1) -bounce 0.3 -stick 0.6 -slide 0.5\nsettle\n\
         view Ground -centre (0, 4) m -height 11 m\nobservers Ground",
    ),
    ("Empty scene in space", "scene \"New scene in space\""),
];

enum Said {
    Echo(String),
    /// The command, the message, and the part of the command it is about.
    Wrong(String, String, Range<usize>),
}

#[derive(Default)]
pub struct CommandLine {
    pub open: bool,
    /// The keyboard should go to the text field.
    wanted: bool,
    text: String,
    said: Vec<Said>,
    typed: Vec<String>,
    /// How far back in `typed` the up arrow has gone.
    back: usize,
    console: Console,
}

impl CommandLine {
    pub fn show(&mut self) {
        (self.open, self.wanted) = (true, true);
    }

    fn say(&mut self, said: Said) {
        self.said.push(said);
        if self.said.len() > LINES {
            self.said.remove(0);
        }
    }
}

impl Fishsticks {
    /// The scene as it is now, seen as it is seen now.
    pub fn scene_now(&self) -> Scene {
        let mut s = self.session.scene().clone();
        s.world = self.session.world().clone();
        s.system = self.session.books().system().clone();
        s.view = self.camera.observer.clone();
        let (high, off) = self.free();
        s.centre = self.camera.centre - fs_core::V3::Y * (off / self.camera.scale);
        s.height = high / self.camera.scale;
        s.speed = self.session.speed;
        // By name, those of the app are part of it.
        s.vectors = self.vectors();
        s
    }

    /// Carry out one command. A mistake is explained and changes nothing.
    pub fn command(&mut self, text: &str) -> Result<String, (String, Range<usize>)> {
        let mut scene = self.scene_now();
        let before = scene.clone();
        self.line.console.selected = self.selected.first().copied();
        self.line.console.here = self.pointer;
        let reply = self.line.console.execute(&mut scene, text).map_err(|e| (e.message, e.span))?;
        if any(&reply.act, &|a| *a == Act::NewScene) {
            self.lesson = None;
            self.open(scene);
        } else {
            self.adopt(&before, scene, any(&reply.act, &|a| *a == Act::World));
        }
        self.perform(reply.act).map_err(|e| (e, 0..text.len()))?;
        Ok(reply.echo)
    }

    /// Take over what a command changed.
    fn adopt(&mut self, before: &Scene, scene: Scene, world_changed: bool) {
        // What the scene brought stays with it. The app keeps the rest.
        let own = &self.session.scene().vectors;
        let own = scene.vectors.only(|v| own.at(v.key()).is_some());
        let new = scene.vectors.iter().filter(|v| own.at(v.key()).is_none());
        for v in new.filter(|v| before.vectors.iter().all(|b| b != *v)) {
            let text = v.definition(&scene.world);
            if let Err(e) = self.define(&text, self.shelf.at(v.key())) {
                self.notice = Some(e);
            }
        }
        if world_changed {
            let world = scene.world.clone();
            self.session.edit(|w| *w = world);
        } else if scene.arrows != before.arrows {
            self.session.keep_for_undo();
        }
        let framed = scene.centre != before.centre || scene.height != before.height;
        let (view, system) = (scene.view.clone(), scene.system.clone());
        let (centre, height) = (scene.centre, scene.height);
        self.session.speed = scene.speed;
        self.session.restyle(|s| {
            s.title = scene.title;
            s.topic = scene.topic;
            s.about = scene.about;
            s.decor = scene.decor;
            s.observers = scene.observers;
            s.traced = scene.traced;
            s.lead = scene.lead;
            s.looks = scene.looks;
            s.vectors = own;
            s.arrows = scene.arrows;
        });
        if view != self.camera.observer {
            self.look_from(view);
        }
        if system != *self.session.books().system() {
            self.set_system(system);
        }
        if framed {
            self.frame(centre, height);
        }
        self.forget_missing();
    }

    fn perform(&mut self, act: Act) -> Result<(), String> {
        match act {
            Act::Nothing | Act::NewScene | Act::World | Act::Look => {}
            Act::Select(id) => self.selected = id.into_iter().collect(),
            Act::Run(n) => self.session.play_until(self.session.step_number() + n),
            Act::Seek(n) => {
                self.session.playing = false;
                self.session.seek(n);
            }
            Act::Play => self.session.playing = true,
            Act::Pause => self.session.playing = false,
            Act::Undo => {
                self.session.undo();
                self.forget_missing();
            }
            Act::Redo => {
                self.session.redo();
                self.forget_missing();
            }
            Act::Plot { selected, formula, text, against } => {
                let (name, unit, measure) = self.follow(selected, formula, &text);
                let along = against.map(|(formula, text)| {
                    let (name, unit, measure) = self.follow(selected, formula, &text);
                    Along { name, unit, measure }
                });
                self.session.add_plot(Plot::new(&name, &unit, measure).about(selected).against(along));
                self.panel = Some(Panel::Plots);
            }
            Act::Law { id, system, observer } => {
                let law = fs_laws::law(&id).ok_or_else(|| format!("There is no law called {id}."))?;
                self.look_from(observer);
                self.set_system(system);
                (self.panel, self.find_law) = (Some(Panel::Laws), Some(law.id));
            }
            Act::Many(all) => all.into_iter().try_for_each(|a| self.perform(a))?,
        }
        Ok(())
    }

    /// The name, unit and measure of a formula, for the system and observer chosen
    /// now.
    fn follow(&self, selected: Option<Id>, formula: Formula, text: &str) -> (String, String, Measure) {
        let (system, by): (System, Observer) =
            (self.session.books().system().clone(), self.camera.observer.clone());
        let world = self.session.world();
        let view = View { world, system: &system, observer: &by, selected };
        let unit = formula.value(&view).map_or(String::new(), |v| v.dim.to_string());
        let of = selected.map_or(String::new(), |id| format!(" of {}", world.name(id)));
        // A formula that names its observer needs no other.
        let who = if text.contains('@') { String::new() } else { observer_name(self, &by) };
        let title =
            if who.is_empty() { format!("{text}{of}") } else { format!("{text}{of}, relative to {who}") };
        let measure = move |world: &fs_bodies::World| {
            formula.value(&View { world, system: &system, observer: &by, selected }).ok()?.as_number()
        };
        (title, unit, Arc::new(measure))
    }

    /// Open a scene from its script. The one that is open stays if it fails.
    pub fn open_script(&mut self, text: &str) {
        match play_script(text) {
            Ok(played) => {
                self.lesson = None;
                self.open(played.scene);
                for act in played.acts {
                    if let Err(e) = self.perform(act) {
                        self.notice = Some(e);
                    }
                }
            }
            Err(e) => self.notice = Some(format!("This scene could not be opened. {e}")),
        }
    }

    /// Places to build in, at the top of the scene menu.
    pub fn new_menu(&mut self, ui: &mut Ui) {
        for (name, script) in EMPTY {
            if ui.button(name).clicked() {
                self.open_script(script);
                ui.close();
            }
        }
    }

    /// Entries at the end of the scene menu.
    pub fn file_menu(&mut self, ui: &mut Ui) {
        let mut done = false;
        if ui.button("Open a file").clicked() {
            self.files.open(ui.ctx());
            done = true;
        }
        if ui.button("Copy this scene as text").clicked() {
            self.notice = Some(match write_script(&self.scene_now()) {
                Ok(script) => {
                    ui.ctx().copy_text(script);
                    "The scene is copied as commands. Put them in a file to open it again.".into()
                }
                Err(e) => e,
            });
            done = true;
        }
        if !files::framed() && ui.button("Save to a file").clicked() {
            match write_script(&self.scene_now()) {
                Ok(script) => self.files.save(ui.ctx(), &self.session.scene().title, script),
                Err(e) => self.notice = Some(e),
            }
            done = true;
        }
        if let Some(page) = files::page()
            && ui.button("Copy a link to this scene").clicked()
        {
            self.notice = Some(match write_script(&self.scene_now()) {
                Ok(script) => {
                    ui.ctx().copy_text(format!("{page}#{}", files::pack(&script)));
                    "The link is copied. It holds the whole scene as it is now.".into()
                }
                Err(e) => e,
            });
            done = true;
        }
        if ui.button("Command line  ( / )").clicked() {
            self.line.show();
            done = true;
        }
        if done {
            ui.close();
        }
    }
}

fn any(act: &Act, test: &dyn Fn(&Act) -> bool) -> bool {
    match act {
        Act::Many(all) => all.iter().any(|a| any(a, test)),
        one => test(one),
    }
}

const WRONG: Color32 = Color32::from_rgb(0xB3, 0x3A, 0x2B);

pub fn show(app: &mut Fishsticks, ui: &mut Ui) {
    let mono = |s: &str| RichText::new(s).monospace().size(12.5);
    egui::ScrollArea::vertical().max_height(150.0).stick_to_bottom(true).show(ui, |ui| {
        for said in &app.line.said {
            match said {
                Said::Echo(text) => {
                    ui.label(mono(text));
                }
                Said::Wrong(text, message, at) => {
                    // The part that is wrong is red.
                    let cut = |i: usize| (i.min(text.len())..=text.len()).find(|&i| text.is_char_boundary(i));
                    let (from, to) = (cut(at.start).unwrap(), cut(at.end).unwrap());
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label(mono(&text[..from]));
                        ui.label(mono(&text[from..to.max(from)]).color(WRONG).underline());
                        ui.label(mono(&text[to.max(from)..]));
                    });
                    ui.label(RichText::new(message).small().color(WRONG));
                }
            }
        }
    });
    let line = &mut app.line;
    // Taken before the field sees them, or it would move its own cursor.
    let (up, down) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, Key::ArrowUp),
            i.consume_key(egui::Modifiers::NONE, Key::ArrowDown),
        )
    });
    if up || down {
        line.back = if up { (line.back + 1).min(line.typed.len()) } else { line.back.saturating_sub(1) };
        line.text = match line.back {
            0 => String::new(),
            n => line.typed[line.typed.len() - n].clone(),
        };
    }
    let field = egui::TextEdit::singleline(&mut line.text)
        .font(FontId::monospace(13.5))
        .hint_text("create ball here -r 0.25 -m 1")
        .desired_width(f32::INFINITY);
    let field = ui.add(field);
    if std::mem::take(&mut line.wanted) {
        field.request_focus();
    }
    let verb = line.text.split_whitespace().next().unwrap_or("").to_lowercase();
    if verb.is_empty() {
        let names: Vec<&str> = COMMANDS.iter().map(|c| c.0).collect();
        ui.label(RichText::new(names.join("  ")).small().color(theme::SOFT_INK));
    } else {
        for (_, usage, what) in COMMANDS.iter().filter(|c| c.0.starts_with(verb.as_str())).take(3) {
            ui.label(RichText::new(format!("{what}: {usage}")).small().color(theme::SOFT_INK));
        }
    }
    if ui.input(|i| i.key_pressed(Key::Escape)) {
        app.line.open = false;
    } else if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        let text = std::mem::take(&mut app.line.text).trim().to_owned();
        app.line.wanted = true;
        if text.is_empty() {
            return;
        }
        app.line.back = 0;
        app.line.typed.push(text.clone());
        let said = match app.command(&text) {
            Ok(echo) => Said::Echo(echo),
            Err((message, at)) => Said::Wrong(text, message, at),
        };
        app.line.say(said);
    }
}
