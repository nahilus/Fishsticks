//! Slits all around, with light from every side: dark rings that stand still.

use super::hands::{Held, count_control, wave_control};
use super::{About, Setup, Shown, TableLab, UM};
use crate::icons::Icon;
use crate::lab::Edit;
use crate::optics::{CHALK, Paper, handle, words};
use crate::theme;
use crate::waves::slide;
use eframe::egui::{Align2, Painter, Shape, Stroke, Ui};
use fs_core::math::{TAU, cos, sin};
use fs_core::{V3, v3};
use fs_optics::table::{AROUND, CELL, Piece, THIN, Table, What};

/// Radius of the wall.
const WALL: f64 = 3.5 * UM;
/// The dark ring that can be dragged is the fifth: J₀(2πr/λ) is zero there, at
/// this many wavelengths from the middle.
pub(super) const FIFTH: f64 = 14.930_918 / TAU;
/// The next bright ring, where J₀ is at its lowest or highest.
const BRIGHT: f64 = 16.470_630 / TAU;
/// With shorter waves the rings would be only a few cells wide.
const WAVES: [f64; 2] = [0.45 * UM, 0.75 * UM];
/// The rings can be seen after light has gone this far.
const ARRIVES: f64 = 15.0 * UM;

/// The note whose formula goes with this.
pub(super) const NOTE: &str = "Rings that stand still";

pub(super) fn setup() -> Setup {
    let cells = [360, 240];
    let middle = [0, 1].map(|k| (cells[k] as f64 - 1.0) * CELL / 2.0 / UM);
    let ring = What::Ring { radius: WALL, count: 36, width: 0.35 * UM, wave: 0.6 * UM };
    Setup {
        text: "Light comes from every side through slits all around. Where the waves cross, they make rings \
               that stay where they are, so an eye could see them without a strobe. Take away slits one by \
               one: when do the rings break up?",
        table: Table::new(cells, vec![Piece::new(ring, middle[0], middle[1])]),
        first: (Held::Dot(0), "This dark ring stands still. Drag it: its size follows the wavelength."),
        main: vec![0],
        about: About::Ring,
        shown: Shown::Bright,
        far: false,
        speed: 0.7e-14,
        lead: 0,
        gain: 1.0,
    }
}

/// The nearest wavelength that the scene can show, in whole nanometres.
pub(super) fn fitting(wave: f64) -> f64 {
    (wave.clamp(WAVES[0], WAVES[1]) * 1e9).round() * 1e-9
}

/// Widest slit that leaves some wall between two.
fn widest(radius: f64, count: usize) -> f64 {
    (0.75 * TAU * radius / count as f64).min(2.0 * UM)
}

pub(super) fn controls(ui: &mut Ui, radius: f64, count: &mut usize, width: &mut f64, wave: &mut f64) -> Edit {
    let mut edit = count_control(ui, Icon::Slits, "Number of slits", count, 3, 40);
    let most = widest(radius, *count);
    if edit != Edit::None {
        *width = width.min(most);
    }
    if ui.ctx().content_rect().width() < 500.0 {
        ui.end_row();
    }
    let mut um = *width / UM;
    let slid = slide(ui, Icon::SlitWidth, "Width of each slit", &mut um, 0.2..=most / UM, "µm");
    if slid != Edit::None {
        (*width, edit) = (um * UM, slid);
    }
    let slid = wave_control(ui, wave, WAVES[0] * 1e9, WAVES[1] * 1e9);
    if slid != Edit::None {
        edit = slid;
    }
    edit
}

impl TableLab {
    /// The wall with slits all around, if there is one: where it is, how many slits
    /// it has, and the wavelength.
    fn round(&self) -> Option<(V3, usize, f64)> {
        let one =
            |w: &What| if let What::Ring { count, wave, .. } = w { Some((*count, *wave)) } else { None };
        let (i, (count, wave)) = self.find(one)?;
        Some((self.table.things()[i].at, count, wave))
    }

    /// Brightness of the fifth dark ring, over that of the bright one around it.
    fn dark_round(&self, bright: &impl Fn(usize) -> f64) -> f64 {
        let Some((middle, _, wave)) = self.round() else { return f64::NAN };
        self.around(bright, middle, FIFTH * wave) / self.around(bright, middle, BRIGHT * wave)
    }

    pub(super) fn round_readings(&self, bright: &impl Fn(usize) -> f64) -> [f64; 2] {
        let count = self.round().map_or(f64::NAN, |r| r.1 as f64);
        [count, if self.table.settled() { 100.0 * self.dark_round(bright) } else { f64::NAN }]
    }

    /// Brightness to expose the picture for, if there are rings that stand still.
    /// The middle is far brighter than the rest, so this is a ring halfway out, but
    /// not while there is hardly any light. Slits narrower than half a wave keep
    /// most light out, and then the rings outside count too.
    pub(super) fn expose(&self, bright: &impl Fn(usize) -> f64) -> Option<f64> {
        let (middle, ..) = self.round()?;
        let some = [0.35, 0.4, 0.45, 0.5, 0.55].map(|part| self.around(bright, middle, part * WALL));
        let outside = [0.3, 0.5, 0.7].map(|part| self.around(bright, middle, WALL + part * AROUND));
        Some((some.iter().sum::<f64>() / 5.0).max(outside.iter().sum::<f64>() / 3.0).max(0.5))
    }

    pub(super) fn draw_round(&self, p: &Paper, inside: &Painter, whole: &Painter) {
        for piece in self.table.things() {
            let What::Ring { radius, count, width, wave } = piece.what else { continue };
            let arc = |radius: f64, from: f64, to: f64| -> Vec<_> {
                let steps = 2 + ((to - from) * 40.0) as u32;
                let turn = |i: u32| from + (to - from) * f64::from(i) / f64::from(steps);
                let at = |t: f64| p.at(piece.at + v3(cos(t), sin(t), 0.0) * radius);
                (0..=steps).map(|i| at(turn(i))).collect()
            };
            inside.line(arc(radius + AROUND, 0.0, TAU), Stroke::new(2.0, CHALK.gamma_multiply(0.6)));
            let (each, gap) = (TAU / count as f64, width / radius / 2.0);
            let wide = (1.6 * THIN * p.camera.scale) as f32;
            for i in 0..count {
                let at = i as f64 * each;
                inside.line(arc(radius, at + gap, at + each - gap), Stroke::new(wide + 2.0, CHALK));
            }
            let ring = arc(FIFTH * wave, 0.0, TAU);
            inside.extend(Shape::dashed_line(&ring, Stroke::new(1.5, theme::YELLOW), 4.0, 6.0));
            handle(inside, p.at(piece.at + v3(FIFTH * wave, 0.0, 0.0)));
            let below = p.at(v3(piece.at.x, self.corners()[0].y - 0.35 * UM, 0.0));
            words(whole, below, Align2::CENTER_CENTER, format!("{count} slits"), CHALK);
        }
    }

    pub(super) fn round_title(&self) -> Option<&'static str> {
        let (_, count, _) = self.round()?;
        Some(match self.shown {
            _ if self.table.since() < ARRIVES => "The light is still coming in",
            Shown::Waves => "Crests and troughs now",
            Shown::Eye => "What an eye would see",
            // N slits make round rings up to where 2πr/λ is N.
            _ if count as f64 <= TAU * FIFTH => "Too few slits for round rings",
            _ => "Brightness now: these rings stand still",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::Lab;
    use fs_laws::State;

    /// The light once it has settled, and how much it changes after that.
    fn settle(count: usize, wave: f64) -> (TableLab, f64) {
        let mut lab = TableLab::new(setup());
        lab.change(|things| {
            let width = widest(WALL, count).min(0.35 * UM);
            things[0].what = What::Ring { radius: WALL, count, width, wave };
        });
        while !lab.table.settled() {
            lab.step();
        }
        let before = lab.table.brightness();
        (0..400).for_each(|_| lab.step());
        // Up to where the fifth ring ends.
        let near = |c: &usize| {
            let r = v3((c % 360) as f64, (c / 360) as f64, 0.0) * CELL - lab.table.things()[0].at;
            r.length() < BRIGHT * wave
        };
        let after = lab.table.brightness();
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
                    let dark = lab.dark_round(&lab.table.strands()[0].flat.bright());
                    let mean = lab.dark_round(&|c| lab.seen.0[c]);
                    println!("{count} slits, {wave}: dark {dark}, mean {mean}, change {change}");
                    assert!(dark < 0.15 && mean < 0.15, "{count} {wave}: {dark} {mean}");
                    // At 750 nm the slits are narrower than half a wave, and light is
                    // still filling the inside.
                    assert!(change < 0.1, "{count} {wave}: {change}");
                    // The darkest place is where J₀ is zero, now and in the mean.
                    let darkest = |bright: &dyn Fn(usize) -> f64| {
                        let at = |i: i32| FIFTH * wave * (1.0 + f64::from(i) * 0.002);
                        let one = |i: &i32| lab.around(&bright, lab.table.things()[0].at, at(*i));
                        let best = (-30..=30).min_by(|a, b| one(a).total_cmp(&one(b))).unwrap();
                        at(best) / (FIFTH * wave)
                    };
                    for place in [darkest(&lab.table.strands()[0].flat.bright()), darkest(&|c| lab.seen.0[c])]
                    {
                        println!("{count} {wave}: darkest at {place}");
                        assert!((place - 1.0).abs() < 0.02, "{count} {wave}: {place}");
                    }
                    for v in lab.laws(1e-3) {
                        assert_eq!(v.state(), State::Holds, "{v:?}");
                    }
                });
            }
            s.spawn(|| {
                let (lab, _) = settle(8, 0.6 * UM);
                let dark = lab.dark_round(&lab.table.strands()[0].flat.bright());
                println!("8 slits: {dark}");
                assert!(dark > 0.5, "few slits: {dark}");
            });
        });
    }
}
