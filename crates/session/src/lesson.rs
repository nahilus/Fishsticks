//! Lessons: predict, run, compare, and change observer. See topics/README.md.

use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub title: String,
    pub chapter: u32,
    /// Sections of the book.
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
    /// Look with axes that turn with `view`.
    pub turning: bool,
    pub system: Vec<String>,
    pub show: Vec<String>,
    pub until: Option<f64>,
    pub law: Option<String>,
    pub holds: bool,
}

macro_rules! lessons {
    ($($file:literal),* $(,)?) => {
        &[$(($file, include_str!(concat!("../../../topics/", $file, ".toml")))),*]
    };
}

const FILES: &[(&str, &str)] = lessons![
    "02-vectors/ship",
    "03-motion-in-one-dimension/two-balls",
    "04-motion-in-two-dimensions/truck",
    "04-motion-in-two-dimensions/boat",
    "05-laws-of-motion/astronauts",
    "05-laws-of-motion/slope",
    "05-laws-of-motion/stack",
    "06-circular-motion/platform",
    "06-circular-motion/skydiver",
    "07-energy-of-a-system/towed",
    "08-conservation-of-energy/bouncing",
    "08-conservation-of-energy/belt",
    "09-momentum/drop",
    "09-momentum/bump",
    "10-rotation/disc-and-hoop",
    "10-rotation/race",
    "11-angular-momentum/skaters",
    "12-static-equilibrium/beams",
    "13-gravitation/orbit",
    "14-fluids/floating",
    "14-fluids/channel",
    "15-oscillations/pendulum",
    "15-oscillations/spring",
    "15-oscillations/resonance",
    "16-waves/pulse",
    "16-waves/siren",
    "17-superposition/speakers",
    "17-superposition/joined",
    "17-superposition/harmonics",
    "17-superposition/pipe",
    "19-first-law/bar",
    "20-kinetic-theory/gas",
    "21-heat-engines/mixing",
    "21-heat-engines/engine",
    "22-electric-fields/lines",
    "23-continuous-charge-distributions-and-gausss-law/bubble",
    "24-electric-potential/cage",
    "25-capacitance-and-dielectrics/plates",
    "28-magnetic-fields/field",
    "28-magnetic-fields/bottle",
    "29-sources-of-the-magnetic-field/wires",
    "30-faradays-law/falling-magnet",
    "30-faradays-law/who-moves",
    "30-faradays-law/generator",
    "33-electromagnetic-waves/antenna",
    "33-electromagnetic-waves/light-pushes",
    "38-relativity/light-clock",
    "38-relativity/twins",
    "38-relativity/lightning",
    "38-relativity/crash",
    "38-relativity/fast-charge",
];

/// Every lesson, in book order.
pub fn lessons() -> Vec<Lesson> {
    let read = |&(file, text): &(&str, &str)| {
        toml::from_str(text).unwrap_or_else(|e| panic!("topics/{file}.toml: {e}"))
    };
    FILES.iter().map(read).collect()
}
