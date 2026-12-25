//! Adding things by hand: bodies, and springs, rods and pins between them.
//! See docs/app/scene-editing.md.

use crate::app::Fishsticks;
use crate::sight::Eye;
use eframe::egui::{self, Ui};
use fs_bodies::{Force, NewBody, Solid, Surface, World};
use fs_core::math::turn;
use fs_core::{Anchor, Id, Observer, Spacetime, System, V3, v3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Select,
    Add(Shape),
    Join(Join),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Ball,
    Box,
    Beam,
    Disc,
    Hoop,
    Triangle,
    Hexagon,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Spring,
    Rod,
    Pin,
}

impl Shape {
    /// About half the width in metres, so that it looks the same at any zoom.
    pub fn size(self, scale: f64) -> f64 {
        round(22.0 / scale)
    }

    pub fn solid(self, size: f64) -> Solid {
        match self {
            Self::Ball => Solid::Sphere { radius: size },
            Self::Box => Solid::rectangle(2.0 * size, 2.0 * size),
            Self::Beam => Solid::rectangle(8.0 * size, 0.6 * size),
            Self::Disc => Solid::Disk { radius: size },
            Self::Hoop => Solid::Hoop { radius: size },
            Self::Triangle => Solid::regular(3, 1.2 * size),
            Self::Hexagon => Solid::regular(6, size),
        }
    }
}

impl Tool {
    pub fn name(self) -> String {
        match self {
            Self::Select => "Select".into(),
            Self::Add(s) => format!("{s:?}"),
            Self::Join(j) => format!("{j:?}"),
        }
    }

    /// What to do next, shown while the tool is in hand.
    pub fn hint(self, started: bool) -> Option<&'static str> {
        match self {
            Self::Select => None,
            Self::Add(_) => Some("Tap where it should go"),
            Self::Join(Join::Pin) => Some("Tap a point on an object. It can turn about the pin"),
            Self::Join(_) if started => Some("Now tap the other end"),
            Self::Join(_) => Some("Drag from one object to another, or from an empty place to hang it"),
        }
    }
}

/// One end of a join: a point that moves with a body, or with an anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    on: Id,
    local: V3,
}

/// Where a click at `r` lands on a body, for the camera's observer.
pub fn covers(app: &Fishsticks, id: Id, r: V3, slack: f64) -> bool {
    let world = app.session.world();
    let at = r - Eye { session: &app.session, camera: &app.camera }.place(id);
    match world.solid(id) {
        Solid::Plate { corners } => {
            let p = turn(at, -world.angle(id).by(app.camera.observer.clone()).value);
            corners.iter().zip(corners.iter().cycle().skip(1)).all(|(&a, &b)| {
                let side = b - a;
                fs_core::math::cross_z(side, p - a) >= -slack * side.length()
            })
        }
        solid => at.length() <= solid.reach() + slack,
    }
}

impl Fishsticks {
    /// A click with a tool in hand.
    pub fn use_tool(&mut self, r: V3, under: Option<Id>) {
        match self.tool {
            Tool::Select => {}
            Tool::Add(shape) => self.add_body(shape, r),
            Tool::Join(Join::Pin) => {
                let Some(top) = under else { return };
                let world = self.session.world();
                let below = world.body_ids().find(|&i| i != top && self.small(i) && covers(self, i, r, 0.0));
                let on = self.grip_at(r, Some(top), false);
                let to = self.grip_at(r, below, false);
                self.join(Join::Pin, on, to);
            }
            Tool::Join(kind) => {
                let grip = self.grip_at(r, under, true);
                match self.grip.take() {
                    None => self.grip = Some(grip),
                    Some(first) if first == grip => {}
                    Some(first) => self.join(kind, first, grip),
                }
            }
        }
    }

    /// Small enough to be a thing and not the ground.
    fn small(&self, id: Id) -> bool {
        self.session.world().solid(id).reach() * self.camera.scale < 4000.0
    }

    /// A point on a body, or fixed to whatever the camera is anchored to. With
    /// `snap`, a click near a body's centre means the centre.
    fn grip_at(&self, r: V3, under: Option<Id>, snap: bool) -> Grip {
        let world = self.session.world();
        let (anchor, origin) = self.edit_anchor();
        // An empty place moves with the camera's anchor. If that is painted on a
        // body, such as the ground on Earth, then with that body.
        let on = under.or_else(|| world.owner(anchor)).unwrap_or(anchor);
        let by = &self.camera.observer;
        if !world.is_body(on) {
            return Grip { on, local: turn(r - origin, world.axes_angle(by)) };
        }
        let away = r - world.position(on).by(by.clone()).value;
        if snap && under.is_some() && away.length() < 0.3 * world.solid(on).reach() + 4.0 / self.camera.scale
        {
            return Grip { on, local: V3::ZERO };
        }
        Grip { on, local: turn(away, -world.angle(on).by(by.clone()).value) }
    }

    /// Where a grip is for the camera's observer.
    pub fn grip_place(&self, g: Grip) -> V3 {
        let world = self.session.world();
        let by = self.camera.observer.clone();
        let angle =
            if world.is_body(g.on) { world.angle(g.on).by(by.clone()).value } else { -world.axes_angle(&by) };
        world.position(g.on).by(by).value + turn(g.local, angle)
    }

    fn join(&mut self, kind: Join, a: Grip, b: Grip) {
        let apart = (self.grip_place(a) - self.grip_place(b)).length();
        let world = self.session.world();
        let loose = |g: Grip| !world.is_body(g.on);
        // Both ends fixed to the same thing would hold nothing.
        if a.on == b.on || (loose(a) && loose(b)) || (kind != Join::Pin && apart == 0.0) {
            return;
        }
        let light = [a, b].iter().filter(|g| !loose(**g)).map(|g| world.mass(g.on)).fold(f64::MAX, f64::min);
        self.session.edit(|w| {
            let (a, b) = (hold(w, a), hold(w, b));
            w.add_force(match kind {
                // The lighter end swings about once a second.
                Join::Spring => Force::Spring { a, b, k: round(light * 40.0), rest: apart },
                Join::Rod => Force::Rod { a, b, length: apart },
                Join::Pin => Force::Pivot { a, b },
            });
        });
        self.selected = [a.on, b.on].into_iter().filter(|&i| self.small_body(i)).take(1).collect();
        self.tool = Tool::Select;
    }

    fn small_body(&self, id: Id) -> bool {
        self.session.world().is_body(id) && self.small(id)
    }

    /// An anchor that can be named in edits. A centre of mass cannot hold
    /// things, so its first member stands in.
    pub fn edit_anchor(&self) -> (Id, V3) {
        match &self.camera.observer.anchor {
            Anchor::At(id) => (*id, V3::ZERO),
            Anchor::CentreOfMass(s) => {
                let first = s.ids()[0];
                (first, self.session.world().position(first).by(self.camera.observer.clone()).value)
            }
        }
    }

    /// A new body starts at rest for the camera's observer.
    fn add_body(&mut self, shape: Shape, r: V3) {
        let solid = shape.solid(shape.size(self.camera.scale));
        let (anchor, origin) = self.edit_anchor();
        let turned = self.session.world().axes_angle(&self.camera.observer);
        let name = free_name(self.session.world(), &format!("{shape:?}"));
        let body = NewBody::new(&name, 1.0, solid).angle(turned);
        self.put(body, anchor, turn(r - origin, turned), V3::ZERO);
    }

    /// Another of the selected body, beside it and moving with it.
    pub fn duplicate(&mut self) {
        let &[id] = self.selected.as_slice() else { return };
        let w = self.session.world();
        if !self.small_body(id) || w.mass(id) == 0.0 {
            return;
        }
        let (anchor, _) = self.edit_anchor();
        let anchor = if anchor == id { World::START } else { anchor };
        let kind = w.name(id).trim_end_matches(|c: char| c.is_ascii_digit()).trim_end();
        let solid = w.solid(id).clone();
        let aside = V3::X * (2.05 * solid.reach());
        let start = Observer::at(World::START);
        let body =
            NewBody::new(&free_name(w, if kind.is_empty() { "Copy" } else { kind }), w.mass(id), solid)
                .charge(w.charge(id))
                .angle(w.angle(id).by(start.clone()).value)
                .omega(w.angular_velocity(id).by(start).value);
        let r = w.position(id).by(anchor).value + aside;
        let v = w.velocity(id).by(anchor).value;
        self.put(body, anchor, r, v);
    }

    fn put(&mut self, body: NewBody, anchor: Id, r: V3, v: V3) {
        let mut new = None;
        self.session.edit(|w| {
            let id = w.add(body, anchor, r, v);
            make_solid(w);
            w.make_room(id);
            new = Some(id);
        });
        let id = new.unwrap();
        let system = System::new(self.session.books().system().ids().iter().copied().chain([id]));
        self.set_system(system);
        self.session.restyle(|s| s.traced.push(id));
        self.selected = vec![id];
        self.tool = Tool::Select;
    }

    /// Nothing is here but the ground.
    pub fn nothing_yet(&self) -> bool {
        !self.session.world().body_ids().any(|i| self.small(i))
    }

    /// Something was dragged from the hotbar and let go here.
    pub fn drop_tool(&mut self, tool: Tool, at: egui::Pos2) {
        let q = [f64::from(at.x - self.canvas.left()), f64::from(at.y - self.canvas.top())];
        self.tool = tool;
        let under = self.under(q);
        self.use_tool(self.camera.world_at(q), under);
    }
}

/// What someone adds should not pass through what is there, unless the scene
/// already has things inside each other.
fn make_solid(w: &mut World) {
    let solid = |f: &Force| matches!(f, Force::Contact { between: None, .. } | Force::Collisions { .. });
    if w.forces().iter().any(solid) {
        return;
    }
    let mut trial = w.clone();
    if w.spacetime() != Spacetime::Galilean {
        trial.add_force(Force::Collisions { bounce: 1.0 });
        if !trial.overlaps() {
            *w = trial;
        }
        return;
    }
    let surface = Surface { bounce: 0.3, stick: 0.6, slide: 0.5 };
    trial.add_force(Force::Contact { between: None, surface });
    let floor = trial.forces().iter().any(|f| matches!(f, Force::Floor { .. }));
    if let Some(anchor) = trial.find("Ground").filter(|_| !floor) {
        trial.add_force(Force::Floor { anchor, normal: V3::Y, surface });
    }
    if !trial.overlaps() {
        *w = trial;
    }
}

/// Whether a body is a part of another, such as the wheel of a truck.
pub fn is_part(w: &World, id: Id) -> bool {
    let name = w.name(id);
    let (all, _) = w.joined(id);
    all.iter().any(|&i| i != id && name.strip_prefix(w.name(i)).is_some_and(|rest| rest.starts_with(' ')))
}

fn hold(w: &mut World, g: Grip) -> Id {
    if g.local == V3::ZERO && w.is_body(g.on) {
        g.on
    } else if w.is_body(g.on) {
        let name = free_name(w, &format!("{} point", w.name(g.on)));
        w.add_marker(&name, g.on, g.local)
    } else {
        let name = free_name(w, "Hook");
        w.add_free(&name, g.on, g.local, V3::ZERO)
    }
}

fn free_name(w: &World, kind: &str) -> String {
    (1..).map(|n| format!("{kind} {n}")).find(|name| w.find(name).is_none()).unwrap()
}

/// To two digits, so that new things have readable sizes.
fn round(x: f64) -> f64 {
    let unit = fs_core::math::pow(10.0, f64::from(fs_core::math::log10_floor(x.abs()) - 1));
    (x / unit).round() * unit
}

/// Springs, rods and pins on a body, with their numbers to change.
pub fn joins(app: &mut Fishsticks, ui: &mut Ui, id: Id) {
    let world = app.session.world();
    let mine: Vec<(usize, Force)> = world
        .forces()
        .iter()
        .enumerate()
        .filter(|(_, f)| match f {
            Force::Spring { a, b, .. } | Force::Rod { a, b, .. } | Force::Pivot { a, b } => {
                [a, b].into_iter().any(|&e| e == id || world.owner(e) == Some(id))
            }
            _ => false,
        })
        .map(|(i, f)| (i, f.clone()))
        .collect();
    if mine.is_empty() {
        return;
    }
    ui.separator();
    ui.label(egui::RichText::new("Joined by").strong());
    let mut change: Option<(usize, Option<Force>)> = None;
    for (i, mut f) in mine {
        ui.horizontal(|ui| {
            let mut changed = false;
            let mut field = |ui: &mut Ui, v: &mut f64, unit: &str| {
                let step = v.abs().max(1e-3) * 0.01;
                changed |=
                    ui.add(egui::DragValue::new(v).speed(step).range(0.0..=1e40).suffix(unit)).changed();
            };
            match &mut f {
                Force::Spring { k, rest, .. } => {
                    ui.label("Spring");
                    field(ui, k, " N/m");
                    field(ui, rest, " m");
                }
                Force::Rod { length, .. } => {
                    ui.label(format!("Rod, {}", crate::format::quantity(*length, "m")));
                }
                _ => {
                    ui.label("Pin");
                }
            }
            if changed {
                change = Some((i, Some(f.clone())));
            }
            if ui.small_button("Remove").clicked() {
                change = Some((i, None));
            }
        });
    }
    match change {
        Some((i, Some(f))) => app.session.edit(|w| w.forces_mut()[i] = f),
        Some((i, None)) => app.session.edit(|w| {
            w.remove_force(i);
        }),
        None => {}
    }
}

/// The line from the first end to the pointer.
pub fn rubber(app: &Fishsticks, painter: &egui::Painter, rect: egui::Rect, pointer: Option<egui::Pos2>) {
    let (Some(g), Some(p)) = (app.grip, pointer) else { return };
    let at = app.camera.to_screen(app.grip_place(g));
    let from = rect.min + egui::Vec2::new(at[0] as f32, at[1] as f32);
    let stroke = egui::Stroke::new(2.0, crate::theme::GREEN);
    painter.extend(egui::Shape::dashed_line(&[from, p], stroke, 6.0, 4.0));
    painter.circle_filled(from, 4.0, crate::theme::GREEN);
}

/// A body's angle and turning speed as this observer finds them.
pub fn spin(app: &mut Fishsticks, ui: &mut Ui, id: Id) {
    let w = app.session.world();
    let (mut angle, mut omega) =
        (w.angle(id).by(Observer::at(id)).value, w.angular_velocity(id).by(Observer::at(id)).value);
    let solid = w.solid(id).clone();
    if w.inertia(id) == 0.0 {
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Turned");
        let a = ui.add(
            egui::DragValue::new(&mut angle)
                .speed(0.01)
                .suffix(" rad")
                .max_decimals(3)
                .custom_formatter(crate::format::field),
        );
        let b = ui.add(
            egui::DragValue::new(&mut omega)
                .speed(0.01)
                .suffix(" rad/s")
                .max_decimals(3)
                .custom_formatter(crate::format::field),
        );
        if a.changed() || b.changed() {
            app.session.edit(|w| w.set_angle(id, angle, omega));
        }
    });
    let mut reach = solid.reach();
    let step = reach * 0.01;
    ui.horizontal(|ui| {
        ui.label("Size");
        let drag = egui::DragValue::new(&mut reach).speed(step).range(1e-12..=1e12);
        if ui.add(drag.suffix(" m")).on_hover_text("From the centre to the farthest point").changed() {
            let by = reach / solid.reach();
            let by = v3(by, by, 1.0);
            let bigger = crate::handles::stretched(&solid, by);
            app.session.edit(|w| {
                w.resize(id, bigger, by, V3::ZERO);
            });
        }
    });
}

/// Bounce and friction of everything that can touch.
pub fn surfaces(app: &mut Fishsticks, ui: &mut Ui) {
    let world = app.session.world();
    if world.spacetime() != Spacetime::Galilean {
        return;
    }
    ui.separator();
    ui.label(egui::RichText::new("Surfaces").strong());
    let mut change = None;
    let mut any = false;
    for (i, force) in world.forces().iter().enumerate() {
        let (name, mut surface) = match force {
            Force::Contact { between: None, surface } => ("Objects".to_owned(), *surface),
            Force::Contact { between: Some((a, b)), surface } => {
                (format!("{} and {}", world.name(*a), world.name(*b)), *surface)
            }
            Force::Floor { anchor, surface, .. } => (format!("Floor on {}", world.name(*anchor)), *surface),
            _ => continue,
        };
        any = true;
        ui.label(egui::RichText::new(name).small());
        ui.horizontal(|ui| {
            let mut changed = false;
            let mut field = |ui: &mut Ui, name: &str, v: &mut f64, most: f64, hint: &str| {
                let drag = egui::DragValue::new(v)
                    .speed(0.01)
                    .range(0.0..=most)
                    .prefix(name)
                    .max_decimals(3)
                    .custom_formatter(crate::format::field);
                changed |= ui.add(drag).on_hover_text(hint).changed();
            };
            let Surface { bounce, stick, slide } = &mut surface;
            field(ui, "bounce ", bounce, 1.0, "Speed apart over speed together");
            field(ui, "stick ", stick, 100.0, "Coefficient of static friction");
            field(ui, "slide ", slide, 100.0, "Coefficient of kinetic friction");
            // Sliding friction above the static kind would hold a body that it moves.
            *slide = slide.min(*stick);
            if changed {
                let mut force = force.clone();
                if let Force::Contact { surface: old, .. } | Force::Floor { surface: old, .. } = &mut force {
                    *old = surface;
                }
                change = Some((i, force));
            }
        });
    }
    if !any {
        ui.label("Objects pass through each other here.");
    }
    let ground = world.find("Ground");
    if !any && ui.button("Make them solid").clicked() {
        let surface = Surface { bounce: 0.3, stick: 0.6, slide: 0.5 };
        app.session.edit(|w| {
            w.add_force(Force::Contact { between: None, surface });
            if let Some(anchor) = ground {
                w.add_force(Force::Floor { anchor, normal: V3::Y, surface });
            }
        });
    } else if let Some((i, force)) = change {
        app.session.edit(|w| w.forces_mut()[i] = force);
    }
}
