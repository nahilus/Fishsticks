//! Where simulations that are not made of bodies plug in: waves, gases, fields,
//! circuits, rays. A topic writes a `Lab` and adds one line to `LABS`. Play,
//! rewind, undo, zoom, the laws, the plots and the menu come from here.
//! See docs/app/labs.md.

use crate::app::{Fishsticks, Panel};
use crate::camera::Camera;
use crate::fields::{FieldLab, LightLab};
use crate::icons::Icon;
use crate::{optics, theme, waves};
use eframe::egui::{self, Align2, Painter, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use fs_core::{Topic, V3};
use fs_fields::presets;
use fs_laws::Verdict;
use fs_session::{Session, Step};
use std::collections::BTreeMap;
use std::rc::Rc;

pub struct Entry {
    /// What a lesson calls it, and what follows `#` in the address.
    pub id: &'static str,
    pub title: &'static str,
    pub topic: Topic,
    pub build: fn() -> Box<dyn Lab>,
}

/// In book order.
pub const LABS: &[Entry] = &[
    Entry {
        id: "floating",
        title: "Floating and sinking",
        topic: Topic::Fluids,
        build: crate::fluids::floating,
    },
    Entry {
        id: "channel",
        title: "Liquid in a narrow channel",
        topic: Topic::Fluids,
        build: crate::fluids::channel,
    },
    Entry { id: "resonance", title: "Resonance", topic: Topic::Oscillations, build: waves::resonance },
    Entry { id: "pulse", title: "A pulse on a string", topic: Topic::Waves, build: waves::pulse },
    Entry { id: "siren", title: "A passing siren", topic: Topic::Waves, build: waves::siren },
    Entry { id: "speakers", title: "Two speakers", topic: Topic::Waves, build: waves::speakers },
    Entry { id: "joined", title: "Two strings joined", topic: Topic::Waves, build: waves::joined },
    Entry { id: "harmonics", title: "Standing waves", topic: Topic::Waves, build: waves::harmonics },
    Entry { id: "pipe", title: "Sound in a pipe", topic: Topic::Waves, build: waves::pipe },
    Entry { id: "bar", title: "Heat along a bar", topic: Topic::Heat, build: crate::heat::bar },
    Entry { id: "gas", title: "Molecules and a piston", topic: Topic::Heat, build: crate::gas::piston },
    Entry { id: "mixing", title: "Two gases mix", topic: Topic::Heat, build: crate::gas::mixing },
    Entry { id: "engine", title: "A heat engine", topic: Topic::Heat, build: crate::heat::engine },
    Entry {
        id: "charges",
        title: "Lines between charges",
        topic: Topic::Electricity,
        build: || FieldLab::boxed(presets::charges),
    },
    Entry {
        id: "bubble",
        title: "Flux through a bubble",
        topic: Topic::Electricity,
        build: || FieldLab::boxed(presets::bubble),
    },
    Entry {
        id: "cage",
        title: "Inside a metal box",
        topic: Topic::Electricity,
        build: || FieldLab::boxed(presets::cage),
    },
    Entry {
        id: "capacitor",
        title: "Two charged plates",
        topic: Topic::Electricity,
        build: || FieldLab::boxed(presets::capacitor),
    },
    Entry {
        id: "bottle",
        title: "Magnetic bottle",
        topic: Topic::Magnetism,
        build: || FieldLab::boxed(presets::bottle),
    },
    Entry {
        id: "wires",
        title: "Around a wire",
        topic: Topic::Magnetism,
        build: || FieldLab::boxed(presets::wires),
    },
    Entry {
        id: "falling-magnet",
        title: "Magnet falling through coils",
        topic: Topic::Magnetism,
        build: || FieldLab::boxed(presets::falling_magnet),
    },
    Entry {
        id: "magnet-and-coil",
        title: "Magnet and coil",
        topic: Topic::Magnetism,
        build: || FieldLab::boxed(presets::magnet_and_coil),
    },
    Entry {
        id: "generator",
        title: "Generator",
        topic: Topic::Magnetism,
        build: || FieldLab::boxed(presets::generator),
    },
    Entry { id: "fish", title: "Where is the fish?", topic: Topic::Optics, build: optics::fish },
    Entry { id: "refraction", title: "Light meets glass", topic: Topic::Optics, build: optics::refraction },
    Entry { id: "fibre", title: "Light trapped in glass", topic: Topic::Optics, build: optics::fibre },
    Entry { id: "rainbow", title: "A rainbow from a raindrop", topic: Topic::Optics, build: optics::rainbow },
    Entry { id: "prism", title: "Colours from a prism", topic: Topic::Optics, build: optics::prism },
    Entry { id: "mirror", title: "Inside a torch", topic: Topic::Optics, build: optics::mirror },
    Entry { id: "camera", title: "Focus a camera", topic: Topic::Optics, build: optics::photo },
    Entry { id: "telescope", title: "A telescope", topic: Topic::Optics, build: optics::telescope },
    Entry {
        id: "antenna",
        title: "Light from an antenna",
        topic: Topic::Light,
        build: || LightLab::boxed(presets::antenna),
    },
    Entry {
        id: "light-pushes",
        title: "Light pushes charges",
        topic: Topic::Light,
        build: || LightLab::boxed(presets::light_pushes),
    },
    Entry { id: "one-slit", title: "Light through a gap", topic: Topic::Light, build: optics::one_slit },
    Entry { id: "two-slits", title: "Two slits", topic: Topic::Light, build: optics::two_slits },
    Entry { id: "lens-waves", title: "Rays or waves?", topic: Topic::Light, build: optics::lens_waves },
    Entry { id: "headlights", title: "One light or two?", topic: Topic::Light, build: optics::headlights },
    Entry { id: "soap", title: "Colours of a soap film", topic: Topic::Light, build: optics::soap },
    Entry { id: "filters", title: "Polarising filters", topic: Topic::Light, build: optics::filters },
    Entry { id: "glare", title: "Sunglasses at a lake", topic: Topic::Light, build: optics::lake },
    Entry {
        id: "fast-charge",
        title: "Field of a fast charge",
        topic: Topic::Relativity,
        build: || FieldLab::boxed(presets::fast_charge),
    },
];

pub fn find(id: &str) -> Option<&'static Entry> {
    LABS.iter().find(|e| e.id == id)
}

pub trait Lab {
    /// What to notice, in a sentence or two.
    fn about(&self) -> &str;

    // ---- the simulation

    /// Go on by one step. The same input must give the same bits.
    fn step(&mut self);
    /// Seconds in a step.
    fn step_size(&self) -> f64;
    fn step_number(&self) -> u64;
    /// The whole state. Rewinding goes back to a copy and steps on from it.
    fn copy(&self) -> Box<dyn Lab>;
    /// Every law that is checked here, since the last change by hand.
    fn laws(&self, accuracy: f64) -> Vec<Verdict>;
    /// Numbers to follow over the run: name, value, unit. Always the same ones
    /// in the same order.
    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![]
    }

    // ---- how it is shown

    /// The middle of the view and its height, in metres, to begin with.
    fn view(&self) -> (V3, f64);
    /// Seconds of the simulation in a second of watching.
    fn speed(&self) -> f64 {
        1.0
    }
    /// Whom everything is relative to.
    fn observer(&self) -> &str;
    /// Others to choose from, by name.
    fn observers(&self) -> Vec<String> {
        vec![]
    }
    /// One of those was chosen. This changes the view, not the simulation.
    fn look_from(&mut self, _index: usize) {}
    /// The picture. `camera` turns metres into points from the corner of `rect`.
    /// Something drawn on the graphics card goes in as a paint callback.
    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera);
    /// A lesson reached this step, and may want something shown.
    fn stage(&mut self, _step: &Step) {}

    // ---- what a person can do

    /// Things to drag into the scene, as icons with a name shown on hover.
    fn slots(&self) -> Vec<(Icon, &'static str)> {
        vec![]
    }
    /// One was let go at this point of the view, or tapped, which means the
    /// middle.
    fn place(&mut self, _slot: usize, _at: [f64; 2], _camera: &Camera) -> Edit {
        Edit::None
    }
    /// Other controls in the bar at the bottom: icons, and few of them.
    fn controls(&mut self, _ui: &mut Ui) -> Edit {
        Edit::None
    }
    /// Everything the pointer does, before anything else sees it: for a lab with
    /// a camera of its own. `Some` if it was used, and then nothing else happens.
    fn pointer(&mut self, _ui: &Ui, _response: &Response, _rect: Rect) -> Option<Edit> {
        None
    }
    /// The pointer went down, moved or came up. `None` if it holds nothing
    /// here, and then the view moves instead.
    fn touch(&mut self, _touch: Touch) -> Option<Edit> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    None,
    /// Something changed, and undo should come back to just before it.
    New,
    /// The latest change goes on, as while dragging.
    More,
}

/// A slider for `Lab::controls`. One undo takes back a whole drag of it.
pub fn slide(ui: &mut Ui, value: &mut f64, range: std::ops::RangeInclusive<f64>, unit: &str) -> Edit {
    let slider = egui::Slider::new(value, range).suffix(unit).max_decimals(1);
    let r = ui.add(slider);
    match (r.changed(), r.dragged() && !r.drag_started()) {
        (false, _) => Edit::None,
        (_, true) => Edit::More,
        _ => Edit::New,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub phase: Phase,
    /// Where, in metres.
    pub at: V3,
    /// How far off still counts as touching something, in metres.
    pub reach: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

/// Anything that runs and can be rewound.
pub trait Clock {
    fn playing(&self) -> bool;
    fn play(&mut self, on: bool);
    fn speed(&self) -> f64;
    fn set_speed(&mut self, speed: f64);
    fn usual_speed(&self) -> f64;
    fn step_size(&self) -> f64;
    fn step_number(&self) -> u64;
    fn first(&self) -> u64;
    /// The last step that has been simulated.
    fn head(&self) -> u64;
    fn edits(&self) -> &[u64];
    /// What the observer's clock shows, in seconds.
    fn time(&self) -> f64;
    fn behind(&self) -> bool;
    fn step(&mut self);
    fn seek(&mut self, step: u64);
    fn play_until(&mut self, step: u64);
    fn can_undo(&self) -> bool;
    fn can_redo(&self) -> bool;
    fn undo(&mut self);
    fn redo(&mut self);
}

impl Clock for Session {
    fn playing(&self) -> bool {
        self.playing
    }
    fn play(&mut self, on: bool) {
        self.playing = on;
    }
    fn speed(&self) -> f64 {
        self.speed
    }
    fn set_speed(&mut self, speed: f64) {
        self.speed = speed;
    }
    fn usual_speed(&self) -> f64 {
        self.scene().speed
    }
    fn step_size(&self) -> f64 {
        self.world().step_size()
    }
    fn step_number(&self) -> u64 {
        Session::step_number(self)
    }
    fn first(&self) -> u64 {
        Session::first(self)
    }
    fn head(&self) -> u64 {
        Session::head(self)
    }
    fn edits(&self) -> &[u64] {
        Session::edits(self)
    }
    fn time(&self) -> f64 {
        self.world().clock(self.books().observer())
    }
    fn behind(&self) -> bool {
        self.behind
    }
    fn step(&mut self) {
        Session::step(self);
    }
    fn seek(&mut self, step: u64) {
        Session::seek(self, step);
    }
    fn play_until(&mut self, step: u64) {
        Session::play_until(self, step);
    }
    fn can_undo(&self) -> bool {
        Session::can_undo(self)
    }
    fn can_redo(&self) -> bool {
        Session::can_redo(self)
    }
    fn undo(&mut self) {
        Session::undo(self);
    }
    fn redo(&mut self) {
        Session::redo(self);
    }
}

const SAVES: usize = 60;
const UNDOS: usize = 30;
const POINTS: usize = 2000;

/// A reading over the run: step numbers and values.
#[derive(Clone)]
pub struct Line {
    pub name: &'static str,
    pub unit: &'static str,
    pub points: Vec<(u64, f64)>,
}

struct State {
    lab: Box<dyn Lab>,
    saves: BTreeMap<u64, Rc<Box<dyn Lab>>>,
    /// Steps between saves.
    gap: u64,
    /// Steps between points of the readings.
    sparse: u64,
    lines: Vec<Line>,
    head: u64,
    edits: Vec<u64>,
}

impl Clone for State {
    fn clone(&self) -> Self {
        Self {
            lab: self.lab.copy(),
            saves: self.saves.clone(),
            gap: self.gap,
            sparse: self.sparse,
            lines: self.lines.clone(),
            head: self.head,
            edits: self.edits.clone(),
        }
    }
}

/// A lab with its past.
pub struct Bench {
    pub title: &'static str,
    now: State,
    undo: Vec<State>,
    redo: Vec<State>,
    playing: bool,
    speed: f64,
    first: u64,
    stop: Option<u64>,
    owed: f64,
    behind: bool,
}

impl Bench {
    pub fn new(entry: &Entry) -> Self {
        let lab = (entry.build)();
        let (first, speed) = (lab.step_number(), lab.speed());
        let line = |(name, _, unit)| Line { name, unit, points: vec![] };
        let lines = lab.readings().into_iter().map(line).collect();
        let saves = BTreeMap::new();
        let mut now = State { lab, saves, gap: 16, sparse: 1, lines, head: first, edits: vec![] };
        now.remember(first);
        Self {
            title: entry.title,
            now,
            undo: vec![],
            redo: vec![],
            playing: false,
            speed,
            first,
            stop: None,
            owed: 0.0,
            behind: false,
        }
    }

    pub fn lab(&self) -> &dyn Lab {
        &*self.now.lab
    }

    /// To draw or stage it. Changes by hand go through `alter`.
    pub fn lab_mut(&mut self) -> &mut dyn Lab {
        &mut *self.now.lab
    }

    pub fn lines(&self) -> &[Line] {
        &self.now.lines
    }

    /// Let a person change it. The old future is dropped, and undo brings it
    /// back. `busy` is false when nothing can have happened, which saves a copy.
    pub fn alter<T>(&mut self, busy: bool, change: impl FnOnce(&mut dyn Lab) -> (T, Edit)) -> T {
        let before = busy.then(|| self.now.clone());
        let (answer, edit) = change(&mut *self.now.lab);
        if edit == Edit::None {
            return answer;
        }
        if edit == Edit::New
            && let Some(before) = before
        {
            self.undo.push(before);
            if self.undo.len() > UNDOS {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        let step = self.now.lab.step_number();
        let now = &mut self.now;
        now.saves.split_off(&step);
        now.lines.iter_mut().for_each(|l| l.points.retain(|p| p.0 < step));
        now.edits.retain(|&s| s < step);
        now.edits.push(step);
        now.head = step;
        now.remember(self.first);
        answer
    }

    /// As `Session::advance`.
    pub fn advance(&mut self, seconds: f64, mut enough: impl FnMut() -> bool) {
        self.behind = false;
        if !self.playing {
            return;
        }
        self.owed += seconds * self.speed / self.step_size();
        while self.owed >= 1.0 {
            self.now.step(self.first);
            self.owed -= 1.0;
            if self.stop.is_some_and(|s| self.step_number() >= s) {
                (self.playing, self.stop, self.owed) = (false, None, 0.0);
                return;
            }
            // A step of a large grid can take a while, so each one is timed.
            if self.owed >= 1.0 && enough() {
                (self.behind, self.owed) = (true, 0.0);
            }
        }
    }
}

impl State {
    fn step(&mut self, first: u64) {
        self.lab.step();
        self.head = self.head.max(self.lab.step_number());
        self.remember(first);
    }

    fn remember(&mut self, first: u64) {
        let step = self.lab.step_number();
        if step.is_multiple_of(self.sparse) {
            for (line, (_, value, _)) in self.lines.iter_mut().zip(self.lab.readings()) {
                if value.is_finite() && line.points.last().is_none_or(|p| p.0 < step) {
                    line.points.push((step, value));
                }
            }
            if self.lines.iter().any(|l| l.points.len() > POINTS) {
                self.sparse *= 2;
                let sparse = self.sparse;
                self.lines.iter_mut().for_each(|l| l.points.retain(|p| p.0.is_multiple_of(sparse)));
            }
        }
        let start = self.edits.last().copied().unwrap_or(first);
        if (step == start || step.is_multiple_of(self.gap)) && !self.saves.contains_key(&step) {
            self.saves.insert(step, Rc::new(self.lab.copy()));
            if self.saves.len() > SAVES {
                self.gap *= 2;
                let (gap, edits) = (self.gap, &self.edits);
                self.saves.retain(|s, _| s.is_multiple_of(gap) || *s == first || edits.contains(s));
            }
        }
    }
}

impl Clock for Bench {
    fn playing(&self) -> bool {
        self.playing
    }
    fn play(&mut self, on: bool) {
        self.playing = on;
        self.stop = None;
    }
    fn speed(&self) -> f64 {
        self.speed
    }
    fn set_speed(&mut self, speed: f64) {
        self.speed = speed;
    }
    fn usual_speed(&self) -> f64 {
        self.now.lab.speed()
    }
    fn step_size(&self) -> f64 {
        self.now.lab.step_size()
    }
    fn step_number(&self) -> u64 {
        self.now.lab.step_number()
    }
    fn first(&self) -> u64 {
        self.first
    }
    fn head(&self) -> u64 {
        self.now.head
    }
    fn edits(&self) -> &[u64] {
        &self.now.edits
    }
    fn time(&self) -> f64 {
        self.step_number() as f64 * self.step_size()
    }
    fn behind(&self) -> bool {
        self.behind
    }
    fn step(&mut self) {
        self.now.step(self.first);
    }
    fn seek(&mut self, step: u64) {
        let (step, here) = (step.max(self.first), self.step_number());
        let (&at, save) = self.now.saves.range(..=step).next_back().expect("the first step is always saved");
        if step < here || at > here {
            self.now.lab = save.copy();
        }
        while self.step_number() < step {
            self.now.step(self.first);
        }
        (self.owed, self.stop) = (0.0, None);
    }
    fn play_until(&mut self, step: u64) {
        (self.stop, self.playing) = (Some(step), true);
    }
    fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    fn undo(&mut self) {
        if let Some(old) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.now, old));
        }
    }
    fn redo(&mut self) {
        if let Some(new) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.now, new));
        }
    }
}

impl Fishsticks {
    /// What runs now: a lab, or a world of bodies.
    pub fn clock(&mut self) -> &mut dyn Clock {
        match &mut self.lab {
            Some(bench) => bench,
            None => &mut self.session,
        }
    }

    pub fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        match &self.lab {
            Some(bench) => bench.lab().laws(accuracy),
            None => self.session.laws(accuracy),
        }
    }

    pub fn open_lab(&mut self, entry: &Entry) {
        let bench = Bench::new(entry);
        self.session.playing = false;
        self.selected.clear();
        self.let_go();
        (self.about, self.drag) = (false, None);
        if matches!(self.panel, Some(Panel::Object | Panel::Energy)) {
            self.panel = None;
        }
        self.camera.observer = fs_bodies::World::START.into();
        self.camera.sight = Default::default();
        let (centre, height) = bench.lab().view();
        self.frame(centre, height);
        self.lab = Some(bench);
    }

    /// The view of a lab, and its controls over the lower edge.
    pub fn show_lab(&mut self, ui: &mut Ui) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.fit_view(rect);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, theme::ink(theme::PAPER));
        let Some(mut bench) = self.lab.take() else { return };
        // A copy is made only when something may be about to change.
        let busy = ui.input(|i| i.pointer.any_down() || i.pointer.any_released() || !i.events.is_empty());
        let taken = bench.alter(busy, |l| {
            let answer = l.pointer(ui, &response, rect);
            (answer.is_some(), answer.unwrap_or(Edit::None))
        });
        if !taken {
            self.touch_lab(ui, rect, &response, &mut bench);
        }
        bench.lab_mut().draw(&painter, rect, &self.camera);
        if self.shows_hotbar() {
            self.lab_bar(ui, rect, busy, &mut bench);
        }
        self.lab = Some(bench);
        self.canvas = rect;
    }

    fn touch_lab(&mut self, ui: &Ui, rect: Rect, response: &Response, bench: &mut Bench) {
        let local = |p: Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
        if let Some(p) = response.hover_pos() {
            self.wheel(ui, local(p));
        }
        let (press, at) = ui.input(|i| (i.pointer.press_origin(), response.interact_pointer_pos()));
        let tell = |phase, p: Pos2, bench: &mut Bench| {
            let touch = Touch { phase, at: self.camera.world_at(local(p)), reach: 14.0 / self.camera.scale };
            bench.alter(true, |l| {
                let answer = l.touch(touch);
                (answer.is_some(), answer.unwrap_or(Edit::None))
            })
        };
        if let Some(p) = press.filter(|_| response.drag_started() || response.clicked()).or(at) {
            if response.drag_started() || response.clicked() {
                self.holding = tell(Phase::Down, p, bench);
            }
            if self.holding && response.dragged() {
                tell(Phase::Move, at.unwrap_or(p), bench);
            }
            if self.holding && (response.drag_stopped() || response.clicked()) {
                tell(Phase::Up, at.unwrap_or(p), bench);
            }
        }
        if response.dragged() && !self.holding {
            let d = response.drag_delta();
            self.camera.pan(f64::from(d.x), f64::from(d.y));
        }
        if response.drag_stopped() || response.clicked() {
            self.holding = false;
        }
    }

    /// What can be dragged into the lab, and its other controls.
    fn lab_bar(&mut self, ui: &Ui, rect: Rect, busy: bool, bench: &mut Bench) {
        let slots = bench.lab().slots();
        let local = |p: Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
        let mut put = None;
        let foot = Pos2::new(rect.center().x, rect.bottom() - 10.0);
        let bar = egui::Area::new(egui::Id::unique("lab")).pivot(Align2::CENTER_BOTTOM).fixed_pos(foot);
        let bar = bar.show(ui.ctx(), |ui| {
            ui.set_max_width(rect.width() - 20.0);
            crate::panels::card().inner_margin(5).show(ui, |ui| {
                if !slots.is_empty() {
                    let side = ((rect.width() - 42.0) / slots.len() as f32).clamp(28.0, 50.0);
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.horizontal(|ui| {
                        for (i, (icon, name)) in slots.iter().enumerate() {
                            let (at, slot) =
                                ui.allocate_exact_size(Vec2::splat(side), Sense::click_and_drag());
                            slot.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                            if slot.hovered() || self.lab_drag == Some(i) {
                                ui.painter().rect_filled(at.shrink(1.0), 9.0, theme::PICKED);
                            }
                            icon.paint(ui.painter(), at.shrink(side * 0.2), theme::INK, theme::YELLOW);
                            if slot.clicked() {
                                put = Some((i, local(rect.center())));
                            }
                            if slot.drag_started() {
                                self.lab_drag = Some(i);
                            }
                            slot.on_hover_cursor(egui::CursorIcon::Grab).on_hover_text(*name);
                        }
                    });
                }
                ui.spacing_mut().item_spacing.x = 6.0;
                if rect.width() < 500.0 {
                    ui.spacing_mut().slider_width = 55.0;
                }
                bench.alter(busy, |l| ((), l.controls(ui)));
            });
        });
        self.bar = bar.response.rect;
        if let Some(i) = self.lab_drag {
            let (at, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.any_down()));
            let free = at.filter(|&p| rect.contains(p) && !self.bar.contains(p));
            if !down {
                self.lab_drag = None;
                put = free.map(|p| (i, local(p)));
            } else if let (Some(at), Some((icon, _))) = (at, slots.get(i)) {
                let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("carried"));
                let painter = ui.ctx().layer_painter(layer);
                painter.circle(at, 20.0, theme::GREEN.gamma_multiply(0.2), Stroke::new(1.6, theme::GREEN));
                icon.paint(
                    &painter,
                    Rect::from_center_size(at, Vec2::splat(26.0)),
                    theme::INK,
                    theme::YELLOW,
                );
            }
        }
        if let Some((slot, at)) = put {
            bench.alter(true, |l| ((), l.place(slot, at, &self.camera)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_session::lessons;

    /// x doubles, less a little that depends on the step.
    #[derive(Clone)]
    struct Toy(u64, f64);

    impl Lab for Toy {
        fn about(&self) -> &str {
            ""
        }
        fn step(&mut self) {
            self.0 += 1;
            self.1 = (self.1 * 1.7 + 0.1 * self.0 as f64).fract();
        }
        fn step_size(&self) -> f64 {
            0.01
        }
        fn step_number(&self) -> u64 {
            self.0
        }
        fn copy(&self) -> Box<dyn Lab> {
            Box::new(self.clone())
        }
        fn laws(&self, _: f64) -> Vec<Verdict> {
            vec![]
        }
        fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
            vec![("x", self.1, "m")]
        }
        fn view(&self) -> (V3, f64) {
            (V3::ZERO, 1.0)
        }
        fn observer(&self) -> &str {
            "Table"
        }
        fn draw(&mut self, _: &Painter, _: Rect, _: &Camera) {}
        fn touch(&mut self, t: Touch) -> Option<Edit> {
            self.1 = t.at.x;
            Some(if t.phase == Phase::Down { Edit::New } else { Edit::More })
        }
    }

    fn bench() -> Bench {
        Bench::new(&Entry { id: "toy", title: "Toy", topic: Topic::Motion, build: || Box::new(Toy(0, 0.3)) })
    }

    fn x(b: &Bench) -> f64 {
        b.lab().readings()[0].1
    }

    fn poke(b: &mut Bench, phase: Phase, to: f64) {
        let touch = Touch { phase, at: V3::X * to, reach: 0.0 };
        b.alter(true, |l| ((), l.touch(touch).unwrap()));
    }

    #[test]
    fn rewinding_gives_the_same_bits() {
        let mut b = bench();
        b.seek(777);
        let middle = x(&b);
        b.seek(5000);
        let end = x(&b);
        b.seek(777);
        assert_eq!((x(&b), b.head()), (middle, 5000));
        b.seek(5000);
        assert_eq!(x(&b), end);
        assert!(b.now.saves.len() <= SAVES && b.lines()[0].points.len() <= POINTS);
    }

    #[test]
    fn one_undo_takes_back_a_whole_drag() {
        let mut b = bench();
        b.seek(300);
        b.seek(100);
        let old = x(&b);
        poke(&mut b, Phase::Down, 0.5);
        poke(&mut b, Phase::Move, 0.6);
        poke(&mut b, Phase::Move, 0.7);
        assert_eq!((x(&b), b.head(), b.edits()), (0.7, 100, &[100][..]));
        b.seek(200);
        b.seek(100);
        assert_eq!(x(&b), 0.7);
        b.undo();
        assert_eq!((x(&b), b.head(), b.can_undo()), (old, 300, false));
        b.redo();
        assert_eq!(x(&b), 0.7);
    }

    /// Lessons about bodies are checked in `crates/session/tests/lessons.rs`.
    #[test]
    fn labs_agree_with_their_lessons() {
        for l in lessons() {
            if fs_scene::preset(&l.scene).is_some() {
                continue;
            }
            let entry = find(&l.scene).unwrap_or_else(|| panic!("{}: no scene called {}", l.title, l.scene));
            let mut b = Bench::new(entry);
            for s in &l.steps {
                b.lab_mut().stage(s);
                if let Some(until) = s.until {
                    b.seek((until / b.step_size()).round() as u64);
                }
                let Some(id) = &s.law else { continue };
                let all = b.lab().laws(crate::panels::ACCURACY);
                let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{}: {id}", l.title));
                let right = if s.holds { fs_laws::State::Holds } else { fs_laws::State::FailsAsPredicted };
                assert_eq!(v.state(), right, "{}: {v:?}", l.title);
            }
        }
    }

    #[test]
    fn no_law_is_broken_in_any_lab() {
        for e in LABS {
            let mut b = Bench::new(e);
            for step in [1, 400] {
                b.seek(b.first() + step);
                for v in b.lab().laws(crate::panels::ACCURACY) {
                    assert_ne!(v.state(), fs_laws::State::Broken, "{} at step {step}: {v:?}", e.id);
                }
            }
        }
    }
}
