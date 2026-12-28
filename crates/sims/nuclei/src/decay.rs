//! How long things last, and what they turn into.

use crate::nuclide::{Way, nuclide, on_map};
use crate::particle::{ELECTRON, Particle, find};
use crate::reaction::Reaction;

/// Below this, in MeV beyond the least, a nucleus rather takes in an electron
/// than makes a positron. The real shares also depend on the charge.
const POSITRON: f64 = 0.55;

/// Of particles that are not nuclei (Particle Data Group): the mean life in
/// seconds on their own clocks, and the ways they go, with the rare ones left
/// out.
type Short = (&'static str, f64, &'static [(f64, &'static [&'static str])]);
const SHORT: &[Short] = &[
    ("neutron", 878.4, &[(1.0, &["proton", "electron", "antineutrino"])]),
    ("muon", 2.196_981_1e-6, &[(1.0, &["electron", "antineutrino", "muon-neutrino"])]),
    ("antimuon", 2.196_981_1e-6, &[(1.0, &["positron", "neutrino", "muon-antineutrino"])]),
    ("pion-plus", 2.603_3e-8, &[(1.0, &["antimuon", "muon-neutrino"])]),
    ("pion-minus", 2.603_3e-8, &[(1.0, &["muon", "muon-antineutrino"])]),
    ("pion-zero", 8.43e-17, &[(1.0, &["photon", "photon"])]),
    ("kaon-plus", 1.238e-8, &[(0.75, &["antimuon", "muon-neutrino"]), (0.25, &["pion-plus", "pion-zero"])]),
    ("kaon-minus", 1.238e-8, &[(0.75, &["muon", "muon-antineutrino"]), (0.25, &["pion-minus", "pion-zero"])]),
    // The short-lived half of them.
    ("kaon-zero", 8.954e-11, &[(0.69, &["pion-plus", "pion-minus"]), (0.31, &["pion-zero", "pion-zero"])]),
    ("lambda", 2.617e-10, &[(0.64, &["proton", "pion-minus"]), (0.36, &["neutron", "pion-zero"])]),
    ("sigma-plus", 8.018e-11, &[(0.52, &["proton", "pion-zero"]), (0.48, &["neutron", "pion-plus"])]),
    ("sigma-minus", 1.479e-10, &[(1.0, &["neutron", "pion-minus"])]),
    ("xi-zero", 2.90e-10, &[(1.0, &["lambda", "pion-zero"])]),
    ("xi-minus", 1.639e-10, &[(1.0, &["lambda", "pion-minus"])]),
    ("omega", 8.21e-11, &[(0.68, &["lambda", "kaon-minus"]), (0.32, &["xi-zero", "pion-minus"])]),
    ("delta-plus-plus", 5.63e-24, &[(1.0, &["proton", "pion-plus"])]),
    ("delta-minus", 5.63e-24, &[(1.0, &["neutron", "pion-minus"])]),
    ("antidelta-plus-plus", 5.63e-24, &[(1.0, &["antiproton", "pion-minus"])]),
    ("antidelta-minus", 5.63e-24, &[(1.0, &["antineutron", "pion-plus"])]),
    ("phi", 1.55e-22, &[(0.59, &["kaon-plus", "kaon-minus"]), (0.41, &["kaon-zero", "antikaon-zero"])]),
    ("barium-137m", 153.1 / std::f64::consts::LN_2, &[(1.0, &["barium-137", "photon"])]),
];

/// Seconds, on average, until it decays. Endless for a stable one.
pub fn mean_life(what: &Particle) -> f64 {
    if let Some(s) = SHORT.iter().find(|s| s.0 == what.id) {
        return s.1;
    }
    on_map(what).map_or(f64::INFINITY, |n| n.half_life / std::f64::consts::LN_2)
}

pub fn half_life(what: &Particle) -> f64 {
    mean_life(what) * std::f64::consts::LN_2
}

/// What it can turn into, with shares that add up to 1. Empty for a stable one.
pub fn ways(what: &'static Particle) -> Vec<(f64, Reaction)> {
    let one = |after: &[&str]| {
        let after = after.iter().map(|id| find(id).unwrap_or_else(|| panic!("no particle called {id}")));
        Reaction { before: vec![what], after: after.collect() }
    };
    let mut all: Vec<(f64, Reaction)> = if let Some(s) = SHORT.iter().find(|s| s.0 == what.id) {
        s.2.iter().map(|(share, after)| (*share, one(after))).collect()
    } else if what.id == "caesium-137" {
        // Most of them leave barium with energy to spare.
        vec![
            (0.944, one(&["barium-137m", "electron", "antineutrino"])),
            (0.056, one(&["barium-137", "electron", "antineutrino"])),
        ]
    } else {
        let Some(n) = on_map(what) else { return vec![] };
        n.ways.iter().filter_map(|&(way, share)| Some((share, turn(what, way)?))).collect()
    };
    all.retain(|(_, r)| r.q() > 0.0);
    let sum: f64 = all.iter().map(|w| w.0).sum();
    all.iter_mut().for_each(|w| w.0 /= sum);
    all
}

/// A nucleus goes this way. `None` if what would be left is not on the map.
fn turn(what: &'static Particle, way: Way) -> Option<Reaction> {
    let (z, a) = (what.charge as u32, what.baryon as u32);
    let left = |dz: i32, da: i32| nucleus(z as i32 + dz, a as i32 + da);
    let get = |id: &str| find(id).expect("listed");
    let r = |before: Vec<_>, after: Vec<_>| Some(Reaction { before, after });
    let captured = left(-1, 0).map_or(0.0, |d| what.mass + ELECTRON - d.mass);
    match way {
        Way::Alpha => r(vec![what], vec![left(-2, -4)?, get("alpha")]),
        Way::BetaMinus => r(vec![what], vec![left(1, 0)?, get("electron"), get("antineutrino")]),
        Way::BetaPlus if captured > 2.0 * ELECTRON + POSITRON => {
            r(vec![what], vec![left(-1, 0)?, get("positron"), get("neutrino")])
        }
        Way::BetaPlus | Way::Capture => r(vec![what, get("electron")], vec![left(-1, 0)?, get("neutrino")]),
        Way::Neutrons(k) => {
            let mut after = vec![left(0, -i32::from(k))?];
            after.extend((0..k).map(|_| get("neutron")));
            r(vec![what], after)
        }
        Way::Protons(k) => {
            let mut after = vec![left(-i32::from(k), -i32::from(k))?];
            after.extend((0..k).map(|_| get("proton")));
            r(vec![what], after)
        }
        // One split of many: a lighter and a heavier piece, and three neutrons.
        Way::Fission => {
            let light = [z, a - 3].map(|x| (0.42 * f64::from(x)).round() as i32);
            let after = [nucleus(light[0], light[1])?, left(-light[0], -light[1] - 3)?];
            r(vec![what], after.into_iter().chain([get("neutron"); 3]).collect())
        }
        Way::TwoBetas => {
            let [e, n] = ["electron", "antineutrino"].map(get);
            r(vec![what], vec![left(2, 0)?, e, e, n, n])
        }
        Way::TwoCaptures => {
            let [e, n] = ["electron", "neutrino"].map(get);
            r(vec![what, e, e], vec![left(-2, 0)?, n, n])
        }
    }
}

/// Of so many protons, and protons and neutrons together. One neutron counts.
pub fn nucleus(z: i32, a: i32) -> Option<&'static Particle> {
    match (z, a) {
        (0, 1) => find("neutron"),
        _ if z < 1 || a < 1 => None,
        _ => nuclide(z as u32, a as u32).map(|n| n.what),
    }
}
