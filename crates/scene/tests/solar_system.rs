//! The solar system scene against the real one: where the planets are, how long
//! their years last, and how far away the Moon is.

use fs_bodies::World;
use fs_core::math::{PI, TAU, atan2, cos, cross_z, sin, turn};
use fs_core::{Id, V3, v3};
use fs_scene::{Scene, preset};

const AU: f64 = 149_597_870_700.0;
const DAY: f64 = 86_400.0;
/// Noon on 1 January 2027, in centuries since J2000.
const START: f64 = (2_461_407.0 - 2_451_545.0) / 36_525.0;

/// JPL, Approximate Positions of the Planets, table 1, for 1800 to 2050. Each
/// pair is a value at J2000 and its change per century: half-axis (au),
/// eccentricity, mean longitude and longitude of perihelion (degrees). The last
/// two are the year, in years, and the product G m in m³/s², also from JPL.
/// "Earth" stands for the centre of mass of Earth and Moon.
#[allow(clippy::type_complexity)]
#[rustfmt::skip]
const ELEMENTS: [(&str, [(f64, f64); 4], f64, f64); 8] = [
    ("Mercury", [(0.38709927, 0.00000037), (0.20563593, 0.00001906), (252.25032350, 149472.67411175), (77.45779628, 0.16047689)], 0.2408467, 2.2031868551e13),
    ("Venus", [(0.72333566, 0.00000390), (0.00677672, -0.00004107), (181.97909950, 58517.81538729), (131.60246718, 0.00268329)], 0.61519726, 3.24858592e14),
    ("Earth", [(1.00000261, 0.00000562), (0.01671123, -0.00004392), (100.46457166, 35999.37244981), (102.93768193, 0.32327364)], 1.0000174, 4.03503235625e14),
    ("Mars", [(1.52371034, 0.00001847), (0.09339410, 0.00007882), (-4.55343205, 19140.30268499), (-23.94362959, 0.44441088)], 1.8808476, 4.2828375816e13),
    ("Jupiter", [(5.20288700, -0.00011607), (0.04838624, -0.00013253), (34.39644051, 3034.74612775), (14.72847983, 0.21252668)], 11.862615, 1.267127641e17),
    ("Saturn", [(9.53667594, -0.00125060), (0.05386179, -0.00050991), (49.95424423, 1222.49362201), (92.59887831, -0.41897216)], 29.447498, 3.79405848418e16),
    ("Uranus", [(19.18916464, -0.00196176), (0.04725744, -0.00004397), (313.23810451, 428.48202785), (170.95427630, 0.40805281)], 84.016846, 5.7945564e15),
    ("Neptune", [(30.06992276, 0.00026291), (0.00859048, 0.00005105), (-55.12002969, 218.45945325), (44.96476227, -0.32241464)], 164.79132, 6.83652710058e15),
];
const GM_SUN: f64 = 1.327_124_400_412_794e20;

/// Place and velocity relative to the Sun, `t` centuries after J2000.
fn real(of: usize, t: f64) -> (V3, V3) {
    let (_, elements, _, gm) = ELEMENTS[of];
    let [a, e, l, w] = elements.map(|(x, rate)| x + rate * t);
    let (a, w) = (a * AU, w * PI / 180.0);
    let mean = (l * PI / 180.0 - w).rem_euclid(TAU);
    let mut angle = mean;
    for _ in 0..30 {
        angle -= (angle - e * sin(angle) - mean) / (1.0 - e * cos(angle));
    }
    let (s, c, flat) = (sin(angle), cos(angle), (1.0 - e * e).sqrt());
    let rate = ((GM_SUN + gm) / (a * a * a)).sqrt() / (1.0 - e * c);
    let r = v3(a * (c - e), a * flat * s, 0.0);
    let v = v3(-a * s * rate, a * flat * c * rate, 0.0);
    (turn(r, w), turn(v, w))
}

struct Sky {
    scene: Scene,
    sun: Id,
    planets: Vec<Id>,
    earth: Id,
    moon: Id,
}

fn sky() -> Sky {
    let scene = (preset("solar-system").unwrap().build)();
    let find = |name: &str| scene.world.find(name).unwrap();
    let planets = ELEMENTS.iter().map(|e| find(e.0)).collect();
    let (sun, earth, moon) = (find("Sun"), find("Earth"), find("Moon"));
    Sky { scene, sun, planets, earth, moon }
}

/// Relative to the Sun. For Earth: the point Earth and the Moon both circle.
fn seen(w: &World, s: &Sky, id: Id) -> (V3, V3) {
    let (r, v) = w.relative(id, s.sun);
    if id != s.earth {
        return (r, v);
    }
    let share = w.mass(s.moon) / (w.mass(s.moon) + w.mass(s.earth));
    let (dr, dv) = w.relative(s.moon, s.earth);
    (r + dr * share, v + dv * share)
}

fn between(a: V3, b: V3) -> f64 {
    atan2(cross_z(a, b), a.dot(b))
}

#[test]
fn planets_start_where_they_are() {
    let s = sky();
    let pull = s.scene.world.mass(s.sun) * s.scene.world.constants().g;
    assert!((pull / GM_SUN - 1.0).abs() < 1e-5, "{pull}");
    for (i, &id) in s.planets.iter().enumerate() {
        let ((r, v), (r0, v0)) = (seen(&s.scene.world, &s, id), real(i, START));
        assert!((r - r0).length() < 1e-6 * r0.length(), "{}: {r:?}, not {r0:?}", ELEMENTS[i].0);
        assert!((v - v0).length() < 1e-6 * v0.length(), "{}: {v:?}, not {v0:?}", ELEMENTS[i].0);
    }
}

#[test]
fn ten_years_later_they_are_where_they_should_be() {
    let s = sky();
    let mut w = s.scene.world.clone();
    let steps = (3652.0 * DAY / w.step_size()).round();
    w.run(steps as u64);
    let then = START + steps * w.step_size() / DAY / 36_525.0;
    for (i, &id) in s.planets.iter().enumerate() {
        let (r, r0) = (seen(&w, &s, id).0, real(i, then).0);
        let (turned, far) = (between(r0, r) * 180.0 / PI, r.length() / r0.length() - 1.0);
        assert!(turned.abs() < 0.3, "{} is {turned} degrees off", ELEMENTS[i].0);
        assert!(far.abs() < 2e-3, "{} is {far} of its distance off", ELEMENTS[i].0);
    }
}

#[test]
fn years_and_months_last_as_long_as_the_real_ones() {
    let s = sky();
    let mut w = s.scene.world.clone();
    let year = 365.25 * DAY;
    // Each with what it goes round, and the real time for that. Uranus and
    // Neptune would take a century or two.
    let mut all: Vec<_> =
        (0..6).map(|i| (ELEMENTS[i].0, s.planets[i], s.sun, ELEMENTS[i].2 * year)).collect();
    all.push(("Moon", s.moon, s.earth, 27.321_661 * DAY));
    let mut last: Vec<V3> = all.iter().map(|a| w.relative(a.1, a.2).0).collect();
    let mut swept = vec![0.0; all.len()];
    // Whole turns so far, and when the latest ended.
    let mut done = vec![(0.0, 0.0); all.len()];
    let (mut near, mut far) = (f64::MAX, 0.0f64);
    for step in 0..(30.0 * year / w.step_size()) as u64 {
        w.step();
        for (i, a) in all.iter().enumerate() {
            let r = w.relative(a.1, a.2).0;
            let turned = between(last[i], r);
            let turns = ((swept[i] + turned) / TAU).floor();
            if turns > done[i].0 {
                let part = (turns * TAU - swept[i]) / turned;
                done[i] = (turns, (step as f64 + part) * w.step_size());
            }
            swept[i] += turned;
            last[i] = r;
        }
        let r = last[6].length();
        (near, far) = (near.min(r), far.max(r));
    }
    for ((name, _, _, real), (turns, time)) in all.into_iter().zip(done) {
        let off = time / turns / real - 1.0;
        // The Moon is pulled about by the Sun, and here its orbit is flat.
        let most = if name == "Moon" { 5e-3 } else { 1e-3 };
        assert!(off.abs() < most, "{name}: {off} of its time off after {turns} turns");
    }
    // Really 356 400 to 406 700 km.
    assert!((near / 3.564e8 - 1.0).abs() < 5e-3 && (far / 4.067e8 - 1.0).abs() < 5e-3, "{near:e} {far:e}");
}
