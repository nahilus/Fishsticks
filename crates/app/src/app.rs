//! The window: what is open, what is selected, and what the pointer does.

use crate::camera::Camera;
use crate::canvas::{ArrowScale, Label, draw};
use crate::console::{Arrow, CommandLine};
use crate::files::{self, Files};
use crate::learn::Running;
use crate::make::{Grip, Tool, covers, rubber};
use crate::sight::Eye;
use crate::{panels, theme, timeline};
use eframe::egui::{self, Align2, FontId, Key, PointerButton, Pos2, Rect, Sense, Vec2};
use egui_wgpu::{CallbackResources, CallbackTrait, ScreenDescriptor};
use fs_core::{Anchor, Id, Observer, System, V3};
use fs_render::{Frame, Renderer};
use fs_scene::{PRESETS, Scene, preset};
use fs_session::Session;
use web_time::{Duration, Instant};

/// What is drawn on top of the bodies.
pub struct Shown {
    pub grid: bool,
    pub names: bool,
    pub paths: bool,
    pub velocity: bool,
    pub momentum: bool,
    pub acceleration: bool,
    pub forces: bool,
    /// Accelerations that come only from the observer's own motion.
    pub fictitious: bool,
    pub clocks: bool,
    pub scales: [ArrowScale; 5],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Learn,
    Laws,
    Energy,
    Plots,
    Object,
}

pub struct Fishsticks {
    pub session: Session,
    pub camera: Camera,
    pub shown: Shown,
    pub selected: Vec<Id>,
    pub tool: Tool,
    /// The first end of a spring or rod, while the second is being chosen.
    pub grip: Option<Grip>,
    pub panel: Option<Panel>,
    pub lesson: Option<Running>,
    pub line: CommandLine,
    pub files: Files,
    /// Something the person should know, until they close it.
    pub notice: Option<String>,
    /// What is typed in the plot panel, and what is wrong with it.
    pub formula: String,
    pub formula_wrong: Option<String>,
    /// Arrows asked for by formula.
    pub arrows: Vec<Arrow>,
    /// Where the pointer last was, for the camera's observer.
    pub pointer: Option<V3>,
    pub open_law: Option<&'static str>,
    /// The camera still has to be fitted to the scene, once the size is known.
    fit: Option<(V3, f64)>,
    /// A body being dragged, and where on it the pointer holds.
    held: Option<(Id, V3)>,
    last_frame: Option<Instant>,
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
        let first = scene.and_then(preset).or(preset("truck")).unwrap_or(&PRESETS[0]);
        let mut app = Self {
            session: Session::new((first.build)()),
            camera: Camera {
                observer: fs_bodies::World::START.into(),
                sight: Default::default(),
                centre: V3::ZERO,
                scale: 50.0,
                size: [1.0, 1.0],
            },
            shown: Shown {
                grid: true,
                names: true,
                paths: true,
                velocity: true,
                momentum: false,
                acceleration: false,
                forces: false,
                fictitious: true,
                clocks: true,
                scales: Default::default(),
            },
            selected: vec![],
            tool: Tool::Select,
            grip: None,
            panel: Some(Panel::Learn),
            lesson: None,
            line: Default::default(),
            files: Default::default(),
            notice: None,
            formula: String::new(),
            formula_wrong: None,
            arrows: vec![],
            pointer: None,
            open_law: None,
            fit: None,
            held: None,
            last_frame: None,
        };
        app.open((first.build)());
        if let Some(name) = scene.filter(|s| preset(s).is_none() && !s.is_empty()) {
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

    pub fn frame(&mut self, centre: V3, height: f64) {
        self.fit = Some((centre, height));
    }

    pub fn open(&mut self, scene: Scene) {
        self.camera.observer = scene.view.clone();
        self.frame(scene.centre, scene.height);
        self.selected.clear();
        self.arrows.clear();
        (self.tool, self.grip) = (Tool::Select, None);
        self.shown.scales = Default::default();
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
        let system = self.session.books().system().clone();
        self.session.watch(system, observer);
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
        });
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let pressed = |k| ctx.input(|i| i.key_pressed(k));
        let (command, shift) = ctx.input(|i| (i.modifiers.command, i.modifiers.shift));
        if pressed(Key::Space) {
            self.session.playing = !self.session.playing;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Slash)) {
            // The key that opens the line should not be typed into it.
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(t) if t == "/")));
            self.line.show();
        }
        let jump = if shift { 100 } else { 1 };
        if pressed(Key::ArrowRight) {
            self.session.playing = false;
            self.session.seek(self.session.step_number() + jump);
        }
        if pressed(Key::ArrowLeft) {
            self.session.playing = false;
            self.session.seek(self.session.step_number().saturating_sub(jump));
        }
        if command && pressed(Key::Z) {
            if shift {
                self.session.redo()
            } else {
                self.session.undo()
            }
            self.forget_missing();
        }
        if pressed(Key::Delete) || pressed(Key::Backspace) {
            self.delete_selected();
        }
        if pressed(Key::Escape) {
            self.selected.clear();
            (self.tool, self.grip) = (Tool::Select, None);
        }
    }

    /// After undo or redo, let go of anything that is not there any more.
    pub fn forget_missing(&mut self) {
        let world = self.session.world();
        self.selected.retain(|&id| world.is_body(id));
        self.arrows.retain(|a| world.is_body(a.on));
        self.camera.observer = self.session.books().observer().clone();
    }

    fn canvas(&mut self, ui: &mut egui::Ui) -> Rect {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        self.camera.size = [f64::from(rect.width()).max(1.0), f64::from(rect.height()).max(1.0)];
        if let Some((centre, height)) = self.fit.take() {
            self.camera.centre = centre;
            // Leave room for the controls, and fit narrow screens too.
            self.camera.scale = (self.camera.size[1] / height).min(self.camera.size[0] / (height * WIDE));
        }
        let ppp = f64::from(ui.ctx().pixels_per_point());
        let picture =
            draw(&self.session, &self.camera, &mut self.shown, &mut self.arrows, &self.selected, ppp);
        self.pointer(ui, rect, &response, &picture.targets);
        ui.painter().add(egui_wgpu::Callback::new_paint_callback(rect, Shapes(picture.frame)));
        for l in &picture.labels {
            text(ui.painter(), rect, l);
        }
        rubber(self, ui.painter(), rect, response.hover_pos());
        rect
    }

    /// The topmost body at a point on screen.
    fn under(&self, targets: &[(Id, [f64; 2], f64)], q: [f64; 2]) -> Option<Id> {
        let away = |c: [f64; 2]| ((c[0] - q[0]) * (c[0] - q[0]) + (c[1] - q[1]) * (c[1] - q[1])).sqrt();
        // Small things are hard to hit, so a near miss counts for them.
        let hit = |t: &&(Id, [f64; 2], f64)| {
            let exact = || covers(self, t.0, self.camera.world_at(q), 3.0 / self.camera.scale);
            away(t.1) <= t.2 + 3.0 && (t.2 < 12.0 || exact())
        };
        // The last one drawn is on top.
        targets.iter().rev().find(hit).map(|t| t.0)
    }

    fn pointer(
        &mut self,
        ui: &egui::Ui,
        rect: Rect,
        response: &egui::Response,
        targets: &[(Id, [f64; 2], f64)],
    ) {
        let local = |p: Pos2| [f64::from(p.x - rect.left()), f64::from(p.y - rect.top())];
        if let Some(p) = response.hover_pos() {
            self.pointer = Some(self.camera.world_at(local(p)));
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let factor = f64::from(pinch) * fs_core::math::exp(f64::from(scroll) * 0.004);
            if factor != 1.0 {
                self.camera.zoom(factor, local(p));
            }
        }
        if response.drag_started_by(PointerButton::Primary) && self.tool == Tool::Select {
            let start = ui.input(|i| i.pointer.press_origin());
            if let Some((id, p)) = start.and_then(|p| Some((self.under(targets, local(p))?, p)))
                && !self.session.playing
            {
                let r = Eye { session: &self.session, camera: &self.camera }.place(id);
                self.held = Some((id, r - self.camera.world_at(local(p))));
                self.selected = vec![id];
                self.session.keep_for_undo();
            }
        }
        if response.dragged() {
            match (self.held, response.interact_pointer_pos()) {
                (Some((id, grip)), Some(p)) => {
                    let to = self.camera.world_at(local(p)) + grip;
                    self.move_to(id, to);
                }
                _ => {
                    let d = response.drag_delta();
                    self.camera.pan(f64::from(d.x), f64::from(d.y));
                }
            }
        }
        if response.drag_stopped() {
            self.held = None;
        }
        let Some(p) = response.interact_pointer_pos() else { return };
        if response.double_clicked() {
            if let Some(id) = self.under(targets, local(p)) {
                self.look_from(id.into());
            }
        } else if response.clicked() {
            match (self.tool, self.under(targets, local(p))) {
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
            && let Some(id) = self.under(targets, local(p))
        {
            self.selected = vec![id];
            self.panel = Some(Panel::Object);
        }
    }

    fn move_to(&mut self, id: Id, r: V3) {
        let (anchor, origin) = self.edit_anchor();
        let turned = self.session.world().axes_angle(&self.camera.observer);
        if anchor != id {
            self.session.adjust(|w| w.place(id, anchor, fs_core::math::turn(r - origin, turned)));
        }
    }
}

impl eframe::App for Fishsticks {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let now = Instant::now();
        let passed = self.last_frame.replace(now).map_or(0.0, |t| (now - t).as_secs_f64().min(0.1));
        self.keys(&ctx);
        match self.files.arrived() {
            Some(Ok(script)) => self.open_script(&script),
            Some(Err(e)) => self.notice = Some(e),
            None => {}
        }
        self.session.advance(passed, || now.elapsed() > Duration::from_millis(9));
        timeline::show(self, ui);
        panels::show(self, ui);
        let canvas =
            egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| self.canvas(ui)).inner;
        panels::floating(self, &ctx, canvas);
        if self.session.playing {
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
