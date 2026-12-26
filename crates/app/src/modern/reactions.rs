//! Put particles together, and see whether nature allows it.

use super::{BAD, GOOD, HALF, HIGH, Hand, SUN, arrow, big, choose, either};
use crate::camera::Camera;
use crate::format::number;
use crate::icons::Icon;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::optics::{CHALK, FAINT, Paper, words};
use crate::waves::slide_far;
use eframe::egui::{Align2, Color32, FontId, Painter, Rect, Stroke, StrokeKind, Ui, Vec2};
use fs_core::math::pow;
use fs_core::{Random, V3, v3};
use fs_laws::{Verdict, check_flight};
use fs_nuclei::{Flying, Particle, Reaction, Wrong, find};

/// Before and after, by example. The names say where it happens.
const EXAMPLES: [(&str, &[&str], &[&str], f64); 9] = [
    ("PET scan", &["positron", "electron"], &["photon", "photon"], 0.001),
    ("The Sun", &["proton", "proton"], &["deuteron", "positron", "neutrino"], 0.01),
    ("Smoke alarm", &["americium-241"], &["neptunium-237", "alpha"], 0.0),
    ("Banana", &["potassium-40"], &["calcium-40", "electron", "antineutrino"], 0.0),
    ("Fusion", &["deuteron", "triton"], &["alpha", "neutron"], 0.1),
    ("Lone neutron", &["neutron"], &["proton", "electron", "antineutrino"], 0.0),
    ("X-ray", &["photon", "electron"], &["photon", "electron"], 0.06),
    ("Making antimatter", &["proton", "proton"], &["proton", "proton", "proton", "antiproton"], 7000.0),
    ("Strange pair", &["pion-minus", "proton"], &["kaon-zero", "lambda"], 1200.0),
];

/// What can be picked up, in two rows.
const TRAY: [&str; 18] = [
    "proton",
    "neutron",
    "electron",
    "positron",
    "neutrino",
    "antineutrino",
    "photon",
    "muon",
    "muon-neutrino",
    "deuteron",
    "triton",
    "helium-3",
    "alpha",
    "antiproton",
    "pion-plus",
    "pion-minus",
    "pion-zero",
    "lambda",
];
const ROW: usize = 9;
/// Boxes for before and after: half their size, and their middles.
const BOX: V3 = v3(2.75, 0.72, 0.0);
const MIDDLES: [V3; 2] = [v3(-3.5, 0.55, 0.0), v3(3.5, 0.55, 0.0)];
/// Where they fly.
const ARENA: V3 = v3(1.4, 2.95, 0.0);
const MOST: usize = 5;
const STEP: f64 = 0.01;
/// Steps from one try to the next.
const TURN: u64 = 260;

#[derive(Clone, Copy, Debug)]
struct Held {
    what: &'static Particle,
    at: V3,
}

#[derive(Clone)]
pub struct Reactions {
    reaction: Reaction,
    /// Kinetic energy of the beam, in MeV.
    kinetic: f64,
    out: Option<Vec<Flying>>,
    step: u64,
    since: u64,
    dice: Random,
    hand: Hand<Held>,
}

pub fn reactions() -> Box<dyn Lab> {
    let mut lab = Reactions {
        reaction: Reaction { before: vec![], after: vec![] },
        kinetic: 0.0,
        out: None,
        step: 0,
        since: 0,
        dice: Random::new(1932),
        hand: Hand::default(),
    };
    lab.example(0);
    Box::new(lab)
}

fn tray(i: usize) -> V3 {
    v3(-5.6 + 1.4 * (i % ROW) as f64, -2.55 - 1.15 * (i / ROW) as f64, 0.0)
}

fn tint(p: &Particle) -> Color32 {
    let [r, g, b] = match p {
        _ if p.id == "photon" => [0xF2, 0xC2, 0x3A],
        _ if p.lepton != [0, 0] && p.charge == 0 => [0x7C, 0x8B, 0x86],
        _ if p.lepton != [0, 0] => [0x4F, 0xA3, 0xE0],
        _ if p.baryon < 0 => [0xB0, 0x6A, 0xD9],
        _ if p.baryon > 1 => [0xD9, 0x7A, 0x3A],
        _ if p.baryon == 1 && p.charge == 0 => [0x9A, 0xA6, 0xA0],
        _ if p.baryon == 1 => [0xE2, 0x57, 0x4C],
        _ => [0x3F, 0xB0, 0x8A],
    };
    Color32::from_rgb(r, g, b)
}

/// A name with raised marks, set smaller where it is long.
fn ball(p: &Paper, painter: &Painter, what: &Particle, at: V3, size: f64) {
    let r = (size * p.camera.scale) as f32;
    let at = p.at(at);
    painter.circle(at, r, tint(what), Stroke::new(1.4, CHALK));
    let long = what.symbol.chars().count() as f32;
    let letters = (1.15 * r).min(3.0 * r / long).clamp(6.0, 22.0);
    // Two lines for what would be too small in one.
    if let Some(rest) = what.symbol.strip_prefix("anti-") {
        for (text, up, size) in [("anti", 0.36, 0.55), (rest, -0.24, 0.9)] {
            let at = at - Vec2::new(0.0, up * r);
            painter.text(at, Align2::CENTER_CENTER, text, FontId::proportional(size * r), Color32::BLACK);
        }
        return;
    }
    painter.text(at, Align2::CENTER_CENTER, what.symbol, FontId::proportional(letters), Color32::BLACK);
}

impl Reactions {
    fn example(&mut self, i: usize) {
        let (_, before, after, kinetic) = EXAMPLES[i];
        self.reaction = Reaction::of(before, after);
        self.kinetic = kinetic;
        self.again();
    }

    fn again(&mut self) {
        self.since = self.step;
        let works = !self.reaction.before.is_empty() && self.reaction.wrong().is_empty();
        self.out = if works { self.reaction.happen(self.kinetic, &mut self.dice) } else { None };
    }

    fn side(&mut self, k: usize) -> &mut Vec<&'static Particle> {
        if k == 0 { &mut self.reaction.before } else { &mut self.reaction.after }
    }

    /// Places of those in a box.
    fn seat(&self, k: usize, i: usize) -> V3 {
        let count = [self.reaction.before.len(), self.reaction.after.len()][k];
        MIDDLES[k] + v3((i as f64 - (count as f64 - 1.0) / 2.0) * 1.07, 0.0, 0.0)
    }

    /// Rows of the scales: a name, what is before and after, and whether it fits.
    fn scales(&self) -> Vec<(&'static str, String, bool)> {
        let sum = |all: &[&Particle], of: &dyn Fn(&Particle) -> i32| all.iter().map(|p| of(p)).sum::<i32>();
        let (before, after) = (&self.reaction.before, &self.reaction.after);
        let wrong = self.reaction.wrong();
        let row = |name, of: &dyn Fn(&Particle) -> i32, bad: Wrong| {
            let (a, b) = (sum(before, of), sum(after, of));
            let sign = if a == b { "=" } else { "≠" };
            (name, format!("{a} {sign} {b}").replace('-', "−"), !wrong.contains(&bad))
        };
        let mut all = vec![
            row("Charge", &|p| p.charge, Wrong::Charge),
            row("Protons and neutrons", &|p| p.baryon, Wrong::Baryon),
            row("Electron kind", &|p| p.lepton[0], Wrong::Electron),
        ];
        let any = |of: &dyn Fn(&Particle) -> bool| before.iter().chain(after).any(|p| of(p));
        if any(&|p| p.lepton[1] != 0) {
            all.push(row("Muon kind", &|p| p.lepton[1], Wrong::Muon));
        }
        if any(&|p| p.strange != 0) {
            all.push(row("Strangeness", &|p| p.strange, Wrong::Strangeness));
        }
        if wrong.contains(&Wrong::Spin) {
            all.push(("Spin", "a half is left over".into(), false));
        }
        if wrong.contains(&Wrong::Momentum) {
            all.push(("Momentum", "cannot stay".into(), false));
        }
        let q = self.reaction.q();
        let least = self.reaction.threshold();
        let enough = !wrong.contains(&Wrong::Energy) && self.kinetic >= least;
        let text = if q >= 0.0 {
            format!("{} MeV free", number(q))
        } else {
            format!("needs a beam of {} MeV", number(least))
        };
        all.push(("Energy from mass", text, enough));
        all
    }

    fn draw_flight(&self, p: &Paper, painter: &Painter) {
        let t = (self.step - self.since) as f64 / TURN as f64;
        let came = self.reaction.incoming(self.kinetic);
        // Speeds are shown as they are, as parts of c, but the slowest are lifted
        // so that a heavy nucleus is seen to move at all.
        let shown = |f: &Flying| {
            let u = f.p / f.energy();
            let size = u.length();
            if size == 0.0 { V3::ZERO } else { v3(u.x, u.y, 0.0) / size * pow(size, 0.35) }
        };
        const MEET: f64 = 0.3;
        let clip = Rect::from_two_pos(p.at(ARENA - v3(5.2, 1.35, 0.0)), p.at(ARENA + v3(5.2, 1.35, 0.0)));
        let painter = painter.with_clip_rect(clip.intersect(painter.clip_rect()));
        let show = |f: &Flying, at: V3| {
            let size = 0.16 + 0.05 * fs_core::math::cbrt(f64::from(f.what.baryon.abs()));
            ball(p, &painter, f.what, at, size.max(0.2));
        };
        if t < MEET || self.out.is_none() {
            let back = (MEET - t).max(0.0) * 9.0;
            for (i, f) in came.iter().enumerate() {
                let aside = if self.out.is_none() && came.len() > 1 { 0.3 * (i as f64 - 0.5) } else { 0.0 };
                show(f, ARENA - shown(f) * back + V3::X * aside);
            }
            return;
        }
        let Some(out) = &self.out else { return };
        let far = (t - MEET) * 9.0;
        let burst = ((t - MEET) / 0.12) as f32;
        if burst < 1.0 {
            let ring = Stroke::new(3.0, SUN.gamma_multiply(1.0 - burst));
            painter.circle_stroke(p.at(ARENA), 6.0 + 40.0 * burst, ring);
        }
        for f in out {
            let way = shown(f) * far;
            let trail = Stroke::new(1.6, tint(f.what).gamma_multiply(0.6));
            painter.line_segment([p.at(ARENA), p.at(ARENA + way)], trail);
            show(f, ARENA + way);
        }
    }
}

impl Lab for Reactions {
    fn about(&self) -> &str {
        "What can turn into what? Nature keeps count of charge, of protons and neutrons, and of electrons \
         and neutrinos, and energy must be paid. Drag particles into the two boxes. If every count fits, it \
         happens."
    }

    fn step(&mut self) {
        self.step += 1;
        if self.step - self.since >= TURN {
            self.again();
        }
    }

    fn step_size(&self) -> f64 {
        STEP
    }

    fn step_number(&self) -> u64 {
        self.step
    }

    fn copy(&self) -> Box<dyn Lab> {
        Box::new(self.clone())
    }

    fn laws(&self, _: f64) -> Vec<Verdict> {
        match &self.out {
            Some(out) => check_flight(&self.reaction, &self.reaction.incoming(self.kinetic), out),
            None => vec![],
        }
    }

    fn readings(&self) -> Vec<(&'static str, f64, &'static str)> {
        vec![("Energy from mass, Q", self.reaction.q(), "MeV"), ("Beam", self.kinetic, "MeV")]
    }

    /// Lengths here are only those of the drawing.
    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    fn observer(&self) -> &str {
        "Laboratory"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(self.seat(1, 1)), "Drag one of these out. Does it still happen?"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            if let Some(i) = EXAMPLES.iter().position(|e| e.0 == s) {
                self.example(i);
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let inside = p.within(p.night(-HALF, HALF));
        self.draw_flight(&p, &inside);
        for (k, name) in ["Before", "After"].iter().enumerate() {
            let onto = Rect::from_two_pos(p.at(MIDDLES[k] - BOX), p.at(MIDDLES[k] + BOX));
            let over = self.hand.held.is_some_and(|h| onto.contains(p.at(h.at)));
            let ink = if over { SUN } else { FAINT };
            inside.rect(onto, 10.0, Color32::from_white_alpha(10), Stroke::new(1.6, ink), StrokeKind::Middle);
            let at = onto.left_top() + Vec2::new(9.0, 4.0);
            words(&inside, at, Align2::LEFT_TOP, *name, FAINT);
        }
        let ends =
            [MIDDLES[0] + V3::X * (BOX.x + 0.12), MIDDLES[1] - V3::X * (BOX.x + 0.12)].map(|r| p.at(r));
        let works = self.out.is_some();
        arrow(&inside, ends[0], ends[1], Stroke::new(4.0, if works { GOOD } else { BAD }));
        for k in 0..2 {
            let all = [&self.reaction.before, &self.reaction.after][k];
            for (i, what) in all.iter().enumerate() {
                ball(&p, &inside, what, self.seat(k, i), 0.47);
            }
        }
        // The scales.
        let scales = self.scales();
        let wide = 2.0 * (HALF.x - 0.4) / scales.len() as f64;
        for (i, (name, text, fits)) in scales.iter().enumerate() {
            let x = -HALF.x + 0.4 + wide * (i as f64 + 0.5);
            let at = p.at(v3(x, -1.02, 0.0));
            let ink = if *fits { GOOD } else { BAD };
            let small = camera.scale < 45.0;
            let size = if small { 9.0 } else { 15.0 };
            big(&inside, at, Align2::CENTER_CENTER, text.clone(), size, ink);
            let size = if small { 6.5 } else { 11.5 };
            big(
                &inside,
                at + Vec2::new(0.0, 0.42 * camera.scale as f32),
                Align2::CENTER_CENTER,
                *name,
                size,
                CHALK,
            );
        }
        for (i, id) in TRAY.iter().enumerate() {
            ball(&p, &inside, find(id).expect("listed"), tray(i), 0.42);
        }
        if let Some(h) = self.hand.held {
            ball(&p, &inside, h.what, h.at, 0.52);
            let at = p.at(h.at + V3::Y * 0.6);
            words(&inside, at, Align2::CENTER_BOTTOM, h.what.name, CHALK);
        }
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let now = EXAMPLES.iter().position(|e| Reaction::of(e.1, e.2) == self.reaction);
            let mut pick = now;
            let title = now.map_or("Your own", |i| EXAMPLES[i].0);
            eframe::egui::ComboBox::from_id_salt("examples").selected_text(title).show_ui(ui, |ui| {
                let all: Vec<_> = EXAMPLES.iter().enumerate().map(|(i, e)| (Some(i), e.0)).collect();
                choose(ui, &mut pick, &all);
            });
            let mut edit = Edit::None;
            if let Some(i) = pick.filter(|_| pick != now) {
                self.example(i);
                edit = Edit::New;
            }
            if self.reaction.before.len() > 1 {
                let beam = &mut self.kinetic;
                let slid = slide_far(ui, Icon::Energy, "Energy of the beam", beam, 1e-3..=1e4, "MeV");
                if slid != Edit::None {
                    self.again();
                }
                edit = either(edit, slid);
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        let near = |at: V3| (touch.at - at).length() < 0.5 + 0.5 * touch.reach;
        match touch.phase {
            Phase::Down => {
                if let Some(i) = (0..TRAY.len()).find(|&i| near(tray(i))) {
                    let what = find(TRAY[i]).expect("listed");
                    return self.hand.down(Some(Held { what, at: touch.at }));
                }
                for k in 0..2 {
                    let count = self.side(k).len();
                    if let Some(i) = (0..count).find(|&i| near(self.seat(k, i))) {
                        let what = self.side(k).remove(i);
                        self.hand.down(Some(Held { what, at: touch.at }));
                        self.again();
                        return self.hand.edit();
                    }
                }
                self.hand.down(None)
            }
            Phase::Move => {
                let held = self.hand.held.as_mut()?;
                held.at = touch.at;
                Some(Edit::None)
            }
            Phase::Up => {
                let held = self.hand.held.take()?;
                let inside = |k: usize| {
                    let d = touch.at - MIDDLES[k];
                    d.x.abs() < BOX.x + 0.3 && d.y.abs() < BOX.y + 0.3
                };
                let Some(k) = (0..2).find(|&k| inside(k)) else { return Some(Edit::None) };
                // A beam and a target, or one that decays.
                let room = if k == 0 { 2 } else { MOST };
                if self.side(k).len() >= room {
                    return Some(Edit::None);
                }
                self.side(k).push(held.what);
                self.again();
                self.hand.edit()
            }
        }
    }
}
