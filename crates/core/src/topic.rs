//! The parts of physics that scenes, lessons and notes are sorted into.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Topic {
    #[default]
    Motion,
    Forces,
    Energy,
    Momentum,
    Rotation,
    Gravity,
    Fluids,
    Oscillations,
    Waves,
    Heat,
    Electricity,
    Magnetism,
    Optics,
    Light,
    Relativity,
    Quantum,
    Nuclei,
    Astronomy,
    /// Not a topic of physics: what is still being tried out.
    Experimental,
}

impl Topic {
    /// In the order to learn them.
    pub const ALL: [Self; 19] = [
        Self::Motion,
        Self::Forces,
        Self::Energy,
        Self::Momentum,
        Self::Rotation,
        Self::Gravity,
        Self::Fluids,
        Self::Oscillations,
        Self::Waves,
        Self::Heat,
        Self::Electricity,
        Self::Magnetism,
        Self::Optics,
        Self::Light,
        Self::Relativity,
        Self::Quantum,
        Self::Nuclei,
        Self::Astronomy,
        Self::Experimental,
    ];

    /// For people.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Motion => "Motion",
            Self::Forces => "Forces",
            Self::Energy => "Work and energy",
            Self::Momentum => "Momentum and collisions",
            Self::Rotation => "Rotation and balance",
            Self::Gravity => "Gravity",
            Self::Fluids => "Liquids and pressure",
            Self::Oscillations => "Oscillations",
            Self::Waves => "Waves and sound",
            Self::Heat => "Heat and gases",
            Self::Electricity => "Electricity",
            Self::Magnetism => "Magnetism",
            Self::Optics => "Mirrors and lenses",
            Self::Light => "Light as waves",
            Self::Relativity => "Relativity",
            Self::Quantum => "Quantum physics",
            Self::Nuclei => "Nuclei and particles",
            Self::Astronomy => "Astronomy",
            Self::Experimental => "Experimental",
        }
    }

    /// For files and commands: one word.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Motion => "motion",
            Self::Forces => "forces",
            Self::Energy => "energy",
            Self::Momentum => "momentum",
            Self::Rotation => "rotation",
            Self::Gravity => "gravity",
            Self::Fluids => "fluids",
            Self::Oscillations => "oscillations",
            Self::Waves => "waves",
            Self::Heat => "heat",
            Self::Electricity => "electricity",
            Self::Magnetism => "magnetism",
            Self::Optics => "optics",
            Self::Light => "light",
            Self::Relativity => "relativity",
            Self::Quantum => "quantum",
            Self::Nuclei => "nuclei",
            Self::Astronomy => "astronomy",
            Self::Experimental => "experimental",
        }
    }

    pub fn find(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.word() == word)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_is_found_by_its_word() {
        for t in Topic::ALL {
            assert_eq!(Topic::find(t.word()), Some(t));
        }
        assert_eq!(Topic::find("chapter 4"), None);
    }
}
