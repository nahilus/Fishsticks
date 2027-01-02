//! The effects that can be switched, one by one.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Effect {
    /// Newton's pull between every two.
    Gravity,
    /// Push and pull between charges.
    Electric,
    /// The first order beyond Newton, as one group: what is fast or deep has
    /// more inertia and pulls more, gravity pulls too, and moving charges are
    /// magnets.
    Relativity,
    /// What spins is wider at its middle.
    Bulge,
    /// What spins drags space around with it.
    Dragging,
    /// Waves of gravity carry energy away.
    Waves,
    /// A bounce turns motion into heat.
    Loss,
    Friction,
    /// Air slows what moves through it, and carries a little of its weight.
    Air,
}

impl Effect {
    pub const ALL: [Self; 9] = [
        Self::Gravity,
        Self::Electric,
        Self::Relativity,
        Self::Bulge,
        Self::Dragging,
        Self::Waves,
        Self::Loss,
        Self::Friction,
        Self::Air,
    ];

    const fn bit(self) -> u16 {
        1 << self as u16
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Set(u16);

impl Set {
    pub const NONE: Self = Self(0);
    pub const ALL: Self = Self(0x1FF);

    pub fn has(self, e: Effect) -> bool {
        self.0 & e.bit() != 0
    }

    pub const fn with(self, e: Effect) -> Self {
        Self(self.0 | e.bit())
    }

    pub const fn without(self, e: Effect) -> Self {
        Self(self.0 & !e.bit())
    }

    pub fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn covers(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn each(self) -> impl Iterator<Item = Effect> {
        Effect::ALL.into_iter().filter(move |&e| self.has(e))
    }
}

impl FromIterator<Effect> for Set {
    fn from_iter<T: IntoIterator<Item = Effect>>(all: T) -> Self {
        all.into_iter().fold(Self::NONE, Self::with)
    }
}

/// What a person wants of an effect.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Switch {
    /// On if it is large enough to matter.
    #[default]
    Auto,
    On,
    Off,
}
