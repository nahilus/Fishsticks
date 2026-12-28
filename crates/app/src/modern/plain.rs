//! The landscape bench seen from above: an electron as a wave on a sheet, atoms
//! and dips that stand in its way, a wall with gaps, and a screen where it is
//! found. See docs/engine/quantum.md.

use super::{BLUE, HALF, HIGH, Hand, SUN, big, choose, either, new_row_if_narrow};
use crate::camera::Camera;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, Slide, eye, handle, words};
use crate::waves::{slide, toggle};
use eframe::egui::{Align2, Color32, Painter, Rect, Stroke, Ui, Vec2};
use fs_core::constants::ELECTRON_MASS;
use fs_core::math::{TAU, cos, sin};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_screen, check_sheet};
use fs_quantum::sheet::{SCREEN, SIZE, WALL, pick};
use fs_quantum::{Flight, Gaps, Plan, Post, Sheet};
use std::rc::Rc;

const NM: f64 = 1e-9;
/// Steps after which nothing more reaches the screen.
const FLIGHT: u64 = 560;
/// Units of the picture for each cell, and most things on the sheet.
const CELL: f64 = 7.4 / SIZE[1] as f64;
/// The screen, seen from the front, and the count.
const FRONT: [f64; 2] = [2.6, 4.5];
const COUNT: [f64; 2] = [4.7, 6.5];
/// Dots that are drawn at most.
const DOTS: usize = 3000;
const POSTS: usize = 60;
/// On copper, electrons at the surface move as if they had this mass.
const COPPER: f64 = 0.38 * ELECTRON_MASS;
/// Radius of an atom, and of a dip.
const ATOM: f64 = 0.27 * NM;
const DIP: f64 = 1.5 * NM;

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Both,
    Watched,
    One,
    NoWall,
}

/// Fences of atoms.
#[derive(Clone, Copy, PartialEq)]
enum Fence {
    Ring,
    Oval,
    Own,
}

#[derive(Clone, Copy, PartialEq)]
enum Grip {
    Gap,
    Post(usize),
    Electron,
}

#[derive(Clone)]
pub struct Plain {
    sheet: Rc<Sheet>,
    plan: Plan,
    /// Mass, wavelength and cells for each wavelength.
    scale: [f64; 3],
    way: Way,
    gaps: Gaps,
    fence: Fence,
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
    /// The chances of all moments added up, as a slow camera would.
    slow: Option<Rc<Vec<f32>>>,
    picture: Slide,
    hand: Hand<Grip>,
}

fn plain(scale: [f64; 3], plan: Plan) -> Plain {
    let [mass, wave, per] = scale;
    let gaps = Gaps { width: 1.2 * NM, apart: 4.0 * NM, open: [true, true], watched: false };
    let mut lab = Plain {
        sheet: Rc::new(Sheet::new(mass, wave, per, plan.clone())),
        way: if plan.gaps.is_some() { Way::Both } else { Way::NoWall },
        gaps: plan.gaps.unwrap_or(gaps),
        plan,
        scale,
        fence: Fence::Own,
        chances: None,
        scout: None,
        found: Rc::new(vec![0; SIZE[1]]),
        dots: Rc::default(),
        fate: 0.0,
        hit: None,
        flight: 0,
        step: 0,
        dice: Random::new(1961),
        slow: None,
        picture: Slide::default(),
        hand: Hand::default(),
    };
    lab.fate = lab.dice.range(0.0, 1.0);
    lab
}

pub fn electrons() -> Box<dyn Lab> {
    let gaps = Gaps { width: 1.2 * NM, apart: 4.0 * NM, open: [true, true], watched: false };
    Box::new(plain([ELECTRON_MASS, 1.2 * NM, 12.0], Plan::wall(gaps, 0.1 * NM)))
}

pub fn corral() -> Box<dyn Lab> {
    let flight = Flight { at: [0.0; 2], wide: [0.4 * NM; 2], way: [0.0; 2] };
    // Electrons at the top of the sea in copper have waves of 3 nm.
    let scale = [COPPER, 2.95 * NM, 24.6];
    let mut lab = plain(scale, Plan { gaps: None, posts: vec![], screen: false, flight });
    lab.set_fence(Fence::Ring);
    Box::new(lab)
}

fn row(y: usize) -> f64 {
    (y as f64 - (SIZE[1] - 1) as f64 / 2.0) * CELL
}

impl Plain {
    fn afresh(&self) -> Sheet {
        let [mass, wave, per] = self.scale;
        Sheet::new(mass, wave, per, self.plan.clone())
    }

    fn set_fence(&mut self, fence: Fence) {
        self.fence = fence;
        // As many atoms as stood in the first ring that was built.
        const COUNT: usize = 48;
        let [a, b] = if fence == Fence::Ring { [7.1 * NM; 2] } else { [7.3 * NM, 5.4 * NM] };
        let mut at = 0.0;
        // Even steps along the fence, also where it bends.
        let whole: f64 = (0..720).map(|i| pace(a, b, f64::from(i) * TAU / 720.0)).sum::<f64>() * TAU / 720.0;
        self.plan.posts.clear();
        for _ in 0..COUNT {
            self.plan.posts.push(Post { at: [a * cos(at), b * sin(at)], radius: ATOM, high: None });
            let fine = 40;
            (0..fine).for_each(|_| at += whole / (COUNT * fine) as f64 / pace(a, b, at));
        }
        // In an oval, begin at one of its two focal points.
        self.plan.flight.at = [-(a * a - b * b).max(0.0).sqrt(), 0.0];
        self.rebuild();
    }

    /// Where the picture begins, and how many columns it shows.
    fn frame(&self) -> (f64, usize) {
        if self.plan.screen { (-6.5, SCREEN) } else { (-0.5 * SIZE[0] as f64 * CELL, SIZE[0]) }
    }

    /// From metres on the sheet to the picture, and back.
    fn spot(&self, at: [f64; 2]) -> V3 {
        let unit = CELL / self.sheet.side();
        v3(self.frame().0 + 0.5 * SIZE[0] as f64 * CELL + at[0] * unit, at[1] * unit, 0.0)
    }

    fn under(&self, r: V3) -> [f64; 2] {
        let unit = CELL / self.sheet.side();
        [(r.x - self.frame().0 - 0.5 * SIZE[0] as f64 * CELL) / unit, r.y / unit]
    }

    fn wall(&self) -> f64 {
        self.frame().0 + WALL[0].midpoint(WALL[1]) as f64 * CELL
    }

    fn rebuild(&mut self) {
        self.gaps.open = [true, self.way != Way::One];
        self.gaps.watched = self.way == Way::Watched;
        self.plan.gaps = (self.way != Way::NoWall).then_some(self.gaps);
        self.sheet = Rc::new(self.afresh());
        if let Some(slow) = &mut self.slow {
            *slow = Rc::new(vec![0.0; SIZE[0] * SIZE[1]]);
        }
        (self.chances, self.scout) = (None, None);
        self.found = Rc::new(vec![0; SIZE[1]]);
        self.dots = Rc::default();
        (self.flight, self.hit) = (0, None);
    }

    /// Work on the chance of each row, over a whole flight, for some steps.
    /// Every electron starts alike.
    fn look_ahead(&mut self, steps: u64) {
        if self.chances.is_some() || !self.plan.screen {
            return;
        }
        let scout = self.scout.take();
        let (mut done, mut one) = scout.unwrap_or_else(|| (0, Rc::new(self.afresh())));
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
        let slow = self.slow.as_ref();
        let density = |i: usize| slow.map_or_else(|| self.sheet.density(i), |s| f64::from(s[i]));
        // Behind a wall it is thin, so each side has its own brightness.
        let side = |from: usize, to: usize| {
            let all = (0..h).step_by(2).flat_map(|y| (from..to).step_by(2).map(move |x| y * w + x));
            all.map(density).fold(0.0, f64::max)
        };
        let cell = self.sheet.side() * self.sheet.side();
        let [a, b] = self.plan.flight.wide;
        let start = if slow.is_some() { 0.0 } else { 1.0 / (TAU * a * b) };
        let split = if self.plan.gaps.is_some() { WALL[0] } else { w };
        let most = if self.plan.screen {
            [side(0, split).max(0.25 * start), side(split.min(w - 2), w).max(0.02 * start)]
        } else {
            // Bright spots may burn out, so that ripples show.
            // The slow camera adds up chances for each cell, not for each square metre.
            let floor = if slow.is_some() { 1e-9 } else { 1e-5 / cell };
            [(0.35 * side(0, split)).max(floor); 2]
        };
        let columns = self.frame().1;
        let shade = |i: usize| {
            let (x, y) = (i % columns, h - 1 - i / columns);
            let wall = self.plan.gaps.is_some() && (WALL[0]..WALL[1]).contains(&x);
            if wall && self.sheet.gap(y).is_none() {
                return Color32::from_rgb(0xC9, 0xD3, 0xCD);
            }
            let part = density(y * w + x) / most[usize::from(x >= split)];
            let bright = part.min(1.0).sqrt() * gone;
            let mix = |a: f64, b: f64| (a + (b - a) * bright) as u8;
            Color32::from_rgb(mix(20.0, 120.0), mix(26.0, 215.0), mix(28.0, 255.0))
        };
        (0..columns * h).map(shade).collect()
    }

    /// The electron is somewhere on the sheet, and goes on until it is gone.
    fn roam(&mut self) {
        Rc::make_mut(&mut self.sheet).step();
        if let Some(slow) = self.slow.as_mut().filter(|_| self.flight.is_multiple_of(3)) {
            let sheet = &self.sheet;
            let unit = sheet.side() * sheet.side();
            Rc::make_mut(slow)
                .iter_mut()
                .enumerate()
                .for_each(|(i, s)| *s += (sheet.density(i) * unit) as f32);
        }
        if self.sheet.probability() < 0.12 {
            self.flight = 0;
            Rc::make_mut(&mut self.sheet).fire();
        }
    }

    fn draw_posts(&self, p: &Paper, painter: &Painter) {
        let unit = CELL / self.sheet.side() * p.camera.scale;
        for post in &self.plan.posts {
            let (at, r) = (p.at(self.spot(post.at)), (post.radius * unit) as f32);
            if post.high.is_some() {
                painter.circle(at, r, SUN.gamma_multiply(0.10), Stroke::new(1.4, SUN));
            } else {
                painter.circle(at, r * 1.25, ORANGE, Stroke::new(1.0, CHALK));
                painter.circle_filled(at - Vec2::splat(r * 0.35), r * 0.4, CHALK.gamma_multiply(0.7));
            }
        }
    }
}

/// How far a point on an ellipse moves for each radian.
fn pace(a: f64, b: f64, at: f64) -> f64 {
    ((a * sin(at)) * (a * sin(at)) + (b * cos(at)) * (b * cos(at))).sqrt()
}

const ORANGE: Color32 = Color32::from_rgb(0xE0, 0x8A, 0x4A);

impl Lab for Plain {
    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "many" => self.many(1000),
                "watched" => {
                    self.way = Way::Watched;
                    self.rebuild();
                }
                "oval" => self.set_fence(Fence::Oval),
                "slow" => self.slow = Some(Rc::new(vec![0.0; SIZE[0] * SIZE[1]])),
                _ => {}
            }
        }
    }

    fn about(&self) -> &str {
        if !self.plan.screen {
            return "Atoms of iron, put one by one in a ring on copper, seen from above. An electron on the \
                    copper is a wave. It bounces between the atoms and makes ripples, as water does in a \
                    round bowl. Tap to put it elsewhere, drag the atoms, or add some.";
        }
        "One electron at a time flies at a wall with two gaps. It travels as a wave through both, and is \
         found at one spot. Each spot is chance, yet together they draw stripes. Then watch which gap it takes."
    }

    fn step(&mut self) {
        self.step += 1;
        self.flight += 1;
        if !self.plan.screen {
            return self.roam();
        }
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
        vec![
            ("Electrons found", f64::from(self.found.iter().sum::<u32>()), ""),
            ("Chance that it is still here", 100.0 * self.sheet.probability(), "%"),
        ]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        (if self.plan.screen { 200.0 } else { 90.0 }) * self.sheet.step_size()
    }

    fn observer(&self) -> &str {
        if self.plan.screen { "Wall" } else { "Copper" }
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        if !self.plan.screen {
            return Some((
                camera.to_screen(v3(1.6, 1.0, 0.0)),
                "Tap here to put the electron in another place",
            ));
        }
        let at = v3((FRONT[0] + FRONT[1]) / 2.0, -3.2, 0.0);
        Some((camera.to_screen(at), "Each dot is one electron. Tap here for 100 more"))
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        let top = 0.5 * SIZE[1] as f64 * CELL;
        let (left, columns) = self.frame();
        let right = left + columns as f64 * CELL;
        let shades = self.shades();
        let onto = Rect::from_two_pos(p.at(v3(left, top, 0.0)), p.at(v3(right, -top, 0.0)));
        self.picture.show(&inside, onto, [columns, SIZE[1]], shades);
        self.draw_posts(&p, &inside);
        let wall = self.wall();
        if let Way::Both | Way::Watched = self.way {
            for s in [1.0, -1.0] {
                let edge = s * (0.5 * (self.gaps.apart + self.gaps.width) / self.sheet.side() * CELL + 0.32);
                handle(&inside, p.at(v3(wall, edge, 0.0)));
            }
        }
        if self.way == Way::Watched {
            let at = p.at(v3(wall + 0.75, 0.5 * self.gaps.apart / self.sheet.side() * CELL + 0.75, 0.0));
            eye(&inside, at, Vec2::new(-0.7, 0.7));
        }
        let at = p.at(v3(left + 0.2, -top + 0.12, 0.0));
        words(&inside, at, Align2::LEFT_BOTTOM, "Bright: likely here", FAINT);
        if !self.plan.screen {
            let across = SIZE[0] as f64 * self.sheet.side() / NM;
            let at = p.at(v3(right - 0.2, -top + 0.12, 0.0));
            words(&inside, at, Align2::RIGHT_BOTTOM, format!("{across:.0} nm wide"), FAINT);
            return;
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
    }

    fn slots(&self) -> Vec<(Icon, &'static str)> {
        vec![
            (Icon::Metal, "An atom in its way"),
            (Icon::Pit, "A dip that bends its wave"),
            (Icon::Slits, "A wall with two gaps"),
        ]
    }

    fn place(&mut self, slot: usize, at: [f64; 2], camera: &Camera) -> Edit {
        let at = self.under(camera.world_at(at));
        let inside = [0, 1].iter().all(|&k| at[k].abs() < 0.5 * SIZE[k] as f64 * self.sheet.side());
        if slot == 2 {
            if self.way != Way::NoWall {
                return Edit::None;
            }
            self.way = Way::Both;
        } else if inside && self.plan.posts.len() < POSTS {
            // A dip as deep as the energy with which the electron flies.
            let speed = self.sheet.speed();
            let deep = -0.5 * self.sheet.mass * speed * speed;
            let dip = slot == 1;
            let (radius, high) = if dip { (DIP, Some(deep)) } else { (ATOM, None) };
            self.plan.posts.push(Post { at, radius, high });
            self.fence = Fence::Own;
        } else {
            return Edit::None;
        }
        self.rebuild();
        Edit::New
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut edit = Edit::None;
            if !self.plan.screen {
                let mut fence = self.fence;
                edit = choose(ui, &mut fence, &[(Fence::Ring, "Ring"), (Fence::Oval, "Oval")]);
                if edit != Edit::None {
                    self.set_fence(fence);
                }
                new_row_if_narrow(ui);
                let slow = self.slow.is_some();
                if toggle(ui, Icon::Camera, "Slow camera: all moments added up", slow) {
                    self.slow = (!slow).then(|| Rc::new(vec![0.0; SIZE[0] * SIZE[1]]));
                    edit = Edit::New;
                }
            }
            if self.plan.screen || self.way != Way::NoWall {
                let ways = [
                    (Way::Both, "Two gaps"),
                    (Way::Watched, "Watch the upper gap"),
                    (Way::One, "One gap"),
                    (Way::NoWall, "No wall"),
                ];
                let shown = if self.plan.screen { &ways[..3] } else { &ways[..] };
                let chosen = choose(ui, &mut self.way, shown);
                new_row_if_narrow(ui);
                let mut nm = self.gaps.width / NM;
                let slid = slide(ui, Icon::SlitWidth, "Width of each gap", &mut nm, 0.8..=2.0, "nm");
                if slid != Edit::None {
                    self.gaps.width = nm * NM;
                }
                let chosen = either(slid, chosen);
                if chosen != Edit::None {
                    self.rebuild();
                    edit = chosen;
                }
            }
            if self.plan.screen && ui.button("+ 1000").on_hover_text("A thousand more, one by one").clicked()
            {
                self.many(1000);
                edit = Edit::New;
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let (wall, unit) = (self.wall(), CELL / self.sheet.side());
        match touch.phase {
            Phase::Down => {
                let front = self.plan.screen && (FRONT[0]..FRONT[1]).contains(&touch.at.x);
                if front && touch.at.y.abs() < 3.7 {
                    self.many(100);
                    self.hand.down(None);
                    return Some(Edit::New);
                }
                let edge = 0.5 * (self.gaps.apart + self.gaps.width) * unit + 0.32;
                let gap = v3(touch.at.x - wall, touch.at.y.abs() - edge, 0.0).length();
                if gap < 0.3 + touch.reach && matches!(self.way, Way::Both | Way::Watched) {
                    return self.hand.down(Some(Grip::Gap));
                }
                let off = |p: &Post| (self.spot(p.at) - touch.at).length() - p.radius * unit;
                let near = (0..self.plan.posts.len())
                    .min_by(|&a, &b| off(&self.plan.posts[a]).total_cmp(&off(&self.plan.posts[b])));
                if let Some(i) = near.filter(|&i| off(&self.plan.posts[i]) < 0.5 * touch.reach) {
                    return self.hand.down(Some(Grip::Post(i)));
                }
                let (left, columns) = self.frame();
                let on = (left..left + columns as f64 * CELL).contains(&touch.at.x) && touch.at.y.abs() < 3.7;
                if self.plan.screen || !on {
                    return self.hand.down(None);
                }
                // Put the electron here.
                self.plan.flight.at = self.under(touch.at);
                self.rebuild();
                self.hand.down(Some(Grip::Electron));
                self.hand.edit()
            }
            Phase::Move => {
                let cell = 2.0 * self.sheet.side();
                match self.hand.held? {
                    Grip::Gap => {
                        let half = (touch.at.y.abs() - 0.32) / unit;
                        let apart =
                            (2.0 * half - self.gaps.width).clamp(self.gaps.width + 0.4 * NM, 6.5 * NM);
                        // Whole cells, so that not every point of a drag starts again.
                        let apart = (apart / cell).round() * cell;
                        if (apart - self.gaps.apart).abs() < 0.5 * cell {
                            return Some(Edit::None);
                        }
                        self.gaps.apart = apart;
                    }
                    Grip::Post(i) => {
                        self.plan.posts[i].at = self.under(touch.at);
                        self.fence = Fence::Own;
                    }
                    Grip::Electron => self.plan.flight.at = self.under(touch.at),
                }
                self.rebuild();
                self.hand.edit()
            }
            Phase::Up => {
                if let Some(Grip::Post(i)) = self.hand.held {
                    // Carried off the sheet, it is gone.
                    let at = self.plan.posts[i].at;
                    if (0..2).any(|k| at[k].abs() > 0.5 * SIZE[k] as f64 * self.sheet.side()) {
                        self.plan.posts.remove(i);
                        self.rebuild();
                    }
                }
                self.hand.up()
            }
        }
    }
}
