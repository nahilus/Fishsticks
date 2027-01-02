//! Two nuclei that come at each other, and the hill between them.

use super::{Window, ball, draw_chamber, draw_flashes, label};
use crate::camera::Camera;
use crate::format::number;
use crate::lab::{Edit, Lab, Phase, Touch};
use crate::modern::{BAD, GOOD, HALF, HIGH, Hand, SUN, big, choose, either};
use crate::optics::{CHALK, FAINT, Paper, dashes, handle, words};
use crate::waves::slide_far;
use eframe::egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Ui, Vec2};
use fs_core::math::{ln, pow};
use fs_core::{V3, v3};
use fs_laws::{Verdict, check_chamber, gamow};
use fs_nuclei::{Chamber, Particle, Reaction, hill};

/// 600 fm across.
const VIEW: Window = Window { middle: v3(0.0, 2.45, 0.0), half: [6.5, 1.7], zoom: 6.5 / 3e-13 };
const STEP: f64 = 1.5e-22;
/// They start this far apart.
const FAR: f64 = 5.4e-13;
/// Energies that can be chosen, in keV, for the two together.
const ENERGY: [f64; 2] = [4.0, 1000.0];
/// The picture of the hill: left, right, foot, top. Distances up to `WIDE`, in
/// metres, and energies up to `HIGHEST`, in keV.
const HILL: [f64; 4] = [-5.6, 3.1, -3.7, 0.3];
const WIDE: f64 = 6e-14;
const HIGHEST: f64 = 500.0;
/// How many more to try at one press.
const MANY: u64 = 10_000;

const FUELS: [(&str, [&str; 2], [&str; 2]); 3] = [
    ("Heavy hydrogen and tritium", ["deuteron", "triton"], ["alpha", "neutron"]),
    ("Heavy hydrogen alone", ["deuteron", "deuteron"], ["helium-3", "neutron"]),
    ("With helium-3", ["deuteron", "helium-3"], ["alpha", "proton"]),
];

#[derive(Clone)]
pub struct Fusion {
    chamber: Chamber,
    fuel: usize,
    /// Of both together, for someone who sees them come with equal momentum, in keV.
    energy: f64,
    /// The step of the latest shot, and that of the end of it.
    shot: u64,
    ended: Option<u64>,
    /// Of the many tries: how many, and how many got through.
    tries: [u64; 2],
    hand: Hand<f64>,
}

pub fn fusion() -> Box<dyn Lab> {
    let mut chamber = Chamber::new(VIEW.chamber(), STEP, 1928);
    (chamber.push, chamber.fade) = (true, 700);
    let hand = Hand::default();
    let mut lab = Fusion { chamber, fuel: 0, energy: 60.0, shot: 0, ended: None, tries: [0; 2], hand };
    lab.changed();
    Box::new(lab)
}

impl Fusion {
    fn pair(&self) -> [&'static Particle; 2] {
        let r = &self.chamber.rules[0];
        [r.before[0], r.before[1]]
    }

    fn changed(&mut self) {
        let (_, before, after) = &FUELS[self.fuel];
        self.chamber.rules = vec![Reaction::of(before, after)];
        self.chamber.mark();
        self.tries = [0; 2];
        self.shoot();
    }

    fn shoot(&mut self) {
        let [a, b] = self.pair();
        self.chamber.clear();
        // Energy that they still have at this distance.
        let kinetic = 1e-3 * self.energy - hill::height(a, b, FAR);
        let p = (2.0 * hill::reduced(a, b) * kinetic.max(1e-6)).sqrt();
        let share = a.mass / (a.mass + b.mass);
        self.chamber.shoot(a, -V3::X * (FAR * (1.0 - share)), V3::X * p);
        self.chamber.shoot(b, V3::X * (FAR * share), -V3::X * p);
        (self.shot, self.ended) = (self.chamber.step_number(), None);
    }

    /// Where they turn back, and the chance to get through what is left.
    fn turn(&self) -> (f64, f64) {
        let [a, b] = self.pair();
        let near = hill::height(a, b, 1.0) / (1e-3 * self.energy);
        (near, gamow(a, b, near))
    }

    fn apart(&self) -> Option<f64> {
        let [a, b] = self.pair();
        match self.chamber.flyers() {
            [x, y] if [x.what.id, y.what.id] == [a.id, b.id] => Some((x.r - y.r).length()),
            _ => None,
        }
    }

    fn fused(&self) -> bool {
        self.chamber.events().next_back().is_some()
    }

    /// Where the hand sets the speed: further out is faster, as with a sling.
    fn grip(&self) -> V3 {
        let part = ln(self.energy / ENERGY[0]) / ln(ENERGY[1] / ENERGY[0]);
        v3(1.2 + 4.9 * part, VIEW.middle.y + 1.15, 0.0)
    }

    fn draw_hill(&self, p: &Paper, painter: &Painter) {
        let [a, b] = self.pair();
        let [left, right, foot, top] = HILL;
        let spot = |r: f64, kev: f64| {
            p.at(v3(left + (right - left) * r / WIDE, foot + (top - foot) * kev / HIGHEST, 0.0))
        };
        let touch = hill::touch(a, b);
        let peak = 1e3 * hill::height(a, b, touch);
        let at = |i: i32| {
            let r = touch * pow(WIDE / touch, f64::from(i) / 80.0);
            spot(r, 1e3 * hill::height(a, b, r))
        };
        let line: Vec<Pos2> = (0..=80).map(at).collect();
        let slope = Color32::from_rgb(0x3E, 0x5C, 0x40);
        let mut mesh = Mesh::default();
        for q in &line {
            mesh.colored_vertex(*q, slope);
            mesh.colored_vertex(Pos2::new(q.x, spot(0.0, 0.0).y), slope);
        }
        for i in 0..2 * (line.len() as u32 - 1) {
            mesh.add_triangle(i, i + 1, i + 2);
        }
        painter.add(Shape::mesh(mesh));
        // The hollow where they stick together.
        let wall = [spot(touch, peak.min(HIGHEST)), spot(touch, 0.0), spot(0.0, 0.0)];
        painter.line(wall.to_vec(), Stroke::new(2.2, CHALK));
        painter.line(line, Stroke::new(2.2, CHALK));
        let end = spot(WIDE, 0.0) + Vec2::new(0.0, 5.0);
        words(painter, end, Align2::RIGHT_TOP, "distance between them, up to 60 fm", FAINT);
        words(painter, spot(0.0, 0.0) + Vec2::new(0.0, 5.0), Align2::LEFT_TOP, "touching", FAINT);
        let name = spot(touch, peak.min(HIGHEST)) + Vec2::new(12.0, 0.0);
        let text = format!("The hill: they push each other away. {peak:.0} keV high");
        words(painter, name, Align2::LEFT_CENTER, text, CHALK);
        let (near, _) = self.turn();
        let e = self.energy.min(HIGHEST * 1.02);
        if near < WIDE {
            dashes(painter, spot(near, e), spot(WIDE, e), Stroke::new(1.4, SUN));
        }
        if near > touch {
            // The way through.
            let ink = Stroke::new(2.4, BAD);
            dashes(painter, spot(touch, e), spot(near.min(WIDE), e), ink);
        }
        let r = match self.apart() {
            Some(r) => r,
            None if self.fused() => 0.4 * touch,
            None => WIDE,
        };
        if r < WIDE {
            let high = if r < touch { 0.0 } else { (1e3 * hill::height(a, b, r)).min(HIGHEST) };
            painter.circle(spot(r, high) - Vec2::new(0.0, 7.0), 7.0, SUN, Stroke::new(1.4, Color32::BLACK));
        }
    }
}

/// One in so many, as people say it.
fn odds(chance: f64) -> String {
    match chance {
        c if c > 0.95 => "Nearly every time".into(),
        c if c > 0.095 => format!("{:.0} in 100", 100.0 * c),
        c if c > 1e-6 => {
            let n = 1.0 / c;
            let round = pow(10.0, f64::from(fs_core::math::log10_floor(n) - 1));
            let text = format!("{:.0}", (n / round).round() * round);
            let mut out = String::new();
            for (i, c) in text.chars().enumerate() {
                if i > 0 && (text.len() - i).is_multiple_of(3) {
                    out.push(' ');
                }
                out.push(c);
            }
            format!("1 in {out}")
        }
        c => format!("1 in {}", number(1.0 / c)),
    }
}

impl Lab for Fusion {
    fn about(&self) -> &str {
        "The Sun joins light nuclei, and that is why it shines. But nuclei push each other away. Even in the \
         middle of the Sun, none is fast enough to climb this hill. They get through it now and then, because \
         they are waves too."
    }

    fn step(&mut self) {
        self.chamber.step();
        let now = self.chamber.step_number();
        let over = self.fused() || self.chamber.flyers().len() < 2;
        if over && self.ended.is_none() {
            self.ended = Some(now);
        }
        let rest = if self.fused() { 1.6 } else { 0.3 };
        if self.ended.is_some_and(|e| (now - e) as f64 * STEP > rest * self.speed()) {
            self.shoot();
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
        let (near, chance) = self.turn();
        vec![
            ("Energy of the two", self.energy, "keV"),
            ("Nearest they get", near * 1e15, "fm"),
            ("Chance to join", 100.0 * chance, "%"),
        ]
    }

    fn view(&self) -> (V3, f64) {
        (V3::ZERO, HIGH)
    }

    /// Slow ones are given more time, so that each shot takes as long to watch.
    fn speed(&self) -> f64 {
        let [a, b] = self.pair();
        let v = (2e-3 * self.energy / hill::reduced(a, b)).sqrt() * fs_core::constants::NATURE.c;
        FAR / v / 1.3
    }

    fn observer(&self) -> &str {
        "Middle of the two"
    }

    fn hint(&self, camera: &Camera) -> Option<([f64; 2], &'static str)> {
        Some((camera.to_screen(self.grip()), "Drag this to make them faster, as in a hotter gas"))
    }

    fn stage(&mut self, step: &fs_session::Step) {
        for s in &step.show {
            match s.as_str() {
                "many" => self.tries = [MANY, self.chamber.many(1e-3 * self.energy, MANY)],
                kev => {
                    self.energy = kev.parse().unwrap_or(self.energy);
                    self.changed();
                }
            }
        }
    }

    fn draw(&mut self, painter: &Painter, rect: Rect, camera: &Camera) {
        let p = Paper { painter, rect, camera };
        let night = p.within(p.night(-HALF, HALF));
        let inside = draw_chamber(&p, &night, &VIEW, &self.chamber, 0);
        let unit = camera.scale as f32;
        for f in self.chamber.flyers() {
            ball(&inside, f.what, p.at(VIEW.out(f.r)), 0.24 * unit);
        }
        draw_flashes(&p, &inside, &VIEW, &self.chamber, 0.9, 0.7 * self.speed() / STEP);
        let grip = self.grip();
        let [from, to] = [1.2, 6.1].map(|x| p.at(v3(x, grip.y, 0.0)));
        inside.line_segment([from, to], Stroke::new(3.0, FAINT.gamma_multiply(0.6)));
        words(&inside, from - Vec2::new(8.0, 0.0), Align2::RIGHT_CENTER, "Speed", FAINT);
        handle(&inside, p.at(grip));
        if self.fused() {
            let q = self.chamber.rules[0].q();
            let at = p.at(VIEW.middle - V3::Y * 1.1);
            big(&inside, at, Align2::CENTER_CENTER, format!("Joined! {q:.1} MeV set free"), 17.0, GOOD);
        }
        self.draw_hill(&p, &night);
        let (_, chance) = self.turn();
        let x = 5.0;
        let mut y = 0.25;
        let mut line = |name: &str, text: String, ink: Color32| {
            words(&night, p.at(v3(x, y, 0.0)), Align2::CENTER_CENTER, name, FAINT);
            big(&night, p.at(v3(x, y - 0.42, 0.0)), Align2::CENTER_CENTER, text, 16.0, ink);
            y -= 1.15;
        };
        let hot = hill::as_hot_as(1e-3 * self.energy) / 1e6;
        let hot = if hot < 995.0 {
            format!("{hot:.0} million °C")
        } else {
            format!("{:.1} billion °C", hot / 1e3)
        };
        line("As fast as in a gas of", hot, SUN);
        line("Gets through", odds(chance), if chance > 0.01 { GOOD } else { BAD });
        if self.tries[0] > 0 {
            let text = format!("{} of {}", self.tries[1], "10 000");
            line("Of many more tries", text, CHALK);
        }
        let foot = p.at(v3(x, -3.55, 0.0));
        label(&night, foot, Align2::CENTER_CENTER, "Middle of the Sun:\n15 million °C", CHALK);
    }

    fn controls(&mut self, ui: &mut Ui) -> Edit {
        ui.horizontal_wrapped(|ui| {
            let mut fuel = self.fuel;
            eframe::egui::ComboBox::from_id_salt("fuel").selected_text(FUELS[fuel].0).show_ui(ui, |ui| {
                let all: Vec<_> = FUELS.iter().enumerate().map(|(i, f)| (i, f.0)).collect();
                choose(ui, &mut fuel, &all);
            });
            let mut edit = Edit::None;
            if fuel != self.fuel {
                (self.fuel, edit) = (fuel, Edit::New);
                self.changed();
            }
            let hint = "Energy of the two together";
            let [low, high] = ENERGY;
            let slid = slide_far(ui, crate::icons::Icon::Flame, hint, &mut self.energy, low..=high, "keV");
            if slid != Edit::None {
                self.changed();
            }
            edit = either(edit, slid);
            if ui.button("Try 10 000 times").clicked() {
                self.tries = [MANY, self.chamber.many(1e-3 * self.energy, MANY)];
                edit = Edit::New;
            }
            edit
        })
        .inner
    }

    fn touch(&mut self, touch: Touch) -> Option<Edit> {
        match touch.phase {
            Phase::Down => {
                let off = self.grip() - touch.at;
                self.hand.down((off.length() < 0.35 + touch.reach).then_some(off.x))
            }
            Phase::Move => {
                let part = ((touch.at.x + self.hand.held? - 1.2) / 4.9).clamp(0.0, 1.0);
                self.energy = ENERGY[0] * pow(ENERGY[1] / ENERGY[0], part);
                self.changed();
                self.hand.edit()
            }
            Phase::Up => self.hand.up(),
        }
    }
}
