//! The window: what is open, what is selected, and what the pointer does.

use crate::camera::Camera;
use crate::canvas::{ArrowScale, Label, draw};
use crate::catalog::Catalog;
use crate::console::CommandLine;
use crate::files::{self, Files};
use crate::handles::{self, Gesture, Kind};
use crate::lab::Bench;
use crate::learn::{self, Running};
use crate::make::{Grip, Join, Tool, covers, rubber};
use crate::notebook::Notebook;
use crate::sight::Eye;
use crate::vectors::{self, Draft};
use crate::{panels, theme, timeline};
use eframe::egui::{self, Align2, FontId, Key, PointerButton, Pos2, Rect, Sense, Vec2};
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use fs_core::{Anchor, Id, Observer, System, V3};
use fs_render::{Frame, Renderer};
use fs_scene::command::Dim;
use fs_scene::{Look, PRESETS, Scene, Vectors, preset};
use fs_session::Session;
use std::collections::BTreeSet;
use web_time::{Duration, Instant};

/// What is drawn on top of the bodies.
pub struct Shown {
    pub grid: bool,
    pub names: bool,
    pub paths: bool,
    /// How much of each path, in seconds. All of it if `None`.
    pub trail: Option<f64>,
    pub velocity: bool,
    pub momentum: bool,
    pub acceleration: bool,
    pub forces: bool,
    /// Accelerations that come only from the observer's own motion.
    pub fictitious: bool,
    pub clocks: bool,
    pub scales: [ArrowScale; 5],
    /// The same for units that only a person's own vectors have.
    pub more_scales: Vec<(Dim, ArrowScale)>,
    /// Seconds since the last picture, for changes that take a moment.
    pub since: f64,
    /// Keep the scales as they are, while an arrow is being pulled.
    pub hold: bool,
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            grid: true,
            names: true,
            paths: true,
            trail: None,
            velocity: true,
            momentum: false,
            acceleration: false,
            forces: false,
            fictitious: true,
            clocks: true,
            scales: Default::default(),
            more_scales: vec![],
            since: 0.0,
            hold: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    /// Of a lab that answers a question out of a book.
    Question,
    /// Of a lab in which effects can be switched.
    Effects,
    Learn,
    Laws,
    Notebook,
    Ask,
    Energy,
    Plots,
    Object,
}

pub struct Fishsticks {
    pub session: Session,
    /// A simulation of another kind, shown instead of the session's world.
    pub lab: Option<Bench>,
    /// The pointer holds something in the lab.
    pub holding: bool,
    /// Which of the lab's slots is on its way to the scene.
    pub lab_drag: Option<usize>,
    /// Its bar shows everything, not only what is pinned for the scene.
    pub lab_open: bool,
    pub camera: Camera,
    pub shown: Shown,
    pub selected: Vec<Id>,
    pub tool: Tool,
    /// The first end of a spring or rod, while the second is being chosen.
    pub grip: Option<Grip>,
    pub panel: Option<Panel>,
    pub lesson: Option<Running>,
    /// IDs of the lessons that were finished, kept from one visit to the next.
    pub learnt: BTreeSet<String>,
    pub line: CommandLine,
    pub files: Files,
    /// Something the person should know, until they close it.
    pub notice: Option<String>,
    /// What is typed in the plot panel, and what is wrong with it.
    pub formula: String,
    pub formula_wrong: Option<String>,
    /// The plot that is shown large, by its place in the list.
    pub enlarged: Option<usize>,
    /// Vectors a person made, kept from one visit to the next.
    pub shelf: Vectors,
    /// The vector that is being typed.
    pub draft: Draft,
    /// Where the pointer last was, for the camera's observer.
    pub pointer: Option<V3>,
    pub notebook: Notebook,
    pub ask: crate::ask::Ask,
    pub catalog: Catalog,
    #[cfg(not(target_arch = "wasm32"))]
    pub updates: crate::update::Updates,
    /// Taking pictures for the catalog, and nothing else.
    #[cfg(not(target_arch = "wasm32"))]
    pub shoot: Option<crate::pictures::Shoot>,
    /// A law to scroll to in the list.
    pub find_law: Option<&'static str>,
    /// The camera still has to be fitted to the scene, once the size is known.
    fit: Option<(V3, f64)>,
    /// The room for the scene, and how far off its middle is, in the last frame.
    fitted: Option<(f64, f64)>,
    /// The first frame is still to come.
    pub fresh: bool,
    pub gesture: Option<Gesture>,
    /// A join being pulled from one end to the other.
    joining: bool,
    /// What is on its way from the hotbar to the scene.
    pub drag: Option<Tool>,
    /// Where the scene is drawn, and the bars over its lower edge.
    pub canvas: Rect,
    pub bar: Rect,
    /// Where each body is on screen and how large.
    targets: Vec<(Id, [f64; 2], f64)>,
    /// The description of the scene is open.
    pub about: bool,
    last_frame: Option<Instant>,
    #[cfg(target_arch = "wasm32")]
    keyboard: crate::keyboard::Keyboard,
}

/// A scene is this many times wider than it is high. A narrow window zooms out
/// until all of it fits.
const WIDE: f64 = 1.7;

impl Fishsticks {
    pub fn new(cc: &eframe::CreationContext<'_>, scene: Option<&str>) -> Self {
        theme::apply(&cc.egui_ctx);
        let gpu = cc.wgpu_render_state.as_ref().expect("Fishsticks draws with wgpu");
        let renderer = Renderer::new(&gpu.device, gpu.target_format, 1);
        gpu.renderer.write().callback_resources.insert(renderer);
        let (learnt, shelf) = (learn::stored(cc.storage), vectors::stored(cc.storage));
        #[cfg_attr(target_arch = "wasm32", expect(unused_mut))]
        let mut app = Self { learnt, shelf, ..Self::start(scene) };
        #[cfg(not(target_arch = "wasm32"))]
        app.updates.look(&cc.egui_ctx);
        app
    }

    /// Everything but the window, which tests do without.
    pub fn start(scene: Option<&str>) -> Self {
        let first = scene.and_then(preset).or(preset("truck")).unwrap_or(&PRESETS[0]);
        let mut app = Self {
            session: Session::new((first.build)()),
            lab: None,
            holding: false,
            lab_drag: None,
            lab_open: false,
            camera: Camera {
                observer: fs_bodies::World::START.into(),
                sight: Default::default(),
                centre: V3::ZERO,
                scale: 50.0,
                size: [1.0, 1.0],
            },
            shown: Default::default(),
            selected: vec![],
            tool: Tool::Select,
            grip: None,
            panel: Some(Panel::Learn),
            lesson: None,
            learnt: BTreeSet::new(),
            line: Default::default(),
            files: Default::default(),
            notice: None,
            formula: String::new(),
            formula_wrong: None,
            enlarged: None,
            shelf: Vectors::default(),
            draft: Draft::default(),
            pointer: None,
            notebook: Notebook::default(),
            ask: Default::default(),
            catalog: Catalog::default(),
            #[cfg(not(target_arch = "wasm32"))]
            updates: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            shoot: None,
            find_law: None,
            fit: None,
            fitted: None,
            fresh: true,
            gesture: None,
            joining: false,
            drag: None,
            canvas: Rect::NOTHING,
            bar: Rect::NOTHING,
            targets: vec![],
            about: false,
            last_frame: None,
            #[cfg(target_arch = "wasm32")]
            keyboard: Default::default(),
        };
        app.open((first.build)());
        if let Some(entry) = scene.and_then(crate::lab::find) {
            app.open_lab(entry);
        } else if let Some(name) = scene.filter(|s| preset(s).is_none() && !s.is_empty()) {
            app.open_named(name);
        }
        app
    }

    /// What came after `#` in the address, or on the command line.
    fn open_named(&mut self, name: &str) {
        if let Some(script) = files::unpack(name) {
            return self.open_script(&script);
        }
        #[cfg(not(target_arch = "wasm32"))]
        match std::fs::read_to_string(name) {
            Ok(script) => self.open_script(&script),
            Err(e) => self.notice = Some(format!("{name} could not be opened: {e}")),
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.notice = Some("The scene in this link could not be read.".into());
        }
    }

    pub fn narrow(&self) -> bool {
        self.camera.size[0] < 620.0
    }

    /// Whether pictures are being taken for the catalog, which show no controls.
    pub fn shooting(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.shoot.is_some();
        #[cfg(target_arch = "wasm32")]
        false
    }

    /// In a narrow window an open panel takes the hotbar's place.
    pub fn shows_hotbar(&self) -> bool {
        !self.shooting() && !(self.narrow() && self.panel.is_some())
    }

    /// The height that controls leave free, and how far the middle of the view
    /// is above the middle of that. Both in points.
    pub fn free(&self) -> (f64, f64) {
        if self.shooting() {
            return (self.camera.size[1], 0.0);
        }
        let top = if self.narrow() { 115.0 } else { 0.0 };
        let bottom = if self.shows_hotbar() { 100.0 } else { 10.0 };
        let high = self.camera.size[1];
        ((high - top - bottom).max(0.4 * high), (top - bottom) / 2.0)
    }

    pub fn frame(&mut self, centre: V3, height: f64) {
        self.fit = Some((centre, height));
    }

    pub fn open(&mut self, scene: Scene) {
        (self.lab, self.enlarged) = (None, None);
        self.camera.observer = scene.view.clone();
        self.frame(scene.centre, scene.height);
        self.selected.clear();
        (self.tool, self.grip) = (Tool::Select, None);
        self.let_go();
        self.shown.scales = Default::default();
        self.shown.more_scales.clear();
        self.shown.trail = None;
        // Among many bodies that all turn about each other, the same arrow on
        // every one hides more than it shows. It can still be ticked.
        self.shown.fictitious = scene.looks.is_empty();
        self.session = Session::new(scene);
    }

    /// Anchor the camera. The view stays centred on the new anchor if the old
    /// centre would be out of sight.
    pub fn look_from(&mut self, observer: Observer) {
        if observer == self.camera.observer {
            return;
        }
        let world = self.session.world();
        let eye = Eye { session: &self.session, camera: &self.camera };
        let origin = |o: &Observer| match &o.anchor {
            Anchor::At(id) => eye.place(*id),
            group => world.position(group.clone()).by(self.camera.observer.clone()).value,
        };
        let half = self.camera.size[1].min(self.camera.size[0]) / 2.0 / self.camera.scale;
        let shift = self.camera.centre - origin(&observer);
        self.camera.centre = if shift.length() < half { shift } else { V3::ZERO };
        self.camera.observer = observer.clone();
        self.shown.scales = Default::default();
        self.shown.more_scales.clear();
        let system = self.session.books().system().clone();
        self.session.watch(system, observer);
    }

    /// A view that the scene offers.
    pub fn show_look(&mut self, look: &Look) {
        self.look_from(look.view.clone());
        self.frame(V3::ZERO, look.height);
        self.session.speed = look.speed;
        self.shown.trail = look.trail;
        // What the choices of speed are counted from.
        self.session.restyle(|s| s.speed = look.speed);
    }

    pub fn set_system(&mut self, system: System) {
        self.session.watch(system, self.camera.observer.clone());
    }

    pub fn delete_selected(&mut self) {
        let doomed = std::mem::take(&mut self.selected);
        if doomed.is_empty() {
            return;
        }
        let sees = |o: &Observer| match &o.anchor {
            Anchor::At(id) => doomed.contains(id),
            Anchor::CentreOfMass(s) => s.ids().iter().any(|i| doomed.contains(i)),
        };
        if sees(&self.camera.observer) {
            self.look_from(fs_bodies::World::START.into());
        }
        self.session.edit(|w| doomed.iter().for_each(|&id| w.remove(id)));
        self.session.restyle(|s| {
            s.decor.retain(|d| !doomed.contains(&d.anchor));
            s.observers.retain(|o| !doomed.contains(o));
            s.traced.retain(|o| !doomed.contains(o));
            s.looks.retain(|l| !sees(&l.view));
        });
        self.forget_vectors();
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        if self.lab.is_none() {
            crate::hotbar::keys(self, ctx);
        }
        let pressed = |k| ctx.input(|i| i.key_pressed(k));
        let shift = ctx.input(|i| i.modifiers.shift);
        // These carry their own modifiers, which may be up again by now.
        let chord = |with, key| ctx.input_mut(|i| i.consume_key(with, key));
        let command = egui::Modifiers::COMMAND;
        if pressed(Key::Space) {
            let on = !self.clock().playing();
            self.clock().play(on);
        }
        if self.lab.is_none() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Slash)) {
            // The key that opens the line should not be typed into it.
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == "/")));
            self.line.show();
        }
        let jump = if shift { 100 } else { 1 };
        if pressed(Key::ArrowRight) {
            let to = self.clock().step_number() + jump;
            self.clock().play(false);
            self.clock().seek(to);
        }
        if pressed(Key::ArrowLeft) {
            let to = self.clock().step_number().saturating_sub(jump);
            self.clock().play(false);
            self.clock().seek(to);
        }
        if chord(command | egui::Modifiers::SHIFT, Key::Z) || chord(command, Key::Y) {
            self.redo();
        }
        if chord(command, Key::Z) {
            self.undo();
        }
        if self.lab.is_none() && chord(command, Key::D) {
            self.duplicate();
        }
        if let Some(bench) = &mut self.lab {
            let another = ctx.input_mut(|i| i.consume_key(command, Key::D));
            let gone = pressed(Key::Delete) || pressed(Key::Backspace);
            if another || gone {
                bench.alter(true, |l| ((), if gone { l.remove() } else { l.make_another() }));
            }
        } else if pressed(Key::Delete) || pressed(Key::Backspace) {
            self.delete_selected();
        }
        if pressed(Key::Escape) && self.enlarged.is_none() {
            self.selected.clear();
            (self.tool, self.grip) = (Tool::Select, None);
        }
    }

    pub fn undo(&mut self) {
        self.clock().undo();
        self.forget_missing();
    }

    pub fn redo(&mut self) {
        self.clock().redo();
        self.forget_missing();
    }

    /// After undo or redo, let go of anything that is not there any more.
    pub fn forget_missing(&mut self) {
        if self.lab.is_some() {
            return;
        }
        let world = self.session.world();
        self.selected.retain(|&id| world.is_body(id));
        self.camera.observer = self.session.books().observer().clone();
        self.forget_vectors();
    }

    /// Vectors about objects that are gone go too.
    fn forget_vectors(&mut self) {
        let mut vectors = self.session.scene().vectors.clone();
        vectors.forget_missing(self.session.world());
        let there: Vec<Id> = self.session.world().body_ids().collect();
        self.session.restyle(|s| {
            s.vectors = vectors;
            s.arrows.retain(|a| there.contains(&a.1));
        });
    }

    /// Take in the size of the view, and fit a scene that was just opened. When a
    /// panel takes room or gives it back, what was in view stays in view.
    pub fn fit_view(&mut self, rect: Rect) {
        self.camera.size = [f64::from(rect.width()).max(1.0), f64::from(rect.height()).max(1.0)];
        let (high, off) = self.free();
        // Points for a scene that is one metre high.
        let room = high.min(self.camera.size[0] / WIDE);
        if let Some((centre, height)) = self.fit.take() {
            self.camera.scale = room / height;
            self.camera.centre = centre + V3::Y * (off / self.camera.scale);
        } else if let Some((old_room, old_off)) = self.fitted
            && (old_room, old_off) != (room, off)
        {
            let old = self.camera.scale;
            self.camera.scale *= room / old_room;
            self.camera.centre += V3::Y * (off / self.camera.scale - old_off / old);
        }
        self.fitted = Some((room, off));
    }

    /// Zoom about the pointer.
    pub fn wheel(&mut self, ui: &egui::Ui, at: [f64; 2]) {
        let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
        let factor = f64::from(pinch) * fs_core::math::exp(f64::from(scroll) * 0.004);
        if factor != 1.0 {
            self.camera.zoom(factor, at);
        }
    }

    /// The scene that is open, without the controls over it.
    pub fn scene(&mut self, ui: &mut egui::Ui) {
        if self.lab.is_some() { self.show_lab(ui) } else { self.canvas(ui) }
    }

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.fit_view(rect);
        let ppp = f64::from(ui.ctx().pixels_per_point());
        self.shown.since = ui.input(|i| f64::from(i.stable_dt)).min(0.1);
        let own = self.vectors();
        let picture = draw(&self.session, &self.camera, &mut self.shown, &own, &self.selected, ppp);
        (self.targets, self.canvas) = (picture.targets, rect);
        self.pointer(ui, rect, &response);
        if self.shown.scales.iter().chain(self.shown.more_scales.iter().map(|s| &s.1)).any(ArrowScale::busy) {
            ui.ctx().request_repaint();
        }
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, Shapes(picture.frame)));
        let painter = ui.painter_at(rect);
        for l in &picture.labels {
            text(&painter, rect, l);
        }
        rubber(self, &painter, rect, response.hover_pos().or(response.interact_pointer_pos()));
        handles::paint(self, &painter, rect);
        // A mouse shows beforehand what a click will add. A finger covers it.
        if let (Tool::Add(shape), Some(p), false) =
            (self.tool, response.hover_pos(), ui.input(|i| i.any_touches()))
        {
            crate::hotbar::ghost(self, &painter, shape, p);
        }
    }

    /// The topmost body at a point on screen.
    pub fn under(&self, q: [f64; 2]) -> Option<Id> {
        let away = |c: [f64; 2]| ((c[0] - q[0]) * (c[0] - q[0]) + (c[1] - q[1]) * (c[1] - q[1])).sqrt();
        // Small things are hard to hit, so a near miss counts for them.
        let hit = |t: &&(Id, [f64; 2], f64)| {
            let exact = || covers(self, t.0, self.camera.world_at(q), 3.0 / self.camera.scale);
            away(t.1) <= t.2 + 3.0 && (t.2 < 12.0 || exact())
        };
        // The last one drawn is on top.
        self.targets.iter().rev().find(hit).map(|t| t.0)
    }

    fn pointer(&mut self, ui: &egui::Ui, rect: Rect, response: &egui::Response) {
        let local = |p: Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
        if let Some(p) = response.hover_pos() {
            self.pointer = Some(self.camera.world_at(local(p)));
            self.wheel(ui, local(p));
            if self.gesture.is_none() && self.tool == Tool::Select {
                if let Some(kind) = self.handle_at(local(p)) {
                    ui.set_cursor_icon(handles::cursor(kind));
                } else if self.under(local(p)).is_some() {
                    ui.set_cursor_icon(egui::CursorIcon::Grab);
                }
            }
        }
        if response.drag_started_by(PointerButton::Primary)
            && let Some(p) = ui.input(|i| i.pointer.press_origin())
        {
            self.press(local(p));
        }
        if response.dragged() {
            match (&self.gesture, response.interact_pointer_pos()) {
                (Some(_), Some(p)) => self.pull(self.camera.world_at(local(p))),
                _ if self.joining => {}
                _ => {
                    let d = response.drag_delta();
                    self.camera.pan(f64::from(d.x), f64::from(d.y));
                }
            }
        }
        if response.drag_stopped() {
            self.let_go();
            if std::mem::take(&mut self.joining)
                && let Some(p) = response.interact_pointer_pos()
            {
                self.use_tool(self.camera.world_at(local(p)), self.under(local(p)));
            }
        }
        let Some(p) = response.interact_pointer_pos() else { return };
        let on = self.under(local(p));
        if response.double_clicked() && self.tool == Tool::Select {
            if let Some(id) = on {
                self.look_from(id.into());
            }
        } else if response.clicked() {
            match (self.tool, on) {
                (Tool::Select, Some(id)) => {
                    let add = ui.input(|i| i.modifiers.shift);
                    if !add {
                        self.selected.clear();
                    }
                    if let Some(i) = self.selected.iter().position(|&s| s == id) {
                        self.selected.remove(i);
                    } else {
                        self.selected.push(id);
                    }
                }
                (Tool::Select, None) => self.selected.clear(),
                (_, on) => self.use_tool(self.camera.world_at(local(p)), on),
            }
        }
        if response.secondary_clicked()
            && let Some(id) = on
        {
            self.selected = vec![id];
            self.panel = Some(Panel::Object);
        }
    }

    /// A drag begins here: on a handle, an object, or the empty scene.
    fn press(&mut self, q: [f64; 2]) {
        let r = self.camera.world_at(q);
        match self.tool {
            Tool::Select => {
                if let (Some(kind), &[id]) = (self.handle_at(q), self.selected.as_slice()) {
                    self.grab(id, kind, r);
                } else if let Some(id) = self.under(q) {
                    self.grab(id, Kind::Move, r);
                }
            }
            Tool::Join(Join::Spring | Join::Rod) if self.grip.is_none() => {
                self.use_tool(r, self.under(q));
                self.joining = true;
            }
            _ => {}
        }
    }
}

impl eframe::App for Fishsticks {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.keep(storage);
    }

    /// Only what was learnt and made is kept. Panels and menus start fresh.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let typing = ctx.memory(|m| m.focused());
        let (known, shelf) = (self.learnt.len(), self.shelf.clone());
        self.show(ui);
        // At once, since a phone may close the page without a word.
        if (self.learnt.len() > known || self.shelf != shelf)
            && let Some(storage) = frame.storage_mut()
        {
            self.keep(storage);
            storage.flush();
        }
        // Whatever fills the window, the scene or the catalog.
        crate::keyboard::open_in_time(&ctx, typing);
    }

    #[cfg(target_arch = "wasm32")]
    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        self.keyboard.follow(ctx, output.platform_output.ime.as_ref());
    }
}

impl Fishsticks {
    fn keep(&self, storage: &mut dyn eframe::Storage) {
        learn::store(&self.learnt, storage);
        vectors::store(&self.shelf, storage);
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let passed = self.last_frame.replace(now).map_or(0.0, |t| (now - t).as_secs_f64().min(0.25));
        // A narrow window needs its room for the scene.
        if std::mem::take(&mut self.fresh) && ui.available_width() < 700.0 {
            self.panel = None;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.shoot.is_some() {
            return crate::pictures::show(self, ui);
        }
        // The scene waits while the catalog is open.
        if self.catalog.open {
            return crate::catalog::show(self, ui);
        }
        self.keys(&ctx);
        match self.files.arrived() {
            Some(Ok(script)) => self.open_script(&script),
            Some(Err(e)) => self.notice = Some(e),
            None => {}
        }
        // Where drawing is slow, steps may take longer too, so that time is not lost.
        let most = Duration::from_secs_f64((0.5 * passed).max(0.009));
        let enough = || now.elapsed() > most;
        match &mut self.lab {
            Some(bench) => bench.advance(passed, enough),
            None => self.session.advance(passed, enough),
        }
        timeline::show(self, ui);
        panels::show(self, ui);
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.scene(ui));
        panels::floating(self, &ctx, self.canvas);
        if self.lab.is_none() {
            crate::hotbar::show(self, &ctx, self.canvas);
        }
        #[cfg(not(target_arch = "wasm32"))]
        crate::update::show(self, &ctx, self.canvas);
        crate::plots::enlarged(self, &ctx);
        if self.clock().playing() {
            ctx.request_repaint();
        } else {
            self.last_frame = None;
        }
    }
}

fn text(painter: &egui::Painter, rect: Rect, l: &Label) {
    let at = rect.min + Vec2::new(l.at[0], l.at[1]);
    if !rect.expand(40.0).contains(at) {
        return;
    }
    let font = FontId::proportional(if l.small { 11.5 } else { 13.0 });
    // A pale edge keeps text readable over lines.
    let pale = theme::ink(theme::PAPER.fade(0.85));
    for d in [Vec2::new(1.0, 0.0), Vec2::new(-1.0, 0.0), Vec2::new(0.0, 1.0), Vec2::new(0.0, -1.0)] {
        painter.text(at + d, Align2::CENTER_CENTER, &l.text, font.clone(), pale);
    }
    painter.text(at, Align2::CENTER_CENTER, &l.text, font, theme::ink(l.colour));
}

struct Shapes(Frame);

impl CallbackTrait for Shapes {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &ScreenDescriptor,
        _: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(r) = resources.get_mut::<Renderer>() {
            r.prepare(device, queue, &self.0);
        }
        vec![]
    }

    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(r) = resources.get::<Renderer>() {
            r.paint(pass);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_that_opens_hides_nothing_of_the_scene() {
        let mut app = Fishsticks::start(Some("truck"));
        let size = |w, h| Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
        for (whole, less) in [((1280.0, 744.0), (640.0, 744.0)), ((390.0, 788.0), (390.0, 300.0))] {
            app.panel = None;
            app.frame(V3::new(3.0, 1.0, 0.0), 8.0);
            app.fit_view(size(whole.0, whole.1));
            // Zoomed in by hand.
            app.camera.zoom(1.5, [100.0, 200.0]);
            let before = (app.camera.scale, app.camera.centre);
            app.panel = Some(Panel::Plots);
            app.fit_view(size(less.0, less.1));
            assert!(app.camera.scale < before.0);
            app.panel = None;
            app.fit_view(size(whole.0, whole.1));
            assert!((app.camera.scale / before.0 - 1.0).abs() < 1e-9);
            assert!((app.camera.centre - before.1).length() < 1e-9);
        }
    }
}
