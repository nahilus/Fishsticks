//! The notebook: laws and equations in our own words. See topics/README.md.

use fs_core::Topic;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    /// The folder it is in.
    #[serde(skip)]
    pub topic: Topic,
    pub name: String,
    /// In the notation of `crates/app/src/formula.rs`, the main one first.
    pub formulas: Vec<String>,
    pub about: String,
    /// What each letter stands for: `m: mass (kg)`.
    pub symbols: Vec<String>,
    /// When it may be used.
    pub holds: Option<String>,
    /// IDs of the laws it explains.
    #[serde(default)]
    pub laws: Vec<String>,
    /// IDs of scenes that show it.
    #[serde(default)]
    pub scenes: Vec<String>,
    /// Those of `scenes` that show it before all other notes.
    #[serde(default)]
    pub main_in: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    note: Vec<Note>,
}

macro_rules! pages {
    ($($topic:ident $word:literal),* $(,)?) => {
        &[$((Topic::$topic, include_str!(concat!("../../../topics/", $word, "/notes.toml")))),*]
    };
}

const PAGES: &[(Topic, &str)] = pages![
    Motion "motion",
    Forces "forces",
    Energy "energy",
    Momentum "momentum",
    Rotation "rotation",
    Gravity "gravity",
    Fluids "fluids",
    Oscillations "oscillations",
    Waves "waves",
    Heat "heat",
    Electricity "electricity",
    Magnetism "magnetism",
    Optics "optics",
    Light "light",
    Relativity "relativity",
    Quantum "quantum",
    Nuclei "nuclei",
    Astronomy "astronomy",
    Experimental "experimental",
];

static NOTES: LazyLock<Vec<Note>> = LazyLock::new(|| {
    let read = |&(topic, text): &(Topic, &str)| {
        let page: Page =
            toml::from_str(text).unwrap_or_else(|e| panic!("topics/{}/notes.toml: {e}", topic.word()));
        page.note.into_iter().map(move |n| Note { topic, ..n })
    };
    PAGES.iter().flat_map(read).collect()
});

/// Every note, topic by topic.
pub fn notes() -> &'static [Note] {
    &NOTES
}

/// The note with this name, or the one that explains the law with this ID.
pub fn note(name_or_law: &str) -> Option<&'static Note> {
    NOTES.iter().find(|n| n.name == name_or_law || n.laws.iter().any(|l| l == name_or_law))
}
