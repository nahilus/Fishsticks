//! Lessons: predict, run, compare, and change observer. See topics/README.md.

use fs_core::Topic;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    /// Its file: `motion/truck`.
    #[serde(skip)]
    pub id: String,
    pub title: String,
    /// The folder it is in.
    #[serde(skip)]
    pub topic: Topic,
    /// Sections of the book it goes with. For us, not for students.
    pub sections: String,
    /// ID of the scene it plays in.
    pub scene: String,
    /// What it is about, in the words that physics has for it.
    #[serde(default)]
    pub idea: String,
    /// What to take away. Shown at the end, as are all of the following.
    #[serde(default)]
    pub remember: Vec<String>,
    /// The idea once more, with numbers.
    pub example: Option<String>,
    /// Something to try by hand.
    pub challenge: Option<String>,
    /// Names of the notes with the formulas that matter most.
    #[serde(default)]
    pub formulas: Vec<String>,
    #[serde(rename = "step")]
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Step {
    pub say: Option<String>,
    pub ask: Option<String>,
    pub options: Vec<String>,
    pub answer: usize,
    pub because: Option<String>,
    pub view: Option<String>,
    /// Name of a view that the scene offers. `view` then changes only the observer.
    pub look: Option<String>,
    /// Look with axes that turn with `view`.
    pub turning: bool,
    /// Middle and height of the picture, in metres from `view`.
    pub see: Option<[f64; 3]>,
    pub system: Vec<String>,
    pub show: Vec<String>,
    /// What a lab does once the question is answered, in the words of `show`.
    pub then: Vec<String>,
    pub until: Option<f64>,
    pub law: Option<String>,
    pub holds: bool,
    /// Name of the note whose formulas go with this step, if not that of `law`.
    pub note: Option<String>,
}

macro_rules! lessons {
    ($($file:literal),* $(,)?) => {
        &[$(($file, include_str!(concat!("../../../topics/", $file, ".toml")))),*]
    };
}

const FILES: &[(&str, &str)] = lessons![
    "motion/ship",
    "motion/two-balls",
    "motion/truck",
    "motion/boat",
    "forces/astronauts",
    "forces/slope",
    "forces/stack",
    "forces/platform",
    "forces/skydiver",
    "energy/towed",
    "energy/bouncing",
    "energy/belt",
    "momentum/drop",
    "momentum/bump",
    "rotation/disc-and-hoop",
    "rotation/race",
    "rotation/skaters",
    "rotation/beams",
    "rotation/phones",
    "rotation/wheel",
    "gravity/orbit",
    "gravity/solar-system",
    "fluids/floating",
    "fluids/channel",
    "oscillations/pendulum",
    "oscillations/spring",
    "oscillations/resonance",
    "waves/pulse",
    "waves/siren",
    "waves/speakers",
    "waves/joined",
    "waves/harmonics",
    "waves/pipe",
    "heat/bar",
    "heat/gas",
    "heat/mixing",
    "heat/engine",
    "electricity/lines",
    "electricity/bubble",
    "electricity/cage",
    "electricity/plates",
    "magnetism/field",
    "magnetism/bottle",
    "magnetism/wires",
    "magnetism/falling-magnet",
    "magnetism/who-moves",
    "magnetism/generator",
    "optics/fish",
    "optics/refraction",
    "optics/fibre",
    "optics/rainbow",
    "optics/prism",
    "optics/mirror",
    "optics/camera",
    "optics/telescope",
    "light/antenna",
    "light/light-pushes",
    "light/one-slit",
    "light/two-slits",
    "light/dark-ring",
    "light/lens-waves",
    "light/grating",
    "light/speckle",
    "light/blue-sky",
    "light/two-arms",
    "light/ether",
    "light/headlights",
    "light/soap",
    "light/filters",
    "light/glare",
    "relativity/light-clock",
    "relativity/twins",
    "relativity/lightning",
    "relativity/crash",
    "relativity/fast-charge",
    "relativity/interval",
    "relativity/fast-sky",
    "relativity/muons",
    "relativity/falling",
    "relativity/why-fall",
    "relativity/straight",
    "relativity/bent-space",
    "relativity/gps",
    "relativity/black-hole",
    "relativity/dark-sky",
    "relativity/hole-picture",
    "relativity/fall-in",
    "relativity/ripples",
    "quantum/glow",
    "quantum/photoelectric",
    "quantum/one-by-one",
    "quantum/trap",
    "quantum/tunnel",
    "quantum/atom",
    "quantum/dots",
    "quantum/compton",
    "quantum/squeeze",
    "quantum/corral",
    "quantum/molecule",
    "quantum/metal",
    "quantum/shells",
    "quantum/spin",
    "quantum/bell",
    "quantum/laser",
    "nuclei/wood",
    "nuclei/reactions",
    "nuclei/chain",
    "nuclei/nucleus",
    "nuclei/uranium",
    "nuclei/shields",
    "nuclei/fusion",
    "nuclei/quarks",
    "astronomy/moon",
    "astronomy/seasons",
    "astronomy/tides",
    "astronomy/star-distance",
    "astronomy/starlight",
    "astronomy/wink",
    "astronomy/squeeze-star",
    "astronomy/cloud",
    "astronomy/star-lives",
    "astronomy/collapse",
    "astronomy/galaxy",
    "astronomy/expanding",
];

/// Part of the core course.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub name: String,
    pub about: String,
    /// IDs of lessons, in the order to learn them.
    pub lessons: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Course {
    unit: Vec<Unit>,
}

static COURSE: LazyLock<Vec<Unit>> = LazyLock::new(|| {
    let text = include_str!("../../../topics/course.toml");
    let course: Course = toml::from_str(text).unwrap_or_else(|e| panic!("topics/course.toml: {e}"));
    course.unit
});

static LESSONS: LazyLock<Vec<Lesson>> = LazyLock::new(read_all);

/// The core course: the most important ideas, in the order to learn them.
pub fn course() -> &'static [Unit] {
    &COURSE
}

/// The lesson with this ID.
pub fn lesson(id: &str) -> Option<&'static Lesson> {
    LESSONS.iter().find(|l| l.id == id)
}

/// Every lesson, those outside the course too.
pub fn lessons() -> &'static [Lesson] {
    &LESSONS
}

fn read_all() -> Vec<Lesson> {
    let read = |&(file, text): &(&str, &str)| {
        let mut l: Lesson = toml::from_str(text).unwrap_or_else(|e| panic!("topics/{file}.toml: {e}"));
        l.id = file.into();
        l.topic = file.split('/').next().and_then(Topic::find).expect("a folder named after its topic");
        l
    };
    FILES.iter().map(read).collect()
}
