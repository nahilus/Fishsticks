//! The optical table: every scene of light as a wave. A scene is a list of what
//! stands on it, in `setups`. The rest is the same for all: `draw` shows things
//! and light, `hands` moves, turns and changes them. See docs/engine/light.md.

mod draw;
mod hands;
mod ring;
mod round;
mod setups;

pub use ring::dark_ring;
pub use setups::{blue_sky, ether, grating, lens_waves, one_slit, speckle, two_arms, two_slits};

use super::Slide;
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Touch};
use eframe::egui::{Painter, Rect, Ui};
use fs_core::math::cos;
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_table, spot};
use fs_optics::table::{CELL, Shine, Table, What};
use fs_optics::{Slits, Trace};
use hands::Held;
use ring::Strobe;
use std::f64::consts::PI;
use std::rc::Rc;

const UM: f64 = 1e-6;
/// Goes on past the top and the bottom of any table.
const WHOLE: f64 = 30.0 * UM;
/// Cells of all strands together that a slow computer steps through in time.
/// With more, time runs slower.
const SWIFT: f64 = 260_000.0;
/// The mean over time takes in every so many steps.
const SAMPLE: u64 = 4;

/// What of the light is painted.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    /// Crests and troughs.
    Waves,
    /// How bright each place is right now.
    Bright,
    /// The mean over time, as an eye takes it. Only things that move make it
    /// differ from `Bright`.
    Eye,
    /// Rings that fly in dim light, and a strobe that flashes once for each.
    Strobe,
}

/// What the readings are about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum About {
    Slits,
    Spot,
    Arms,
    Ether,
    Colours,
    Sky,
    Grains,
    Ring,
}

/// How a scene begins.
struct Setup {
    text: &'static str,
    table: Table,
    /// What to try first, and what to do with it.
    first: (Held, &'static str),
    /// Things whose controls are shown when none is picked.
    main: Vec<usize>,
    about: About,
    shown: Shown,
    /// Show the pattern very far away.
    far: bool,
    /// Seconds of light in a second of watching.
    speed: f64,
    /// Steps that have passed when the scene opens, so that there is light in it.
    lead: u64,
    /// Exposure of the picture of brightness.
    gain: f64,
}

#[derive(Clone)]
pub struct TableLab {
    table: Rc<Table>,
    text: &'static str,
    first: (Held, &'static str),
    main: Vec<usize>,
    about: About,
    shown: Shown,
    far: bool,
    speed: f64,
    lead: u64,
    gain: f64,
    /// Rays through the same things, if they are shown.
    rays: Option<Rc<Trace>>,
    /// An ether that would carry light along, in parts of c. It moves nothing.
    wind: Option<V3>,
    /// Sum of the brightness since the last change, and its samples.
    seen: Rc<(Vec<f64>, u32)>,
    strobe: Strobe,
    picture: Slide,
    picked: Option<usize>,
    held: Option<Held>,
    grip: V3,
    fresh: bool,
}

impl TableLab {
    fn new(setup: Setup) -> Self {
        let mut lab = Self {
            table: Rc::new(setup.table),
            text: setup.text,
            first: setup.first,
            main: setup.main,
            about: setup.about,
            shown: setup.shown,
            far: setup.far,
            speed: setup.speed,
            lead: setup.lead,
            gain: setup.gain,
            rays: None,
            wind: None,
            seen: Rc::default(),
            strobe: Strobe::default(),
            picture: Slide::default(),
            picked: None,
            held: None,
            grip: V3::ZERO,
            fresh: false,
        };
        if lab.table.printer().is_some() {
            let first = lab.lead as f64 * lab.table.step_size() * fs_core::constants::NATURE.c;
            Rc::make_mut(&mut lab.table).start_ring(first);
        }
        Rc::make_mut(&mut lab.table).run(lab.lead);
        lab.look_anew();
        lab
    }

    /// Change things on the table. Whatever follows from them is worked out again.
    fn change<T>(&mut self, how: impl FnOnce(&mut Vec<fs_optics::table::Piece>) -> T) -> T {
        let answer = Rc::make_mut(&mut self.table).change(how);
        if self.rays.is_some() {
            self.rays = Some(Rc::new(self.table.rays()));
        }
        self.restart_ring();
        self.look_anew();
        answer
    }

    /// Whether brightness has to be followed over time.
    fn follows(&self) -> bool {
        self.table.things().iter().any(|p| matches!(p.what, What::Moving(_) | What::Ring { .. }))
    }

    /// Forget how bright it was before a change.
    fn look_anew(&mut self) {
        self.seen = Rc::default();
        self.strobe.flash = Rc::default();
    }

    /// The colour of a table that has only one.
    fn wave(&self) -> f64 {
        self.table.strands()[0].wave()
    }

    /// The first thing for which this gives something.
    fn find<T>(&self, one: impl Fn(&What) -> Option<T>) -> Option<(usize, T)> {
        self.table.things().iter().enumerate().find_map(|(i, p)| Some((i, one(&p.what)?)))
    }

    fn slits(&self) -> Option<(usize, Slits)> {
        self.find(|w| if let What::Wall { slits, .. } = w { Some(*slits) } else { None })
    }

    /// Lower left and upper right of what is in view: all but the layer that
    /// soaks up light.
    fn corners(&self) -> [V3; 2] {
        let edge = v3(1.0, 1.0, 0.0) * self.table.margin();
        [edge, self.table.size() - edge]
    }

    /// Brightness of all strands at the meter that was put there first.
    fn meter(&self, nth: usize) -> Option<Vec<f64>> {
        let mut meters = self.table.things().iter().filter(|p| matches!(p.what, What::Meter { .. }));
        meters.nth(nth).map(|p| self.table.meter(p))
    }

    /// The light at a meter, all colours together.
    fn at_meter(&self, nth: usize) -> f64 {
        let both =
            self.meter(nth).map(|m| m.into_iter().zip(self.table.strands()).map(|(b, s)| b * s.share).sum());
        both.unwrap_or(f64::NAN)
    }

    /// How much more blue than red there is at a meter, over that in the lamp.
    fn blue(&self, nth: usize) -> f64 {
        let Some(all) = self.meter(nth).filter(|m| m.len() > 2) else { return f64::NAN };
        let strands = self.table.strands();
        let mean = |blue: bool| {
            let side = |w: f64| if blue { w < 0.49 * UM } else { w > 0.59 * UM };
            let some = all.iter().zip(strands).filter(|(_, s)| side(s.wave()));
            let (sum, n) = some.fold((0.0, 0.0), |(sum, n), (b, _)| (sum + b, n + 1.0));
            sum / n
        };
        mean(true) / mean(false)
    }

    /// What two arms would show at the meter if an ether carried light along, over
    /// the most that they can show.
    fn with_wind(&self) -> Option<f64> {
        let arms = self.table.arms()?;
        let size = cos(PI * arms.ahead(self.wave(), self.wind?));
        Some(size * size)
    }

    /// Words of a lesson that set something up.
    fn set_up(&mut self, word: &str) {
        let shine = |shine: Shine, wide: f64| {
            move |things: &mut Vec<fs_optics::table::Piece>| {
                for p in things {
                    if let What::Beam { shine: s, wide: w, .. } = &mut p.what {
                        (*s, *w) = (shine, wide);
                    }
                }
            }
        };
        let count = |n: usize| {
            move |things: &mut Vec<fs_optics::table::Piece>| {
                for p in things {
                    if let What::Wall { slits, .. } = &mut p.what {
                        slits.count = n;
                    }
                }
            }
        };
        let bits = |n: usize| {
            move |things: &mut Vec<fs_optics::table::Piece>| {
                for p in things {
                    if let What::Dust { count, .. } = &mut p.what {
                        *count = n;
                    }
                }
            }
        };
        match word {
            "one slit" => self.change(count(1)),
            "two slits" => self.change(count(2)),
            "three slits" => self.change(count(3)),
            "many slits" => self.change(count(9)),
            "laser" => self.change(shine(Shine::One(self.wave()), 0.0)),
            "lamp" => self.change(shine(Shine::One(self.wave()), setups::LAMP)),
            "white" => self.change(shine(Shine::White, 0.0)),
            "hydrogen" => self.change(shine(Shine::Gas(0), 0.0)),
            "mercury" => self.change(shine(Shine::Gas(4), 0.0)),
            "little air" => self.change(bits(25)),
            "much air" => self.change(bits(90)),
            "brightness" => self.shown = Shown::Bright,
            "waves" => self.shown = Shown::Waves,
            "calm" => self.wind = Some(V3::ZERO),
            "wind" => self.wind = Some(v3(0.22, 0.0, 0.0)),
            "quarter wave" => self.change(|things| {
                let across = |p: &&mut fs_optics::table::Piece| {
                    matches!(p.what, What::Mirror { .. }) && p.angle == 0.0
                };
                if let Some(p) = things.iter_mut().find(across) {
                    p.at.x += 3.0 * CELL;
                }
            }),
            "strobe" => self.shown = Shown::Strobe,
            "flying" => self.shown = Shown::Bright,
            "mean" => self.shown = Shown::Eye,
            _ => {}
        }
    }
}

impl Lab for TableLab {
    fn about(&self) -> &str {
        self.text
    }

    fn stage(&mut self, step: &fs_session::Step) {
        step.show.iter().for_each(|word| self.set_up(word));
    }

    fn step(&mut self) {
        let way = self.table.way();
        Rc::make_mut(&mut self.table).step();
        self.flash(way);
        let ready = self.table.printer().is_some() || self.table.settled();
        if self.follows() && ready && self.table.step_number().is_multiple_of(SAMPLE) {
            let bright = self.table.brightness();
            let (sum, count) = Rc::make_mut(&mut self.seen);
            sum.resize(bright.len(), 0.0);
            sum.iter_mut().zip(bright).for_each(|(s, b)| *s += b);
            *count += 1;
        }
    }

    fn step_size(&self) -> f64 {
        self.table.step_size()
    }

    fn step_number(&self) -> u64 {
        self.table.step_number() - self.lead
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn saves(&self) -> usize {
        // A strand is some two million bytes.
        (60 / self.table.strands().len()).max(12)
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        check_table(&self.table)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let energy = ("Energy in the fields", self.table.energy(), "J/m");
        let settled = |x: f64| if self.table.settled() { x } else { f64::NAN };
        match self.about {
            About::Slits => {
                let light = self.slits().map_or(f64::NAN, |(i, slits)| {
                    let p = &self.table.things()[i];
                    let at = p.outwards(v3(0.3 * UM, slits.middle(0), 0.0)) / CELL;
                    let [nx, ny] = self.table.cells();
                    let cell = |x: f64, n: usize| (x.round().max(1.0) as usize).min(n - 2);
                    self.table.strands()[0].flat.bright()(cell(at.x, nx) + nx * cell(at.y, ny))
                        .max(0.0)
                        .sqrt()
                });
                vec![("Size of the waves behind the first slit", light, "of 1"), energy]
            }
            About::Spot => {
                let wide = self.table.focus().and_then(|_| spot(&self.table.strands()[0].flat, 1));
                vec![("Width of the spot", settled(wide.unwrap_or(f64::NAN)) / UM, "µm"), energy]
            }
            About::Arms | About::Ether => {
                let ahead = self.table.arms().map_or(f64::NAN, |a| a.ahead(self.wave(), V3::ZERO));
                let mut all = vec![
                    ("Light at the meter", 100.0 * self.at_meter(0), "% of the lamp"),
                    ("Extra way in the arm to the right", ahead, "waves"),
                ];
                if self.about == About::Ether {
                    let wind = self.with_wind().unwrap_or(f64::NAN);
                    all.push(("With an ether, of the most", 100.0 * wind, "%"));
                }
                all.push(energy);
                all
            }
            About::Colours => {
                let first =
                    self.slits().map(|(_, s)| fs_core::math::asin(self.wave() / s.apart).to_degrees());
                let count = self.slits().map_or(f64::NAN, |(_, s)| s.count as f64);
                vec![
                    ("First bright line of the first colour", first.unwrap_or(f64::NAN), "°"),
                    ("Colours closer than 1 part in this melt together", count, ""),
                    energy,
                ]
            }
            About::Sky => vec![
                ("Blue over red, from the side", settled(self.blue(0)), "times"),
                ("Blue over red, straight ahead", settled(self.blue(1)), "times"),
                energy,
            ],
            About::Grains => {
                let grains = check_table(&self.table).into_iter().find(|v| v.law.id == "OPT-15");
                let says = 1.0 / (self.table.strands().len() as f64).sqrt();
                let grains = grains.map_or(f64::NAN, |v| 100.0 * (v.measured[0] + says));
                vec![("Grains: how uneven the light is", grains, "% of the mean"), energy]
            }
            About::Ring => {
                let [count, dark] = self.ring_readings();
                vec![("Open slits", count, ""), ("Brightness of the ring", dark, "% of beside it"), energy]
            }
        }
    }

    fn view(&self) -> (V3, f64) {
        let size = self.table.size();
        let middle = v3(size.x / 2.0, size.y / 2.0 - 0.2 * UM, 0.0);
        if self.far { (middle + v3(1.1, 0.0, 0.0) * UM, size.y + 1.6 * UM) } else { (middle, size.y) }
    }

    fn speed(&self) -> f64 {
        let [nx, ny] = self.table.cells();
        let cells = (nx * ny * self.table.strands().len()) as f64;
        self.speed * self.strobe.pace.get() * (SWIFT / cells).min(1.0)
    }

    fn observer(&self) -> &str {
        if matches!(self.about, About::Arms | About::Ether) { "Table" } else { "Wall" }
    }

    fn running(&mut self, on: bool) {
        self.strobe.runs = on;
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let (held, words) = self.first;
        Some((camera.to_screen(self.place_of(held)?), words))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        self.draw_all(painter, rect, camera);
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        hands::SLOTS.to_vec()
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        self.put(slot, camera.world_at(at))
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        self.handle(touch)
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| self.all_controls(ui)).inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lab::Phase;
    use fs_laws::State;
    use fs_optics::table::Piece;

    fn settled(mut lab: TableLab) -> TableLab {
        while !lab.table.settled() {
            lab.step();
        }
        lab
    }

    #[track_caller]
    fn sound(lab: &TableLab) {
        for v in lab.laws(1e-3) {
            assert_ne!(v.state(), State::Broken, "{v:?}");
        }
    }

    #[test]
    fn laws_hold_for_all_that_the_sliders_allow() {
        let slits = |count, width, apart| Slits { count, width: width * UM, apart: apart * UM };
        std::thread::scope(|s| {
            for (slits, waves) in [
                (slits(1, 1.0, 1.0), [400.0, 550.0]),
                (slits(1, 6.0, 1.0), [400.0, 750.0]),
                (slits(2, 0.4, 1.0), [400.0, 750.0]),
                (slits(2, 3.2, 4.0), [400.0, 750.0]),
                (slits(5, 0.8, 1.6), [400.0, 750.0]),
                (slits(8, 0.5, 1.0), [400.0, 750.0]),
            ] {
                for nm in waves {
                    s.spawn(move || {
                        let mut lab = TableLab::new(setups::two_slits_setup());
                        lab.change(|things| {
                            things[0].what =
                                What::Beam { shine: Shine::One(nm * 1e-9), wide: 0.0, half: WHOLE };
                            things[1].what = What::Wall { slits, half: WHOLE };
                        });
                        sound(&settled(lab));
                    });
                }
            }
            for high in [1.0, 3.0] {
                for nm in [400.0, 1500.0] {
                    s.spawn(move || {
                        let mut lab = TableLab::new(setups::lens_setup());
                        lab.change(|things| {
                            things[0].what =
                                What::Beam { shine: Shine::One(nm * 1e-9), wide: 0.0, half: WHOLE };
                            let What::Glass { kind: fs_optics::Kind::Lens { high: h, .. }, .. } =
                                &mut things[1].what
                            else {
                                panic!("no lens")
                            };
                            *h = high * UM;
                        });
                        sound(&settled(lab));
                    });
                }
            }
        });
    }

    fn drag(lab: &mut TableLab, from: V3, to: V3) -> Vec<Option<Edit>> {
        let touch = |phase, at| Touch { phase, at, reach: 0.15 * UM };
        let all = [touch(Phase::Down, from), touch(Phase::Move, to), touch(Phase::Up, to)];
        all.into_iter().map(|t| lab.touch(t)).collect()
    }

    #[test]
    fn a_mirror_moved_by_a_quarter_of_a_wave_turns_light_into_dark() {
        let lab = settled(TableLab::new(setups::arms_setup()));
        let bright = lab.at_meter(0);
        let mut lab = lab;
        let mirror = lab.place_of(Held::Thing(2)).unwrap();
        let edits = drag(&mut lab, mirror, mirror + v3(0.15, 0.4, 0.0) * UM);
        assert_eq!(edits, [Some(Edit::None), Some(Edit::New), Some(Edit::None)]);
        // It runs on rails.
        assert_eq!(lab.table.things()[2].at.y, mirror.y);
        let lab = settled(lab);
        assert!(bright > 0.5 && lab.at_meter(0) < 0.04, "{bright} {}", lab.at_meter(0));
        sound(&lab);
    }

    #[test]
    fn everything_in_the_bar_goes_onto_every_table_and_off_again() {
        for slot in 0..hands::SLOTS.len() {
            let mut lab = TableLab::new(setups::two_slits_setup());
            let before = lab.table.things().len();
            let at = v3(9.0, 6.0, 0.0) * UM;
            assert_eq!(lab.put(slot, at), Edit::New, "{slot}");
            (0..300).for_each(|_| lab.step());
            sound(&lab);
            let peak = lab.table.brightness().into_iter().fold(0.0, f64::max);
            assert!(peak.is_finite() && peak < 1000.0, "{slot}: {peak}");
            let last = lab.place_of(Held::Thing(before)).unwrap();
            drag(&mut lab, last, v3(9.0, 40.0, 0.0) * UM);
            assert_eq!(lab.table.things().len(), before, "{slot}");
        }
    }

    #[test]
    fn a_full_table_takes_no_more() {
        let mut lab = TableLab::new(setups::blue_sky_setup());
        // White light has seven colours, and there is room for eight.
        let at = v3(6.0, 8.0, 0.0) * UM;
        assert_eq!((lab.put(0, at), lab.put(0, at)), (Edit::New, Edit::None));
        while lab.put(5, at) == Edit::New {}
        assert!(lab.table.things().len() <= hands::MOST);
    }

    #[test]
    fn the_sky_is_blue_and_the_sunset_is_red() {
        let lab = settled(TableLab::new(setups::blue_sky_setup()));
        assert!(lab.blue(0) > 1.8 && lab.blue(1) < 0.9, "{} {}", lab.blue(0), lab.blue(1));
        let mut more = lab.clone();
        more.set_up("much air");
        let more = settled(more);
        assert!(more.blue(1) < 0.7 * lab.blue(1), "{} {}", more.blue(1), lab.blue(1));
        sound(&more);
    }

    #[test]
    fn a_lamp_has_fewer_grains_than_a_laser() {
        let lab = settled(TableLab::new(setups::speckle_setup()));
        let laser = lab.readings()[0].1;
        let mut lab = lab;
        lab.set_up("lamp");
        let lab = settled(lab);
        assert!(laser > 60.0 && lab.readings()[0].1 < 0.7 * laser, "{laser} {}", lab.readings()[0].1);
        sound(&lab);
    }

    #[test]
    fn an_ether_would_show_but_nothing_does() {
        let mut lab = settled(TableLab::new(setups::ether_setup()));
        lab.wind = Some(v3(0.22, 0.0, 0.0));
        let (seen, says) = (lab.at_meter(0), lab.with_wind().unwrap());
        assert!(seen > 0.5 && says < 0.1, "{seen} {says}");
        // From the front or from the side makes the same difference.
        lab.wind = Some(v3(0.0, 0.22, 0.0));
        assert!((lab.with_wind().unwrap() - says).abs() < 1e-9);
        lab.wind = Some(v3(0.15, 0.15, 0.0));
        assert!(lab.with_wind().unwrap() > 0.99);
    }

    #[test]
    fn two_lamps_never_make_stripes_and_two_lasers_do() {
        let stripes = |things: Vec<Piece>| {
            let mut table = Table::new([200, 240], things);
            table.run(700);
            let bright = table.brightness();
            // Along a line on which one lamp comes closer and the other moves away.
            let line = |j: usize| bright[150 + 200 * j];
            let steps = (90..150).map(|j| (line(j + 1) - line(j)).abs()).sum::<f64>();
            steps / (90..150).map(line).sum::<f64>()
        };
        let point = |y| Piece::new(What::Point { wave: 0.6 * UM }, 3.0, y);
        let laser = |y| {
            let shine = Shine::One(0.6 * UM);
            Piece::new(What::Beam { shine, wide: 0.0, half: 0.4 * UM }, 3.0, y)
        };
        let (lamps, lasers) = (stripes(vec![point(4.5), point(7.5)]), stripes(vec![laser(4.5), laser(7.5)]));
        assert!(lamps < 0.02 && lasers > 0.1, "{lamps} {lasers}");
    }
}
