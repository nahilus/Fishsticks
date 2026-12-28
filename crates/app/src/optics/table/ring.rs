//! Slits that move while light goes through, so that it carries a dark ring,
//! and the strobe that shows it.

use super::round;
use super::{About, Held, Setup, Shown, TableLab, UM, WHOLE};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Touch};
use crate::optics::{CHALK, Paper, boxed, handle, words};
use crate::theme;
use crate::waves::{slide, toggle};
use eframe::egui::{Align2, Painter, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{TAU, cos, exp, sin};
use fs_core::{V3, v3};
use fs_laws::Verdict;
use fs_optics::Printer;
use fs_optics::table::{CELL, Piece, SHUTS, Shine, Table, What};
use std::cell::Cell;
use std::rc::Rc;

/// Radii that a hand can choose.
const RADII: [f64; 2] = [1.6 * UM, 2.6 * UM];
/// The scene opens this many steps after the lamp was lit. Light then fills the
/// view, and half of the first ring is written.
const LEAD: u64 = 560;
/// From this much faster on, flashes would come about a second apart.
const HASTE: f64 = 4.0;
/// Brightness between the flashes, over that in a flash.
pub(super) const DIM: f64 = 0.3;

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

#[derive(Clone)]
pub(super) struct Strobe {
    /// Brightness at the latest flash, and flashes since the last change by hand.
    pub flash: Rc<(Vec<f64>, u32)>,
    glow: Afterglow,
    /// How much faster time runs. All copies share it, as it is about watching.
    pub pace: Rc<Cell<f64>>,
    /// Whether time runs, and when the picture was last drawn.
    pub runs: bool,
    drawn: Option<f64>,
}

impl Default for Strobe {
    fn default() -> Self {
        Self {
            flash: Rc::default(),
            glow: Afterglow::default(),
            pace: Rc::new(Cell::new(1.0)),
            runs: false,
            drawn: None,
        }
    }
}

impl Strobe {
    /// The picture is drawn anew, at this time on the watcher's clock.
    pub fn watch(&mut self, now: f64) {
        let passed = self.drawn.replace(now).map_or(0.0, |last| now - last);
        self.glow.haste = self.pace.get() >= HASTE;
        self.glow.pass(if self.runs { passed } else { 0.0 }, self.flash.1);
    }

    /// How much of the latest flash is still seen.
    pub fn left(&self) -> f64 {
        if self.flash.1 > 0 { self.glow.left() } else { 0.0 }
    }
}

/// Room for the laser behind the wall, and the wall that writes rings.
fn wall() -> Setup {
    let cells = [360, 240];
    let y = (cells[1] as f64 - 1.0) * CELL / 2.0 / UM;
    let printer = Printer { radius: 2.2 * UM, thick: 1.4 * UM, slower: 1.0, tall: 8.4 * UM };
    let lamp = What::Beam { shine: Shine::One(0.47 * UM), wide: 0.0, half: WHOLE };
    Setup {
        text: "The slits change in size, number and distance while the light goes through. Each moment of the \
               wall flies on at the speed of light, so together they draw a dark ring. A strobe flashes each \
               time a ring reaches the yellow line. Speed up time below, and the flashes melt into a ring \
               that seems to stand still.",
        table: Table::new(cells, vec![Piece::new(lamp, 1.9, y), Piece::new(What::Moving(printer), 4.0, y)]),
        first: (Held::Dot(1), "Drag this dot to draw a larger or smaller ring."),
        main: vec![1, 0],
        about: About::Ring,
        shown: Shown::Strobe,
        far: false,
        speed: 0.7e-14,
        lead: LEAD,
        gain: 1.0,
    }
}

impl TableLab {
    /// Begin a new ring now, if the wall is one that draws them.
    pub(super) fn restart_ring(&mut self) {
        if let Some((_, printer)) = self.table.printer() {
            let first = self.table.gone() + printer.half() + 0.5 * SHUTS;
            Rc::make_mut(&mut self.table).start_ring(first);
        }
    }

    /// How far the middle of a ring has gone when the strobe flashes: just clear
    /// of the wall, or in the middle of the view if the ring is too long for that.
    fn flash_at(printer: &Printer) -> f64 {
        (printer.half() + 0.4 * UM).min(6.0 * UM)
    }

    /// Time went on by a step. Light had gone `before` since the middle of the ring.
    pub(super) fn flash(&mut self, before: f64) {
        let Some((_, printer)) = self.table.printer() else { return };
        let at = Self::flash_at(&printer);
        let written = self.table.gone() - self.table.first();
        if before < at && self.table.way() >= at && written >= at && self.table.step_number() > self.lead {
            self.strobe.flash = Rc::new((self.table.brightness(), self.strobe.flash.1 + 1));
        }
    }

    /// Mean brightness on a circle around a place.
    pub(super) fn around(&self, bright: &impl Fn(usize) -> f64, middle: V3, radius: f64) -> f64 {
        const SPOTS: u32 = 180;
        let nx = self.table.cells()[0];
        let one = |i: u32| {
            let turn = TAU * f64::from(i) / f64::from(SPOTS);
            let at = (middle + v3(cos(turn), sin(turn), 0.0) * radius) / CELL;
            // Between the four cells around the place, as rings can be thin.
            let (x, y) = (at.x.floor(), at.y.floor());
            let (a, b) = (at.x - x, at.y - y);
            let c = x as usize + nx * y as usize;
            (bright(c) * (1.0 - a) + bright(c + 1) * a) * (1.0 - b)
                + (bright(c + nx) * (1.0 - a) + bright(c + nx + 1) * a) * b
        };
        (0..SPOTS).map(one).sum::<f64>() / f64::from(SPOTS)
    }

    /// Brightness on the ring that is drawn, over that just inside and outside,
    /// if its middle is this far behind the wall.
    fn dark(&self, bright: &impl Fn(usize) -> f64, away: f64) -> f64 {
        let Some((wall, Printer { radius, thick, .. })) = self.table.printer() else { return f64::NAN };
        let middle = wall + v3(away, 0.0, 0.0);
        let (inside, outside) = (0.4 * radius, radius + thick / 2.0 + 0.3 * UM);
        let beside = (self.around(bright, middle, inside) + self.around(bright, middle, outside)) / 2.0;
        self.around(bright, middle, radius) / beside
    }

    /// How far behind the wall the middle of a whole ring is, if one is in view.
    fn whole_ring(&self) -> Option<f64> {
        let (wall, printer) = self.table.printer()?;
        let round = printer.radius + printer.thick / 2.0 + 0.4 * UM;
        let way = self.table.way();
        let away = if way < round { way + self.table.every() } else { way };
        let is_first = self.table.gone() - self.table.first() >= round;
        let last = self.corners()[1].x - wall.x - round;
        (is_first && (round..last).contains(&away)).then_some(away)
    }

    /// Open slits, and brightness of the ring in percent of what is beside it.
    pub(super) fn ring_readings(&self) -> [f64; 2] {
        let bright = self.table.strands()[0].flat.bright();
        if let Some((_, printer)) = self.table.printer() {
            let dark = self.whole_ring().map(|away| self.dark(&bright, away));
            return [printer.slits(self.table.way()).len() as f64, 100.0 * dark.unwrap_or(f64::NAN)];
        }
        self.round_readings(&bright)
    }

    /// The dot that a hand can hold: at the bottom of the ring that is drawn, or on
    /// one that stands still.
    pub(super) fn dot(&self, i: usize) -> Option<V3> {
        let piece = self.table.things().get(i)?;
        match piece.what {
            What::Moving(printer) => Some(piece.at - v3(0.0, printer.radius, 0.0)),
            What::Ring { wave, .. } => Some(piece.at + v3(round::FIFTH * wave, 0.0, 0.0)),
            _ => None,
        }
    }

    pub(super) fn move_dot(&mut self, i: usize, r: V3) {
        self.change(|things| {
            let away = r - things[i].at;
            match &mut things[i].what {
                What::Moving(printer) => printer.radius = (-away.y).clamp(RADII[0], RADII[1]),
                What::Ring { wave, .. } => *wave = round::fitting(away.length() / round::FIFTH),
                _ => {}
            }
        });
    }

    pub(super) fn strobe_controls(&mut self, ui: &mut Ui) {
        let strobe = self.shown == Shown::Strobe;
        if !strobe {
            return;
        }
        if ui.ctx().content_rect().width() < 500.0 {
            ui.end_row();
        }
        let mut pace = self.strobe.pace.get();
        let hint = "Speed up time, until the flashes melt together";
        if slide(ui, Icon::Forward, hint, &mut pace, 1.0..=8.0, "× speed") != Edit::None {
            self.strobe.pace.set(pace);
        }
    }

    /// Where the strobe catches each ring, what is left of the wall, and words.
    pub(super) fn draw_ring_wall(&self, p: &Paper, inside: &Painter, whole: &Painter) {
        let Some((at, printer)) = self.table.printer() else { return };
        let [low, high] = self.corners();
        if self.shown == Shown::Strobe {
            let Printer { radius, thick, slower, .. } = printer;
            let (middle, tall) = (at + v3(Self::flash_at(&printer), 0.0, 0.0), radius + thick / 2.0);
            let spot = |i: u32| {
                let turn = TAU * f64::from(i) / 72.0;
                p.at(middle + v3(tall * slower * cos(turn), tall * sin(turn), 0.0))
            };
            let points: Vec<_> = (0..=72).map(spot).collect();
            inside.extend(Shape::dashed_line(&points, Stroke::new(2.0, theme::YELLOW), 6.0, 5.0));
            let top = p.at(middle + v3(0.0, tall, 0.0)) - Vec2::new(0.0, 4.0);
            words(inside, top, Align2::CENTER_BOTTOM, "Flash when a ring is here", theme::YELLOW);
        }
        let slits = printer.slits(self.table.way());
        let mut from = low.y;
        for [a, b] in slits.iter().copied().chain([[high.y - at.y; 2]]) {
            let r = Rect::from_two_pos(
                p.at(v3(at.x - 0.1 * UM, from, 0.0)),
                p.at(v3(at.x + 0.1 * UM, at.y + a, 0.0)),
            );
            inside.rect_filled(r.expand2(Vec2::new(1.0, 0.0)), 0.0, CHALK);
            from = at.y + b;
        }
        handle(inside, p.at(at - v3(0.0, printer.radius, 0.0)));
        let count = match slits.len() {
            1 => "1 slit",
            2 => "2 slits",
            _ => "3 slits",
        };
        words(whole, p.at(v3(at.x, low.y - 0.35 * UM, 0.0)), Align2::CENTER_CENTER, count, CHALK);
    }

    pub(super) fn ring_title(&self) -> String {
        match (self.shown, self.strobe.flash.1) {
            (Shown::Strobe, 0) => "Dim light, until the first flash".into(),
            (Shown::Strobe, _) if self.strobe.glow.melted() => {
                "So many flashes: the ring seems to stand".into()
            }
            (Shown::Strobe, n) if self.strobe.left() > 0.5 => format!("Flash {n} lights ring {n}"),
            (Shown::Strobe, n) => format!("Dim light, until flash {}", n + 1),
            (Shown::Bright, _) => "Brightness now".into(),
            (Shown::Waves, _) => "Crests and troughs now".into(),
            (Shown::Eye, _) => "What an eye would see".into(),
        }
    }
}

pub fn dark_ring() -> Box<dyn Lab> {
    boxed(Rings::new())
}

/// The scene: one wall whose slits move, or slits all around that do not. The
/// one that is not shown waits.
#[derive(Clone)]
struct Rings {
    wall: TableLab,
    round: Option<TableLab>,
    around: bool,
    /// Of either, since the scene was opened.
    steps: u64,
}

impl Rings {
    fn new() -> Self {
        Self { wall: TableLab::new(wall()), round: None, around: false, steps: 0 }
    }

    fn look(&mut self, around: bool) {
        self.around = around;
        if around {
            self.round.get_or_insert_with(|| TableLab::new(round::setup()));
        }
    }

    /// The table that is shown.
    fn shown(&self) -> &TableLab {
        self.round.as_ref().filter(|_| self.around).unwrap_or(&self.wall)
    }

    fn shown_mut(&mut self) -> &mut TableLab {
        self.round.as_mut().filter(|_| self.around).unwrap_or(&mut self.wall)
    }
}

impl Lab for Rings {
    fn about(&self) -> &str {
        self.shown().about()
    }

    fn note(&self) -> Option<&'static str> {
        self.around.then_some(round::NOTE)
    }

    fn step(&mut self) {
        self.shown_mut().step();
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

    fn saves(&self) -> usize {
        self.shown().saves()
    }

    fn laws(&self, accuracy: f64) -> Vec<Verdict> {
        self.shown().laws(accuracy)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        self.shown().readings()
    }

    fn view(&self) -> (V3, f64) {
        self.wall.view()
    }

    fn speed(&self) -> f64 {
        self.shown().speed()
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
        self.shown().hint(camera)
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        self.shown_mut().draw(painter, rect, camera);
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        self.shown().slots()
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        self.shown_mut().place(slot, at, camera)
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        self.shown_mut().touch(touch)
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let hint = "Slits all around: rings that really stand still";
            if toggle(ui, Icon::Around, hint, self.around) {
                self.look(!self.around);
                return Edit::New;
            }
            self.shown_mut().all_controls(ui)
        })
        .inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_laws::State;
    use fs_optics::table::LAYER;

    /// A wall of its own kind, that begins a new ring.
    fn with(change: impl FnOnce(&mut Printer)) -> TableLab {
        let mut lab = TableLab::new(wall());
        lab.change(|things| {
            if let What::Moving(printer) = &mut things[1].what {
                change(printer);
            }
        });
        lab
    }

    /// Go on until a whole ring has just left the wall, and say how dark it is:
    /// then, and in the mean over one more round of the slits.
    fn darkness(change: impl Fn(&mut Printer)) -> [f64; 2] {
        let mut lab = with(change);
        while lab.whole_ring().is_none() {
            lab.step();
        }
        let away = lab.whole_ring().unwrap();
        let now = lab.dark(&lab.table.strands()[0].flat.bright(), away);
        lab.look_anew();
        let until = lab.table.gone() + lab.table.every();
        while lab.table.gone() < until {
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
                    let [now, mean] = darkness(|p| p.radius = radius);
                    println!("{radius}: {now} {mean}");
                    assert!(now < 0.25, "{radius}: {now}");
                    assert!(mean > 0.6, "{radius}: {mean}");
                });
            }
            s.spawn(|| {
                let [now, _] = darkness(|p| p.slower = 4.0);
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
        fn at_flash(lab: &mut TableLab, n: u32) -> (Vec<f64>, f64) {
            while lab.strobe.flash.1 < n {
                lab.step();
            }
            let flash = lab.strobe.flash.clone();
            let at = TableLab::flash_at(&lab.table.printer().unwrap().1);
            (flash.0.clone(), lab.dark(&|c| flash.0[c], at))
        }
        // The light in the view, but not in the layers at its sides.
        let sum = |f: &dyn Fn(usize) -> f64| {
            let rows = LAYER..240 - LAYER;
            let row = |j: usize| (82..360 - LAYER).map(move |i| j * 360 + i);
            rows.flat_map(row).map(f).sum::<f64>()
        };
        std::thread::scope(|s| {
            for (radius, slower) in [(RADII[0], 1.0), (2.2 * UM, 1.0), (RADII[1], 1.0), (2.2 * UM, 0.5)] {
                s.spawn(move || {
                    let mut lab = with(|p| (p.radius, p.slower) = (radius, slower));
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
        let mut lab = Rings::new();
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
        assert_eq!(lab.round.as_ref().unwrap().step_size(), lab.step_size());
    }
}
