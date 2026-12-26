//! Lessons: predict, run, compare, and change observer. See topics/README.md.

use fs_core::Topic;
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub title: String,
    /// The folder it is in.
    #[serde(skip)]
    pub topic: Topic,
    /// Sections of the book it goes with. For us, not for students.
    pub sections: String,
    /// ID of the scene it plays in.
    pub scene: String,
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
    pub system: Vec<String>,
    pub show: Vec<String>,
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
    "light/headlights",
    "light/soap",
    "light/filters",
    "light/glare",
    "relativity/light-clock",
    "relativity/twins",
    "relativity/lightning",
    "relativity/crash",
    "relativity/fast-charge",
    "relativity/muons",
    "relativity/gps",
    "relativity/black-hole",
    "relativity/dark-sky",
    "quantum/glow",
    "quantum/photoelectric",
    "quantum/one-by-one",
    "quantum/trap",
    "quantum/tunnel",
    "quantum/atom",
    "quantum/dots",
    "nuclei/wood",
    "nuclei/reactions",
    "nuclei/chain",
];

/// Every lesson, in the order to learn them.
pub fn lessons() -> Vec<Lesson> {
    let read = |&(file, text): &(&str, &str)| {
        let mut l: Lesson = toml::from_str(text).unwrap_or_else(|e| panic!("topics/{file}.toml: {e}"));
        l.topic = file.split('/').next().and_then(Topic::find).expect("a folder named after its topic");
        l
    };
    FILES.iter().map(read).collect()
}
