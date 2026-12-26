//! Slits that move while light goes through, so that it carries a dark ring.

use super::colour::{name, pure, shown};
use super::round::Round;
use super::{CHALK, FAINT, Paper, Slide, boxed, handle, words};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::theme;
use crate::waves::{slide, toggle};
use eframe::egui::{Align2, Color32, Painter, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{TAU, cos, exp, sin};
use fs_core::{V3, v3};
use fs_fields::flat::{Filling, Flat, Glow};
use fs_laws::{Verdict, check_flat};
use fs_optics::Printer;
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

const UM: f64 = 1e-6;
const CELL: f64 = 0.05 * UM;
const CELLS: [usize; 2] = [360, 240];
const LAYER: usize = 30;
const LAMP: f64 = 1.9 * UM;
/// The shutter is three cells thick, around this place.
const WALL: f64 = 4.0 * UM;
const COLUMNS: Range<usize> = 79..82;
/// Width over which the wall goes from shut to open. A sharper edge would send
/// out waves too short for the grid.
const SOFT: f64 = 0.6 * UM;
/// How much more open the wall can get in a step. A hand changes the ring at
/// once, and a wall that jumps leaves ripples as small as the grid's cells.
const FASTEST: f64 = 0.1;
/// Least light between one ring and the next.
const GAP: f64 = 3.0 * UM;
const RADII: [f64; 2] = [1.6 * UM, 2.6 * UM];
/// The scene opens this many steps after the lamp was lit. Light then fills the
/// view, and half of the first ring is written.
const LEAD: u64 = 560;
/// The mean over time takes in every so many steps.
const SAMPLE: u64 = 4;

/// From this much faster on, flashes would come about a second apart.
const HASTE: f64 = 4.0;
/// Brightness between the flashes, over that in a flash.
const DIM: f64 = 0.3;

/// What an eye keeps of the latest flash. This is only about the picture, and runs
/// on the watcher's clock, in seconds.
#[derive(Clone, Copy, Debug, Default)]
struct Afterglow {
    flash: u32,
    /// Since that flash, and from the one before it.
    since: f64,
    between: Option<f64>,
    /// The watcher asked for fast time.
    haste: bool,
}

impl Afterglow {
    /// Flashes closer together than this melt into steady light. A picture that
    /// flickers faster than about three times a second can cause a seizure, so
    /// that is never shown.
    const MELTS: f64 = 1.0;
    /// The same when the watcher asked for fast time, as a slow computer may not
    /// keep up.
    const MELTS_IN_HASTE: f64 = 3.0;

    /// Time went on, and this many flashes have been.
    fn pass(&mut self, seconds: f64, flashes: u32) {
        self.since += seconds;
        if flashes > self.flash {
            let first = self.flash == 0;
            let between = (!first).then_some(self.since);
            *self = Self { flash: flashes, since: 0.0, between, ..*self };
        } else if flashes < self.flash {
            // Someone went back in time.
            *self = Self { flash: flashes, since: f64::INFINITY, between: None, ..*self };
        }
    }

    fn melted(&self) -> bool {
        let melts = if self.haste { Self::MELTS_IN_HASTE } else { Self::MELTS };
        self.between.is_some_and(|b| b < melts) && self.since < 2.0 * melts
    }

    /// From 1 in the flash to 0 long after it.
    fn left(&self) -> f64 {
        if self.melted() { 1.0 } else { exp(-(self.since - 0.4).max(0.0) / 0.6) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    /// Rings that fly in dim light, and a strobe that flashes once for each, when
    /// it is where the one before it was.
    Strobe,
    /// How bright each place is right now.
    Bright,
    /// Crests and troughs.
    Waves,
    /// The mean over time, as an eye takes it.
    Eye,
}

#[derive(Clone)]
pub struct Ring {
    flat: Rc<Flat>,
    printer: Printer,
    /// How open the wall is at each height.
    open: Rc<Vec<f64>>,
    /// How far light had gone when the middle of the first ring was written.
    first: f64,
    /// Sum of the brightness since the last change by hand, and its samples.
    seen: Rc<(Vec<f64>, u32)>,
    /// Brightness at the latest flash, and flashes since the last change by hand.
    flash: Rc<(Vec<f64>, u32)>,
    shown: Shown,
    glow: Afterglow,
    /// How much faster time runs. All copies share it, as it is about watching.
    pace: Rc<Cell<f64>>,
    /// Whether time runs, and when the picture was last drawn.
    runs: bool,
    drawn: Option<f64>,
    picture: Slide,
    held: bool,
    fresh: bool,
}

pub fn dark_ring() -> Box<dyn Lab> {
    boxed(Rings { wall: Ring::new(), round: None, around: false, steps: 0 })
}

/// The scene: one wall whose slits move, or slits all around that do not. The
/// one that is not shown waits.
#[derive(Clone)]
struct Rings {
    wall: Ring,
    round: Option<Round>,
    around: bool,
    /// Of either, since the scene was opened.
    steps: u64,
}

impl Rings {
    fn look(&mut self, around: bool) {
        self.around = around;
        if around {
            self.round.get_or_insert_with(Round::new);
        }
    }

    /// What is shown, if that is the slits all around.
    fn shown(&self) -> Option<&Round> {
        self.round.as_ref().filter(|_| self.around)
    }

    fn shown_mut(&mut self) -> Option<&mut Round> {
        self.round.as_mut().filter(|_| self.around)
    }
}

impl Lab for Rings {
    fn about(&self) -> &str {
        match self.shown() {
            Some(round) => round.about(),
            None => self.wall.about(),
        }
    }

    fn note(&self) -> Option<&'static str> {
        self.shown().map(|_| Round::NOTE)
    }

    fn step(&mut self) {
        match self.shown_mut() {
            Some(round) => round.step(),
            None => self.wall.step(),
        }
        self.steps += 1;
    }

    fn step_size(&self) -> f64 {
        // Both grids have the same cells, and so the same step.
        self.wall.step_size()
    }

    fn step_number(&self) -> u64 {
        self.steps
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        self.shown().map_or_else(|| self.wall.laws(accuracy), Round::laws)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let mut all = self.wall.readings();
        if let Some(round) = self.shown() {
            all.iter_mut().zip(round.readings()).for_each(|(line, value)| line.1 = value);
        }
        all
    }

    fn view(&self) -> (V3, f64) {
        self.wall.view()
    }

    fn speed(&self) -> f64 {
        self.wall.speed()
    }

    fn observer(&self) -> &str {
        "Wall"
    }

    fn running(&mut self, on: bool) {
        self.wall.running(on);
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for word in &step.show {
            match word.as_str() {
                "around" => self.look(true),
                "strobe" | "flying" | "mean" => self.look(false),
                _ => {}
            }
        }
        self.wall.stage(step);
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        self.shown().map_or_else(|| self.wall.hint(camera), |r| r.hint(camera))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        match self.shown_mut() {
            Some(round) => round.draw(painter, rect, camera),
            None => self.wall.draw(painter, rect, camera),
        }
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match self.shown_mut() {
            Some(round) => round.touch(touch),
            None => self.wall.touch(touch),
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let hint = "Slits all around: rings that really stand still";
            if toggle(ui, Icon::Around, hint, self.around) {
                self.look(!self.around);
                return Edit::New;
            }
            match self.shown_mut() {
                Some(round) => round.controls(ui),
                None => self.wall.controls(ui),
            }
        })
        .inner
    }
}

impl Ring {
    fn new() -> Self {
        let glow = Glow { at: LAMP, wave: 0.47 * UM, peak: 1.0 };
        let mut flat = Flat::new(CELLS, CELL, LAYER, glow);
        flat.fill(|_| Filling::Clear(1.0));
        let first = LEAD as f64 * flat.step_size() * flat.nature().c;
        let printer = Printer { radius: 2.2 * UM, thick: 1.4 * UM, slower: 1.0, tall: 8.4 * UM };
        let mut lab = Self {
            flat: Rc::new(flat),
            printer,
            open: Rc::new(vec![0.0; CELLS[1]]),
            first,
            seen: Rc::default(),
            flash: Rc::default(),
            shown: Shown::Strobe,
            glow: Afterglow::default(),
            pace: Rc::new(Cell::new(1.0)),
            runs: false,
            drawn: None,
            picture: Slide::default(),
            held: false,
            fresh: false,
        };
        (0..LEAD).for_each(|_| lab.step());
        lab.changed();
        lab
    }

    fn middle(&self) -> f64 {
        self.flat.size().y / 2.0
    }

    fn gone(&self) -> f64 {
        self.flat.time() * self.flat.nature().c
    }

    /// From one ring to the next: whole steps, and as nearly as possible whole
    /// waves. The slits then meet the same part of the wave each time, and draw the
    /// same ring.
    fn every(&self) -> f64 {
        let step = self.flat.step_size() * self.flat.nature().c;
        let wave = self.flat.glow.wave;
        let least = ((2.0 * self.printer.half() + GAP) / wave).ceil();
        let steps = |more: u32| (least + f64::from(more)) * wave / step;
        let off = |more: &u32| (steps(*more) - steps(*more).round()).abs();
        let best = (0..8).min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(0);
        steps(best).round() * step
    }

    /// Way of light since the middle of the present ring was written. Below zero
    /// it is still to come.
    fn way(&self) -> f64 {
        let half = self.every() / 2.0;
        (self.gone() - self.first + half).rem_euclid(self.every()) - half
    }

    /// Begin a new ring now, and look at the light anew.
    fn restart(&mut self) {
        self.first = self.gone() + self.printer.half() + 0.5 * SOFT;
        self.changed();
    }

    fn changed(&mut self) {
        self.seen = Rc::new((vec![0.0; CELLS[0] * CELLS[1]], 0));
        self.flash = Rc::default();
    }

    /// How far the middle of a ring has gone when the strobe flashes: just clear
    /// of the wall, or in the middle of the view if the ring is too long for that.
    fn flash_at(&self) -> f64 {
        (self.printer.half() + 0.4 * UM).min(6.0 * UM)
    }

    /// Mean brightness on a circle around a place behind the wall.
    fn around(&self, bright: &impl Fn(usize) -> f64, away: f64, radius: f64) -> f64 {
        const SPOTS: u32 = 120;
        let one = |i: u32| {
            let turn = TAU * f64::from(i) / f64::from(SPOTS);
            let x = (WALL + away + radius * cos(turn)) / CELL;
            let y = (self.middle() + radius * sin(turn)) / CELL;
            bright(x.round() as usize + CELLS[0] * y.round() as usize)
        };
        (0..SPOTS).map(one).sum::<f64>() / f64::from(SPOTS)
    }

    /// Brightness on the ring, over that just inside and outside. Around a place
    /// this far behind the wall.
    fn dark(&self, bright: &impl Fn(usize) -> f64, away: f64) -> f64 {
        let Printer { radius, thick, .. } = self.printer;
        let (inside, outside) = (0.4 * radius, radius + thick / 2.0 + 0.3 * UM);
        let beside = (self.around(bright, away, inside) + self.around(bright, away, outside)) / 2.0;
        self.around(bright, away, radius) / beside
    }

    /// How far behind the wall the middle of a whole ring is, if one is in view.
    fn whole(&self) -> Option<f64> {
        let round = self.printer.radius + self.printer.thick / 2.0 + 0.4 * UM;
        let way = self.way();
        let away = if way < round { way + self.every() } else { way };
        let is_first = self.gone() - self.first >= round;
        let last = self.flat.size().x - self.flat.margin() - WALL - round;
        (is_first && (round..last).contains(&away)).then_some(away)
    }

    /// Where the strobe catches each ring.
    fn draw_spot(&self, p: &Paper, painter: &Painter) {
        let Printer { radius, thick, slower, .. } = self.printer;
        let (at, high) = (WALL + self.flash_at(), radius + thick / 2.0);
        let spot = |i: u32| {
            let turn = TAU * f64::from(i) / 72.0;
            p.at(v3(at + high * slower * cos(turn), self.middle() + high * sin(turn), 0.0))
        };
        let points: Vec<_> = (0..=72).map(spot).collect();
        painter.extend(Shape::dashed_line(&points, Stroke::new(2.0, theme::YELLOW), 6.0, 5.0));
        let top = p.at(v3(at, self.middle() + high, 0.0)) - Vec2::new(0.0, 4.0);
        words(painter, top, Align2::CENTER_BOTTOM, "Flash when a ring is here", theme::YELLOW);
    }

    fn draw_light(&mut self, p: &Paper, painter: &Painter) {
        let light = pure(self.flat.glow.wave);
        let peak = self.flat.glow.peak;
        let table: Vec<Color32> = (0..=255).map(|i| shown(light, f64::from(i) / 255.0)).collect();
        let level = |x: f64| table[(255.0 * x).clamp(0.0, 255.0) as usize];
        let values: Vec<Color32> = match self.shown {
            Shown::Strobe => {
                let left = if self.flash.1 > 0 { self.glow.left() } else { 0.0 };
                let scale = 0.75 / (peak * peak);
                let live = self.flat.brightness();
                let flash = self.flash.0.iter().copied().chain(std::iter::repeat(0.0));
                let both = live.iter().zip(flash);
                both.map(|(now, then)| level(scale * ((1.0 - left) * DIM * now + left * then))).collect()
            }
            Shown::Bright => self.flat.brightness().iter().map(|b| level(0.75 * b / (peak * peak))).collect(),
            Shown::Waves => self.flat.electric().iter().map(|e| level(0.3 + 0.45 * e / peak)).collect(),
            Shown::Eye => {
                let (sum, count) = &*self.seen;
                let scale = 0.75 / (peak * peak * f64::from((*count).max(1)));
                sum.iter().map(|b| level(b * scale)).collect()
            }
        };
        let [nx, ny] = CELLS;
        let dots = (0..ny).rev().flat_map(|j| values[j * nx..(j + 1) * nx].iter().copied()).collect();
        let half = v3(0.5, 0.5, 0.0) * CELL;
        let all = Rect::from_two_pos(p.at(-half), p.at(self.flat.size() + half));
        self.picture.show(painter, all, [nx, ny], dots);
    }
}

impl Lab for Ring {
    fn about(&self) -> &str {
        "The slits change in size, number and distance while the light goes through. Each moment of the wall \
         flies on at the speed of light, so together they draw a dark ring. A strobe \
         flashes each time a ring reaches the yellow line. Speed up time below, and the flashes melt into a ring \
         that seems to stand still."
    }

    fn step(&mut self) {
        let way = self.way();
        let middle = self.middle();
        let printer = self.printer;
        for (j, open) in Rc::make_mut(&mut self.open).iter_mut().enumerate() {
            let wanted = printer.open(way, j as f64 * CELL - middle, SOFT);
            *open += (wanted - *open).clamp(-FASTEST, FASTEST);
        }
        let flat = Rc::make_mut(&mut self.flat);
        flat.shutter(COLUMNS, self.open.to_vec());
        flat.step();
        let at = self.flash_at();
        if way < at && self.way() >= at && self.gone() - self.first >= at {
            self.flash = Rc::new((self.flat.brightness(), self.flash.1 + 1));
        }
        if self.flat.step_number() > LEAD && self.flat.step_number().is_multiple_of(SAMPLE) {
            let (sum, count) = Rc::make_mut(&mut self.seen);
            sum.iter_mut().zip(self.flat.brightness()).for_each(|(s, b)| *s += b);
            *count += 1;
        }
    }

    fn step_size(&self) -> f64 {
        self.flat.step_size()
    }

    fn step_number(&self) -> u64 {
        self.flat.step_number() - LEAD
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_flat(&self.flat)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let dark = self.whole().map(|away| self.dark(&self.flat.bright(), away));
        vec![
            ("Open slits", self.printer.slits(self.way()).len() as f64, ""),
            ("Brightness of the ring", 100.0 * dark.unwrap_or(f64::NAN), "% of beside it"),
            ("Energy in the fields", self.flat.energy(), "J/m"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        let size = self.flat.size();
        (v3(size.x / 2.0, size.y / 2.0 - 0.2 * UM, 0.0), 12.0 * UM)
    }

    fn speed(&self) -> f64 {
        0.7e-14 * self.pace.get()
    }

    fn observer(&self) -> &str {
        "Wall"
    }

    fn running(&mut self, on: bool) {
        self.runs = on;
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for word in &step.show {
            match word.as_str() {
                "strobe" => self.shown = Shown::Strobe,
                "flying" => self.shown = Shown::Bright,
                "mean" => self.shown = Shown::Eye,
                _ => {}
            }
        }
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = v3(WALL, self.middle() - self.printer.radius, 0.0);
        Some((camera.to_screen(at), "Drag this dot to draw a larger or smaller ring."))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let (size, m, middle) = (self.flat.size(), self.flat.margin(), self.middle());
        let (low, high) = (v3(m, m, 0.0), v3(size.x - m, size.y - m, 0.0));
        let room = p.night(low - v3(0.0, 0.7, 0.0) * UM, high + v3(0.0, 0.7, 0.0) * UM);
        let inside = p.within(Rect::from_two_pos(p.at(low), p.at(high)));
        let now = painter.ctx().input(|i| i.time);
        let passed = self.drawn.replace(now).map_or(0.0, |last| now - last);
        self.glow.haste = self.pace.get() >= HASTE;
        self.glow.pass(if self.runs { passed } else { 0.0 }, self.flash.1);
        self.draw_light(&p, &inside);
        if self.shown == Shown::Strobe {
            self.draw_spot(&p, &inside);
        }
        let lamp = |y: f64| p.at(v3(LAMP, y, 0.0));
        inside.line_segment([lamp(low.y), lamp(high.y)], Stroke::new(2.0, CHALK.gamma_multiply(0.6)));
        // The wall is what the slits leave.
        let slits = self.printer.slits(self.way());
        let mut from = low.y;
        for [a, b] in slits.iter().copied().chain([[high.y - middle; 2]]) {
            let r = Rect::from_two_pos(
                p.at(v3(WALL - 0.1 * UM, from, 0.0)),
                p.at(v3(WALL + 0.1 * UM, middle + a, 0.0)),
            );
            inside.rect_filled(r.expand2(Vec2::new(1.0, 0.0)), 0.0, CHALK);
            from = middle + b;
        }
        handle(&inside, p.at(v3(WALL, middle - self.printer.radius, 0.0)));
        let whole = p.within(room);
        let count = match slits.len() {
            1 => "1 slit",
            2 => "2 slits",
            _ => "3 slits",
        };
        words(&whole, p.at(v3(WALL, low.y - 0.35 * UM, 0.0)), Align2::CENTER_CENTER, count, CHALK);
        let title = match (self.shown, self.flash.1) {
            (Shown::Strobe, 0) => "Dim light, until the first flash".into(),
            (Shown::Strobe, _) if self.glow.melted() => "So many flashes: the ring seems to stand".into(),
            (Shown::Strobe, n) if self.glow.left() > 0.5 => format!("Flash {n} lights ring {n}"),
            (Shown::Strobe, n) => format!("Dim light, until flash {}", n + 1),
            (Shown::Bright, _) => "Brightness now".into(),
            (Shown::Waves, _) => "Crests and troughs now".into(),
            (Shown::Eye, _) => "What an eye would see".into(),
        };
        let at = p.at(v3(high.x - 0.2 * UM, high.y + 0.35 * UM, 0.0));
        words(&whole, at, Align2::RIGHT_CENTER, title, CHALK);
        let foot = v3(high.x - 0.2 * UM, low.y - 0.35 * UM, 0.0);
        let ends = [p.at(foot - v3(UM, 0.0, 0.0)), p.at(foot)];
        whole.line_segment(ends, Stroke::new(2.0, FAINT));
        words(&whole, ends[0] - Vec2::new(6.0, 0.0), Align2::RIGHT_CENTER, "1 µm", FAINT);
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        // The dot is at the bottom of the ring.
        let y = self.middle() - touch.at.y;
        match touch.phase {
            Phase::Down => {
                let near = 2.5 * touch.reach;
                self.held = (touch.at.x - WALL).abs() < near && (y - self.printer.radius).abs() < near;
                self.fresh = true;
                self.held.then_some(Edit::None)
            }
            Phase::Move if self.held => {
                self.printer.radius = y.clamp(RADII[0], RADII[1]);
                self.restart();
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Move => None,
            Phase::Up => std::mem::take(&mut self.held).then_some(Edit::None),
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        for (icon, hint, shown) in [
            (
                Icon::Strobe,
                "Strobe: dim light, and a flash each time a ring reaches the same place",
                Shown::Strobe,
            ),
            (Icon::Lamp, "Brightness now: the rings fly", Shown::Bright),
            (Icon::Frequency, "Crests and troughs", Shown::Waves),
            (Icon::Eye, "What an eye would see: the mean over time", Shown::Eye),
        ] {
            if toggle(ui, icon, hint, self.shown == shown) {
                self.shown = shown;
            }
        }
        if self.shown == Shown::Strobe {
            if ui.ctx().content_rect().width() < 500.0 {
                ui.end_row();
            }
            let mut pace = self.pace.get();
            let hint = "Speed up time, until the flashes melt together";
            if slide(ui, Icon::Forward, hint, &mut pace, 1.0..=8.0, "× speed") != Edit::None {
                self.pace.set(pace);
            }
            if ui.ctx().content_rect().width() < 500.0 {
                ui.end_row();
            }
        }
        let hint = "How long the slits take, over what a round ring needs";
        let slid = slide(ui, Icon::Slits, hint, &mut self.printer.slower, 0.5..=4.0, "× as long");
        if slid != Edit::None {
            self.restart();
            edit = slid;
        }
        if ui.ctx().content_rect().width() < 500.0 {
            ui.end_row();
        }
        let mut nm = self.flat.glow.wave * 1e9;
        let hint = format!("Wavelength: {}", name(self.flat.glow.wave));
        let slid = slide(ui, Icon::Wavelength, &hint, &mut nm, 400.0..=700.0, "nm");
        if slid != Edit::None {
            let glow = Glow { wave: nm.round() * 1e-9, ..self.flat.glow };
            Rc::make_mut(&mut self.flat).shine(glow);
            self.changed();
            edit = slid;
        }
        edit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_laws::State;

    /// Go on until a whole ring has just left the wall, and say how dark it is:
    /// then, and in the mean over one more round of the slits.
    fn darkness(change: impl Fn(&mut Ring)) -> [f64; 2] {
        let mut lab = Ring::new();
        change(&mut lab);
        lab.restart();
        while lab.whole().is_none() {
            lab.step();
        }
        let away = lab.whole().unwrap();
        let now = lab.dark(&lab.flat.bright(), away);
        lab.changed();
        let until = lab.gone() + lab.every();
        while lab.gone() < until {
            lab.step();
        }
        for v in lab.laws(1e-3) {
            assert_eq!(v.state(), State::Holds, "{v:?}");
        }
        [now, lab.dark(&|c| lab.seen.0[c], away)]
    }

    #[test]
    fn light_carries_a_dark_ring_that_no_eye_can_see() {
        std::thread::scope(|s| {
            for radius in [RADII[0], 2.2 * UM, RADII[1]] {
                s.spawn(move || {
                    let [now, mean] = darkness(|lab| lab.printer.radius = radius);
                    println!("{radius}: {now} {mean}");
                    assert!(now < 0.25, "{radius}: {now}");
                    assert!(mean > 0.6, "{radius}: {mean}");
                });
            }
            s.spawn(|| {
                let [now, _] = darkness(|lab| lab.printer.slower = 4.0);
                println!("slow: {now}");
                assert!(now > 0.5, "slow slits: {now}");
            });
        });
    }

    #[test]
    fn flashes_fade_or_melt_but_never_flicker() {
        let mut glow = Afterglow::default();
        glow.pass(0.1, 1);
        assert_eq!(glow.left(), 1.0);
        glow.pass(3.0, 1);
        assert!(glow.left() < 0.05);
        glow.pass(0.1, 2);
        assert!(glow.left() == 1.0 && !glow.melted());
        // Five times a second.
        for n in 0..100 {
            glow.pass(0.02, 3 + n / 10);
            assert!(n < 1 || glow.left() == 1.0, "{n}: {glow:?}");
        }
        assert!(glow.melted());
        glow.pass(0.1, 1);
        assert_eq!(glow.left(), 0.0);
        // A slow computer, asked to hurry.
        glow.haste = true;
        glow.pass(0.1, 2);
        glow.pass(1.5, 3);
        glow.pass(1.4, 3);
        assert!(glow.melted() && glow.left() == 1.0);
    }

    #[test]
    fn a_strobe_makes_the_ring_stand_still() {
        /// Brightness at a flash, and how dark the ring is there.
        fn at_flash(lab: &mut Ring, n: u32) -> (Vec<f64>, f64) {
            while lab.flash.1 < n {
                lab.step();
            }
            (lab.flash.0.clone(), lab.dark(&|c| lab.flash.0[c], lab.flash_at()))
        }
        // The light in the view, but not in the layers at its sides.
        let sum = |f: &dyn Fn(usize) -> f64| {
            let rows = LAYER..CELLS[1] - LAYER;
            let row = |j: usize| (COLUMNS.end..CELLS[0] - LAYER).map(move |i| j * CELLS[0] + i);
            rows.flat_map(row).map(f).sum::<f64>()
        };
        std::thread::scope(|s| {
            for (radius, slower) in [(RADII[0], 1.0), (2.2 * UM, 1.0), (RADII[1], 1.0), (2.2 * UM, 0.5)] {
                s.spawn(move || {
                    let mut lab = Ring::new();
                    (lab.printer.radius, lab.printer.slower) = (radius, slower);
                    lab.restart();
                    // Light from before the change is still in view at the second.
                    let (third, dark) = at_flash(&mut lab, 3);
                    for n in 4..=5 {
                        let (now, _) = at_flash(&mut lab, n);
                        let gap = sum(&|c| (now[c] - third[c]).abs()) / sum(&|c| third[c]);
                        println!("{radius} {slower}: ring {n} differs by {gap}, dark {dark}");
                        assert!(gap < 0.01, "{radius} {slower}: {gap}");
                    }
                    assert!(slower != 1.0 || dark < 0.25, "{radius}: {dark}");
                });
            }
        });
    }

    #[test]
    fn time_goes_on_when_the_wall_changes() {
        let mut lab = Rings { wall: Ring::new(), round: None, around: false, steps: 0 };
        let names: Vec<_> = lab.readings().iter().map(|r| r.0).collect();
        for around in [true, false, true] {
            let before = lab.step_number();
            lab.look(around);
            assert_eq!(lab.note().is_some(), around);
            assert!(lab.note().is_none_or(|n| fs_session::note(n).is_some()));
            assert_eq!(lab.step_number(), before);
            assert_eq!(lab.readings().iter().map(|r| r.0).collect::<Vec<_>>(), names);
            (0..5).for_each(|_| lab.step());
            assert_eq!(lab.step_number(), before + 5);
        }
        let round = Round::new();
        assert_eq!(round.step_size(), lab.step_size());
    }
}
