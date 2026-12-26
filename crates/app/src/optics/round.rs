//! Slits all around, with light from every side: dark rings that stand still.

use super::colour::{name, pure, shown};
use super::ring::Shown;
use super::{CHALK, FAINT, Paper, Slide, handle, words};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Phase, Touch, slide_by};
use crate::theme;
use crate::waves::{slide, toggle};
use eframe::egui::{Align2, Color32, Painter, Rect, Sense, Shape, Stroke, Ui, Vec2};
use fs_core::math::{TAU, atan2, cos, sin};
use fs_core::{V3, v3};
use fs_fields::flat::{Filling, Flat, Glow};
use fs_laws::{Verdict, check_flat};
use std::rc::Rc;

const UM: f64 = 1e-6;
const CELL: f64 = 0.05 * UM;
const CELLS: [usize; 2] = [360, 240];
const LAYER: usize = 30;
/// Radius of the lamp, and of the wall inside it.
const LAMP: f64 = 4.05 * UM;
const WALL: f64 = 3.5 * UM;
const THICK: f64 = 0.16 * UM;
/// The dark ring that can be dragged is the fifth: J₀(2πr/λ) is zero there, at
/// this many wavelengths from the middle.
const FIFTH: f64 = 14.930_918 / TAU;
/// The next bright ring, where J₀ is at its lowest or highest.
const BRIGHT: f64 = 16.470_630 / TAU;
/// With shorter waves the rings would be only a few cells wide.
const WAVES: [f64; 2] = [0.45 * UM, 0.75 * UM];
/// Light has crossed to and fro a few times after this much way.
const SETTLES: f64 = 45.0 * UM;
/// The rings can be seen after this much.
const ARRIVES: f64 = 15.0 * UM;
/// The mean over time takes in every so many steps.
const SAMPLE: u64 = 4;

#[derive(Clone)]
pub struct Round {
    flat: Rc<Flat>,
    count: usize,
    width: f64,
    /// Sum of the brightness since the light settled, and its samples.
    seen: Rc<(Vec<f64>, u32)>,
    pub shown: Shown,
    picture: Slide,
    held: bool,
    fresh: bool,
}

/// The upper half of the brightness makes room for what is brighter still, so
/// that crowded light keeps its pattern.
fn eased(x: f64) -> f64 {
    if x < 0.5 { x } else { 1.0 - 0.25 / x }
}

impl Round {
    /// The note whose formula goes with this.
    pub const NOTE: &str = "Rings that stand still";

    pub fn new() -> Self {
        let glow = Glow { at: 0.0, wave: 0.6 * UM, peak: 1.0 };
        let mut flat = Flat::new(CELLS, CELL, LAYER, glow);
        flat.light_round(flat.size() * 0.5, LAMP);
        let mut lab = Self {
            flat: Rc::new(flat),
            count: 36,
            width: 0.35 * UM,
            seen: Rc::default(),
            shown: Shown::Bright,
            picture: Slide::default(),
            held: false,
            fresh: false,
        };
        lab.build();
        lab
    }

    fn middle(&self) -> V3 {
        self.flat.size() * 0.5
    }

    /// Widest slit that leaves some wall between two.
    fn widest(&self) -> f64 {
        (0.75 * TAU * WALL / self.count as f64).min(2.0 * UM)
    }

    /// Put the wall on the grid. The light goes on.
    fn build(&mut self) {
        self.width = self.width.min(self.widest());
        let (middle, each, half) = (self.middle(), TAU / self.count as f64, self.width / 2.0);
        Rc::make_mut(&mut self.flat).fill(|r| {
            let r = r - middle;
            if (r.length() - WALL).abs() > THICK / 2.0 {
                return Filling::Clear(1.0);
            }
            let turns = atan2(r.y, r.x) / each;
            let off = (turns - turns.round()).abs() * each * WALL;
            if off > half { Filling::Metal } else { Filling::Clear(1.0) }
        });
        self.seen = Rc::default();
    }

    fn settled(&self) -> bool {
        self.flat.undisturbed() * self.flat.nature().c > SETTLES
    }

    /// Mean brightness on a circle around the middle.
    fn around(&self, bright: &impl Fn(usize) -> f64, radius: f64) -> f64 {
        const SPOTS: u32 = 180;
        let one = |i: u32| {
            let turn = TAU * f64::from(i) / f64::from(SPOTS);
            let at = (self.middle() + v3(cos(turn), sin(turn), 0.0) * radius) * (1.0 / CELL);
            // Between the four cells around the place, as the rings are thin.
            let (x, y) = (at.x.floor(), at.y.floor());
            let (a, b) = (at.x - x, at.y - y);
            let c = x as usize + CELLS[0] * y as usize;
            (bright(c) * (1.0 - a) + bright(c + 1) * a) * (1.0 - b)
                + (bright(c + CELLS[0]) * (1.0 - a) + bright(c + CELLS[0] + 1) * a) * b
        };
        (0..SPOTS).map(one).sum::<f64>() / f64::from(SPOTS)
    }

    /// Brightness of the fifth dark ring, over that of the bright one around it.
    fn dark(&self, bright: &impl Fn(usize) -> f64) -> f64 {
        let wave = self.flat.glow.wave;
        self.around(bright, FIFTH * wave) / self.around(bright, BRIGHT * wave)
    }

    pub fn about(&self) -> &'static str {
        "Light comes from every side through slits all around. Where the waves cross, they make rings that \
         stay where they are, so an eye could see them without a strobe. Take away slits one by one: when do \
         the rings break up?"
    }

    pub fn step(&mut self) {
        Rc::make_mut(&mut self.flat).step();
        if self.settled() && self.flat.step_number().is_multiple_of(SAMPLE) {
            let (sum, count) = Rc::make_mut(&mut self.seen);
            sum.resize(CELLS[0] * CELLS[1], 0.0);
            sum.iter_mut().zip(self.flat.brightness()).for_each(|(s, b)| *s += b);
            *count += 1;
        }
    }

    #[cfg(test)]
    pub fn step_size(&self) -> f64 {
        self.flat.step_size()
    }

    pub fn laws(&self) -> Vec<Verdict> {
        check_flat(&self.flat)
    }

    /// Slits, brightness of the ring in percent, and energy.
    pub fn readings(&self) -> [f64; 3] {
        let dark = if self.settled() { 100.0 * self.dark(&self.flat.bright()) } else { f64::NAN };
        [self.count as f64, dark, self.flat.energy()]
    }

    fn dot(&self) -> V3 {
        self.middle() + v3(FIFTH * self.flat.glow.wave, 0.0, 0.0)
    }

    pub fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((
            camera.to_screen(self.dot()),
            "This dark ring stands still. Drag it: its size follows the wavelength.",
        ))
    }

    fn draw_light(&mut self, p: &Paper, painter: &Painter) {
        let light = pure(self.flat.glow.wave);
        let table: Vec<Color32> = (0..=255).map(|i| shown(light, f64::from(i) / 255.0)).collect();
        let level = |x: f64| table[(255.0 * eased(x)).clamp(0.0, 255.0) as usize];
        // The middle is far brighter than the rest, so expose for a ring halfway
        // out, but not while there is hardly any light. Slits narrower than half a
        // wave keep most light out, and then the rings outside count too.
        let expose = |bright: &dyn Fn(usize) -> f64| {
            let some = [0.35, 0.4, 0.45, 0.5, 0.55].map(|part| self.around(&bright, part * WALL));
            let outside = [0.3, 0.5, 0.7].map(|part| self.around(&bright, WALL + part * (LAMP - WALL)));
            (some.iter().sum::<f64>() / 5.0).max(outside.iter().sum::<f64>() / 3.0).max(0.5)
        };
        let live = self.flat.bright();
        let values: Vec<Color32> = match self.shown {
            Shown::Waves => {
                let scale = 0.35 / expose(&live).sqrt();
                self.flat.electric().iter().map(|e| level(0.3 + scale * e)).collect()
            }
            Shown::Eye if self.seen.1 > 0 => {
                let sum = &self.seen.0;
                let count = f64::from(self.seen.1);
                let scale = 0.5 / count / expose(&|c| sum[c] / count);
                sum.iter().map(|b| level(b * scale)).collect()
            }
            _ => {
                let scale = 0.5 / expose(&live);
                self.flat.brightness().iter().map(|b| level(b * scale)).collect()
            }
        };
        let [nx, ny] = CELLS;
        let dots = (0..ny).rev().flat_map(|j| values[j * nx..(j + 1) * nx].iter().copied()).collect();
        let half = v3(0.5, 0.5, 0.0) * CELL;
        let all = Rect::from_two_pos(p.at(-half), p.at(self.flat.size() + half));
        self.picture.show(painter, all, [nx, ny], dots);
    }

    pub fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let (size, m) = (self.flat.size(), self.flat.margin());
        let (low, high) = (v3(m, m, 0.0), v3(size.x - m, size.y - m, 0.0));
        let room = p.night(low - v3(0.0, 0.7, 0.0) * UM, high + v3(0.0, 0.7, 0.0) * UM);
        let inside = p.within(Rect::from_two_pos(p.at(low), p.at(high)));
        self.draw_light(&p, &inside);
        let middle = self.middle();
        let arc = |radius: f64, from: f64, to: f64| -> Vec<_> {
            let steps = 2 + ((to - from) * 40.0) as u32;
            let turn = |i: u32| from + (to - from) * f64::from(i) / f64::from(steps);
            let at = |t: f64| p.at(middle + v3(cos(t), sin(t), 0.0) * radius);
            (0..=steps).map(|i| at(turn(i))).collect()
        };
        inside.line(arc(LAMP, 0.0, TAU), Stroke::new(2.0, CHALK.gamma_multiply(0.6)));
        let (each, gap) = (TAU / self.count as f64, self.width / WALL / 2.0);
        let wide = (p.at(v3(THICK, 0.0, 0.0)) - p.at(V3::ZERO)).length();
        for i in 0..self.count {
            let at = i as f64 * each;
            inside.line(arc(WALL, at + gap, at + each - gap), Stroke::new(wide + 2.0, CHALK));
        }
        let ring = arc(FIFTH * self.flat.glow.wave, 0.0, TAU);
        inside.extend(Shape::dashed_line(&ring, Stroke::new(1.5, theme::YELLOW), 4.0, 6.0));
        handle(&inside, p.at(self.dot()));
        let whole = p.within(room);
        let title = match self.shown {
            _ if self.flat.undisturbed() * self.flat.nature().c < ARRIVES => "The light is still coming in",
            Shown::Waves => "Crests and troughs now",
            Shown::Eye => "What an eye would see",
            // N slits make round rings up to where 2πr/λ is N.
            _ if self.count as f64 <= TAU * FIFTH => "Too few slits for round rings",
            _ => "Brightness now: these rings stand still",
        };
        let at = p.at(v3(high.x - 0.2 * UM, high.y + 0.35 * UM, 0.0));
        words(&whole, at, Align2::RIGHT_CENTER, title, CHALK);
        let foot = v3(high.x - 0.2 * UM, low.y - 0.35 * UM, 0.0);
        let ends = [p.at(foot - v3(UM, 0.0, 0.0)), p.at(foot)];
        whole.line_segment(ends, Stroke::new(2.0, FAINT));
        words(&whole, ends[0] - Vec2::new(6.0, 0.0), Align2::RIGHT_CENTER, "1 µm", FAINT);
        let count = p.at(v3(middle.x, low.y - 0.35 * UM, 0.0));
        words(&whole, count, Align2::CENTER_CENTER, format!("{} slits", self.count), CHALK);
    }

    fn shine(&mut self, wave: f64) {
        let wave = (wave.clamp(WAVES[0], WAVES[1]) * 1e9).round() * 1e-9;
        let glow = Glow { wave, ..self.flat.glow };
        Rc::make_mut(&mut self.flat).shine(glow);
        self.seen = Rc::default();
    }

    pub fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                self.held = (touch.at - self.dot()).length() < 2.5 * touch.reach;
                self.fresh = true;
                self.held.then_some(Edit::None)
            }
            Phase::Move if self.held => {
                self.shine((touch.at - self.middle()).length() / FIFTH);
                Some(if std::mem::take(&mut self.fresh) { Edit::New } else { Edit::More })
            }
            Phase::Move => None,
            Phase::Up => std::mem::take(&mut self.held).then_some(Edit::None),
        }
    }

    pub fn controls(&mut self, ui: &mut Ui) -> Edit {
        let mut edit = Edit::None;
        for (icon, hint, shown) in [
            (Icon::Lamp, "Brightness now", Shown::Bright),
            (Icon::Frequency, "Crests and troughs", Shown::Waves),
            (Icon::Eye, "What an eye would see: the mean over time", Shown::Eye),
        ] {
            if toggle(ui, icon, hint, self.shown == shown) {
                self.shown = shown;
            }
        }
        let mut count = self.count as f64;
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
        Icon::Slits.paint(ui.painter(), rect.shrink(2.5), theme::INK, theme::YELLOW);
        response.on_hover_text("Number of slits");
        ui.spacing_mut().slider_width = ui.spacing().slider_width.min(90.0);
        let slid = slide_by(ui, &mut count, 3.0..=40.0, " slits", 0);
        if slid != Edit::None && count.round() as usize != self.count {
            self.count = count.round() as usize;
            self.build();
            edit = slid;
        }
        if ui.ctx().content_rect().width() < 500.0 {
            ui.end_row();
        }
        let mut um = self.width / UM;
        let slid = slide(ui, Icon::SlitWidth, "Width of each slit", &mut um, 0.2..=self.widest() / UM, "µm");
        if slid != Edit::None {
            self.width = um * UM;
            self.build();
            edit = slid;
        }
        let mut nm = self.flat.glow.wave * 1e9;
        let hint = format!("Wavelength: {}", name(self.flat.glow.wave));
        let slid = slide(ui, Icon::Wavelength, &hint, &mut nm, WAVES[0] * 1e9..=WAVES[1] * 1e9, "nm");
        if slid != Edit::None {
            self.shine(nm * 1e-9);
            edit = slid;
        }
        edit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_laws::State;

    /// The light once it has settled, and how much it changes after that.
    fn settle(count: usize, wave: f64) -> (Round, f64) {
        let mut lab = Round::new();
        lab.count = count;
        lab.build();
        lab.shine(wave);
        while !lab.settled() {
            lab.step();
        }
        let before = lab.flat.brightness();
        (0..400).for_each(|_| lab.step());
        // Up to where the fifth ring ends.
        let near = |c: &usize| {
            let r = v3((c % CELLS[0]) as f64, (c / CELLS[0]) as f64, 0.0) * CELL - lab.middle();
            r.length() < BRIGHT * wave
        };
        let after = lab.flat.brightness();
        let sum = |f: &dyn Fn(usize) -> f64| (0..after.len()).filter(near).map(f).sum::<f64>();
        // The pattern, as slits narrower than half a wave fill the inside slowly.
        let (old, new) = (sum(&|c| before[c]), sum(&|c| after[c]));
        let change = sum(&|c| (after[c] / new - before[c] / old).abs());
        (lab, change)
    }

    #[test]
    fn many_slits_all_around_make_dark_rings_that_stand_still() {
        std::thread::scope(|s| {
            for (count, wave) in [(36, WAVES[0]), (36, 0.6 * UM), (36, WAVES[1]), (40, 0.5 * UM)] {
                s.spawn(move || {
                    let (lab, change) = settle(count, wave);
                    let dark = lab.dark(&lab.flat.bright());
                    let mean = lab.dark(&|c| lab.seen.0[c]);
                    println!("{count} slits, {wave}: dark {dark}, mean {mean}, change {change}");
                    assert!(dark < 0.15 && mean < 0.15, "{count} {wave}: {dark} {mean}");
                    // At 750 nm the slits are narrower than half a wave, and light is
                    // still filling the inside.
                    assert!(change < 0.1, "{count} {wave}: {change}");
                    // The darkest place is where J₀ is zero, now and in the mean.
                    let darkest = |bright: &dyn Fn(usize) -> f64| {
                        let at = |i: i32| FIFTH * wave * (1.0 + f64::from(i) * 0.002);
                        let one = |i: &i32| lab.around(&bright, at(*i));
                        let best = (-30..=30).min_by(|a, b| one(a).total_cmp(&one(b))).unwrap();
                        at(best) / (FIFTH * wave)
                    };
                    for place in [darkest(&lab.flat.bright()), darkest(&|c| lab.seen.0[c])] {
                        println!("{count} {wave}: darkest at {place}");
                        assert!((place - 1.0).abs() < 0.02, "{count} {wave}: {place}");
                    }
                    for v in lab.laws() {
                        assert_eq!(v.state(), State::Holds, "{v:?}");
                    }
                });
            }
            s.spawn(|| {
                let (lab, _) = settle(8, 0.6 * UM);
                let dark = lab.dark(&lab.flat.bright());
                println!("8 slits: {dark}");
                assert!(dark > 0.5, "few slits: {dark}");
            });
        });
    }
}
