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
    /// Effects that the book leaves out, and the name of the world with them.
    pub leaves: &'static [Effect],
    pub world: &'static str,
    /// The name of the world without them, and whether the scene starts with them.
    pub plain: &'static str,
    pub starts_real: bool,
    /// Where the question comes from.
    pub from: &'static str,
}

/// What all questions of the physics book share.
const BOOK: Example = Example {
    about: "",
    hint: ("", ""),
    note: "",
    section: "",
    name: "",
    link: "",
    question: "",
    steps: &[],
    answers: &[],
    real: "",
    after: "",
    leaves: &[],
    world: "",
    plain: "As in the book",
    starts_real: false,
    from: "From University Physics, volume 1, by OpenStax, 2016. What points to figures is left out.",
};

/// The same for what Einstein adds. The book on astronomy tells of it, but asks nothing.
const EINSTEIN: Example = Example {
    leaves: &[Effect::Relativity],
    plain: "Newton alone",
    world: "With Einstein",
    starts_real: true,
    from: "The numbers are from Astronomy, by OpenStax, 2017. The question is our own.",
    ..BOOK
};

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
    leaves: &[Effect::Air],
    world: "With air",
    ..BOOK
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
    leaves: &[Effect::Air],
    world: "With air",
    ..BOOK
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
    leaves: &[Effect::Air],
    world: "With air",
    ..BOOK
};

pub const MEASURE: Example = Example {
    about: "How strong is gravity here? A ball on a rod tells. Time one swing, and the length of the rod does \
            the rest. The bar beside it is half as long again, and still it swings along. Change the \
            length of the rod, or the mass of the ball, and see which of them counts.",
    hint: ("Ball on a rod", "Tap it and make it heavier"),
    note: "Pendulum",
    section: "15.4 Pendulums",
    name: "Measuring Acceleration due to Gravity by the Period of a Pendulum",
    link: "https://pressbooks.online.ucf.edu/osuniversityphysics/chapter/15-4-pendulums/",
    question: "What is the acceleration due to gravity in a region where a simple pendulum having a length \
               75.000 cm has a period of 1.7357 s?",
    steps: &[
        ("The time of a small swing hangs only on the length and on gravity.", "T = 2π sqrt{frac{L}{g}}"),
        ("Square both sides.", "T^2 = 4π^2 frac{L}{g}"),
        ("Solve for g.", "g = 4π^2 frac{L}{T^2}"),
        ("Put in the numbers.", "g = 4π^2 · frac{0.75 \"m\"}{(1.7357 \"s\")^2} = 9.83 \"m/s\"^2"),
        (
            "The bar swings like a ball at two thirds of its length, and two thirds of 1.125 m are 0.75 m.",
            "T = 2π sqrt{frac{2L}{3g}}",
        ),
    ],
    answers: &[
        Answer { name: "Time of one swing", book: "1.7357", unit: "s", digits: 3, slip: None },
        Answer { name: "Gravity", book: "9.8281", unit: "m/s²", digits: 2, slip: None },
    ],
    real: "Air makes each swing a little smaller, but hardly changes its time. That is why pendulums were \
           good clocks.",
    after: "Measured from one swing to the next. Pull it far aside, and a swing takes longer than the \
            formula says.",
    leaves: &[Effect::Air],
    world: "With air",
    ..BOOK
};

/// Metres from the bottom of the basin up to where the wheel starts.
pub const BASIN: f64 = 25.0;

pub const CRASH: Example = Example {
    about: "A car and a truck reach a crossing at the same moment, and neither stops. They lock together. \
            Which way does the wreck fly, and how fast? Change the arrows or the masses and try to send it \
            exactly north-east.",
    hint: ("Car", "Press play and watch the crash"),
    note: "Momentum is conserved",
    section: "9.5 Collisions in Multiple Dimensions",
    name: "Traffic Collision",
    link: "https://pressbooks.online.ucf.edu/osuniversityphysics/chapter/9-5-collisions-in-multiple-dimensions/",
    question: "A small car of mass 1200 kg traveling east at 60 km/hr collides at an intersection with a truck \
               of mass 3000 kg that is traveling due north at 40 km/hr. The two vehicles are locked together. \
               What is the velocity of the combined wreckage?",
    steps: &[
        (
            "In the short moment of the crash only the two push on each other. So their momentum together \
             stays, and that is true for each direction by itself.",
            "m_c v_c + m_T v_T = (m_c + m_T)v",
        ),
        ("To the east only the car brings any.", "v_x = frac{1200 · 16.67}{4200} = 4.76 \"m/s\""),
        ("To the north only the truck does.", "v_y = frac{3000 · 11.11}{4200} = 7.94 \"m/s\""),
        ("Join the two.", "v = sqrt{v_x^2 + v_y^2} = 9.26 \"m/s\" = 33.3 \"km/h\""),
        ("The angle, measured from north towards east.", "tan θ = frac{v_x}{v_y} = 0.60 , θ = 31°"),
    ],
    answers: &[
        Answer { name: "Speed of the wreck", book: "33.3", unit: "km/h", digits: 1, slip: None },
        Answer {
            name: "Direction, east of north",
            book: "59",
            unit: "°",
            digits: 0,
            slip: Some(
                "The book turned its fraction upside down here: 4.76 east and 7.94 north make 31° east of \
                 north, and 59° north of east.",
            ),
        },
    ],
    real: "Air hardly matters here. In the two seconds before the crash it takes less than a hundredth of the \
           speed.",
    after: "Measured at the moment they lock. After that the road slows the wreck.",
    leaves: &[Effect::Air],
    world: "With air",
    ..BOOK
};

pub const WHEEL: Example = Example {
    about: "A wheel gets loose on Mars and rolls down into a basin. Half of what the height gives goes into \
            its turning, so it arrives slower than something that slides. Drop a ball beside it and see \
            which one is faster.",
    hint: ("Wheel", "Press play. Then put a ball beside it and race them"),
    note: "Rolling",
    section: "11.1 Rolling Motion",
    name: "Curiosity Rover",
    link: "https://pressbooks.online.ucf.edu/osuniversityphysics/chapter/11-1-rolling-motion/",
    question: "The Curiosity rover was deployed on Mars on August 6, 2012. The wheels of the rover have a \
               radius of 25 cm. Suppose astronauts arrive on Mars in the year 2050 and find the now-inoperative \
               Curiosity on the side of a basin. While they are dismantling the rover, an astronaut \
               accidentally loses a grip on one of the wheels, which rolls without slipping down into the \
               bottom of the basin 25 meters below. If the wheel has a mass of 5 kg, what is its velocity at \
               the bottom of the basin?",
    steps: &[
        ("At first it is still, and h higher than the bottom.", "E = mgh"),
        ("At the bottom it moves and turns.", "mgh = frac{1}{2}mv^2 + frac{1}{2}Iω^2"),
        ("It rolls without slipping, so the two belong together.", "ω = frac{v}{r}"),
        ("Nearly all of a wheel is in its rim, so take it as a ring.", "I = mr^2"),
        ("Then turning takes as much as moving. The mass and the radius drop out.", "gh = v^2"),
        ("Things fall with 3.71 m/s² on Mars.", "v = sqrt{gh} = sqrt{3.71 · 25.0} = 9.63 \"m/s\""),
    ],
    answers: &[Answer { name: "Speed at the bottom", book: "9.63", unit: "m/s", digits: 2, slip: None }],
    real: "The air on Mars is sixty times thinner than ours, so it takes only a little of the speed.",
    after: "Measured each time it passes the bottom.",
    leaves: &[Effect::Air],
    world: "With the air of Mars",
    ..BOOK
};

pub const STATION: Example = Example {
    about: "The space station is not out of reach of gravity: up there Earth pulls nearly as hard as down here. \
            It falls all the time, and moves aside so fast that it misses the ground. How fast is that, and \
            how long does one round take? Pull its arrow and see what a little more or less speed does.",
    hint: ("Space station", "Tap it, then pull the tip of its arrow"),
    note: "Orbits (Kepler's laws)",
    section: "13.4 Satellite Orbits and Energy",
    name: "The International Space Station",
    link: "https://pressbooks.online.ucf.edu/osuniversityphysics/chapter/13-4-satellite-orbits-and-energy/",
    question: "Determine the orbital speed and period for the International Space Station (ISS).",
    steps: &[
        (
            "The station is 400 km above the ground. What counts is how far it is from the middle of Earth.",
            "r = R + h = 6.36 × 10^6 + 0.40 × 10^6 = 6.76 × 10^6 \"m\"",
        ),
        ("Gravity alone keeps it on its circle.", "frac{GMm}{r^2} = frac{mv^2}{r}"),
        (
            "The mass of the station drops out. Earth has 5.96 × 10^24 kg.",
            "v = sqrt{frac{GM}{r}} = 7.67 × 10^3 \"m/s\"",
        ),
        ("One round is as long as the circle.", "T = frac{2πr}{v}"),
        (
            "Put in the numbers. That is about 92 minutes.",
            "T = frac{2π · 6.76 × 10^6}{7.67 × 10^3} = 5.54 × 10^3 \"s\"",
        ),
    ],
    answers: &[
        Answer { name: "Speed", book: "7.67", unit: "km/s", digits: 3, slip: None },
        Answer {
            name: "Time for one round",
            book: "5550",
            unit: "s",
            digits: 0,
            slip: Some(
                "The book takes Earth 10 km larger here than it did for the speed. With the same size for both \
                 it is 5540 s.",
            ),
        },
    ],
    real: "Earth turns, and that makes it 21 km wider at its middle. The extra pull changes the time by some \
           seconds and slowly swings the orbit round.",
    after: "Measured when it comes back to where it was.",
    leaves: &[Effect::Bulge, Effect::Relativity],
    world: "With a wide Earth",
    ..BOOK
};

pub const OVAL: Example = Example {
    about: "Mercury goes round the Sun on an oval. By Newton's rule the oval would lie still for ever, if \
            Mercury had the Sun to itself. In nature it turns, by so little that it took fifty years of \
            puzzling and Einstein to find out why. Watch it turn, and then try Newton alone.",
    hint: ("Mercury", "Watch the green oval turn"),
    note: "Orbits turn",
    section: "24.3 Tests of General Relativity",
    name: "The Orbit of Mercury",
    link: "https://pressbooks.online.ucf.edu/astronomybc/chapter/24-3-tests-of-general-relativity/",
    question: "Mercury's oval is 57.9 million km from its middle to its far end, and stretched by e = 0.206. \
               Mercury goes round once in 88 days. If nothing but the Sun pulls on it, by how much does the \
               point where it is closest to the Sun turn in a century?",
    steps: &[
        (
            "By Newton's rule alone an oval closes, and its closest point stays where it is. Einstein adds a \
             little pull close to the Sun. So each round ends a bit further on.",
            "Δφ = frac{6πGM}{c^2 a(1 - e^2)}",
        ),
        (
            "Put in the Sun and the oval of Mercury. That is a tenth of a second of arc: a hair, seen from \
             200 m.",
            "Δφ = 5.02 × 10^{-7} \"rad\" = 0.1035″",
        ),
        ("In a century Mercury goes round 415 times.", "N = frac{36525}{87.97} = 415.2"),
        ("So it adds up to", "415.2 · 0.1035″ = 43″"),
    ],
    answers: &[Answer { name: "Turn in a century", book: "43", unit: "″", digits: 2, slip: None }],
    real: "The real oval turns by 574″ in a century. The other planets pull it round by 531″, which Newton's \
           rule explains. The last 43″ are what you see here. Drop a planet in, and it pulls \
           the oval about as well.",
    after: "Measured each time Mercury is closest to the Sun.",
    ..EINSTEIN
};

pub const STARLIGHT: Example = Example {
    about: "Light of a far star passes the edge of the Sun on its way to us. The Sun bends it, and the star \
            seems to stand in another place. In 1919 this made Einstein famous. Drag the light closer or \
            further away, or take the Sun out and put a black hole there.",
    hint: ("Starlight", "Drag this up or down"),
    note: "Gravity bends light",
    section: "24.3 Tests of General Relativity",
    name: "Deflection of Starlight",
    link: "https://pressbooks.online.ucf.edu/astronomybc/chapter/24-3-tests-of-general-relativity/",
    question: "Light of a far star just clears the edge of the Sun on its way to us. By what angle does the \
               Sun bend it?",
    steps: &[
        (
            "Clocks go slower near the Sun, and there is more space there than one would think. Both make \
             light take longer, as glass does. So it bends towards the Sun.",
            "α = frac{4GM}{c^2 b}",
        ),
        ("The closest it can pass is the radius of the Sun.", "b = 6.96 × 10^8 \"m\""),
        ("Put in the mass of the Sun.", "α = frac{4 · 1.327 × 10^{20}}{(3.00 × 10^8)^2 · 6.96 × 10^8}"),
        (
            "That is as much as a coin is wide, seen from 3 km. A ball as fast as light would by Newton's \
             rule turn by only half of it.",
            "α = 8.49 × 10^{-6} \"rad\" = 1.75″",
        ),
    ],
    answers: &[Answer { name: "Bend of the middle ray", book: "1.75", unit: "″", digits: 2, slip: None }],
    real: "Radio telescopes have measured this for many sources behind the Sun, and Einstein's number holds.",
    after: "Measured on the middle ray, from far before the Sun to far behind it.",
    ..EINSTEIN
};

pub const CLOCKS: Example = Example {
    about: "Three good clocks: one on the ground, one in the space station, and one in a satellite that tells \
            phones where they are. All tick as they should, and still they drift apart. High up time goes \
            faster. For what moves it goes slower. Which of the two wins?",
    hint: ("GPS satellite", "Watch the clocks drift apart"),
    note: "Clocks run slow near a mass",
    section: "24.4 Time in General Relativity",
    name: "Relativity: A Practical Application",
    link: "https://pressbooks.online.ucf.edu/astronomybc/chapter/24-4-time-in-general-relativity/",
    question: "A GPS satellite circles 20 000 km above the ground, at 14 000 km/h, with a clock on board. By \
               how much does that clock get ahead of one on the ground in a day?",
    steps: &[
        (
            "Clocks go slower the deeper they are in the pull of Earth. The satellite is high up, so its \
             clock gains on one on the ground.",
            "frac{GM}{c^2}(frac{1}{R} - frac{1}{r}) = 5.28 × 10^{-10}",
        ),
        ("A day has 86 400 s.", "5.28 × 10^{-10} · 86400 \"s\" = 45.6 \"µs\""),
        (
            "Clocks that move go slower too. So it loses some of that.",
            "frac{v^2}{2c^2} · 86400 \"s\" = 7.3 \"µs\"",
        ),
        (
            "What is left is what the engineers have to take off, or maps on phones would be wrong by \
             kilometres after a day.",
            "45.6 \"µs\" - 7.3 \"µs\" = 38 \"µs\"",
        ),
    ],
    answers: &[Answer { name: "Ahead after a day", book: "38", unit: "µs", digits: 1, slip: None }],
    real: "The space station is so low and so fast that speed wins: its clock falls behind.",
    after: "Measured on the two clocks, and worked out for a whole day.",
    ..EINSTEIN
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
    /// Where something that goes round was at first, and which way it went.
    pub start: Option<[V3; 2]>,
    /// When it was let go, and when it last came round, in seconds of the scene.
    pub thrown: f64,
    pub last: f64,
    /// By how much its clock was ahead at that moment.
    pub lead: f64,
    /// How far the closest point of an oval has turned, in radians.
    pub turned: f64,
}

/// The angle of a velocity below level, in degrees.
fn dip(v: V3) -> f64 {
    atan2(-v.y, v.x.abs()) * 360.0 / TAU
}

impl SpaceLab {
    /// Seconds since the scene was opened.
    pub fn time(&self) -> f64 {
        super::pace::time_of(&self.paces, self.world.step_number() as f64)
    }

    /// Nothing is measured yet, and what the question is about is let go now.
    pub fn nothing_found(&self, changed: bool) -> Found {
        let lead = self.asked().map_or(0.0, |i| self.clock_lead(i));
        Found { changed, thrown: self.time(), last: self.time(), lead, ..Default::default() }
    }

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
    pub fn measure(&mut self, before: Option<(V3, V3)>, first: (V3, V3)) {
        self.measure_light();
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
        if example.name == STANDS.name {
            let line = HAND + 10.0;
            if let Some(t) = when(&|r: V3| r.y < line) {
                let v = speed(t);
                let time = self.time() - self.found.thrown - (1.0 - t) * h;
                (self.found.values, self.found.at) = (vec![time, v.length(), dip(v)], Some(t));
            }
        } else if example.name == SWING.name {
            let side = if old.x >= 0.0 { 1.0 } else { -1.0 };
            if let Some(t) = when(&|r: V3| r.x * side >= 0.0) {
                self.found.values = vec![speed(t).length()];
            }
        } else if example.name == MEASURE.name {
            let rod = self.world.joints().into_iter().find(|j| j.a == i && !j.broken);
            let Some(rod) = rod else { return self.found.values.clear() };
            let hang = self.world.place(rod.b).at + rod.hook;
            // Each time it comes by below its nail to the right.
            if let Some(t) = when(&|r: V3| r.x >= hang.x) {
                let time = self.time() - (1.0 - t) * h;
                let last = std::mem::replace(&mut self.found.last, time);
                if self.found.start.is_some() {
                    let (swing, long) = (time - last, (to - hang).length());
                    self.found.values = vec![swing, TAU * TAU * long / (swing * swing)];
                }
                self.found.start = Some([from, old]);
            }
        } else if example.name == CRASH.name {
            // At the moment they lock, before the road has slowed them.
            let knots = &self.world.track().knots;
            if let Some(k) = knots.iter().find(|k| k.bodies.is_some())
                && self.found.values.is_empty()
            {
                let v = k.all[i][1];
                self.found.values = vec![v.length() * 3.6, atan2(v.x, -v.z) * 360.0 / TAU];
            }
        } else if example.name == WHEEL.name {
            let side = if old.x >= 0.0 { 1.0 } else { -1.0 };
            if let Some(t) = when(&|r: V3| r.x * side >= 0.0) {
                self.found.values = vec![speed(t).length()];
            }
        } else if example.name == OVAL.name {
            let first_now = (self.world.place(0).at, self.world.velocities()[0]);
            self.measure_oval([from - first.0, old - first.1], [to - first_now.0, new - first_now.1]);
        } else if example.name == CLOCKS.name {
            self.measure_clocks();
        } else if example.name == STATION.name {
            // Seen from Earth, which moves a little too.
            let earth = self.world.velocities()[0];
            let v = (new - earth).length() / 1000.0;
            let since = self.found.start.get_or_insert([from - self.world.place(0).at, old - earth]);
            let [start, ahead] = *since;
            let middle = self.world.place(0).at;
            let past = |r: V3| (r - middle).dot(ahead) >= 0.0 && (r - middle).dot(start) > 0.0;
            if self.found.values.is_empty() {
                self.found.values = vec![v];
            }
            self.found.values[0] = v;
            if self.time() - self.found.thrown > 10.0 * h
                && let Some(t) = when(&past)
            {
                let time = self.time() - (1.0 - t) * h;
                let last = std::mem::replace(&mut self.found.last, time);
                self.found.values.truncate(1);
                self.found.values.push(time - last);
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
    soft(ui, example.from);
    ui.hyperlink_to(RichText::new("CC BY 4.0").small(), "https://creativecommons.org/licenses/by/4.0/");
    ui.separator();

    ui.label(RichText::new("Measured here").strong());
    let air = example.leaves.first().is_some_and(|&e| lab.world.switch(e) != Switch::Off);
    ui.horizontal_wrapped(|ui| {
        for (with, name) in [(false, example.plain), (true, example.world)] {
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
    if example.name == BEND.name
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
        let here = seen.get(k).map_or("…".into(), |v| {
            let text = format!("{v:.*}", a.digits);
            // No minus before what is shown as nothing.
            let nothing = !text.contains(|c| ('1'..='9').contains(&c));
            format!("{} {}", if nothing { text.trim_start_matches('-') } else { &text }, a.unit)
        });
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
    if example.name == BEND.name && lab.world.age() > 1.0 && lab.slides() {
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
