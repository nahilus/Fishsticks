//! Sound in a room, seen from above. Speakers, listeners, walls and cold air are
//! dragged in, moved about, and dragged out again.

use super::fine::{FINER, Picture, Recipe};
use super::{HIGH, LOW, label, pressure, slide, toggle};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::theme;
use bytemuck::Zeroable;
use eframe::egui::{
    self, Color32, ColorImage, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, Ui, Vec2,
};
use fs_core::math::{PI, TAU};
use fs_core::{V3, v3};
use fs_laws::Verdict;
use fs_laws::waves::RoomBooks;
use fs_render::Look;
use fs_waves::{Ear, Pocket, Room, Sheet, Speaker, Wall};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

const SIZE: [f64; 2] = [12.0, 7.5];
const CELLS: usize = 240;
/// Every speaker is also played alone to check that sounds add up, so there are
/// not too many.
const MOST_SPEAKERS: usize = 4;
const MOST_EARS: usize = 4;
/// Length of an arrow for each m/s.
const ARROW: f64 = 0.007;
/// Where an arrow begins, from the middle of what moves.
const TAIL: f64 = 0.3;
/// Of the ambulance: 216 km/h, so that the waves crowd visibly.
const SPEED: f64 = 60.0;
/// 100 degrees below zero, against 20 above.
const COLD: f64 = 173.15 / 293.15;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Item {
    Speaker(usize),
    /// The tip of its velocity arrow.
    SpeakerArrow(usize),
    Ear(usize),
    EarArrow(usize),
    Pocket(usize),
    Wall(usize),
    WallEnd(usize, bool),
}

pub struct Hall {
    sheet: Sheet,
    books: RoomBooks,
    /// Speakers and listeners can move, and there are arrows to say how.
    moving: bool,
    recipe: Recipe,
    held: Option<Item>,
    /// From the middle of what is held to where the pointer took it.
    grip: V3,
    fresh: bool,
    /// Whom everything is relative to: the air, a speaker or a listener.
    look: usize,
    /// How loud it has been lately for each listener, in Pa.
    level: [f64; MOST_EARS],
    fine: bool,
    able: Arc<AtomicBool>,
    picture: Option<TextureHandle>,
}

impl Clone for Hall {
    fn clone(&self) -> Self {
        Self {
            sheet: self.sheet.clone(),
            books: self.books.clone(),
            recipe: self.recipe.clone(),
            able: self.able.clone(),
            // A copy draws its own.
            picture: None,
            ..*self
        }
    }
}

fn speaker(at: V3, frequency: f64, begin: f64) -> Speaker {
    Speaker { start: at, velocity: V3::ZERO, frequency, begin, flow: 1e-3, radius: 0.2 }
}

impl Hall {
    fn new(room: Room, moving: bool, ears: &[(V3, V3)]) -> Self {
        let mut sheet = Sheet::new(room, CELLS);
        ears.iter().for_each(|&(at, u)| sheet.listen(at, u));
        Self {
            books: RoomBooks::open(&sheet, !moving),
            recipe: vec![(0, sheet.room().clone())],
            sheet,
            moving,
            held: None,
            grip: V3::ZERO,
            fresh: false,
            look: 0,
            level: [0.0; MOST_EARS],
            fine: false,
            able: Arc::default(),
            picture: None,
        }
    }

    pub fn siren() -> Self {
        let mut room = Room::empty(SIZE);
        room.speakers
            .push(Speaker { velocity: v3(SPEED, 0.0, 0.0), ..speaker(v3(-2.6, 0.0, 0.0), 400.0, 0.0) });
        Self::new(room, true, &[(v3(4.2, -0.9, 0.0), V3::ZERO), (v3(-4.4, -0.9, 0.0), V3::ZERO)])
    }

    pub fn speakers() -> Self {
        let mut room = Room::empty(SIZE);
        room.speakers =
            vec![speaker(v3(-3.0, 1.0, 0.0), 500.0, 0.0), speaker(v3(-3.0, -1.0, 0.0), 500.0, 0.0)];
        Self::new(room, false, &[(v3(1.5, 0.0, 0.0), V3::ZERO)])
    }

    /// An ambulance that has left comes round again from the other side.
    fn come_round(&mut self) {
        let (t, [w, _]) = (self.sheet.time(), self.inside());
        let gone = |s: &Speaker| s.at(t).x.abs() > w + 0.3 && s.at(t).x * s.velocity.x > 0.0;
        if !self.sheet.room().speakers.iter().any(gone) {
            return;
        }
        self.sheet.change(|m| {
            for s in m.speakers.iter_mut().filter(|s| gone(s)) {
                let at = s.at(t);
                *s = s.put(v3(-(w + 0.2) * at.x.signum(), at.y, 0.0), s.velocity, t);
            }
        });
        self.note();
    }

    /// How loud it is for a listener, where 1 is as loud as one speaker nearby.
    fn loudness(&self, ear: usize) -> f64 {
        self.level[ear] / self.full()
    }

    /// After a change by hand. The books begin again, and so do the listeners.
    fn note(&mut self) {
        self.sheet.listen_anew();
        let step = self.sheet.step_number();
        self.recipe.retain(|r| r.0 < step);
        self.recipe.push((step, self.sheet.room().clone()));
        self.books = RoomBooks::open(&self.sheet, !self.moving);
    }

    /// Where the chosen observer is, relative to the air.
    fn origin(&self) -> V3 {
        let (t, room) = (self.sheet.time(), self.sheet.room());
        let speakers = room.speakers.len();
        match self.look {
            0 => V3::ZERO,
            i if i <= speakers => room.speakers[i - 1].at(t),
            i => self.sheet.ears.get(i - 1 - speakers).map_or(V3::ZERO, |e| e.at(t)),
        }
    }

    /// The part of the room without the edge that takes in sound.
    fn inside(&self) -> [f64; 2] {
        let edge = self.sheet.room().sponge();
        SIZE.map(|s| s / 2.0 - edge)
    }

    fn tip(at: V3, velocity: V3) -> V3 {
        let way = if velocity == V3::ZERO { V3::X } else { velocity.normalize() };
        at + way * TAIL + velocity * ARROW
    }

    /// What is at a place relative to the air. Small things first.
    fn find(&self, r: V3, reach: f64) -> Option<(Item, V3)> {
        let (t, room) = (self.sheet.time(), self.sheet.room());
        let near = |at: V3, size: f64| (r - at).length() < size + reach;
        let speakers = || room.speakers.iter().enumerate().map(|(i, s)| (i, s.at(t), s.velocity));
        let ears = || self.sheet.ears.iter().enumerate().map(|(i, e)| (i, e.at(t), e.velocity));
        if self.moving {
            for (i, at, u) in speakers() {
                if near(Self::tip(at, u), 0.0) {
                    return Some((Item::SpeakerArrow(i), Self::tip(at, u)));
                }
            }
            for (i, at, u) in ears() {
                if near(Self::tip(at, u), 0.0) {
                    return Some((Item::EarArrow(i), Self::tip(at, u)));
                }
            }
        }
        if let Some((i, at, _)) = speakers().find(|s| near(s.1, 0.2)) {
            return Some((Item::Speaker(i), at));
        }
        if let Some((i, at, _)) = ears().find(|e| near(e.1, 0.15)) {
            return Some((Item::Ear(i), at));
        }
        for (i, w) in room.walls.iter().enumerate() {
            for (first, end) in [(true, w.a), (false, w.b)] {
                if near(end, 0.05) {
                    return Some((Item::WallEnd(i, first), end));
                }
            }
            if w.away(r) < w.thick / 2.0 + reach / 2.0 {
                return Some((Item::Wall(i), (w.a + w.b) / 2.0));
            }
        }
        let pocket = room.pockets.iter().position(|p| (r - p.at).length() < p.radius);
        pocket.map(|i| (Item::Pocket(i), room.pockets[i].at))
    }

    /// Put what is held at `r`.
    fn move_to(&mut self, item: Item, r: V3) {
        let (t, v) = (self.sheet.time(), self.sheet.room().air.speed());
        let half = SIZE.map(|s| s / 2.0 - 0.1);
        let kept = v3(r.x.clamp(-half[0], half[0]), r.y.clamp(-half[1], half[1]), 0.0);
        let speed = |at: V3, most: f64| {
            let pull = r - at;
            let size = ((pull.length() - TAIL) / ARROW).clamp(0.0, most);
            // Standing still is easy to find again.
            if size < 12.0 { V3::ZERO } else { pull.normalize() * size }
        };
        match item {
            Item::Speaker(i) => {
                self.sheet.change(|m| m.speakers[i] = m.speakers[i].put(kept, m.speakers[i].velocity, t))
            }
            Item::SpeakerArrow(i) => self.sheet.change(|m| {
                let at = m.speakers[i].at(t);
                m.speakers[i] = m.speakers[i].put(at, speed(at, 1.8 * v), t);
            }),
            Item::Ear(i) => {
                let e = &mut self.sheet.ears[i];
                *e = Ear::put(kept, e.velocity, t);
            }
            Item::EarArrow(i) => {
                let e = &mut self.sheet.ears[i];
                let at = e.at(t);
                *e = Ear::put(at, speed(at, 0.9 * v), t);
            }
            Item::Pocket(i) => self.sheet.change(|m| m.pockets[i].at = kept),
            Item::Wall(i) => self.sheet.change(|m| {
                let w = &mut m.walls[i];
                let shift = kept - (w.a + w.b) / 2.0;
                (w.a, w.b) = (w.a + shift, w.b + shift);
            }),
            Item::WallEnd(i, first) => self.sheet.change(|m| {
                let w = &mut m.walls[i];
                *(if first { &mut w.a } else { &mut w.b }) = kept;
            }),
        }
        self.note();
    }

    /// Something was dragged out of the room, and is gone.
    fn drop_out(&mut self, item: Item) {
        match item {
            Item::Speaker(i) => self.sheet.change(|m| _ = m.speakers.remove(i)),
            Item::Ear(i) => drop(self.sheet.ears.remove(i)),
            Item::Pocket(i) => self.sheet.change(|m| _ = m.pockets.remove(i)),
            Item::Wall(i) => self.sheet.change(|m| _ = m.walls.remove(i)),
            _ => return,
        }
        // The observer may have been the one that left.
        self.look = 0;
        self.note();
    }

    /// The pressure that has most of its colour: that of a wave some way from
    /// its speaker, so louder tones do not only look louder for their pitch.
    fn full(&self) -> f64 {
        let room = self.sheet.room();
        let one = |s: &Speaker| {
            let w = TAU * s.frequency;
            let near = (2.0 / (PI * w / room.air.speed() * 2.5)).sqrt();
            room.air.density * w * s.flow / 4.0 * near
        };
        room.speakers.iter().map(one).fold(0.02, f64::max)
    }
}

impl Lab for Hall {
    fn about(&self) -> &str {
        if self.moving {
            "An ambulance drives past two people, seen from above and slowed down. You see the sound of its siren: \
             red is higher pressure, blue is lower. Pull the arrows to set how fast each moves through the air."
        } else {
            "Two speakers play the same note, seen from above and slowed down. Red is higher pressure, blue is \
             lower. Walk the person around to find the quiet places. Drag things out of the room to remove them."
        }
    }
    fn step(&mut self) {
        if self.moving && self.held.is_none() {
            self.come_round();
        }
        self.sheet.step();
        self.books.enter();
        // It fades over a few waves, so that it does not flicker.
        let fade = 1.0 - (self.sheet.step_size() / 5e-3).min(1.0);
        for (level, e) in self.level.iter_mut().zip(&self.sheet.ears) {
            *level = (*level * fade).max(e.now().abs());
        }
    }
    fn step_size(&self) -> f64 {
        self.sheet.step_size()
    }
    fn step_number(&self) -> u64 {
        self.sheet.step_number()
    }
    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }
    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        self.books.check(&self.sheet, accuracy)
    }
    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        const NAMES: [&str; MOST_EARS] = ["Listener 1", "Listener 2", "Listener 3", "Listener 4"];
        let ears = &self.sheet.ears;
        let heard = |(i, name)| (name, ears.get(i).map_or(f64::NAN, Ear::now), "Pa");
        NAMES.into_iter().enumerate().map(heard).collect()
    }
    fn view(&self) -> (V3, f64) {
        (v3(0.0, 0.0, 0.0), 5.8)
    }
    fn speed(&self) -> f64 {
        0.006
    }

    fn observer(&self) -> &str {
        const SPEAKERS: [&str; MOST_SPEAKERS] = ["Ambulance", "Ambulance 2", "Ambulance 3", "Ambulance 4"];
        const EARS: [&str; MOST_EARS] = ["Listener 1", "Listener 2", "Listener 3", "Listener 4"];
        let speakers = self.sheet.room().speakers.len();
        match self.look {
            0 => "Air",
            i if i <= speakers => SPEAKERS[i - 1],
            i => EARS[i - 1 - speakers],
        }
    }
    fn observers(&self) -> Vec<String> {
        let mut all = vec!["Air".to_owned()];
        if self.moving {
            let speakers = 1..=self.sheet.room().speakers.len();
            all.extend(speakers.map(|i| if i == 1 { "Ambulance".into() } else { format!("Ambulance {i}") }));
            all.extend((1..=self.sheet.ears.len()).map(|i| format!("Listener {i}")));
        }
        all
    }
    fn look_from(&mut self, index: usize) {
        self.look = index;
    }
    fn stage(&mut self, step: &fs_session::Step) {
        if let Some(i) = step.view.as_ref().and_then(|v| self.observers().iter().position(|o| o == v)) {
            self.look = i;
        }
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let (t, room) = (self.sheet.time(), self.sheet.room());
        let (at, words) = if self.moving {
            let s = room.speakers.first()?;
            (Self::tip(s.at(t), s.velocity), "Pull this arrow to drive faster or slower.")
        } else {
            (self.sheet.ears.first()?.at(t), "Walk me around. Can you find a quiet spot?")
        };
        Some((camera.to_screen(at - self.origin()), words))
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        vec![
            if self.moving { (Icon::Ambulance, "Ambulance") } else { (Icon::Speaker, "Speaker") },
            (Icon::Person, "Someone who listens"),
            (Icon::Wall, "Wall"),
            (Icon::Cold, "Cold air, in which sound is slower"),
        ]
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        let (t, r) = (self.sheet.time(), camera.world_at(at) + self.origin());
        if (0..2).any(|i| r[i].abs() > SIZE[i] / 2.0) {
            return Edit::None;
        }
        match slot {
            0 if self.sheet.room().speakers.len() < MOST_SPEAKERS => {
                let f = self.sheet.room().speakers.first().map_or(500.0, |s| s.frequency);
                self.sheet.change(|m| m.speakers.push(speaker(r, f, t)));
                self.look = 0;
            }
            1 if self.sheet.ears.len() < MOST_EARS => self.sheet.listen(r, V3::ZERO),
            2 => {
                let up = V3::Y;
                self.sheet.change(|m| m.walls.push(Wall { a: r - up, b: r + up, thick: 0.15 }));
            }
            3 => self.sheet.change(|m| m.pockets.push(Pocket { at: r, radius: 1.0, warmth: COLD })),
            _ => return Edit::None,
        }
        self.note();
        Edit::New
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        ui.horizontal_wrapped(|ui| {
            let closed = self.sheet.room().closed;
            if toggle(ui, Icon::Room, "Hard walls all around, so that the sound echoes", closed) {
                self.sheet.change(|m| m.closed = !closed);
                self.note();
                edit = Edit::New;
            }
            if self.able.load(Ordering::Relaxed) {
                let hint = format!("A picture {FINER} times finer, from the graphics card");
                if toggle(ui, Icon::Fine, &hint, self.fine) {
                    self.fine = !self.fine;
                }
            }
            if let Some(first) = self.sheet.room().speakers.first() {
                let mut f = first.frequency;
                let slid = slide(ui, Icon::Frequency, "Frequency", &mut f, 150.0..=600.0, "Hz");
                if slid != Edit::None {
                    let t = self.sheet.time();
                    self.sheet.change(|m| m.speakers.iter_mut().for_each(|s| *s = s.tuned(f, t)));
                    self.note();
                    edit = slid;
                }
            }
        });
        edit
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let r = touch.at + self.origin();
        match touch.phase {
            Phase::Down => {
                let found = self.find(r, touch.reach);
                self.held = found.map(|f| f.0);
                self.grip = found.map_or(V3::ZERO, |f| r - f.1);
                self.fresh = true;
                found.map(|_| Edit::None)
            }
            Phase::Move => {
                let item = self.held?;
                self.move_to(item, r - self.grip);
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Up => {
                let item = self.held.take()?;
                let out = (0..2).any(|i| (r - self.grip)[i].abs() > SIZE[i] / 2.0);
                if self.fresh || !out {
                    return Some(Edit::None);
                }
                self.drop_out(item);
                Some(Edit::More)
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let origin = self.origin();
        let at = |r: V3| {
            let p = camera.to_screen(r - origin);
            rect.min + Vec2::new(p[0] as f32, p[1] as f32)
        };
        let scale = camera.scale as f32;
        let corner = v3(SIZE[0] / 2.0, SIZE[1] / 2.0, 0.0);
        let all = Rect::from_two_pos(at(-corner), at(corner));
        self.draw_sound(painter, rect, all, camera);

        let (t, room) = (self.sheet.time(), self.sheet.room().clone());
        // Paper over the edge that takes in sound, which is not part of the room.
        let [w, h] = self.inside();
        let inside = Rect::from_two_pos(at(v3(-w, -h, 0.0)), at(v3(w, h, 0.0)));
        let paper = theme::ink(theme::PAPER);
        let big = all.expand(2.0);
        for edge in [
            Rect::from_min_max(big.min, Pos2::new(big.max.x, inside.min.y)),
            Rect::from_min_max(Pos2::new(big.min.x, inside.max.y), big.max),
            Rect::from_min_max(big.min, Pos2::new(inside.min.x, big.max.y)),
            Rect::from_min_max(Pos2::new(inside.max.x, big.min.y), big.max),
        ] {
            if room.closed {
                break;
            }
            painter.rect_filled(edge, 0.0, paper);
        }
        let border = if room.closed { Stroke::new(6.0, theme::INK) } else { Stroke::new(1.0, theme::EDGE) };
        painter.rect_stroke(inside, 0.0, border, egui::StrokeKind::Outside);

        for p in &room.pockets {
            let tint = Color32::from_rgb(0x4B, 0xB3, 0xC4);
            let edge = Stroke::new(2.0, tint);
            painter.circle(at(p.at), p.radius as f32 * scale, tint.gamma_multiply(0.18), edge);
            let celsius = p.warmth * 293.15 - 273.15;
            let text = format!("{celsius:.0} °C").replace('-', "−");
            label(painter, at(p.at), &text, theme::INK);
        }
        for w in &room.walls {
            painter.line_segment([at(w.a), at(w.b)], Stroke::new(w.thick as f32 * scale, theme::INK));
            for end in [w.a, w.b] {
                painter.circle_filled(at(end), w.thick as f32 / 2.0 * scale, theme::INK);
            }
        }
        for s in &room.speakers {
            let (middle, r) = (at(s.at(t)), (s.radius as f32 * scale).max(9.0));
            painter.circle(middle, r, theme::YELLOW, Stroke::new(1.5, theme::INK));
            let inner = Rect::from_center_size(middle, Vec2::splat(1.3 * r));
            if self.moving {
                Icon::Ambulance.paint(painter, inner.expand(2.0), theme::INK, theme::CARD);
            } else {
                Icon::Speaker.paint(painter, inner, theme::INK, theme::INK);
            }
            if self.moving {
                arrow(painter, at(s.at(t)), at(Self::tip(s.at(t), s.velocity)), s.velocity.length());
            }
        }
        for (i, e) in self.sheet.ears.iter().enumerate() {
            let middle = at(e.at(t));
            painter.circle(middle, 14.0, theme::CARD, Stroke::new(1.5, theme::INK));
            let inner = Rect::from_center_size(middle, Vec2::splat(17.0));
            Icon::Person.paint(painter, inner, theme::INK, theme::YELLOW);
            if self.moving {
                arrow(painter, middle, at(Self::tip(e.at(t), e.velocity)), e.velocity.length());
                if let Some(f) = e.frequency() {
                    let own = room.speakers.first().map_or(f, |s| s.frequency);
                    let word = match f / own {
                        x if x > 1.02 => "higher",
                        x if x < 0.98 => "lower",
                        _ => "the same",
                    };
                    tag(painter, middle + Vec2::new(0.0, 28.0), &format!("hears {f:.0} Hz, {word}"));
                }
            } else {
                loudness_bars(painter, middle + Vec2::new(0.0, -20.0), self.loudness(i));
            }
        }
    }
}

/// A velocity relative to the air, with a knob to pull.
fn arrow(painter: &Painter, middle: Pos2, tip: Pos2, speed: f64) {
    let ink = theme::ink(theme::VELOCITY);
    if speed == 0.0 {
        painter.circle(tip, 4.0, theme::CARD, Stroke::new(2.0, ink));
        return;
    }
    let way = (tip - middle).normalized();
    painter.arrow(middle + way * 13.0, tip - middle - way * 13.0, Stroke::new(3.0, ink));
    tag(painter, tip + Vec2::new(0.0, -22.0), &format!("{speed:.0} m/s"));
}

/// Five bars over someone's head, and a word.
fn loudness_bars(painter: &Painter, foot: Pos2, loud: f64) {
    let word = match loud {
        x if x < 0.3 => "quiet",
        x if x < 0.85 => "soft",
        _ => "loud",
    };
    tag(painter, foot + Vec2::new(0.0, -34.0), word);
    for i in 0..5u8 {
        let tall = 6.0 + 3.5 * f32::from(i);
        let left = foot + Vec2::new(-19.0 + 8.0 * f32::from(i), 0.0);
        let bar = Rect::from_min_max(left - Vec2::new(0.0, tall), left + Vec2::new(6.0, 0.0));
        let on = loud * 3.2 > f64::from(i) + 0.4;
        let ink = Stroke::new(1.0, theme::INK);
        painter.rect(bar, 1.5, if on { theme::GREEN } else { theme::CARD }, ink, egui::StrokeKind::Middle);
    }
}

/// Words that stay readable on top of the sound.
fn tag(painter: &Painter, at: Pos2, text: &str) {
    let galley = painter.layout_no_wrap(text.into(), egui::FontId::proportional(13.0), theme::INK);
    let around = Rect::from_center_size(at, galley.size() + Vec2::new(8.0, 3.0));
    let around = crate::lab::kept_in(around, painter.clip_rect().shrink(4.0), at);
    painter.rect_filled(around, 5.0, theme::CARD.gamma_multiply(0.85));
    painter.galley(around.center() - galley.size() / 2.0, galley, theme::INK);
}

impl Hall {
    fn draw_sound(&mut self, painter: &Painter, rect: Rect, all: Rect, camera: &Camera) {
        let (full, [nx, ny]) = (self.full(), self.sheet.cells());
        // Pictures go from the top down, and the grid from the bottom up.
        let dot = |c: usize| {
            if self.sheet.is_solid(c) {
                theme::ink(theme::PAPER)
            } else {
                pressure(self.sheet.pressure(c) / full)
            }
        };
        let dots = (0..ny).rev().flat_map(|j| (0..nx).map(move |i| j * nx + i)).map(dot).collect();
        let image = ColorImage::new([nx, ny], dots);
        let picture = match &mut self.picture {
            Some(p) => {
                p.set(image, TextureOptions::LINEAR);
                &*p
            }
            empty => empty.insert(painter.ctx().load_texture("sound", image, TextureOptions::LINEAR)),
        };
        let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        painter.add(Shape::image(picture.id(), all, whole, Color32::WHITE));
        let look = Look {
            corner: [all.left() - rect.left(), all.bottom() - rect.top()],
            cell: (self.sheet.dx() * camera.scale) as f32,
            size: [rect.width(), rect.height()],
            ..Look::zeroed()
        };
        let look = look.colours(LOW, theme::PAPER, HIGH);
        let ask = Picture {
            recipe: self.recipe.clone(),
            step: self.sheet.step_number(),
            cells: nx as u32,
            look,
            full,
            wanted: self.fine,
            able: self.able.clone(),
        };
        painter.add(egui_wgpu::Callback::new_paint_callback(rect, ask));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(h: &mut Hall, from: V3, to: V3) -> Vec<Edit> {
        let touch = |phase, at| Touch { phase, at, reach: 0.1 };
        let all = [touch(Phase::Down, from), touch(Phase::Move, to), touch(Phase::Up, to)];
        all.into_iter().map(|t| h.touch(t).expect("something is there")).collect()
    }

    #[test]
    fn things_can_be_moved_and_dragged_out() {
        let mut h = Hall::speakers();
        let edits = drag(&mut h, v3(-3.0, 1.0, 0.0), v3(-2.0, 2.0, 0.0));
        assert_eq!(edits, [Edit::None, Edit::New, Edit::None]);
        assert_eq!(h.sheet.room().speakers[0].start, v3(-2.0, 2.0, 0.0));
        drag(&mut h, v3(-2.0, 2.0, 0.0), v3(-9.0, 2.0, 0.0));
        drag(&mut h, v3(1.5, 0.0, 0.0), v3(0.0, 6.0, 0.0));
        assert_eq!((h.sheet.room().speakers.len(), h.sheet.ears.len()), (1, 0));
        assert!(h.touch(Touch { phase: Phase::Down, at: v3(3.0, 2.0, 0.0), reach: 0.1 }).is_none());
    }

    #[test]
    fn there_is_a_quiet_spot_to_find() {
        let hear = |y: f64| {
            let mut h = Hall::speakers();
            drag(&mut h, v3(1.5, 0.0, 0.0), v3(1.5, y, 0.0));
            (0..1500).for_each(|_| h.step());
            h.loudness(0)
        };
        let all: Vec<f64> = (0..=12).map(|i| hear(f64::from(i) * 0.2)).collect();
        assert!(all[0] > 0.85 && all.iter().any(|l| *l < 0.3), "{all:.2?}");
    }

    #[test]
    fn the_ambulance_comes_round_again() {
        let mut h = Hall::siren();
        let end = (0.25 / h.step_size()) as usize;
        let mut seen = 0;
        for _ in 0..end {
            h.step();
            let x = h.sheet.room().speakers[0].at(h.sheet.time()).x;
            assert!(x.abs() < 6.0);
            seen += usize::from(x < 0.0 && h.sheet.time() > 0.12);
        }
        assert!(seen > 0);
        for v in h.laws(1e-3) {
            assert_ne!(v.state(), fs_laws::State::Broken, "{v:?}");
        }
    }

    #[test]
    fn an_arrow_sets_the_speed_through_the_air_for_any_observer() {
        for look in [0, 1] {
            let mut h = Hall::siren();
            (0..200).for_each(|_| h.step());
            h.look_from(look);
            let (o, s) = (h.origin(), h.sheet.room().speakers[0]);
            let at = s.at(h.sheet.time());
            let tip = Hall::tip(at, s.velocity) - o;
            drag(&mut h, tip, at - o + V3::Y * (TAIL + 200.0 * ARROW));
            let now = h.sheet.room().speakers[0];
            assert!((now.velocity - V3::Y * 200.0).length() < 1e-6, "{:?}", now.velocity);
            assert!((now.at(h.sheet.time()) - at).length() < 1e-9, "it goes on from where it is");
        }
    }

    /// The recipe is all that the graphics card gets.
    #[test]
    fn the_recipe_gives_the_same_sound() {
        let mut h = Hall::speakers();
        (0..60).for_each(|_| h.step());
        drag(&mut h, v3(-3.0, 1.0, 0.0), v3(-2.0, 2.0, 0.0));
        (0..60).for_each(|_| h.step());
        let mut again = Sheet::new((*h.recipe[0].1).clone(), CELLS);
        for step in 0..120 {
            if let Some((_, room)) = h.recipe.iter().find(|r| r.0 == step) {
                again.change(|m| *m = (**room).clone());
            }
            again.step();
        }
        assert_eq!(again.digest(), h.sheet.digest());
    }
}
