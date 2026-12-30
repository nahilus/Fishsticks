//! Questions out of a book, whose answers the scene has to give by itself. The
//! questions are from University Physics, volume 1, by OpenStax, in the edition
//! of 2016, which may be shared under CC BY 4.0. What is said about them is our
//! own. See docs/app/examples.md.

use super::SpaceLab;
use crate::lab::Edit;
use crate::{formula, theme};
use eframe::egui::{self, RichText, Ui};
use fs_core::V3;
use fs_core::math::{TAU, atan2};
use fs_space::{Effect, Switch};

/// Metres above the ground at which the tennis ball is hit.
pub const HAND: f64 = 1.0;

/// What a scene is asked, and what its answer rests on.
pub struct Example {
    pub about: &'static str,
    pub hint: (&'static str, &'static str),
    pub note: &'static str,
    /// Number and title of the section, and of the example.
    pub section: &'static str,
    pub name: &'static str,
    pub link: &'static str,
    /// Word for word, without what points to figures.
    pub question: &'static str,
    /// What is done, and its formula.
    pub steps: &'static [(&'static str, &'static str)],
    pub answers: &'static [Answer],
    /// What the scene does not leave out, though the book does.
    pub real: &'static str,
    /// What the scene is doing, once there is a measurement.
    pub after: &'static str,
}

pub struct Answer {
    pub name: &'static str,
    /// As it is printed.
    pub book: &'static str,
    pub unit: &'static str,
    pub digits: usize,
    /// If the book is wrong there.
    pub slip: Option<&'static str>,
}

pub const STANDS: Example = Example {
    about: "A tennis ball flies into the stands, and someone waits there to catch it. When does it come, and \
            how fast? Work it out, then measure it here. Let air slow the ball and see how far off the \
            answer is on a real court.",
    hint: ("Tennis ball", "Tap it, then pull its arrow to aim again"),
    note: "Path of a throw",
    section: "4.3 Projectile Motion",
    name: "Calculating Projectile Motion: Tennis Player",
    link: "https://pressbooks.online.ucf.edu/osuniversityphysics/chapter/4-3-projectile-motion/",
    question: "A tennis player wins a match at Arthur Ashe stadium and hits a ball into the stands at 30 m/s \
               and at an angle 45° above the horizontal. On its way down, the ball is caught by a spectator \
               10 m above the point where the ball was hit. (a) Calculate the time it takes the tennis ball \
               to reach the spectator. (b) What are the magnitude and direction of the ball’s velocity at \
               impact?",
    steps: &[
        (
            "Split the velocity. Up and along are equal at 45°.",
            "v_x = v_{0y} = (30 \"m/s\") cos 45° = 21.2 \"m/s\"",
        ),
        ("Only gravity acts, and only downwards. So the height is", "y = v_{0y}t - frac{1}{2}gt^2"),
        ("Put in 10 m for the height, and solve for the time.", "t = frac{v_{0y} ± sqrt{v_{0y}^2 - 2gy}}{g}"),
        (
            "It is at 10 m twice: at 0.54 s on its way up, and later on its way down. The later one counts.",
            "t = 3.79 \"s\"",
        ),
        (
            "Along, the speed stays. Up, it has changed by then.",
            "v_y = v_{0y} - gt = 21.2 - 9.8 · 3.79 = -15.9 \"m/s\"",
        ),
        ("Join the two again.", "v = sqrt{v_x^2 + v_y^2} = 26.5 \"m/s\""),
    ],
    answers: &[
        Answer { name: "Time until the catch", book: "3.79", unit: "s", digits: 2, slip: None },
        Answer { name: "Speed at the catch", book: "26.5", unit: "m/s", digits: 1, slip: None },
        Answer {
            name: "Angle below level",
            book: "53.1",
            unit: "°",
            digits: 1,
            slip: Some(
                "The book turned its fraction upside down here: 15.9 down and 21.2 along make 36.9° below \
                 level, and 53.1° from straight down.",
            ),
        },
    ],
    real: "Air pushes against a ball this fast with more than its own weight. On a real court it comes down \
           sooner, much slower and far short of the stands.",
    after: "Measured at 10 m, on its way down.",
};

pub const BEND: Example = Example {
    about: "A car drives round a flat bend at 90 km/h. Nothing but the rubbing of its tyres keeps it on the \
            road. How slippery may the road be? Make it more and more slippery, until the car slides out.",
    hint: ("Car", "Under Question, make the road slippery"),
    note: "Circular motion",
    section: "6.3 Centripetal Force",
    name: "What Coefficient of Friction Do Cars Need on a Flat Curve?",
    link: "https://pressbooks.online.ucf.edu/osuniversityphysics/chapter/6-3-centripetal-force/",
    question: "(a) Calculate the centripetal force exerted on a 900.0-kg car that negotiates a 500.0-m radius \
               curve at 25.00 m/s. (b) Assuming an unbanked curve, find the minimum static coefficient of \
               friction between the tires and the road, static friction being the reason that keeps the car \
               from slipping.",
    steps: &[
        (
            "To go round, the car needs a push towards the middle of the bend.",
            "F_c = frac{mv^2}{r} = frac{900 · 25^2}{500} = 1125 \"N\"",
        ),
        ("On flat ground the road carries its whole weight.", "N = mg"),
        ("Tyres that do not slip can push with at most", "F_c ≤ μ_s N = μ_s mg"),
        ("Put both together. The mass drops out.", "μ_s = frac{v^2}{rg} = frac{25^2}{500 · 9.8} = 0.13"),
    ],
    answers: &[
        Answer { name: "Push towards the middle", book: "1125", unit: "N", digits: 0, slip: None },
        Answer { name: "Friction in use", book: "0.13", unit: "", digits: 4, slip: None },
    ],
    real: "Air slows a real car too, and this one coasts with no engine. As it gets slower it needs less and \
           less friction.",
    after: "Measured now, at the tyres.",
};

pub const SWING: Example = Example {
    about: "A ball hangs from the ceiling. It is pulled aside and let go. How fast is it at the lowest point? \
            Pull it further aside yourself and see what that changes.",
    hint: ("Ball on a string", "Pull it aside and let go"),
    note: "Mechanical energy is conserved",
    section: "8.3 Conservation of Energy",
    name: "Simple Pendulum",
    link: "https://pressbooks.online.ucf.edu/osuniversityphysics/chapter/8-3-conservation-of-energy/",
    question: "A particle of mass m is hung from the ceiling by a massless string of length 1.0 m. The \
               particle is released from rest, when the angle between the string and the downward vertical \
               direction is 30°. What is its speed when it reaches the lowest point of its arc?",
    steps: &[
        ("At first it is still, and h higher than the lowest point.", "E = mgh"),
        ("At the lowest point all of that has become motion.", "mgh = frac{1}{2}mv^2"),
        ("So the mass drops out.", "v = sqrt{2gh}"),
        ("The string gives the height.", "h = L - L cos θ = L(1 - cos θ)"),
        ("Put in the numbers.", "v = sqrt{2 · 9.8 · 1.0 · (1 - cos 30°)} = 1.62 \"m/s\""),
    ],
    answers: &[Answer {
        name: "Speed at the lowest point",
        book: "1.62",
        unit: "m/s",
        digits: 3,
        slip: None,
    }],
    real: "Air takes a little of the motion each time, so a real pendulum slowly comes to rest. The wire here \
           stretches by a tenth of a millimetre too, as a real one does.",
    after: "Measured each time it passes the lowest point.",
};

/// What was measured since the scene last started.
#[derive(Clone, Debug, Default)]
pub struct Found {
    pub values: Vec<f64>,
    /// The part of the last step at which it was caught. Then time stops.
    pub at: Option<f64>,
    /// Something is not as in the question any more.
    pub changed: bool,
    /// It has just begun again.
    pub again: bool,
}

/// The angle of a velocity below level, in degrees.
fn dip(v: V3) -> f64 {
    atan2(-v.y, v.x.abs()) * 360.0 / TAU
}

impl SpaceLab {
    /// The thing that the question is about.
    pub fn asked(&self) -> Option<usize> {
        let name = self.setup.things.get(1)?.0;
        self.things.iter().position(|t| t.name == name).filter(|&i| self.world.here(i))
    }

    /// The tyres give all that they can, and it is not enough.
    pub fn slides(&self) -> bool {
        let grip = |i: usize| self.world.grip(i).map(|g| g[1] / (g[0] * self.world.body(i).friction));
        self.asked().and_then(grip).is_some_and(|part| part > 0.998)
    }

    /// Metres by which the car is outside its lane.
    pub fn outside(&self) -> f64 {
        let at = self.asked().map_or(V3::ZERO, |i| self.world.place(i).at);
        (at.x * at.x + at.z * at.z).sqrt() - 500.0
    }

    /// Measure, after a step that began with these.
    pub fn measure(&mut self, before: Option<(V3, V3)>) {
        let (Some(example), Some(i), Some((from, old))) = (self.setup.example, self.asked(), before) else {
            return;
        };
        let (to, new) = (self.world.place(i).at, self.world.velocities()[i]);
        let h = self.world.step_size();
        // When it passes a mark within the step, by halving.
        let when = |past: &dyn Fn(V3) -> bool| {
            (!past(from) && past(to)).then(|| {
                let (mut a, mut b) = (0.0, 1.0);
                for _ in 0..50 {
                    let middle = 0.5 * (a + b);
                    let there = self.world.seen(i, middle).is_some_and(|x| past(x.1));
                    (a, b) = if there { (a, middle) } else { (middle, b) };
                }
                b
            })
        };
        // The speed hardly bends within a step.
        let speed = |t: f64| old + (new - old) * t;
        if example.section == STANDS.section {
            let line = HAND + 10.0;
            if let Some(t) = when(&|r: V3| r.y < line) {
                let v = speed(t);
                let time = self.world.age() - (1.0 - t) * h;
                (self.found.values, self.found.at) = (vec![time, v.length(), dip(v)], Some(t));
            }
        } else if example.section == SWING.section {
            let side = if old.x >= 0.0 { 1.0 } else { -1.0 };
            if let Some(t) = when(&|r: V3| r.x * side >= 0.0) {
                self.found.values = vec![speed(t).length()];
            }
        } else if let Some([weight, side]) = self.world.grip(i) {
            // The tyres need a moment to take hold.
            if self.world.age() > 1.0 {
                self.found.values = vec![side, side / weight];
            }
        }
    }
}

pub fn show(lab: &mut SpaceLab, open: &mut usize, ui: &mut Ui) -> Edit {
    let Some(example) = lab.setup.example else { return Edit::None };
    let mut edit = Edit::None;
    let soft = |ui: &mut Ui, text: &str| {
        ui.add(egui::Label::new(RichText::new(text).small().color(theme::SOFT_INK)).wrap());
    };
    ui.heading("Question");
    ui.add(egui::Label::new(example.question).wrap());
    ui.add_space(2.0);
    ui.spacing_mut().item_spacing.y = 3.0;
    ui.hyperlink_to(RichText::new(format!("{}, “{}”", example.section, example.name)).small(), example.link);
    soft(ui, "From University Physics, volume 1, by OpenStax, 2016. What points to figures is left out.");
    ui.hyperlink_to(RichText::new("CC BY 4.0").small(), "https://creativecommons.org/licenses/by/4.0/");
    ui.separator();

    ui.label(RichText::new("Measured here").strong());
    let air = lab.world.switch(Effect::Air) != Switch::Off;
    ui.horizontal_wrapped(|ui| {
        for (with, name) in [(false, "As in the book"), (true, "With air")] {
            if ui.add(egui::Button::selectable(air == with, name)).clicked() && air != with {
                lab.begin_again(with);
                edit = Edit::New;
            }
        }
        if crate::icons::button(ui, crate::icons::Icon::Restart, "Once more from the start").clicked() {
            lab.begin_again(air);
            edit = Edit::New;
        }
    });
    if example.section == BEND.section
        && let Some(i) = lab.asked()
    {
        ui.horizontal(|ui| {
            ui.label("Friction of the road");
            let mut rub = lab.world.body(i).friction;
            ui.spacing_mut().slider_width = 80.0;
            let one = crate::lab::slide_by(ui, &mut rub, 0.05..=1.0, "", 2);
            if one != Edit::None {
                lab.set_friction(i, rub);
                edit = one;
            }
        });
    }
    let seen = lab.found.values.clone();
    let changed = lab.found.changed;
    // Names take what the two numbers leave.
    let wide = (ui.available_width() - 160.0).max(90.0);
    let row = |ui: &mut Ui, name: RichText, here: RichText, book: RichText| {
        ui.horizontal(|ui| {
            for (wide, text) in [(wide, name), (80.0, here), (64.0, book)] {
                ui.allocate_ui(egui::vec2(wide, 18.0), |ui| {
                    ui.set_width(wide);
                    ui.add(egui::Label::new(text).wrap());
                });
            }
        });
    };
    let head = |t: &str| RichText::new(t).small().color(theme::SOFT_INK);
    row(ui, head(""), head("Here"), head("Book"));
    for (k, a) in example.answers.iter().enumerate() {
        let here = seen.get(k).map_or("…".into(), |v| format!("{v:.*} {}", a.digits, a.unit));
        let here = RichText::new(here).strong().color(theme::GREEN);
        let book = RichText::new(format!("{} {}", a.book, a.unit));
        row(ui, RichText::new(a.name), here, if a.slip.is_some() { book.strikethrough() } else { book });
    }
    for slip in example.answers.iter().filter_map(|a| a.slip) {
        soft(ui, slip);
    }
    let warn = |ui: &mut Ui, text: String| {
        ui.add(egui::Label::new(RichText::new(text).color(theme::ink(theme::ACCELERATION))).wrap());
    };
    if example.section == BEND.section && lab.world.age() > 1.0 && lab.slides() {
        warn(ui, format!("Too slippery! The tyres slide. It is {:.1} m outside its lane.", lab.outside()));
    } else if changed {
        warn(ui, "You changed something, so the book’s answer may not fit any more.".into());
    } else if !seen.is_empty() {
        soft(ui, example.after);
    }
    if air {
        ui.add(egui::Label::new(example.real).wrap());
    }
    ui.separator();

    ui.label(RichText::new("Solution").strong());
    for (k, (say, formula)) in example.steps.iter().enumerate().take(*open) {
        ui.add_space(4.0);
        ui.add(egui::Label::new(format!("{}. {say}", k + 1)).wrap());
        ui.vertical_centered(|ui| formula::lines(ui, formula, 15.0));
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if *open < example.steps.len() {
            let name = if *open == 0 { "Show the first step" } else { "Next step" };
            if ui.button(name).clicked() {
                *open += 1;
            }
        }
        if *open > 0 && ui.button("Hide").clicked() {
            *open = 0;
        }
    });
    edit
}
