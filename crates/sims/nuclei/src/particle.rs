//! What reactions are made of. Masses are in MeV/c². The other nuclei, over
//! three thousand, are in nuclide.rs.
//!
//! Particles: Particle Data Group. Nuclei: atomic masses (AME 2020) less those
//! of their electrons. The energy that binds the electrons is left out, up to
//! 0.8 MeV for uranium, and nearly cancels in every reaction here.

/// One atomic mass unit (CODATA 2022).
pub const UNIT: f64 = 931.494_103_72;
pub const ELECTRON: f64 = 0.510_998_950_69;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    /// One word for files and commands.
    pub id: &'static str,
    pub name: &'static str,
    /// As written, such as `p⁺`.
    pub symbol: &'static str,
    pub mass: f64,
    /// In units of e.
    pub charge: i32,
    /// Baryon number: protons and neutrons.
    pub baryon: i32,
    /// Lepton numbers of the electron and the muon kind.
    pub lepton: [i32; 2],
    pub strange: i32,
    /// Twice the spin. Whether it is odd is what a reaction must keep.
    pub spin: u32,
}

#[allow(clippy::too_many_arguments)]
const fn new(
    id: &'static str,
    name: &'static str,
    symbol: &'static str,
    mass: f64,
    charge: i32,
    baryon: i32,
    lepton: [i32; 2],
    strange: i32,
    spin: u32,
) -> Particle {
    Particle { id, name, symbol, mass, charge, baryon, lepton, strange, spin }
}

/// From the mass of the whole atom, in atomic mass units.
const fn nucleus(
    id: &'static str,
    name: &'static str,
    symbol: &'static str,
    atom: f64,
    charge: i32,
    baryon: i32,
    spin: u32,
) -> Particle {
    new(id, name, symbol, atom * UNIT - charge as f64 * ELECTRON, charge, baryon, [0, 0], 0, spin)
}

/// The antimatter twin: the same mass and spin, all counts turned round.
const fn anti(id: &'static str, name: &'static str, symbol: &'static str, of: Particle) -> Particle {
    let [e, m] = of.lepton;
    new(id, name, symbol, of.mass, -of.charge, -of.baryon, [-e, -m], -of.strange, of.spin)
}

const LAMBDA: Particle = new("lambda", "Lambda", "Λ", 1115.683, 0, 1, [0, 0], -1, 1);
const DELTA_UP: Particle = new("delta-plus-plus", "Delta", "Δ⁺⁺", 1232.0, 2, 1, [0, 0], 0, 3);
const DELTA_DOWN: Particle = new("delta-minus", "Delta", "Δ⁻", 1232.0, -1, 1, [0, 0], 0, 3);
const SIGMA_PLUS: Particle = new("sigma-plus", "Sigma", "Σ⁺", 1189.37, 1, 1, [0, 0], -1, 1);
const SIGMA_MINUS: Particle = new("sigma-minus", "Sigma", "Σ⁻", 1197.449, -1, 1, [0, 0], -1, 1);
const XI_ZERO: Particle = new("xi-zero", "Xi", "Ξ⁰", 1314.86, 0, 1, [0, 0], -2, 1);
const XI_MINUS: Particle = new("xi-minus", "Xi", "Ξ⁻", 1321.71, -1, 1, [0, 0], -2, 1);
const OMEGA: Particle = new("omega", "Omega", "Ω⁻", 1672.45, -1, 1, [0, 0], -3, 3);

pub(crate) const PROTON: f64 = 938.272_089_43;
pub(crate) const NEUTRON: f64 = 939.565_421_94;
const MUON: f64 = 105.658_375_5;
const PION: f64 = 139.570_39;

pub static PARTICLES: &[Particle] = &[
    new("photon", "Photon", "γ", 0.0, 0, 0, [0, 0], 0, 2),
    new("electron", "Electron", "e⁻", ELECTRON, -1, 0, [1, 0], 0, 1),
    new("positron", "Positron", "e⁺", ELECTRON, 1, 0, [-1, 0], 0, 1),
    new("neutrino", "Neutrino", "ν", 0.0, 0, 0, [1, 0], 0, 1),
    new("antineutrino", "Antineutrino", "anti-ν", 0.0, 0, 0, [-1, 0], 0, 1),
    new("muon", "Muon", "μ⁻", MUON, -1, 0, [0, 1], 0, 1),
    new("antimuon", "Antimuon", "μ⁺", MUON, 1, 0, [0, -1], 0, 1),
    new("muon-neutrino", "Muon neutrino", "ν(μ)", 0.0, 0, 0, [0, 1], 0, 1),
    new("muon-antineutrino", "Muon antineutrino", "anti-ν(μ)", 0.0, 0, 0, [0, -1], 0, 1),
    new("proton", "Proton", "p", PROTON, 1, 1, [0, 0], 0, 1),
    new("neutron", "Neutron", "n", NEUTRON, 0, 1, [0, 0], 0, 1),
    new("antiproton", "Antiproton", "anti-p", PROTON, -1, -1, [0, 0], 0, 1),
    new("pion-plus", "Pion", "π⁺", PION, 1, 0, [0, 0], 0, 0),
    new("pion-minus", "Pion", "π⁻", PION, -1, 0, [0, 0], 0, 0),
    new("pion-zero", "Pion", "π⁰", 134.976_8, 0, 0, [0, 0], 0, 0),
    new("kaon-plus", "Kaon", "K⁺", 493.677, 1, 0, [0, 0], 1, 0),
    new("kaon-zero", "Kaon", "K⁰", 497.611, 0, 0, [0, 0], 1, 0),
    new("kaon-minus", "Kaon", "K⁻", 493.677, -1, 0, [0, 0], -1, 0),
    new("antikaon-zero", "Antikaon", "anti-K⁰", 497.611, 0, 0, [0, 0], -1, 0),
    new("phi", "Phi", "φ", 1019.461, 0, 0, [0, 0], 0, 2),
    LAMBDA,
    DELTA_UP,
    DELTA_DOWN,
    SIGMA_PLUS,
    SIGMA_MINUS,
    XI_ZERO,
    XI_MINUS,
    OMEGA,
    new("antineutron", "Antineutron", "anti-n", NEUTRON, 0, -1, [0, 0], 0, 1),
    anti("antilambda", "Antilambda", "anti-Λ", LAMBDA),
    anti("antidelta-plus-plus", "Antidelta", "anti-Δ⁺⁺", DELTA_UP),
    anti("antidelta-minus", "Antidelta", "anti-Δ⁻", DELTA_DOWN),
    anti("antisigma-plus", "Antisigma", "anti-Σ⁺", SIGMA_PLUS),
    anti("antisigma-minus", "Antisigma", "anti-Σ⁻", SIGMA_MINUS),
    anti("antixi-zero", "Antixi", "anti-Ξ⁰", XI_ZERO),
    anti("antixi-minus", "Antixi", "anti-Ξ⁻", XI_MINUS),
    anti("antiomega", "Antiomega", "anti-Ω⁻", OMEGA),
    nucleus("deuteron", "Heavy hydrogen", "²H", 2.014_101_777_84, 1, 2, 2),
    nucleus("triton", "Tritium", "³H", 3.016_049_281_32, 1, 3, 1),
    nucleus("helium-3", "Helium-3", "³He", 3.016_029_321_97, 2, 3, 1),
    nucleus("alpha", "Helium", "⁴He", 4.002_603_254_13, 2, 4, 0),
    nucleus("carbon-12", "Carbon-12", "¹²C", 12.0, 6, 12, 0),
    nucleus("carbon-14", "Carbon-14", "¹⁴C", 14.003_241_989, 6, 14, 0),
    nucleus("nitrogen-14", "Nitrogen-14", "¹⁴N", 14.003_074_004_25, 7, 14, 2),
    nucleus("fluorine-18", "Fluorine-18", "¹⁸F", 18.000_937_3, 9, 18, 2),
    nucleus("oxygen-18", "Oxygen-18", "¹⁸O", 17.999_159_612_1, 8, 18, 0),
    nucleus("potassium-40", "Potassium-40", "⁴⁰K", 39.963_998_17, 19, 40, 8),
    nucleus("calcium-40", "Calcium-40", "⁴⁰Ca", 39.962_590_851, 20, 40, 0),
    nucleus("krypton-92", "Krypton-92", "⁹²Kr", 91.926_173_1, 36, 92, 0),
    nucleus("barium-141", "Barium-141", "¹⁴¹Ba", 140.914_404, 56, 141, 3),
    // Full of energy still, which leaves as a gamma ray of 662 keV.
    nucleus("barium-137m", "Barium-137m", "¹³⁷ᵐBa", 136.906_537_5, 56, 137, 11),
    nucleus("uranium-235", "Uranium-235", "²³⁵U", 235.043_928_1, 92, 235, 7),
    nucleus("neptunium-237", "Neptunium-237", "²³⁷Np", 237.048_171_6, 93, 237, 5),
    nucleus("americium-241", "Americium-241", "²⁴¹Am", 241.056_827_3, 95, 241, 5),
];

/// One of those above, or any nucleus on the map, such as `radon-222`.
pub fn find(id: &str) -> Option<&'static Particle> {
    PARTICLES.iter().find(|p| p.id == id).or_else(|| crate::nuclide::named(id))
}
