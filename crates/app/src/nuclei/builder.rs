//! One nucleus, its place on the map, and what it turns into. Two scenes use it:
//! one to build nuclei by hand, and one that follows uranium down to lead.

use super::{NEUTRON, PROTON, Window, draw_chamber, draw_flashes, label, map, spell};
use crate::camera::Camera;
use crate::format::number;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::modern::{GOOD, HALF, HIGH, Hand, SUN, big, choose, either};
use crate::optics::{CHALK, FAINT, Paper, words};
use eframe::egui::{Align2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use fs_core::math::{TAU, cbrt, cos, sin};
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_chamber, check_drop};
use fs_nuclei::matter::AIR;
use fs_nuclei::nuclide::on_map;
use fs_nuclei::{Chamber, Nuclide, Particle, decay, find, nuclides};

const STEP: f64 = 2e-11;
/// Seconds of the chamber in one of watching.
const PACE: f64 = 1.2e-9;
/// What is gone sooner than this never really was a nucleus.
const AT_ONCE: f64 = 1e-12;
/// Radius of a proton in the drawing, and where the heaps are, from the lower left
/// corner of the chamber.
const PIECE: f64 = 0.27;
const HEAPS: [V3; 2] = [v3(0.75, 0.75, 0.0), v3(2.25, 0.75, 0.0)];
/// Where the natural chains of decay begin, and the gas in the cellar.
const STARTS: [(&str, &str); 4] = [
    ("uranium-238", "Uranium-238"),
    ("uranium-235", "Uranium-235"),
    ("thorium-232", "Thorium-232"),
    ("radon-222", "Radon-222"),
];

#[derive(Clone, Copy, Debug)]
struct Piece {
    proton: bool,
    at: V3,
    /// It came out of the nucleus.
    from_it: bool,
    moved: bool,
}

#[derive(Clone)]
pub struct Builder {
    chamber: Chamber,
    /// It goes on by itself, as uranium does.
    chain: bool,
    start: &'static str,
    /// Where it has been on the map: protons, and protons and neutrons.
    past: Vec<(u32, u32)>,
    /// What happened last, in words.
    told: String,
    /// The step at which it will decay by itself.
    due: Option<u64>,
    hand: Hand<Piece>,
}

pub fn nucleus() -> Box<dyn Lab> {
    Box::new(Builder::new("deuteron", false))
}

pub fn uranium() -> Box<dyn Lab> {
    Box::new(Builder::new("uranium-238", true))
}

/// Protons and neutrons packed like oranges, those at the back first: where they
/// are, and whether each is a proton.
fn seats(z: u32, a: u32) -> Vec<(V3, bool)> {
    let apart = 2.0 * PIECE * 0.92;
    let mut all: Vec<V3> = if a < 4 {
        // A few lie side by side.
        let far = if a == 1 { 0.0 } else { 0.55 * apart };
        let turn = |i: u32| TAU * f64::from(i) / f64::from(a);
        (0..a).map(|i| v3(cos(turn(i)), sin(turn(i)), 0.0) * far).collect()
    } else {
        // Corners and middles of the sides of cubes, seen from an odd angle.
        let far = cbrt(f64::from(a)).ceil() as i32 + 1;
        let [x, y, w] = [v3(0.80, 0.36, 0.48), v3(-0.60, 0.48, 0.64), v3(0.0, -0.80, 0.60)];
        let mut all = vec![];
        for i in -far..=far {
            for k in -far..=far {
                for l in (-far..=far).filter(|l| (i + k + l) % 2 == 0) {
                    // Off the middle, so that few are equally far from it.
                    let at =
                        x * (f64::from(i) + 0.31) + y * (f64::from(k) + 0.17) + w * (f64::from(l) + 0.23);
                    all.push(at * (apart / std::f64::consts::SQRT_2));
                }
            }
        }
        all.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
        all.truncate(a as usize);
        let middle = all.iter().sum::<V3>() / f64::from(a);
        all.iter_mut().for_each(|r| *r -= middle);
        all
    };
    // Who is a proton is drawn by lot, the same way each time.
    let mut lots: Vec<(u64, usize)> = (0..all.len()).map(|i| (Random::new(i as u64).bits(), i)).collect();
    if a > 3 {
        lots.sort_unstable();
    }
    let mut proton = vec![false; all.len()];
    lots.iter().take(z as usize).for_each(|l| proton[l.1] = true);
    let mut all: Vec<_> = all.drain(..).zip(proton).collect();
    all.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
    all
}

impl Builder {
    fn new(start: &'static str, chain: bool) -> Self {
        let mut lab = Self {
            chamber: Chamber::new([1.0; 2], STEP, 1911),
            chain,
            start,
            past: vec![],
            told: String::new(),
            due: None,
            hand: Hand::default(),
        };
        lab.chamber.half = lab.window().chamber();
        (lab.chamber.fill, lab.chamber.calm, lab.chamber.fade) = (&AIR, true, 90);
        lab.set(find(start).expect("listed"));
        lab
    }

    fn window(&self) -> Window {
        let wide = if self.chain { 2.25 } else { 3.15 };
        let middle = v3(-6.5 + wide, 0.25, 0.0);
        Window { middle, half: [wide, 3.85], zoom: if self.chain { 45.0 } else { 52.0 } }
    }

    /// Lower left and upper right corner of the map.
    fn map(&self) -> [V3; 2] {
        if self.chain {
            [v3(-1.75, -1.9, 0.0), v3(6.55, 4.1, 0.0)]
        } else {
            [v3(0.1, -0.35, 0.0), v3(6.55, 4.1, 0.0)]
        }
    }

    fn part(&self) -> map::Part {
        if self.chain { map::Part { from: [122.0, 78.8], size: [25.6, 18.5] } } else { map::ALL }
    }

    fn what(&self) -> &'static Particle {
        self.chamber.atoms[0].what
    }

    fn numbers(&self) -> (u32, u32) {
        let what = self.what();
        (what.charge as u32, what.baryon as u32)
    }

    fn known(&self) -> Option<&'static Nuclide> {
        on_map(self.what())
    }

    /// Put this nucleus there, by hand.
    fn set(&mut self, what: &'static Particle) {
        if self.chamber.atoms.is_empty() {
            self.chamber.add_atom(what, V3::ZERO);
        } else {
            self.chamber.swap_atom(0, what);
        }
        self.chamber.calendar = 0.0;
        self.past.clear();
        self.told.clear();
        self.settled();
    }

    /// It has become something. See how long that will last.
    fn settled(&mut self) {
        self.past.push(self.numbers());
        self.chamber.mark();
        let life = decay::half_life(self.what());
        let soon = |seconds: f64| Some(self.chamber.step_number() + (seconds * PACE / STEP) as u64);
        self.due = match life {
            l if l < AT_ONCE => soon(0.9),
            _ if !self.chain => None,
            l if l.is_infinite() => soon(6.0),
            _ => soon(2.2),
        };
    }

    /// Wait for the next decay, however long that takes.
    fn wait(&mut self) {
        self.due = None;
        let old = self.what();
        let steps = self.chamber.happened;
        let Some(long) = self.chamber.wait() else { return };
        if self.chamber.happened == steps {
            self.told = format!("Nobody knows how {} decays", old.name);
            return;
        }
        let waits = (self.chamber.waits, self.chamber.calendar);
        let e = self.chamber.events().next_back().expect("it decayed");
        let sent = |id: &str| e.reaction.after.iter().filter(|p| p.id == id).count();
        let how = if sent("alpha") > 1 {
            "it broke into helium nuclei"
        } else if sent("alpha") > 0 && sent("neutron") + sent("proton") == 0 {
            "a helium nucleus flew out (alpha)"
        } else if sent("electron") > 0 {
            "a neutron became a proton (beta)"
        } else if sent("positron") > 0 {
            "a proton became a neutron (beta)"
        } else if sent("neutron") > 2 {
            "it split in two"
        } else if sent("neutron") > 0 {
            "a neutron dropped out"
        } else if sent("proton") > 0 {
            "a proton dropped out"
        } else {
            "a proton caught an electron"
        };
        self.told = format!("{}: after {}, {how}", old.name, spell(long));
        self.settled();
        // Waiting is not a change by hand.
        (self.chamber.waits, self.chamber.calendar) = waits;
    }

    /// A proton or a neutron more or less.
    fn change(&mut self, proton: bool, more: bool) {
        let (z, a) = self.numbers();
        let step = if more { 1 } else { -1 };
        let new = decay::nucleus(z as i32 + if proton { step } else { 0 }, a as i32 + step);
        let one = find(if proton { "proton" } else { "neutron" }).expect("listed");
        let Some(new) = new else {
            self.told = "Such a nucleus has never been seen. It does not hold together".into();
            return;
        };
        let energy = if more {
            self.chamber.join(0, one, new)
        } else {
            let cost = new.mass + one.mass - self.what().mass;
            self.chamber.swap_atom(0, new);
            -cost
        };
        self.told = match (more, energy > 0.0) {
            (true, true) => {
                format!("Joining set {} MeV free, as light", number((energy * 100.0).round() / 100.0))
            }
            (true, false) => "It had to be pressed in, and will not stay".into(),
            (false, _) => format!("Pulling it out took {} MeV", number((-energy * 100.0).round() / 100.0)),
        };
        if self.past.len() > 60 {
            self.past.remove(0);
        }
        self.settled();
    }

    fn heap(&self, k: usize) -> V3 {
        let w = self.window();
        w.middle - v3(w.half[0], w.half[1], 0.0) + HEAPS[k]
    }

    fn draw_nucleus(&self, p: &Paper, painter: &Painter) {
        let (mut z, mut a) = self.numbers();
        if let Some(h) = self.hand.held.filter(|h| h.from_it && h.moved) {
            z -= u32::from(h.proton);
            a -= 1;
        }
        let middle = self.window().middle;
        // One that is about to fall apart shakes.
        let left = self.due.map_or(u64::MAX, |d| d.saturating_sub(self.chamber.step_number()));
        let shake = if left < 40 { 0.05 * sin(left as f64 * 1.3) } else { 0.0 };
        for (r, proton) in seats(z, a) {
            let at = p.at(middle + v3(r.x + shake, r.y, 0.0));
            // Those at the back are darker.
            let deep = (0.75 + 0.25 * r.z / (PIECE * cbrt(f64::from(a.max(1))))) as f32;
            piece(p, painter, at, proton, deep.clamp(0.5, 1.0));
        }
    }

    /// Energy that holds each piece, for all stable nuclei.
    fn draw_curve(&self, p: &Paper, painter: &Painter) {
        let frame = Rect::from_two_pos(p.at(v3(0.75, -3.75, 0.0)), p.at(v3(6.5, -1.25, 0.0)));
        let spot = |n: &Nuclide| {
            let x = f64::from(n.a) / 250.0;
            let y = n.binding() / f64::from(n.a) / 9.5;
            frame.left_bottom() + Vec2::new(x as f32 * frame.width(), -y as f32 * frame.height())
        };
        let axis = Stroke::new(1.4, CHALK);
        painter.line_segment([frame.left_bottom(), frame.right_bottom()], axis);
        painter.line_segment([frame.left_bottom(), frame.left_top()], axis);
        for n in nuclides().iter().filter(|n| n.half_life > 1e15) {
            painter.circle_filled(spot(n), 1.6, FAINT);
        }
        let top = frame.center_top() - Vec2::new(0.0, 3.0);
        words(painter, top, Align2::CENTER_BOTTOM, "How tightly each piece is held, in MeV", CHALK);
        for mev in [4.0, 8.0] {
            let y = frame.bottom() - (mev / 9.5) as f32 * frame.height();
            let at = Pos2::new(frame.left() - 5.0, y);
            words(painter, at, Align2::RIGHT_CENTER, format!("{mev}"), FAINT);
        }
        let at = frame.center_bottom() + Vec2::new(0.0, 4.0);
        words(painter, at, Align2::CENTER_TOP, "Protons and neutrons together, up to 250", FAINT);
        let fuse = frame.left_bottom() + Vec2::new(0.12 * frame.width(), -0.3 * frame.height());
        words(painter, fuse, Align2::LEFT_CENTER, "↑ joining light ones frees energy", FAINT);
        let Some(n) = self.known() else { return };
        painter.circle(spot(n), 5.0, SUN, Stroke::new(1.4, Color32::BLACK));
        let each = n.binding() / f64::from(n.a);
        let at = spot(n) + Vec2::new(0.0, if each > 5.0 { 9.0 } else { -9.0 });
        let anchor = if each > 5.0 { Align2::CENTER_TOP } else { Align2::LEFT_BOTTOM };
        label(painter, at, anchor, &format!("{each:.1}"), SUN);
    }
}

fn piece(p: &Paper, painter: &Painter, at: Pos2, proton: bool, light: f32) {
    let r = (PIECE * p.camera.scale) as f32;
    let ink = if proton { PROTON } else { NEUTRON };
    painter.circle(at, r, ink.lerp_to_gamma(Color32::BLACK, 1.0 - light), Stroke::new(1.0, Color32::BLACK));
    painter.circle_filled(at - Vec2::splat(0.35 * r), 0.2 * r, Color32::from_white_alpha(70));
}

impl Lab for Builder {
    fn about(&self) -> &str {
        if self.chain {
            "Uranium in the ground decays, and what it turns into decays again, until it is lead. Some steps \
             take billions of years, others less than a blink. One step is radon, a gas that gathers in cellars."
        } else {
            "A nucleus is a heap of protons and neutrons. Protons push each other away, so it takes neutrons to \
             hold them together: about as many in light nuclei, and more in heavy ones. Too many of either, and \
             it decays."
        }
    }

    fn step(&mut self) {
        self.chamber.step();
        if self.due.is_some_and(|d| self.chamber.step_number() >= d) {
            if self.chain && decay::half_life(self.what()).is_infinite() {
                self.set(find(self.start).expect("listed"));
            } else {
                self.wait();
            }
        }
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.chamber.step_number()
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        let mut out = check_chamber(&self.chamber);
        // The drop is only for those near the stable ones.
        out.extend(self.known().filter(|n| n.half_life > 1e5).and_then(check_drop));
        out
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let (z, a) = self.numbers();
        vec![
            ("Protons", f64::from(z), ""),
            ("Neutrons", f64::from(a - z), ""),
            ("Energy that holds it", self.known().map_or(0.0, Nuclide::binding), "MeV"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn speed(&self) -> f64 {
        PACE
    }

    fn observer(&self) -> &str {
        "Nucleus"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some(if self.chain {
            (camera.to_screen(self.window().middle), "Tap it to wait until it decays")
        } else {
            (camera.to_screen(self.heap(1)), "Drag neutrons and protons in. What holds together?")
        })
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "wait" => self.wait(),
                id => self.set(find(id).unwrap_or_else(|| panic!("no nucleus called {id}"))),
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let night = p.within(p.night(-HALF, HALF));
        let w = self.window();
        let inside = draw_chamber(&p, &night, &w, &self.chamber, 0);
        self.draw_nucleus(&p, &inside);
        draw_flashes(&p, &inside, &w, &self.chamber, 1.3, 25.0);
        // The big heaps leave room below, away from the title of the scene.
        let top = if self.chain { V3::Y * -1.95 } else { V3::Y * (w.half[1] - 0.13) };
        let top = p.at(w.middle + top);
        big(&inside, top, Align2::CENTER_TOP, self.what().name, 21.0, CHALK);
        let life = decay::half_life(self.what());
        let (text, ink) = match life {
            l if l.is_infinite() => ("Stable".into(), GOOD),
            l if l < AT_ONCE => ("Falls apart at once".into(), super::lasting(l)),
            l => (format!("Half-life: {}", spell(l)), super::lasting(l)),
        };
        let line = 27.0 * crate::optics::letters(&night);
        words(&inside, top + Vec2::new(0.0, line), Align2::CENTER_TOP, text, ink);
        let told = p.at(w.middle - V3::Y * (w.half[1] - if self.chain { 0.2 } else { 1.65 }));
        let size = 13.0 * crate::optics::letters(&night);
        let wide = (2.0 * w.half[0] * camera.scale) as f32 - 16.0;
        let font = eframe::egui::FontId::proportional(size);
        let galley = inside.layout(self.told.clone(), font, SUN, wide);
        let at = told - Vec2::new(0.5 * galley.size().x, galley.size().y);
        let back = Rect::from_min_size(at, galley.size()).expand(4.0);
        // On a phone, there is no room for it under the name. The map shows the step too.
        if !self.told.is_empty() && !(self.chain && camera.scale < 45.0) {
            inside.rect_filled(back, 4.0, Color32::from_black_alpha(150));
            inside.galley(at, galley, SUN);
        }
        if !self.chain {
            for (k, name) in ["Protons", "Neutrons"].iter().enumerate() {
                let at = self.heap(k);
                for off in [v3(-0.24, -0.1, 0.0), v3(0.24, -0.1, 0.0), v3(0.0, 0.2, 0.0)] {
                    piece(&p, &inside, p.at(at + off), k == 0, 1.0);
                }
                words(&inside, p.at(at - V3::Y * 0.4), Align2::CENTER_TOP, *name, CHALK);
            }
        }
        let [a, b] = self.map();
        let onto = Rect::from_two_pos(p.at(a), p.at(b));
        map::draw(&night, onto, &self.part(), self.known(), &self.past);
        let (from, to) = (onto.right_bottom() + Vec2::new(-130.0, -56.0), Vec2::new(122.0, 9.0));
        if onto.width() > 330.0 {
            for i in 0..24u8 {
                let life = fs_core::math::pow(10.0, -9.0 + 26.0 * f64::from(i) / 23.0);
                let bit = Rect::from_min_size(
                    from + Vec2::new(to.x * f32::from(i) / 24.0, 0.0),
                    Vec2::new(to.x / 24.0 + 0.5, to.y),
                );
                night.rect_filled(bit, 0.0, super::lasting(life));
            }
            let under = Rect::from_min_size(from, to);
            night.rect(under, 0.0, Color32::TRANSPARENT, Stroke::new(1.0, FAINT), StrokeKind::Outside);
            words(&night, under.left_bottom() + Vec2::Y * 2.0, Align2::LEFT_TOP, "soon gone", FAINT);
            words(&night, under.right_bottom() + Vec2::Y * 2.0, Align2::RIGHT_TOP, "lasts", FAINT);
        }
        if self.chain {
            let at = p.at(v3(2.4, -2.35, 0.0));
            let so_far = self.chamber.calendar;
            let text =
                if so_far > 0.0 { format!("{} gone by", spell(so_far)) } else { "The clock starts".into() };
            big(&night, at, Align2::CENTER_TOP, text, 20.0, GOOD);
            let next = at + Vec2::new(0.0, 1.25 * line);
            let done = self.past.len() - 1;
            let text = match life.is_infinite() {
                true => format!("Lead at last, after {done} decays. This one stays as it is"),
                false => format!("{done} decays so far. Each time, chance decides how long it takes"),
            };
            words(&night, next, Align2::CENTER_TOP, text, CHALK);
        } else {
            self.draw_curve(&p, &night);
        }
        if let Some(h) = self.hand.held.filter(|h| h.moved) {
            piece(&p, painter, p.at(h.at), h.proton, 1.0);
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut edit = Edit::None;
            if self.chain {
                let mut start = self.start;
                edit = choose(ui, &mut start, &STARTS);
                if edit != Edit::None {
                    self.start = start;
                    self.set(find(start).expect("listed"));
                }
            }
            let lasts = decay::half_life(self.what()).is_infinite();
            let button = eframe::egui::Button::new("Wait until it decays");
            if ui.add_enabled(!lasts, button).clicked() {
                self.wait();
                edit = either(edit, Edit::New);
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let middle = self.window().middle;
        let (z, a) = self.numbers();
        let size = PIECE * (cbrt(f64::from(a)) + 1.0) + 0.3 * touch.reach;
        match touch.phase {
            Phase::Down => {
                let piece = |proton, from_it| Piece { proton, at: touch.at, from_it, moved: false };
                if !self.chain {
                    let near = |k: usize| (touch.at - self.heap(k)).length() < 0.6 + 0.3 * touch.reach;
                    if let Some(k) = (0..2).find(|&k| near(k)) {
                        return self.hand.down(Some(piece(k == 0, false)));
                    }
                }
                let off = touch.at - middle;
                if off.length() < size {
                    // The one in front, right under the finger.
                    let near = |r: V3| (v3(r.x, r.y, 0.0) - off).length();
                    let all = seats(z, a);
                    let over = all.iter().rev().find(|s| near(s.0) < PIECE);
                    let proton = over.map_or(z > 0, |s| s.1);
                    return self.hand.down(Some(piece(proton, true)));
                }
                let [from, to] = self.map();
                let on = |x: f64, a: f64, b: f64| (a..b).contains(&x);
                if on(touch.at.x, from.x, to.x) && on(touch.at.y, from.y, to.y) {
                    // Any nucleus on the map can be picked.
                    let point = |r: V3| Pos2::new(r.x as f32, -r.y as f32);
                    let onto = Rect::from_two_pos(point(from), point(to));
                    let n = self.part().at(onto, point(touch.at))?;
                    self.set(n.what);
                    return Some(Edit::New);
                }
                self.hand.down(None)
            }
            Phase::Move => {
                let chain = self.chain;
                let h = self.hand.held.as_mut()?;
                (h.at, h.moved) = (touch.at, !chain);
                Some(Edit::None)
            }
            Phase::Up => {
                let h = self.hand.held.take()?;
                if h.from_it && !h.moved {
                    // Only tapped.
                    self.wait();
                    return Some(Edit::New);
                }
                let inside = self.window().holds(h.at);
                let out = (h.at - middle).length() > size;
                match (h.from_it, h.moved) {
                    (true, true) if out && a > 1 => self.change(h.proton, false),
                    (false, true) if inside && (h.at - middle).length() < size + 1.6 => {
                        self.change(h.proton, true)
                    }
                    _ => return Some(Edit::None),
                }
                Some(Edit::New)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heap_has_as_many_as_it_should() {
        for n in nuclides() {
            let all = seats(n.z, n.a);
            assert_eq!((all.len(), all.iter().filter(|s| s.1).count()), (n.a as usize, n.z as usize));
        }
    }
}
