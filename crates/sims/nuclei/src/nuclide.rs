//! The map of all nuclei: masses, half-lives and ways to decay, from
//! NUBASE2020. The table is made by tools/nuclides/make.py.

use crate::particle::{ELECTRON, NEUTRON, PARTICLES, PROTON, Particle, UNIT};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// Throws out a helium nucleus.
    Alpha,
    /// A neutron turns into a proton.
    BetaMinus,
    /// A proton turns into a neutron, and a positron comes out.
    BetaPlus,
    /// A proton takes in an electron of its own atom.
    Capture,
    /// So many neutrons drop out, or protons.
    Neutrons(u8),
    Protons(u8),
    Fission,
    /// Two neutrons at once.
    TwoBetas,
    TwoCaptures,
}

#[derive(Clone, Debug)]
pub struct Nuclide {
    /// Protons, and protons and neutrons together.
    pub z: u32,
    pub a: u32,
    /// In seconds. Endless for a stable one.
    pub half_life: f64,
    /// Not measured, but worked out from its neighbours.
    pub guessed: bool,
    /// Ways to decay, with their shares.
    pub ways: Vec<(Way, f64)>,
    pub what: &'static Particle,
}

impl Nuclide {
    pub fn n(&self) -> u32 {
        self.a - self.z
    }

    pub fn is_stable(&self) -> bool {
        self.half_life.is_infinite()
    }

    /// The energy that it would take to pull it apart into protons and neutrons,
    /// in MeV.
    pub fn binding(&self) -> f64 {
        f64::from(self.z) * PROTON + f64::from(self.n()) * NEUTRON - self.what.mass
    }
}

#[rustfmt::skip]
pub const ELEMENTS: [(&str, &str); 118] = [
    ("H", "Hydrogen"), ("He", "Helium"), ("Li", "Lithium"), ("Be", "Beryllium"), ("B", "Boron"),
    ("C", "Carbon"), ("N", "Nitrogen"), ("O", "Oxygen"), ("F", "Fluorine"), ("Ne", "Neon"),
    ("Na", "Sodium"), ("Mg", "Magnesium"), ("Al", "Aluminium"), ("Si", "Silicon"), ("P", "Phosphorus"),
    ("S", "Sulfur"), ("Cl", "Chlorine"), ("Ar", "Argon"), ("K", "Potassium"), ("Ca", "Calcium"),
    ("Sc", "Scandium"), ("Ti", "Titanium"), ("V", "Vanadium"), ("Cr", "Chromium"), ("Mn", "Manganese"),
    ("Fe", "Iron"), ("Co", "Cobalt"), ("Ni", "Nickel"), ("Cu", "Copper"), ("Zn", "Zinc"),
    ("Ga", "Gallium"), ("Ge", "Germanium"), ("As", "Arsenic"), ("Se", "Selenium"), ("Br", "Bromine"),
    ("Kr", "Krypton"), ("Rb", "Rubidium"), ("Sr", "Strontium"), ("Y", "Yttrium"), ("Zr", "Zirconium"),
    ("Nb", "Niobium"), ("Mo", "Molybdenum"), ("Tc", "Technetium"), ("Ru", "Ruthenium"), ("Rh", "Rhodium"),
    ("Pd", "Palladium"), ("Ag", "Silver"), ("Cd", "Cadmium"), ("In", "Indium"), ("Sn", "Tin"),
    ("Sb", "Antimony"), ("Te", "Tellurium"), ("I", "Iodine"), ("Xe", "Xenon"), ("Cs", "Caesium"),
    ("Ba", "Barium"), ("La", "Lanthanum"), ("Ce", "Cerium"), ("Pr", "Praseodymium"), ("Nd", "Neodymium"),
    ("Pm", "Promethium"), ("Sm", "Samarium"), ("Eu", "Europium"), ("Gd", "Gadolinium"), ("Tb", "Terbium"),
    ("Dy", "Dysprosium"), ("Ho", "Holmium"), ("Er", "Erbium"), ("Tm", "Thulium"), ("Yb", "Ytterbium"),
    ("Lu", "Lutetium"), ("Hf", "Hafnium"), ("Ta", "Tantalum"), ("W", "Tungsten"), ("Re", "Rhenium"),
    ("Os", "Osmium"), ("Ir", "Iridium"), ("Pt", "Platinum"), ("Au", "Gold"), ("Hg", "Mercury"),
    ("Tl", "Thallium"), ("Pb", "Lead"), ("Bi", "Bismuth"), ("Po", "Polonium"), ("At", "Astatine"),
    ("Rn", "Radon"), ("Fr", "Francium"), ("Ra", "Radium"), ("Ac", "Actinium"), ("Th", "Thorium"),
    ("Pa", "Protactinium"), ("U", "Uranium"), ("Np", "Neptunium"), ("Pu", "Plutonium"), ("Am", "Americium"),
    ("Cm", "Curium"), ("Bk", "Berkelium"), ("Cf", "Californium"), ("Es", "Einsteinium"), ("Fm", "Fermium"),
    ("Md", "Mendelevium"), ("No", "Nobelium"), ("Lr", "Lawrencium"), ("Rf", "Rutherfordium"),
    ("Db", "Dubnium"), ("Sg", "Seaborgium"), ("Bh", "Bohrium"), ("Hs", "Hassium"), ("Mt", "Meitnerium"),
    ("Ds", "Darmstadtium"), ("Rg", "Roentgenium"), ("Cn", "Copernicium"), ("Nh", "Nihonium"),
    ("Fl", "Flerovium"), ("Mc", "Moscovium"), ("Lv", "Livermorium"), ("Ts", "Tennessine"),
    ("Og", "Oganesson"),
];

fn read_way(text: &str) -> (Way, f64) {
    let (name, share) = match text.split_once(':') {
        Some(both) => both,
        None => {
            let at = text.rfind(|c: char| c.is_ascii_alphabetic()).expect("a letter") + 1;
            text.split_at(at)
        }
    };
    let many = name.as_bytes()[0].wrapping_sub(b'0');
    let way = match name {
        "a" => Way::Alpha,
        "b" => Way::BetaMinus,
        "p" => Way::BetaPlus,
        "e" => Way::Capture,
        // The table does not tell this from the capture of an electron. Decay does,
        // by the energy at hand.
        "c" => Way::BetaPlus,
        "n" => Way::Neutrons(1),
        "h" => Way::Protons(1),
        "f" => Way::Fission,
        "bb" => Way::TwoBetas,
        "cc" => Way::TwoCaptures,
        _ if name.ends_with('n') => Way::Neutrons(many),
        _ => Way::Protons(many),
    };
    (way, share.parse::<f64>().expect("a share") / 100.0)
}

/// By protons, then by mass number.
struct Map {
    all: Vec<Nuclide>,
    at: BTreeMap<(u32, u32), usize>,
}

fn map() -> &'static Map {
    static MAP: OnceLock<Map> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut all = vec![];
        for line in include_str!("nuclides.txt").lines().filter(|l| !l.starts_with('#')) {
            let mut parts = line.split(' ');
            let mut next = || parts.next().expect("four numbers");
            let (z, a) =
                (next().parse::<u32>().expect("protons"), next().parse::<u32>().expect("mass number"));
            let atom = f64::from(a) + next().parse::<f64>().expect("mass") * 1e-3 / UNIT;
            let life = next();
            let half_life = match life.trim_end_matches('~') {
                "0" => f64::INFINITY,
                x => x.parse().expect("half-life"),
            };
            let ways = parts.map(read_way).collect();
            let (symbol, name) = ELEMENTS[z as usize - 1];
            // Some are known by a name of their own.
            let own = |p: &&Particle| p.charge == z as i32 && p.baryon == a as i32 && !p.id.ends_with('m');
            let what = PARTICLES.iter().find(own).unwrap_or_else(|| {
                let raised = raised_digits(a);
                Box::leak(Box::new(Particle {
                    id: Box::leak(format!("{}-{a}", name.to_lowercase()).into_boxed_str()),
                    name: Box::leak(format!("{name}-{a}").into_boxed_str()),
                    symbol: Box::leak(format!("{raised}{symbol}").into_boxed_str()),
                    mass: atom * UNIT - f64::from(z) * ELECTRON,
                    charge: z as i32,
                    baryon: a as i32,
                    lepton: [0, 0],
                    strange: 0,
                    // Only whether it is odd is known here.
                    spin: a % 2,
                }))
            });
            all.push(Nuclide { z, a, half_life, guessed: life.ends_with('~'), ways, what });
        }
        let at = all.iter().enumerate().map(|(i, n): (usize, &Nuclide)| ((n.z, n.a), i)).collect();
        Map { all, at }
    })
}

fn raised_digits(n: u32) -> String {
    let digit = |c: char| "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().nth(c as usize - '0' as usize).expect("ten digits");
    n.to_string().chars().map(digit).collect()
}

/// All of them, by protons and then by mass.
pub fn nuclides() -> &'static [Nuclide] {
    &map().all
}

pub fn nuclide(z: u32, a: u32) -> Option<&'static Nuclide> {
    map().at.get(&(z, a)).map(|&i| &map().all[i])
}

/// The place on the map of a nucleus in its lowest state.
pub fn on_map(what: &Particle) -> Option<&'static Nuclide> {
    let plain = what.charge > 0 && what.baryon > 0 && what.strange == 0;
    let n = nuclide(plain.then_some(what.charge as u32)?, what.baryon as u32)?;
    (n.what.id == what.id).then_some(n)
}

pub(crate) fn named(id: &str) -> Option<&'static Particle> {
    let (name, a) = id.rsplit_once('-')?;
    let z = ELEMENTS.iter().position(|e| e.1.eq_ignore_ascii_case(name))? as u32 + 1;
    nuclide(z, a.parse().ok()?).map(|n| n.what)
}
