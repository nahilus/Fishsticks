//! Stage 13: REL-12 to REL-15, in gravity from Mercury's to that of a black
//! hole.

use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE, SUN_MASS};
use fs_core::math::{TAU, cos, sin};
use fs_core::{Random, V3, v3};
use fs_holes::{Hole, Path, Sabotage, bend, bend_weak, circling, edge_of_light, shift};
use fs_laws::harness::{close, converges};
use fs_laws::{State, Verdict, check_bend, check_clock, check_fall};

const C: f64 = NATURE.c;
const SUN: Hole = Hole { mass: SUN_MASS };
/// The one in the middle of our galaxy.
const LARGE: Hole = Hole { mass: 4.3e6 * SUN_MASS };

#[track_caller]
fn is(all: &[Verdict], id: &str, state: State) {
    let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} was not checked"));
    assert_eq!(v.state(), state, "{id}: {v:?}");
}

fn mercury() -> Path {
    // At its closest to the Sun.
    Path::thrown(SUN, v3(4.600e10, 0.0, 0.0), v3(0.0, 5.898e4, 0.0))
}

#[test]
fn rel_12_mercury_turns_by_43_seconds_of_arc_in_a_century() {
    let mut m = mercury();
    m.fine = 0.005;
    m.advance(5.3 * 87.969 * 86_400.0);
    is(&check_fall(&m), "REL-12", State::Holds);
    is(&check_fall(&m), "REL-15", State::Holds);
    let century = m.shift().unwrap() * 415.2 * 360.0 * 3600.0 / TAU;
    assert!((century - 42.98).abs() < 0.1, "{century}");
}

#[test]
fn rel_12_fails_as_predicted_near_a_black_hole() {
    let edge = LARGE.edge();
    let mut seen = 0;
    for (r, v) in [(6.0, 0.38), (10.0, 0.25), (12.0, 0.24), (20.0, 0.17)] {
        let mut p = Path::thrown(LARGE, v3(r * edge, 0.0, 0.0), v3(0.0, v * C, 0.0));
        p.advance(3e5 * r / 10.0);
        let all = check_fall(&p);
        is(&all, "REL-15", State::Holds);
        if p.shift().is_some() {
            seen += 1;
            is(&all, "REL-12", State::FailsAsPredicted);
            let [near, far] = p.ends().unwrap();
            close(p.shift().unwrap(), shift(LARGE, near, far), 1e-4);
        }
    }
    assert!(seen >= 3, "{seen}");
}

#[test]
fn rel_12_15_hold_or_fail_as_predicted_for_random_throws() {
    let mut dice = Random::new(12);
    let (mut turned, mut fell) = (0, 0);
    for _ in 0..150 {
        let r = dice.range(2.0, 40.0) * LARGE.edge();
        let (speed, way) = (dice.range(0.0, 0.6) * C, dice.range(0.0, TAU));
        let mut p = Path::thrown(LARGE, v3(0.0, r, 0.0), v3(cos(way), sin(way), 0.0) * speed);
        p.advance(2e5);
        fell += u32::from(p.fallen());
        for v in check_fall(&p) {
            assert_ne!(v.state(), State::Broken, "{r} {speed} {way}: {v:?} {p:?}");
            turned += u32::from(v.law.id == "REL-12");
        }
    }
    assert!(turned > 5 && fell > 10, "{turned} {fell}");
}

#[test]
fn newton_alone_is_caught() {
    let mut m = mercury();
    (m.fine, m.sabotage) = (0.005, Some(Sabotage::Newton));
    m.advance(3.3 * 87.969 * 86_400.0);
    is(&check_fall(&m), "REL-12", State::Broken);
    let mut p = Path::thrown(LARGE, v3(8.0 * LARGE.edge(), 0.0, 0.0), v3(0.0, 0.27 * C, 0.0));
    p.sabotage = Some(Sabotage::Newton);
    p.advance(2e5);
    is(&check_fall(&p), "REL-15", State::Broken);
}

#[test]
fn steps_are_of_the_fourth_order() {
    converges(4, 1e-5, 50, |n| {
        let mut p = Path::thrown(LARGE, v3(8.0 * LARGE.edge(), 0.0, 0.0), v3(0.0, 0.24 * C, 0.0));
        p.fine = 2.0 / n as f64;
        p.advance(2e4);
        p.energy_error()
    });
}

/// How far a flash turns that starts far away and is followed out again.
fn followed(hole: Hole, aside: f64) -> f64 {
    let far = 4000.0 * aside.max(hole.edge());
    let from = v3(-far, aside, 0.0);
    let mut p = Path::flash(hole, from, V3::X);
    p.fine = 0.01;
    p.advance(2.0 * far / C);
    let way = p.w.normalize();
    // Seen from `from`, light aimed along x is on a path that began to bend
    // before, by half of what is left over at that distance.
    fs_core::math::atan2(-way.y, way.x).rem_euclid(TAU)
}

#[test]
fn rel_13_holds_for_the_sun_and_fails_as_predicted_near_a_hole() {
    // Close to the Sun, with rays that start as far away as other stars would
    // need more digits, so it is much heavier here.
    let heavy = Hole { mass: 1000.0 * SUN_MASS };
    let v = check_bend(heavy, 6.957e8, followed(heavy, 6.957e8)).unwrap();
    assert_eq!(v.state(), State::Holds, "{v:?}");
    for aside in [2.7, 3.0, 4.0, 6.0] {
        let turned = followed(LARGE, aside * LARGE.edge());
        let v = check_bend(LARGE, aside * LARGE.edge(), turned).unwrap();
        assert_eq!(v.state(), State::FailsAsPredicted, "{aside}: {v:?}");
    }
    assert!(bend(LARGE, 0.999 * edge_of_light(LARGE)).is_none());
    let far = 1e4 * LARGE.edge();
    close(bend(LARGE, far).unwrap(), bend_weak(LARGE, far), 1e-3);
}

#[test]
fn rel_14_holds_for_satellites_and_beside_a_hole() {
    let earth = Hole { mass: EARTH_MASS };
    let day = 86_400.0;
    let mut lag = vec![];
    for r in [EARTH_RADIUS + 4.0e5, 2.656e7, 4.216e7] {
        let v = circling(earth, r);
        // As someone who hovers there measures it.
        let here = v / earth.slow(r).sqrt();
        let mut p = Path::thrown(earth, v3(r, 0.0, 0.0), v3(0.0, here, 0.0));
        p.advance(day);
        close(p.r.length(), r, 1e-7);
        let verdict = check_clock(earth, r, v, p.behind, day);
        assert_eq!(verdict.state(), State::Holds, "{verdict:?}");
        lag.push(p.behind);
    }
    // Against a clock at rest on the ground, one of GPS gains 38 or 39 µs a day,
    // and one on a space station loses about 25.
    let ground = -fs_holes::still(earth, EARTH_RADIUS, 0.0) * day;
    let gain = |i: usize| (ground - lag[i]) * 1e6;
    assert!((gain(1) - 38.5).abs() < 0.5, "{}", gain(1));
    assert!((gain(0) + 25.0).abs() < 2.0, "{}", gain(0));
    let r = 4.0 * LARGE.edge();
    let v = circling(LARGE, r);
    let mut p = Path::thrown(LARGE, v3(r, 0.0, 0.0), v3(0.0, v / LARGE.slow(r).sqrt(), 0.0));
    p.advance(5000.0);
    assert_eq!(check_clock(LARGE, r, v, p.behind, 5000.0).state(), State::Holds);
}

#[test]
fn far_clocks_never_see_anything_fall_in() {
    let mut p = Path::thrown(LARGE, v3(5.0 * LARGE.edge(), 0.0, 0.0), V3::ZERO);
    p.advance(1e5);
    assert!(p.fallen() && p.r.length() > LARGE.edge());
    // Its own clock shows a finite time: from rest at r, that to the edge.
    let own = p.own();
    assert!(own > 0.0 && own < 3000.0, "{own}");
}
