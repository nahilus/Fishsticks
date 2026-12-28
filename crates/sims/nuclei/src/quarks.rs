//! Quarks in their bag, tied by strings that pull equally hard at any length.
//!
//! This is a model with a limit: real quarks are waves, and the string between
//! them is a field. What is real here is the size of the pull, the energies, the
//! masses, and that a string snaps when a new pair is cheaper than more length.

use crate::hill::HBAR_C;
use crate::particle::{Particle, find};
use fs_core::math::{TAU, cos, sin};
use fs_core::{Random, V3, v3};

/// The pull of a string, in MeV/m: (440 MeV)²/ħc, about 16 tonnes.
pub const PULL: f64 = 440.0 * 440.0 / HBAR_C;
/// It snaps at this length, as sums on a lattice of points find (Bali and others,
/// 2005).
pub const SNAP: f64 = 1.25e-15;
/// Close to the middle, the pull fades, so that a step never jumps over a corner.
const SOFT: f64 = 5e-17;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Flavour {
    Up,
    Down,
    Strange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Quark {
    pub flavour: Flavour,
    pub anti: bool,
}

impl Quark {
    pub const fn new(flavour: Flavour, anti: bool) -> Self {
        Self { flavour, anti }
    }

    /// Thirds of e.
    pub fn thirds(&self) -> i32 {
        let plain = if self.flavour == Flavour::Up { 2 } else { -1 };
        if self.anti { -plain } else { plain }
    }

    /// Of the bare quark, in MeV (Particle Data Group).
    pub fn mass(&self) -> f64 {
        match self.flavour {
            Flavour::Up => 2.16,
            Flavour::Down => 4.70,
            Flavour::Strange => 93.5,
        }
    }

    pub fn letter(&self) -> &'static str {
        match self.flavour {
            Flavour::Up => "u",
            Flavour::Down => "d",
            Flavour::Strange => "s",
        }
    }

    /// What it becomes in beta decay.
    pub fn turned(&self) -> Self {
        let flavour = if self.flavour == Flavour::Up { Flavour::Down } else { Flavour::Up };
        Self { flavour, ..*self }
    }
}

/// Three quarks, in the order of `Flavour`, with the name of the lightest
/// particle that they make.
const THREES: [(&str, &str); 10] = [
    ("uuu", "delta-plus-plus"),
    ("uud", "proton"),
    ("udd", "neutron"),
    ("ddd", "delta-minus"),
    ("uus", "sigma-plus"),
    ("uds", "lambda"),
    ("dds", "sigma-minus"),
    ("uss", "xi-zero"),
    ("dss", "xi-minus"),
    ("sss", "omega"),
];
/// A quark, and an antiquark.
const PAIRS: [(&str, &str); 9] = [
    ("uu", "pion-zero"),
    ("dd", "pion-zero"),
    ("ud", "pion-plus"),
    ("du", "pion-minus"),
    ("us", "kaon-plus"),
    ("su", "kaon-minus"),
    ("ds", "kaon-zero"),
    ("sd", "antikaon-zero"),
    ("ss", "phi"),
];

/// The particle that these make. `None` if they cannot be alone: only three of a
/// kind, or a quark with an antiquark, have no colour left.
pub fn made_of(quarks: &[Quark]) -> Option<&'static Particle> {
    let mut all = quarks.to_vec();
    all.sort_by_key(|q| (q.anti, q.flavour));
    let letters: String = all.iter().map(Quark::letter).collect();
    let named = |list: &[(&str, &'static str)]| list.iter().find(|x| x.0 == letters).map(|x| x.1);
    match all.iter().filter(|q| q.anti).count() {
        0 if all.len() == 3 => find(named(&THREES)?),
        3 if all.len() == 3 => find(&format!("anti{}", named(&THREES)?)),
        1 if all.len() == 2 => find(named(&PAIRS)?),
        _ => None,
    }
}

pub fn contents(what: &Particle) -> Option<Vec<Quark>> {
    let read = |letters: &str, anti: &dyn Fn(usize) -> bool| {
        let one = |(i, c): (usize, char)| {
            let flavour = match c {
                'u' => Flavour::Up,
                'd' => Flavour::Down,
                _ => Flavour::Strange,
            };
            Quark::new(flavour, anti(i))
        };
        letters.chars().enumerate().map(one).collect()
    };
    if let Some((letters, _)) = PAIRS.iter().find(|x| x.1 == what.id) {
        return Some(read(letters, &|i| i == 1));
    }
    let plain = what.id.strip_prefix("anti");
    let (letters, _) = THREES.iter().find(|x| x.1 == plain.unwrap_or(what.id))?;
    Some(read(letters, &|_| plain.is_some()))
}

/// A quark on its string.
#[derive(Clone, Copy, Debug)]
pub struct Bound {
    pub quark: Quark,
    /// From the middle, where all strings meet, in metres.
    pub r: V3,
    /// In MeV/c.
    pub p: V3,
}

impl Bound {
    fn motion(&self) -> f64 {
        let m = self.quark.mass();
        (self.p.length_squared() + m * m).sqrt()
    }

    fn stretch(&self) -> f64 {
        PULL * ((self.r.length_squared() + SOFT * SOFT).sqrt() - SOFT)
    }

    fn force(&self) -> V3 {
        -self.r * (PULL / (self.r.length_squared() + SOFT * SOFT).sqrt())
    }
}

/// A particle made of quarks. Its middle is taken to be too heavy to be shaken.
#[derive(Clone, Debug)]
pub struct Bag {
    pub what: &'static Particle,
    pub quarks: Vec<Bound>,
    pub at: V3,
    /// Of the whole, in MeV/c.
    pub p: V3,
    pub held: Option<usize>,
    /// The one that is held, as it was before.
    was: Option<Bound>,
    pub born: u64,
}

impl Bag {
    /// Its energy at rest is what the scales say: motion and strings share it at
    /// random.
    pub fn new(what: &'static Particle, at: V3, p: V3, born: u64, random: &mut Random) -> Option<Self> {
        let kinds = contents(what)?;
        let free = what.mass - kinds.iter().map(Quark::mass).sum::<f64>();
        let strings = random.range(0.4, 0.6) * free;
        let shares: Vec<f64> = kinds.iter().map(|_| random.range(0.7, 1.3)).collect();
        let sum: f64 = shares.iter().sum();
        let first = random.range(0.0, TAU);
        let way = |a: f64| v3(cos(a), sin(a), 0.0);
        let mut quarks = vec![];
        for (i, (&quark, share)) in kinds.iter().zip(&shares).enumerate() {
            let angle = first + TAU * i as f64 / kinds.len() as f64;
            let far = strings * share / sum / PULL + SOFT;
            let r = way(angle) * (far * far - SOFT * SOFT).sqrt();
            let moves = (free - strings) * shares[(i + 1) % shares.len()] / sum;
            let m = quark.mass();
            let p = way(angle + random.range(0.9, 2.2)) * (moves * (moves + 2.0 * m)).sqrt();
            quarks.push(Bound { quark, r, p });
        }
        Some(Self { what, quarks, at, p, held: None, was: None, born })
    }

    /// Of all that is in it: motion with the masses of the bare quarks, and
    /// strings.
    pub fn parts(&self) -> [f64; 2] {
        [self.quarks.iter().map(Bound::motion).sum(), self.quarks.iter().map(Bound::stretch).sum()]
    }

    pub fn bare(&self) -> f64 {
        self.quarks.iter().map(|q| q.quark.mass()).sum()
    }

    pub fn energy(&self) -> f64 {
        let [motion, strings] = self.parts();
        let m = motion + strings;
        (m * m + self.p.length_squared()).sqrt()
    }

    /// Go on for so many metres of light's way.
    pub(crate) fn step(&mut self, light: f64) {
        self.at += self.p * (light / self.energy());
        let small = (light / 1e-18).ceil().max(1.0);
        let step = light / small;
        for (i, q) in self.quarks.iter_mut().enumerate() {
            if self.held == Some(i) {
                continue;
            }
            for _ in 0..small as usize {
                q.p += q.force() * (0.5 * step);
                q.r += q.p * (step / q.motion());
                q.p += q.force() * (0.5 * step);
            }
        }
    }

    /// Take hold of one: a hand stops it. Gives the work of the hand.
    pub(crate) fn hold(&mut self, i: usize) -> f64 {
        let was = self.quarks[i];
        let before = was.motion();
        self.quarks[i].p = V3::ZERO;
        (self.held, self.was) = (Some(i), Some(was));
        self.quarks[i].motion() - before
    }

    /// Move the one that is held. Gives the work of the hand, from its force along
    /// the way.
    pub(crate) fn pull(&mut self, to: V3) -> f64 {
        let Some(i) = self.held else { return 0.0 };
        let q = &mut self.quarks[i];
        let (from, way) = (q.r, to - q.r);
        const PARTS: usize = 64;
        let mut work = 0.0;
        for k in 0..PARTS {
            q.r = from + way * ((k as f64 + 0.5) / PARTS as f64);
            work -= q.force().dot(way) / PARTS as f64;
        }
        q.r = to;
        work
    }

    /// Bring it back and set it going as it was. Gives the work of the hand.
    pub(crate) fn let_go(&mut self) -> f64 {
        let (Some(i), Some(was)) = (self.held, self.was) else { return 0.0 };
        let mut work = self.pull(was.r);
        self.quarks[i].p = was.p;
        work += was.motion() - Bound { p: V3::ZERO, ..was }.motion();
        (self.held, self.was) = (None, None);
        work
    }

    /// How far the one that is held is from the middle.
    pub fn length(&self) -> f64 {
        self.held.map_or(0.0, |i| self.quarks[i].r.length())
    }

    /// If a new pair appears on the string: what stays, and what goes with the
    /// hand.
    pub(crate) fn torn(&self, new: Flavour) -> Option<[&'static Particle; 2]> {
        let i = self.held?;
        let mut stays: Vec<Quark> = self.quarks.iter().map(|q| q.quark).collect();
        let goes = stays[i];
        stays[i] = Quark::new(new, goes.anti);
        Some([made_of(&stays)?, made_of(&[goes, Quark::new(new, !goes.anti)])?])
    }
}
