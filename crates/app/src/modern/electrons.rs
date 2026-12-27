//! Electrons go through two gaps, one at a time.

use super::{BLUE, HALF, HIGH, Hand, big, choose, new_row_if_narrow};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, Slide, eye, handle, words};
use crate::waves::slide;
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::constants::ELECTRON_MASS;
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_screen, check_sheet};
use fs_quantum::sheet::{SCREEN, SIZE, WALL, pick};
use fs_quantum::{Gaps, Sheet};
use std::rc::Rc;

const NM: f64 = 1e-9;
const WAVE: f64 = 1.2 * NM;
/// Steps after which nothing more reaches the screen.
const FLIGHT: u64 = 560;
/// The picture: left, middle, and units for each cell.
const LEFT: f64 = -6.5;
const CELL: f64 = 7.4 / SIZE[1] as f64;
/// The screen, seen from the front, and the count.
const FRONT: [f64; 2] = [2.6, 4.5];
const COUNT: [f64; 2] = [4.7, 6.5];
/// Dots that are drawn at most.
const DOTS: usize = 3000;

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Both,
    Watched,
    One,
}

#[derive(Clone)]
pub struct Electrons {
    sheet: Rc<Sheet>,
    gaps: Gaps,
    way: Way,
    /// Chance of each row, once a whole flight has been worked out, and the
    /// flight that goes ahead to work it out.
    chances: Option<Rc<Vec<f64>>>,
    scout: Option<(u64, Rc<Sheet>)>,
    found: Rc<Vec<u32>>,
    dots: Rc<Vec<[f32; 2]>>,
    /// Where the present one will be found, as a part of all that arrive.
    fate: f64,
    /// It has been found, at this step of the flight.
    hit: Option<(u64, usize)>,
    flight: u64,
    step: u64,
    dice: Random,
    picture: Slide,
    hand: Hand<()>,
}

pub fn electrons() -> Box<dyn Lab> {
    let gaps = Gaps { width: 1.2 * NM, apart: 4.0 * NM, open: [true, true], watched: false };
    let mut lab = Electrons {
        sheet: Rc::new(Sheet::new(ELECTRON_MASS, WAVE, 12.0, gaps)),
        gaps,
        way: Way::Both,
        chances: None,
        scout: None,
        found: Rc::new(vec![0; SIZE[1]]),
        dots: Rc::default(),
        fate: 0.0,
        hit: None,
        flight: 0,
        step: 0,
        dice: Random::new(1961),
        picture: Slide::default(),
        hand: Hand::default(),
    };
    lab.fate = lab.dice.range(0.0, 1.0);
    Box::new(lab)
}

fn row(y: usize) -> f64 {
    (y as f64 - (SIZE[1] - 1) as f64 / 2.0) * CELL
}

impl Electrons {
    fn rebuild(&mut self) {
        self.gaps.open = [true, self.way != Way::One];
        self.gaps.watched = self.way == Way::Watched;
        self.sheet = Rc::new(Sheet::new(ELECTRON_MASS, WAVE, 12.0, self.gaps));
        (self.chances, self.scout) = (None, None);
        self.found = Rc::new(vec![0; SIZE[1]]);
        self.dots = Rc::default();
        (self.flight, self.hit) = (0, None);
    }

    /// Work on the chance of each row, over a whole flight, for some steps.
    /// Every electron starts alike.
    fn look_ahead(&mut self, steps: u64) {
        if self.chances.is_some() {
            return;
        }
        let new = || (0, Rc::new(Sheet::new(ELECTRON_MASS, WAVE, 12.0, self.gaps)));
        let (mut done, mut one) = self.scout.take().unwrap_or_else(new);
        for _ in 0..steps.min(FLIGHT - done) {
            Rc::make_mut(&mut one).step();
            done += 1;
        }
        if done == FLIGHT {
            self.chances = Some(Rc::new(one.caught().to_vec()));
        } else {
            self.scout = Some((done, one));
        }
    }

    fn chances(&mut self) -> Rc<Vec<f64>> {
        self.look_ahead(FLIGHT);
        self.chances.clone().expect("the whole flight was worked out")
    }

    fn mark(&mut self, y: usize) {
        Rc::make_mut(&mut self.found)[y] += 1;
        let spot = [self.dice.range(0.04, 0.96) as f32, (y as f64 + self.dice.range(-0.5, 0.5)) as f32];
        let dots = Rc::make_mut(&mut self.dots);
        if dots.len() < DOTS {
            dots.push(spot);
        }
    }

    /// Many more, each on its own, without showing their flights.
    fn many(&mut self, count: usize) {
        let chances = self.chances();
        let whole = chances.iter().sum();
        for _ in 0..count {
            if let Some(y) = pick(&chances, &mut self.dice, whole) {
                self.mark(y);
            }
        }
    }

    fn shades(&self) -> Vec<Color32> {
        let [w, h] = SIZE;
        let gone = self.hit.map_or(1.0, |(at, _)| 1.0 - (self.flight - at) as f64 / 12.0).max(0.0);
        // Behind the wall it is thin, so each side has its own brightness.
        let side = |from: usize, to: usize| {
            let all = (0..h).step_by(2).flat_map(|y| (from..to).step_by(2).map(move |x| y * w + x));
            all.map(|i| self.sheet.density(i)).fold(0.0, f64::max)
        };
        let start = 1.0 / (std::f64::consts::TAU * 270.0 * self.sheet.side() * self.sheet.side());
        let most = [side(0, WALL[0]).max(0.25 * start), side(WALL[1], w).max(0.02 * start)];
        let shade = |i: usize| {
            let (x, y) = (i % SCREEN, h - 1 - i / SCREEN);
            if self.sheet.solid(x, y) {
                return Color32::from_rgb(0xC9, 0xD3, 0xCD);
            }
            let part = self.sheet.density(y * w + x) / most[usize::from(x >= WALL[0])];
            let bright = part.min(1.0).sqrt() * gone;
            let mix = |a: f64, b: f64| (a + (b - a) * bright) as u8;
            Color32::from_rgb(mix(20.0, 120.0), mix(26.0, 215.0), mix(28.0, 255.0))
        };
        (0..SCREEN * h).map(shade).collect()
    }
}

impl Lab for Electrons {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "many" => self.many(1000),
                "watched" => {
                    self.way = Way::Watched;
                    self.rebuild();
                }
                _ => {}
            }
        }
    }

    fn about(&self) -> &str {
        "One electron at a time flies at a wall with two gaps. It travels as a wave through both, and is \
         found at one spot. Each spot is chance, yet together they draw stripes. Then watch which gap it takes."
    }

    fn step(&mut self) {
        self.step += 1;
        self.flight += 1;
        if let Some((at, _)) = self.hit {
            if self.flight > at + 14 {
                (self.flight, self.hit) = (0, None);
                self.fate = self.dice.range(0.0, 1.0);
                Rc::make_mut(&mut self.sheet).fire();
            }
            return;
        }
        Rc::make_mut(&mut self.sheet).step();
        // Nothing arrives before this is done.
        self.look_ahead(3);
        if self.flight < FLIGHT / 3 {
            return;
        }
        // Those that bounce off the wall are left out, so each one shown arrives.
        let whole: f64 = self.chances().iter().sum();
        let mut left = self.fate * whole - self.sheet.caught().iter().sum::<f64>();
        if left < 0.0 || self.flight >= FLIGHT {
            let now = self.sheet.caught_now();
            // Go back through what arrived in this step.
            let y = now.iter().position(|c| {
                left += c;
                left >= 0.0
            });
            let y = y.unwrap_or(SIZE[1] / 2);
            self.mark(y);
            self.hit = Some((self.flight, y));
        }
    }

    fn step_size(&self) -> f64 {
        self.sheet.step_size()
    }

    fn step_number(&self) -> u64 {
        self.step
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        let mut all = vec![check_sheet(&self.sheet)];
        if let Some(chances) = &self.chances {
            all.extend(check_screen(&self.found, chances));
        }
        all
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![("Electrons found", f64::from(self.found.iter().sum::<u32>()), "")]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        200.0 * self.sheet.step_size()
    }

    fn observer(&self) -> &str {
        "Wall"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let at = v3((FRONT[0] + FRONT[1]) / 2.0, -3.2, 0.0);
        Some((camera.to_screen(at), "Each dot is one electron. Tap here for 100 more"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let top = 0.5 * SIZE[1] as f64 * CELL;
        let right = LEFT + SCREEN as f64 * CELL;
        let shades = self.shades();
        let onto = Rect::from_two_pos(p.at(v3(LEFT, top, 0.0)), p.at(v3(right, -top, 0.0)));
        self.picture.show(&inside, onto, [SCREEN, SIZE[1]], shades);
        let wall = LEFT + WALL[0].midpoint(WALL[1]) as f64 * CELL;
        if self.way != Way::One {
            for s in [1.0, -1.0] {
                let edge = s * (0.5 * (self.gaps.apart + self.gaps.width) / self.sheet.side() * CELL + 0.32);
                handle(&inside, p.at(v3(wall, edge, 0.0)));
            }
        }
        if self.way == Way::Watched {
            let at = p.at(v3(wall + 0.75, 0.5 * self.gaps.apart / self.sheet.side() * CELL + 0.75, 0.0));
            eye(&inside, at, Vec2::new(-0.7, 0.7));
        }
        // The screen from the front.
        let front = Rect::from_two_pos(p.at(v3(FRONT[0], top, 0.0)), p.at(v3(FRONT[1], -top, 0.0)));
        inside.rect(front, 3.0, Color32::BLACK, Stroke::new(1.4, FAINT), eframe::egui::StrokeKind::Outside);
        for d in self.dots.iter() {
            let y = p.at(v3(0.0, (f64::from(d[1]) - (SIZE[1] - 1) as f64 / 2.0) * CELL, 0.0)).y;
            inside.circle_filled(eframe::egui::pos2(front.left() + d[0] * front.width(), y), 1.4, BLUE);
        }
        if let Some((at, y)) = self.hit {
            let age = (self.flight - at) as f32 / 14.0;
            let ring = Stroke::new(2.0, Color32::WHITE.gamma_multiply(1.0 - age));
            inside.circle_stroke(p.at(v3(right, row(y), 0.0)), 4.0 + 14.0 * age, ring);
        }
        // How many at each height, and the chances.
        const GROUP: usize = 5;
        let counts: Vec<u32> = self.found.chunks(GROUP).map(|c| c.iter().sum()).collect();
        let total = f64::from(self.found.iter().sum::<u32>());
        let most = f64::from(counts.iter().copied().max().unwrap_or(0)).max(4.0);
        let wide = COUNT[1] - COUNT[0];
        for (i, n) in counts.iter().enumerate() {
            let y = row(i * GROUP) - CELL / 2.0;
            let long = COUNT[0] + wide * f64::from(*n) / most;
            let bar =
                Rect::from_two_pos(p.at(v3(COUNT[0], y, 0.0)), p.at(v3(long, y + GROUP as f64 * CELL, 0.0)));
            inside.rect_filled(bar.shrink2(Vec2::new(0.0, 0.5)), 0.0, BLUE.gamma_multiply(0.6));
        }
        if let Some(chances) = self.chances.as_ref().filter(|_| total > 30.0) {
            let whole: f64 = chances.iter().sum();
            let spot = |(y, c): (usize, &f64)| {
                let due = c / whole * total * GROUP as f64 / most;
                p.at(v3(COUNT[0] + wide * due.min(1.1), row(y), 0.0))
            };
            inside.line(chances.iter().enumerate().map(spot).collect(), Stroke::new(1.6, CHALK));
        }
        let at = front.center_bottom() - Vec2::new(0.0, 8.0);
        big(&inside, at, Align2::CENTER_BOTTOM, format!("{total:.0}"), 20.0, Color32::WHITE);
        let at = p.at(v3(LEFT + 0.2, -top + 0.12, 0.0));
        words(&inside, at, Align2::LEFT_BOTTOM, "Bright: likely to be here", FAINT);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let ways =
                [(Way::Both, "Two gaps"), (Way::Watched, "Watch the upper gap"), (Way::One, "One gap")];
            let mut edit = choose(ui, &mut self.way, &ways);
            new_row_if_narrow(ui);
            let mut nm = self.gaps.width / NM;
            let slid = slide(ui, Icon::SlitWidth, "Width of each gap", &mut nm, 0.8..=2.0, "nm");
            if slid != Edit::None {
                self.gaps.width = nm * NM;
                edit = slid;
            }
            if edit != Edit::None {
                self.rebuild();
            }
            if ui.button("+ 1000").on_hover_text("A thousand more, one by one").clicked() {
                self.many(1000);
                edit = Edit::New;
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let wall = LEFT + WALL[0].midpoint(WALL[1]) as f64 * CELL;
        match touch.phase {
            Phase::Down => {
                if (FRONT[0]..FRONT[1]).contains(&touch.at.x) && touch.at.y.abs() < 3.7 {
                    self.many(100);
                    self.hand.down(None);
                    return Some(Edit::New);
                }
                let edge = 0.5 * (self.gaps.apart + self.gaps.width) / self.sheet.side() * CELL + 0.32;
                let gap = v3(touch.at.x - wall, touch.at.y.abs() - edge, 0.0).length();
                self.hand.down((gap < 0.3 + touch.reach && self.way != Way::One).then_some(()))
            }
            Phase::Move => {
                self.hand.held?;
                let half = (touch.at.y.abs() - 0.32) / CELL * self.sheet.side();
                let apart = (2.0 * half - self.gaps.width).clamp(self.gaps.width + 0.4 * NM, 6.5 * NM);
                // Whole cells, so that not every point of a drag starts again.
                let cell = 2.0 * self.sheet.side();
                let apart = (apart / cell).round() * cell;
                if (apart - self.gaps.apart).abs() < 0.5 * cell {
                    return Some(Edit::None);
                }
                self.gaps.apart = apart;
                self.rebuild();
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
