//! Moving, resizing, turning and throwing one object with the pointer. Every
//! change starts from the world as it was when the pointer went down, so
//! dragging back undoes it, and one undo takes back the whole gesture.
//! See docs/app/scene-editing.md.

use crate::app::Fishsticks;
use crate::canvas::{AHEAD, ArrowScale};
use crate::icons::Icon;
use crate::sight::Eye;
use crate::{format, theme};
use eframe::egui::{Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Stroke, Vec2};
use fs_bodies::{Solid, World};
use fs_core::math::{PI, TAU, atan2, turn};
use fs_core::{Anchor, Axes, Id, Spacetime, V3, v3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Move,
    /// A corner: which way it lies, as (±1, ±1). The size changes evenly.
    Corner(V3),
    /// A side of a plate: one of its dimensions changes.
    Side(V3),
    /// Its handle is on this side, the upper one when the turn begins.
    Turn(V3),
    Throw,
}

pub struct Gesture {
    id: Id,
    kind: Kind,
    start: World,
    /// Where the pointer took hold, for the camera's observer.
    from: V3,
    begun: bool,
    /// The number that is being changed.
    note: String,
}

/// A handle and where it is, in points from the corner of the view.
type Handle = (Kind, [f64; 2]);

/// Space between an object and its handles.
const PAD: f64 = 9.0;
/// How near the pointer has to be. Fingers are wide.
const NEAR: f64 = 14.0;

/// An object's own box: middle of the object, its angle, and its lowest and
/// highest corner.
struct Frame {
    r: V3,
    angle: f64,
    low: V3,
    high: V3,
}

fn frame(app: &Fishsticks, id: Id) -> Frame {
    let world = app.session.world();
    let r = Eye { session: &app.session, camera: &app.camera }.place(id);
    match world.solid(id) {
        Solid::Plate { corners } => Frame {
            r,
            angle: world.angle(id).by(app.camera.observer.clone()).value,
            low: corners.iter().copied().reduce(V3::min).unwrap_or_default(),
            high: corners.iter().copied().reduce(V3::max).unwrap_or_default(),
        },
        round => {
            let half = v3(round.reach(), round.reach(), 0.0);
            Frame { r, angle: 0.0, low: -half, high: half }
        }
    }
}

/// The largest of 1, 2 or 5 times a power of ten that is at most `x`.
fn neat(x: f64) -> f64 {
    let ten = fs_core::math::pow(10.0, f64::from(fs_core::math::log10_floor(x)));
    [5.0, 2.0, 1.0].into_iter().find(|n| n * ten <= x).unwrap_or(1.0) * ten
}

fn snapped(x: f64, step: f64) -> f64 {
    (x / step).round() * step
}

impl Fishsticks {
    /// The object that has handles now.
    fn handled(&self) -> Option<Id> {
        let &[id] = self.selected.as_slice() else { return None };
        let w = self.session.world();
        let eye = Eye { session: &self.session, camera: &self.camera };
        let fits = w.is_body(id)
            && w.mass(id) > 0.0
            && w.solid(id).reach() > 0.0
            && w.solid(id).reach() * self.camera.scale < 4000.0;
        let idle = self.tool == crate::make::Tool::Select && !self.session.playing;
        (fits && idle && !eye.distorted(id)).then_some(id)
    }

    fn handles(&self) -> Vec<Handle> {
        let Some(id) = self.handled() else { return vec![] };
        let f = frame(self, id);
        let scale = self.camera.scale;
        let plate = self.session.world().solid(id).round().is_none();
        let size = (f.high - f.low) * scale;
        let middle = (f.high + f.low) * 0.5;
        // Something tiny still gets handles that can be told apart.
        let half = v3((size.x / 2.0 + PAD).max(20.0), (size.y / 2.0 + PAD).max(20.0), 0.0) / scale;
        let at = |x: f64, y: f64| {
            self.camera.to_screen(f.r + turn(middle + v3(half.x * x, half.y * y, 0.0), f.angle))
        };
        let (wide, high) = (size.x > 36.0, size.y > 36.0);
        let mut all = vec![];
        if !plate || wide == high {
            for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
                all.push((Kind::Corner(v3(x, y, 0.0)), at(x, y)));
            }
        }
        if plate {
            if size.y > 56.0 || wide && !high {
                all.extend([1.0, -1.0].map(|x| (Kind::Side(v3(x, 0.0, 0.0)), at(x, 0.0))));
            }
            if size.x > 56.0 || high && !wide {
                all.extend([1.0, -1.0].map(|y| (Kind::Side(v3(0.0, y, 0.0)), at(0.0, y))));
            }
            let sides = [V3::Y, V3::X, -V3::X, -V3::Y];
            let up = |w: &V3| turn(*w, f.angle).y;
            // A little better is not enough to change sides while rounding decides.
            let top = sides.into_iter().reduce(|a, b| if up(&b) > up(&a) + 1e-6 { b } else { a });
            let way = match self.gesture.as_ref().map(|g| g.kind) {
                Some(Kind::Turn(way)) => way,
                _ => top.unwrap_or(V3::Y),
            };
            let out = 27.0 / scale;
            all.push((Kind::Turn(way), at(way.x * (1.0 + out / half.x), way.y * (1.0 + out / half.y))));
        }
        if let Some(at) = self.throw_handle(id, &f, half) {
            all.push((Kind::Throw, at));
        }
        all
    }

    /// Beside the object, or at the tip of its arrow once that is outside.
    fn throw_handle(&self, id: Id, f: &Frame, half: V3) -> Option<[f64; 2]> {
        let Anchor::At(anchor) = self.camera.observer.anchor else { return None };
        if anchor == id || self.camera.observer.axes != Axes::Fixed {
            return None;
        }
        let scale = self.camera.scale;
        let v = Eye { session: &self.session, camera: &self.camera }.velocity(id);
        let arrows = &self.shown.scales[0];
        let tip = if self.shown.hold { v * arrows.now } else { arrows.arrow(v) } / scale;
        let side = turn(V3::X, f.angle);
        let reach = half.x * side.x.abs() + half.y * side.y.abs();
        if self.shown.velocity && tip.length() > reach + 14.0 / scale {
            return Some(self.camera.to_screen(f.r + tip));
        }
        // The turning handle is above, so this one is to the right.
        Some(self.camera.to_screen(f.r + v3(reach + 27.0 / scale, 0.0, 0.0)))
    }

    pub fn handle_at(&self, q: [f64; 2]) -> Option<Kind> {
        let away = |c: [f64; 2]| ((c[0] - q[0]) * (c[0] - q[0]) + (c[1] - q[1]) * (c[1] - q[1])).sqrt();
        let near = self.handles().into_iter().map(|h| (away(h.1), h.0)).filter(|h| h.0 < NEAR);
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|h| h.1)
    }

    /// Take hold of an object or one of its handles. False if it cannot be
    /// moved, because the camera moves with it.
    pub fn grab(&mut self, id: Id, kind: Kind, from: V3) -> bool {
        let world = self.session.world();
        if kind == Kind::Move
            && matches!(&self.camera.observer.anchor, Anchor::At(a) if world.owner(*a) == Some(id))
        {
            return false;
        }
        self.session.playing = false;
        let start = self.session.world().clone();
        if kind == Kind::Throw {
            self.shown.velocity = true;
            if self.shown.scales[0].now == 0.0
                || start.velocity(id).by(self.camera.observer.clone()).value == V3::ZERO
            {
                let natural = AHEAD * self.camera.scale * self.session.speed;
                self.shown.scales[0] = ArrowScale::of(natural);
            }
            self.shown.hold = true;
        }
        self.selected = vec![id];
        self.gesture = Some(Gesture { id, kind, start, from, begun: false, note: String::new() });
        true
    }

    /// The pointer moved to `r` while it holds something.
    pub fn pull(&mut self, r: V3) {
        let Some(mut g) = self.gesture.take() else { return };
        let mut world = g.start.clone();
        let done = self.change(&mut g, &mut world, r);
        if done && world != *self.session.world() {
            if !g.begun {
                self.session.keep_for_undo();
                g.begun = true;
            }
            self.session.adjust(|w| *w = world);
        }
        self.gesture = Some(g);
    }

    fn change(&self, g: &mut Gesture, w: &mut World, r: V3) -> bool {
        let by = &self.camera.observer;
        let id = g.id;
        let axes = w.axes_angle(by);
        let shift = r - g.from;
        let step = neat(5.0 / self.camera.scale);
        let centre = w.position(id).by(by.clone()).value;
        match g.kind {
            Kind::Move => w.carry(id, turn(g.from - centre, axes), turn(shift, axes)),
            Kind::Turn(_) => {
                let way = |p: V3| atan2(p.y - centre.y, p.x - centre.x);
                let now = w.angle(id).by(by.clone()).value;
                let mut to = now + way(r) - way(g.from);
                let eighth = PI / 12.0;
                if (to - snapped(to, eighth)).abs() < 0.06 {
                    to = snapped(to, eighth);
                }
                let shown = (to - TAU * (to / TAU).round()) * 180.0 / PI;
                g.note = format!("{}°", format::number(shown.round() + 0.0));
                w.twist(id, to - now)
            }
            Kind::Throw => {
                let Anchor::At(anchor) = by.anchor else { return false };
                let per = self.shown.scales[0].now / self.camera.scale;
                let mut v = w.velocity(id).by(by.clone()).value + shift / per;
                let step = neat(5.0 / self.shown.scales[0].now);
                let speed = snapped(v.length(), step);
                v = if speed < 2.0 * step { V3::ZERO } else { v.normalize() * speed };
                if let Spacetime::Minkowski { c } = w.spacetime()
                    && speed > 0.99 * c
                {
                    v = v.normalize() * (0.99 * c);
                }
                w.throw(id, anchor, turn(v, axes));
                let real = w.velocity(id).by(by.clone()).value.length();
                g.note = format::quantity(if real < 1e-9 * step { 0.0 } else { real }, "m/s");
                true
            }
            Kind::Corner(way) | Kind::Side(way) => {
                let solid = w.solid(id).clone();
                let f = {
                    let round = solid.round().map(|r| v3(r, r, 0.0));
                    let ends = |c: &Vec<V3>| {
                        let low = c.iter().copied().reduce(V3::min).unwrap_or_default();
                        (low, c.iter().copied().reduce(V3::max).unwrap_or_default())
                    };
                    match (&solid, round) {
                        (Solid::Plate { corners }, _) => ends(corners),
                        (_, Some(half)) => (-half, half),
                        _ => return false,
                    }
                };
                let angle = if solid.round().is_some() { 0.0 } else { w.angle(id).by(by.clone()).value };
                let pull = turn(shift, -angle);
                let size = f.1 - f.0;
                // How far across, along the way this handle goes.
                let diagonal = v3(size.x * way.x, size.y * way.y, 0.0);
                let grown = 1.0 + pull.dot(diagonal) / diagonal.length_squared();
                let old = if way.x != 0.0 { size.x } else { size.y };
                let new = snapped(old * grown, step).max(step);
                let by = if new == snapped(old, step) { 1.0 } else { new / old };
                let grow = |on: f64| if on != 0.0 { by } else { 1.0 };
                let scale = v3(grow(way.x), grow(way.y), 1.0);
                // The opposite corner or side stays where it is.
                let pick = |w: f64, low: f64, high: f64| match w {
                    w if w > 0.0 => low,
                    w if w < 0.0 => high,
                    _ => 0.0,
                };
                let held = v3(pick(way.x, f.0.x, f.1.x), pick(way.y, f.0.y, f.1.y), 0.0);
                let centre = v3(held.x * (1.0 - scale.x), held.y * (1.0 - scale.y), 0.0);
                let metres = |x: f64| format::quantity(snapped(x, step * 0.01), "m");
                g.note = match solid.round() {
                    Some(r) => format!("radius {}", metres(r * by)),
                    None => format!("{} × {}", metres(size.x * scale.x), metres(size.y * scale.y)),
                };
                w.resize(id, stretched(&solid, scale), scale, turn(centre, angle + axes))
            }
        }
    }

    pub fn let_go(&mut self) {
        self.gesture = None;
        self.shown.hold = false;
    }
}

/// A round thing stays round: it follows the x scale.
pub fn stretched(solid: &Solid, by: V3) -> Solid {
    match solid {
        Solid::Point => Solid::Point,
        Solid::Sphere { radius } => Solid::Sphere { radius: radius * by.x },
        Solid::Disk { radius } => Solid::Disk { radius: radius * by.x },
        Solid::Hoop { radius } => Solid::Hoop { radius: radius * by.x },
        Solid::Plate { corners } => {
            Solid::Plate { corners: corners.iter().map(|c| v3(c.x * by.x, c.y * by.y, 0.0)).collect() }
        }
    }
}

pub fn cursor(kind: Kind) -> CursorIcon {
    match kind {
        Kind::Move | Kind::Turn(_) | Kind::Throw => CursorIcon::Grab,
        Kind::Corner(_) => CursorIcon::ResizeNwSe,
        Kind::Side(w) if w.x != 0.0 => CursorIcon::ResizeHorizontal,
        Kind::Side(_) => CursorIcon::ResizeVertical,
    }
}

pub fn paint(app: &Fishsticks, painter: &Painter, rect: Rect) {
    let point = |p: [f64; 2]| rect.min + Vec2::new(p[0] as f32, p[1] as f32);
    let note = |at: Pos2, text: &str| {
        let galley = painter.layout_no_wrap(text.to_owned(), FontId::proportional(13.0), Color32::WHITE);
        let back = Align2::CENTER_BOTTOM.anchor_size(at, galley.size()).expand2(Vec2::new(7.0, 3.0));
        let back = back.translate(Vec2::new(0.0, (rect.top() + 6.0 - back.top()).max(0.0)));
        painter.rect_filled(back, 7.0, theme::DARK);
        painter.galley(back.min + Vec2::new(7.0, 3.0), galley, Color32::WHITE);
    };
    let held = app.gesture.as_ref().map(|g| g.kind);
    for (kind, at) in app.handles() {
        // While one is in use the others are only in the way.
        if held.is_some_and(|h| h != kind) {
            continue;
        }
        let at = point(at);
        match kind {
            Kind::Turn(_) | Kind::Throw => {
                let (icon, colour) = match kind {
                    Kind::Throw => (Icon::Arrows, theme::ink(theme::VELOCITY)),
                    _ => (Icon::Turn, theme::INK),
                };
                painter.circle(at, 10.5, theme::CARD, Stroke::new(1.5, colour));
                icon.paint(painter, Rect::from_center_size(at, Vec2::splat(14.0)), colour, colour);
            }
            _ => {
                painter.circle(at, 5.0, Color32::WHITE, Stroke::new(2.0, theme::GREEN));
            }
        }
    }
    if let Some(g) = &app.gesture
        && !g.note.is_empty()
    {
        let f = frame(app, g.id);
        let up = f.low.length().max(f.high.length()) * app.camera.scale + 44.0;
        let at = app.camera.to_screen(f.r);
        note(point([at[0], at[1] - up]), &g.note);
    }
}
