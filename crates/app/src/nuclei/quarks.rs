//! Protons, neutrons and their relatives, put together from quarks and pulled
//! apart, which never leaves a quark alone.

use super::{PROTON, Window, ball, draw_chamber, draw_flashes, label};
use crate::camera::Camera;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::modern::{BAD, GOOD, HALF, HIGH, Hand, SUN, big};
use crate::optics::{CHALK, FAINT, Paper, dashes, words};
use eframe::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};
use fs_core::constants::NATURE;
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_chamber};
use fs_nuclei::quarks::{Bag, SNAP, made_of};
use fs_nuclei::{Chamber, Flavour, Quark, Wrong, find};

/// 3.4 fm across.
const VIEW: Window = Window { middle: v3(-2.3, 0.85, 0.0), half: [4.2, 3.25], zoom: 4.2 / 1.7e-15 };
/// Light goes a hundredth of a fm in a step.
const STEP: f64 = 1e-17 / NATURE.c;
/// Radius of a quark in the drawing. In truth, they have no size that anybody has
/// found.
const SIZE: f64 = 0.27;
/// Quarks race about, so a hand near one gets the nearest.
const REACH: f64 = 1.1;
const TRAY: [Quark; 6] = [
    Quark::new(Flavour::Up, false),
    Quark::new(Flavour::Down, false),
    Quark::new(Flavour::Strange, false),
    Quark::new(Flavour::Up, true),
    Quark::new(Flavour::Down, true),
    Quark::new(Flavour::Strange, true),
];
/// The three colours, and those of antiquarks.
const COLOURS: [[u8; 3]; 3] = [[0xF0, 0x62, 0x58], [0x5F, 0xC9, 0x6B], [0x5C, 0x9C, 0xF5]];

#[derive(Clone, Copy, Debug)]
enum Held {
    /// From the tray, or a lone one, not yet in a bag.
    New(Quark, V3),
    /// A quark of a bag, and whether it was moved.
    Bound(usize, usize, bool),
}

#[derive(Clone)]
pub struct Quarks {
    chamber: Chamber,
    /// Quarks that do not make a particle yet, and where they are in the drawing.
    lone: Vec<(Quark, V3)>,
    told: &'static str,
    /// The step of the last change of `told`.
    since: u64,
    hand: Hand<Held>,
}

pub fn quarks() -> Box<dyn Lab> {
    let mut chamber = Chamber::new(VIEW.chamber(), STEP, 1964);
    chamber.fade = 150;
    let mut lab = Quarks { chamber, lone: vec![], told: "", since: 0, hand: Hand::default() };
    lab.fill("proton");
    Box::new(lab)
}

fn tray(i: usize) -> V3 {
    v3(-5.75 + 1.38 * i as f64, -3.3, 0.0)
}

fn colour(k: usize, anti: bool) -> Color32 {
    let [r, g, b] = COLOURS[k % 3];
    // What is left of white without the colour.
    let turned = |x: u8| 0xFF - x / 2 - 0x18;
    if anti { Color32::from_rgb(turned(r), turned(g), turned(b)) } else { Color32::from_rgb(r, g, b) }
}

fn token(p: &Paper, painter: &Painter, q: Quark, at: Pos2, ink: Color32, size: f64) {
    let r = (size * p.camera.scale) as f32;
    painter.circle(at, r, ink, Stroke::new(1.4, CHALK));
    let font = FontId::proportional(1.25 * r);
    painter.text(at - Vec2::new(0.0, 0.05 * r), Align2::CENTER_CENTER, q.letter(), font, Color32::BLACK);
    if q.anti {
        // A bar on top is how an antiquark is written.
        let y = at.y - 0.5 * r;
        painter.hline(at.x - 0.32 * r..=at.x + 0.32 * r, y, Stroke::new(1.6, Color32::BLACK));
    }
}

fn thirds(n: i32) -> String {
    let sign = if n < 0 { "−" } else { "" };
    match n.abs() {
        0 => "0".into(),
        k if k % 3 == 0 => format!("{sign}{}", k / 3),
        1 => format!("{sign}⅓"),
        2 => format!("{sign}⅔"),
        k => format!("{sign}{k}/3"),
    }
}

impl Quarks {
    fn fill(&mut self, id: &str) {
        self.chamber.clear();
        self.lone.clear();
        self.chamber.add_bag(find(id).expect("listed"), V3::ZERO);
        self.tell("");
    }

    fn tell(&mut self, what: &'static str) {
        (self.told, self.since) = (what, self.chamber.step_number());
    }

    /// A quark is dropped here, in the drawing.
    fn drop_quark(&mut self, q: Quark, at: V3) {
        // Bags make room for new quarks.
        if self.lone.is_empty() {
            self.chamber.clear();
        }
        self.lone.push((q, at));
        let kinds: Vec<Quark> = self.lone.iter().map(|l| l.0).collect();
        if let Some(what) = made_of(&kinds) {
            self.lone.clear();
            self.chamber.add_bag(what, V3::ZERO);
            self.tell("");
        } else if kinds.len() > 2 {
            self.tell("Only three of a kind, or a quark with an antiquark, have no colour left");
        }
    }

    /// The bag that is spoken of: the one that is held, or the heaviest.
    fn main(&self) -> Option<&Bag> {
        let by = |b: &&Bag| (b.held.is_some(), b.what.baryon != 0, b.born);
        self.chamber.bags.iter().max_by_key(by)
    }

    fn draw_bag(&self, p: &Paper, painter: &Painter, b: &Bag) {
        let unit = p.camera.scale as f32;
        let middle = p.at(VIEW.out(b.at));
        let far = b.quarks.iter().map(|q| q.r.length()).fold(0.0, f64::max).min(0.6e-15);
        let glow = Color32::from_rgb(0xF0, 0xE6, 0xC8);
        for k in 1..=4u8 {
            let r = (far * VIEW.zoom + 0.45) as f32 * unit * f32::from(k) / 4.0;
            painter.circle_filled(middle, r, glow.gamma_multiply(0.045));
        }
        let seat = |r: V3| p.at(VIEW.out(b.at + r));
        for q in &b.quarks {
            let tight = (q.r.length() / SNAP) as f32;
            let ink = glow.lerp_to_gamma(BAD, tight.clamp(0.0, 1.0));
            // The same pull at any length, so it does not get thinner.
            painter.line_segment([middle, seat(q.r)], Stroke::new(0.13 * unit, ink.gamma_multiply(0.55)));
        }
        for (k, q) in b.quarks.iter().enumerate() {
            // A quark and its antiquark have one colour and what cancels it.
            let k = if b.quarks.len() == 2 { 0 } else { k };
            token(p, painter, q.quark, seat(q.r), colour(k, q.quark.anti), SIZE);
        }
        if self.chamber.bags.len() > 1 {
            let at = middle + Vec2::new(0.0, (0.75 * unit).max(16.0));
            label(painter, at, Align2::CENTER_TOP, &format!("{} {}", b.what.name, b.what.symbol), CHALK);
        }
    }

    /// Where its mass comes from.
    fn draw_mass(&self, p: &Paper, painter: &Painter, b: &Bag) {
        let [motion, strings] = b.parts();
        let bare = b.bare();
        let parts = [
            ("Quarks at rest", bare, PROTON),
            ("Their motion", motion - bare, SUN),
            ("Strings", strings, Color32::from_rgb(0xF0, 0xE6, 0xC8)),
        ];
        let sum: f64 = parts.iter().map(|x| x.1).sum();
        let [left, right, foot, top] = [2.5, 3.2, -2.9, 0.5];
        // The bar grows as a string is pulled.
        let high = |mev: f64| foot + (top - foot) * mev / 2100.0;
        let mut from = 0.0;
        for (i, (name, mev, ink)) in parts.into_iter().enumerate() {
            let bar =
                Rect::from_two_pos(p.at(v3(left, high(from), 0.0)), p.at(v3(right, high(from + mev), 0.0)));
            painter.rect_filled(bar, 0.0, ink);
            from += mev;
            let at = p.at(v3(3.5, -2.35 + 0.95 * i as f64, 0.0));
            words(painter, at, Align2::LEFT_BOTTOM, name, ink);
            let text = format!("{:.0} % of it", 100.0 * mev / sum);
            words(painter, at + Vec2::Y * 1.0, Align2::LEFT_TOP, text, CHALK);
        }
        let whole = Rect::from_two_pos(p.at(v3(left, foot, 0.0)), p.at(v3(right, high(from), 0.0)));
        painter.rect(whole, 0.0, Color32::TRANSPARENT, Stroke::new(1.4, CHALK), StrokeKind::Outside);
        let head = p.at(v3(4.55, 1.05, 0.0));
        let text = format!("{sum:.0} MeV");
        big(painter, head, Align2::CENTER_CENTER, text, 17.0, CHALK);
        words(painter, head - Vec2::Y * 16.0, Align2::CENTER_BOTTOM, "Where its mass comes from", FAINT);
    }
}

impl Lab for Quarks {
    fn about(&self) -> &str {
        "A proton is three quarks on strings that never get weaker, however long. Pull one out, and the string \
         stores so much energy that a new quark and antiquark appear. So nobody ever holds a quark alone."
    }

    fn step(&mut self) {
        self.chamber.step();
        if !self.told.is_empty() && self.chamber.step_number() - self.since > 900 {
            self.told = "";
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
        check_chamber(&self.chamber)
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        let [motion, strings] = self.main().map_or([0.0; 2], Bag::parts);
        vec![("Quarks and their motion", motion, "MeV"), ("Strings", strings, "MeV")]
    }

    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    /// Light goes half a proton's width in a second of watching.
    fn speed(&self) -> f64 {
        100.0 * STEP
    }

    fn observer(&self) -> &str {
        "Middle of the particle"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        let b = self.chamber.bags.first()?;
        let at = VIEW.out(b.at + b.quarks.first()?.r);
        Some((camera.to_screen(at), "Drag a quark out, as far as you can"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "pull" => {
                    self.chamber.hold(0, 0);
                    self.chamber.pull(0, V3::X * 1.3 * SNAP);
                    self.chamber.let_go();
                }
                "turn" => {
                    let down = |b: &Bag| b.quarks.iter().position(|q| q.quark.flavour == Flavour::Down);
                    if let Some(i) = self.chamber.bags.first().and_then(down) {
                        let _ = self.chamber.turn_quark(0, i);
                    }
                }
                id => self.fill(id),
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let night = p.within(p.night(-HALF, HALF));
        let inside = draw_chamber(&p, &night, &VIEW, &self.chamber, 0);
        let unit = camera.scale as f32;
        for b in &self.chamber.bags {
            self.draw_bag(&p, &inside, b);
        }
        for f in self.chamber.flyers() {
            ball(&inside, f.what, p.at(VIEW.out(f.r)), 0.24 * unit);
        }
        draw_flashes(&p, &inside, &VIEW, &self.chamber, 0.8, 90.0);
        for (i, (q, at)) in self.lone.iter().enumerate() {
            // A string with a loose end.
            for (_, other) in &self.lone[..i] {
                dashes(&inside, p.at(*at), p.at(*other), Stroke::new(3.0, BAD));
            }
            let end = *at + v3(0.5, 0.75, 0.0);
            dashes(&inside, p.at(*at), p.at(end), Stroke::new(3.0, BAD.gamma_multiply(0.6)));
            token(&p, &inside, *q, p.at(*at), colour(i, q.anti), SIZE);
        }
        let top = p.at(VIEW.middle + V3::Y * VIEW.half[1]) + Vec2::new(0.0, 8.0);
        let line = 24.0 * crate::optics::letters(&night);
        if !self.lone.is_empty() {
            let sum: i32 = self.lone.iter().map(|q| q.0.thirds()).sum();
            big(&inside, top, Align2::CENTER_TOP, "Not a particle yet", 18.0, BAD);
            let text = format!("Charge {}. Add another quark", thirds(sum));
            words(&inside, top + Vec2::Y * line, Align2::CENTER_TOP, text, CHALK);
        } else if let Some(b) = self.main() {
            big(&inside, top, Align2::CENTER_TOP, b.what.name, 20.0, CHALK);
            let each: Vec<String> = b.quarks.iter().map(|q| thirds(q.quark.thirds())).collect();
            let text = format!("Charge {} = {}", each.join(" + ").replace("+ −", "− "), b.what.charge);
            let at = top + Vec2::Y * line;
            words(&inside, at, Align2::CENTER_TOP, text.replace("= -", "= −"), CHALK);
            self.draw_mass(&p, &night, b);
        }
        if !self.told.is_empty() {
            let at = p.at(VIEW.middle - V3::Y * (VIEW.half[1] - 0.35));
            label(&inside, at, Align2::CENTER_CENTER, self.told, SUN);
        }
        for (i, q) in TRAY.iter().enumerate() {
            token(
                &p,
                &night,
                *q,
                p.at(tray(i)),
                if q.anti { Color32::from_gray(150) } else { Color32::from_gray(215) },
                0.36,
            );
        }
        for (from, text) in [(0, "Up, down and strange quarks"), (3, "Their antiquarks")] {
            let at = p.at(tray(from + 1) - V3::Y * 0.45);
            words(&night, at, Align2::CENTER_TOP, text, FAINT);
        }
        if let Some(Held::New(q, at)) = self.hand.held {
            token(&p, &night, q, p.at(at), Color32::from_gray(215), 0.4);
        }
        let ink = if self.chamber.bags.iter().any(|b| b.length() > 0.5 * SNAP) { GOOD } else { FAINT };
        if ink == GOOD {
            let foot = p.at(VIEW.middle - V3::Y * (VIEW.half[1] - 0.35));
            label(&inside, foot, Align2::CENTER_CENTER, "It pulls back with the weight of 16 tonnes", SUN);
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal(|ui| {
            let mut edit = Edit::None;
            for (id, name) in [("proton", "Proton"), ("neutron", "Neutron"), ("pion-plus", "Pion")] {
                if ui.button(name).clicked() {
                    self.fill(id);
                    edit = Edit::New;
                }
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let near = |at: V3, far: f64| (touch.at - at).length() < far + 0.5 * touch.reach;
        match touch.phase {
            Phase::Down => {
                if let Some(i) = (0..TRAY.len()).find(|&i| near(tray(i), 0.45)) {
                    return self.hand.down(Some(Held::New(TRAY[i], touch.at)));
                }
                if let Some(i) = self.lone.iter().position(|l| near(l.1, SIZE)) {
                    let (q, _) = self.lone.remove(i);
                    self.hand.down(Some(Held::New(q, touch.at)));
                    return self.hand.edit();
                }
                let mut best: Option<(f64, usize, usize)> = None;
                for (i, b) in self.chamber.bags.iter().enumerate() {
                    for (k, q) in b.quarks.iter().enumerate() {
                        let far = (VIEW.out(b.at + q.r) - touch.at).length();
                        if far < REACH + 0.5 * touch.reach && best.is_none_or(|x| far < x.0) {
                            best = Some((far, i, k));
                        }
                    }
                }
                let held = best.map(|(_, i, k)| Held::Bound(i, k, false));
                if let Some((_, i, k)) = best {
                    self.chamber.hold(i, k);
                }
                self.hand.down(held)
            }
            Phase::Move => match self.hand.held? {
                Held::New(q, _) => {
                    self.hand.held = Some(Held::New(q, touch.at));
                    Some(Edit::None)
                }
                Held::Bound(i, k, _) => {
                    self.hand.held = Some(Held::Bound(i, k, true));
                    if self.chamber.pull(i, VIEW.inside(touch.at)) {
                        self.hand.held = None;
                        self.tell("It snapped: a new quark and antiquark tied up the ends");
                        return Some(Edit::New);
                    }
                    self.hand.edit()
                }
            },
            Phase::Up => match self.hand.held.take()? {
                Held::New(q, at) => {
                    if !VIEW.holds(at) {
                        return Some(Edit::None);
                    }
                    self.drop_quark(q, at);
                    Some(Edit::New)
                }
                Held::Bound(i, k, moved) => {
                    self.chamber.let_go();
                    if moved {
                        return Some(Edit::More);
                    }
                    // Only tapped: turn it into its other kind.
                    let told = match self.chamber.turn_quark(i, k) {
                        Ok(()) => "Beta decay: a quark changed its kind",
                        Err(w) if w.contains(&Wrong::Energy) => {
                            "It cannot change its kind: what it would become is heavier"
                        }
                        Err(_) => "This one cannot change its kind here",
                    };
                    self.tell(told);
                    Some(Edit::New)
                }
            },
        }
    }
}
