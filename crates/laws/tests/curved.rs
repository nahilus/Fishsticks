//! REL-5, 8 and 16 to 23: laws of any spacetime, checked with the one solver.

use fs_core::constants::{EARTH_MASS, EARTH_RADIUS, NATURE, SUN_MASS};
use fs_core::math::{PI, TAU, atan2, cos, sin};
use fs_core::spacetime::Event;
use fs_core::{Random, V3, v3};
use fs_curved::path::Sabotage;
use fs_curved::{
    Clock, Disc, Frame, Hole, Pair, Path, Seen, Space, Star, Surface, circles_of_light, edge_of_light,
    last_circle, look, sweep,
};
use fs_laws::curved::*;
use fs_laws::harness::{close, converges};
use fs_laws::{State, Verdict};

const C: f64 = NATURE.c;
const LARGE: Hole = Hole::round(4.3e6 * SUN_MASS);
const FAST: Hole = Hole { mass: 4.3e6 * SUN_MASS, spin: 0.95 };

#[track_caller]
fn holds(v: &Verdict) {
    assert_eq!(v.state(), State::Holds, "{v:?}");
}

fn way(dice: &mut Random) -> V3 {
    let (z, turn) = (dice.range(-1.0, 1.0), dice.range(0.0, TAU));
    let flat = (1.0_f64 - z * z).sqrt();
    v3(flat * cos(turn), flat * sin(turn), z)
}

#[test]
fn rel_8_the_interval_is_the_same_for_all_and_the_time_is_not() {
    let mut dice = Random::new(8);
    for _ in 0..200 {
        let mut event = || Event { t: dice.range(-5.0, 5.0), r: way(&mut dice) * dice.range(0.0, 5.0) * C };
        let (a, b) = (event(), event());
        let v = way(&mut dice) * dice.range(0.05, 0.98) * C;
        let all = check_interval(a, b, v);
        holds(&all[0]);
        assert_eq!(all[1].state(), State::FailsAsPredicted, "{:?}", all[1]);
        for v in check_interval(a, b, V3::ZERO) {
            holds(&v);
        }
        // A bit of time lost on the way to the other observer would show.
        let late = Event { t: b.t + 1e-3, ..b };
        assert!((interval(a, late) - interval(a, b)).abs() > 1e3 * all[0].tolerance);
    }
}

#[test]
fn rel_5_light_is_as_fast_for_everyone_everywhere() {
    let mut dice = Random::new(5);
    let earth = Star::new(EARTH_MASS, EARTH_RADIUS);
    for space in [Space::Flat, LARGE.into(), FAST.into(), Space::Star(earth)] {
        let size = if let Space::Star(_) = space { EARTH_RADIUS } else { LARGE.edge() };
        for _ in 0..50 {
            let r = way(&mut dice) * dice.range(1.4, 30.0) * size;
            let (go, v) = (way(&mut dice), way(&mut dice) * dice.range(0.0, 0.95));
            holds(&check_light(space, r, go, v).unwrap());
        }
    }
    // Something slower than light is not as fast for all.
    let here = Frame::hovering(Space::Flat, V3::ZERO).unwrap();
    let p = here.momentum(&here.thrown(V3::X * 0.9));
    assert!((here.boosted(V3::X * -0.5).measure(&p).1.length() - 0.9).abs() > 0.05);
}

#[test]
fn a_spacetime_and_its_inverse_agree_and_motion_keeps_its_length() {
    let mut dice = Random::new(44);
    for space in [LARGE.into(), FAST.into(), Space::Star(Star::new(SUN_MASS, 1.2e4))] {
        let size = if let Space::Star(_) = space { 1.2e4 } else { LARGE.edge() };
        for _ in 0..20 {
            // Inside of the star too, and inside of the hole.
            let r = way(&mut dice) * dice.range(0.3, 9.0) * size;
            let x = [0.0, r.x, r.y, r.z];
            let (up, down) = (space.upper(&x), space.metric(&x));
            for i in 0..4 {
                for k in 0..4 {
                    let one: f64 = (0..4).map(|j| up[i][j] * down[j][k]).sum();
                    assert!((one - f64::from(u8::from(i == k))).abs() < 1e-9, "{space:?} {r}");
                }
            }
            let here = Frame::hovering(space, r * (2.0 / (r.length() / size).min(1.0))).unwrap();
            let u = here.thrown(way(&mut dice) * 0.6);
            let p = here.momentum(&u);
            assert!((space.energy(&here.at, &p) + 0.5).abs() < 1e-10);
            close(here.measure(&p).0, 1.25, 1e-10);
        }
    }
}

/// A ball thrown straight up on Earth: places at equal times.
fn thrown(up: f64, seconds: f64, pieces: usize, sabotage: Option<Sabotage>) -> (Star, Vec<V3>, f64) {
    let earth = Star::new(EARTH_MASS, EARTH_RADIUS);
    let mut p = Path::thrown(Space::Star(earth), V3::X * EARTH_RADIUS, V3::X * up);
    p.sabotage = sabotage;
    p.fine = 1e-5;
    let piece = seconds / pieces as f64;
    let mut out = vec![p.r()];
    for _ in 0..pieces {
        p.advance(piece);
        out.push(p.r());
    }
    (earth, out, piece)
}

/// The same with a bulge, both ends kept.
fn bent(path: &[V3], by: f64, waves: f64) -> Vec<V3> {
    let last = (path.len() - 1) as f64;
    path.iter().enumerate().map(|(i, r)| *r + V3::X * by * sin(PI * waves * i as f64 / last)).collect()
}

#[test]
fn rel_16_a_thrown_ball_takes_the_path_with_the_most_time() {
    // It comes back after 2 s from 4.9 m up, and its clock gained g²T³/24c².
    let g = NATURE.g * EARTH_MASS / (EARTH_RADIUS * EARTH_RADIUS);
    let (earth, free, piece) = thrown(g, 2.0, 40, None);
    close(gained(&earth, free[0], &free, piece), g * g * 8.0 / (24.0 * C * C), 0.01);
    for by in [-3.0, -0.3, -0.01, 0.01, 0.3, 3.0] {
        for waves in [1.0, 2.0, 5.0] {
            holds(&check_most_time(&earth, &free, piece, &bent(&free, by, waves)));
        }
    }
    // With a pull that is too weak, a path bent by a little takes more.
    let (earth, free, piece) = thrown(9.8, 2.0, 40, Some(Sabotage::Weak));
    let better = bent(&free, 0.4, 1.0);
    assert_eq!(check_most_time(&earth, &free, piece, &better).state(), State::Broken);
}

/// Two that go straight ahead side by side: how far apart they end, and what the
/// curvature on the way says.
fn walk(on: Surface, from: V3, ahead: V3, apart: f64, far: f64, sabotage: Option<Sabotage>) -> (f64, f64) {
    let n = on.normal(from);
    let ahead = (ahead - n * ahead.dot(n)).normalize();
    let side = n.cross(ahead);
    let start = |s: f64| {
        let r = on.onto(from + side * s);
        let n = on.normal(r);
        let here = Frame::moving(Space::Surface(on), [0.0, r.x, r.y, r.z], [1.0, 0.0, 0.0, 0.0]);
        let mut p = Path::sent(&here, here.flash((ahead - n * ahead.dot(n)).normalize()), true);
        p.sabotage = sabotage;
        p.fine = 0.01;
        p
    };
    let (mut a, mut b) = (start(-0.5 * apart), start(0.5 * apart));
    let (mut gap, mut rate, steps) = ((b.r() - a.r()).length(), 0.0, 400);
    let h = far / f64::from(steps);
    for _ in 0..steps {
        let bend = on.curvature((a.r() + b.r()) * 0.5);
        rate -= 0.5 * h * bend * gap;
        gap += h * rate;
        a.advance(h / C);
        b.advance(h / C);
        rate -= 0.5 * h * on.curvature((a.r() + b.r()) * 0.5) * gap;
    }
    ((b.r() - a.r()).length(), gap.abs())
}

#[test]
fn rel_17_neighbours_part_or_meet_as_the_surface_bends() {
    let (apart, far) = (0.01, 1.2);
    let start = [
        (Surface::Sheet, V3::ZERO),
        (Surface::Tube(1.0), V3::X),
        (Surface::Ball(1.0), V3::X),
        (Surface::Saddle(1.0), V3::ZERO),
        (Surface::Ring(2.0, 1.0), V3::X * 3.0),
        (Surface::Ring(2.0, 1.0), V3::X),
    ];
    let mut ends = vec![];
    for (on, from) in start {
        let (found, says) = walk(on, from, v3(0.0, 1.0, 0.4), apart, far, None);
        let v = check_neighbours(found, says, apart, on.size(), far);
        assert_eq!(v.state(), State::Holds, "{on:?} {v:?}");
        ends.push(found / apart);
    }
    // Side by side on a sheet and on a tube, closer on a ball, wider on a saddle.
    assert!((ends[0] - 1.0).abs() < 1e-6 && (ends[1] - 1.0).abs() < 1e-4, "{ends:?}");
    assert!((ends[2] - cos(1.2)).abs() < 1e-3 && ends[3] > 1.2 && ends[5] > 1.2, "{ends:?}");
    let (found, says) = walk(Surface::Ball(1.0), V3::X, v3(0.0, 1.0, 0.4), apart, far, Some(Sabotage::Weak));
    assert_eq!(check_neighbours(found, says, apart, 1.0, far).state(), State::Broken);
}

#[test]
fn straight_ahead_on_a_ball_leads_back_home() {
    let here = Frame::moving(Space::Surface(Surface::Ball(1.0)), [0.0, 1.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]);
    let mut p = Path::sent(&here, here.flash(v3(0.0, 0.6, 0.8)), true);
    p.advance(TAU / C);
    assert!((p.r() - V3::X).length() < 1e-6, "{}", p.r());
}

#[test]
fn rel_18_what_falls_towards_a_spinning_hole_is_swept_round() {
    let edge = FAST.edge();
    let drop = |sabotage| {
        // Let go with no turn: not from rest, as hovering there already is one.
        let r = V3::X * 6.0 * edge;
        let x = [0.0, r.x, r.y, r.z];
        let up = Space::Hole(FAST).upper(&x);
        // Momentum along x only, and H = −½ with energy 1.
        let (a, b, c) = (up[1][1], -2.0 * up[0][1], up[0][0] + 1.0);
        let along = (-b - (b * b - 4.0 * a * c).sqrt()) / (2.0 * a);
        let u = Space::Hole(FAST).flow(&x, &[-1.0, along, 0.0, 0.0]).0;
        let here = Frame::moving(FAST.into(), x, u);
        let mut p = Path::sent(&here, u, false);
        p.sabotage = sabotage;
        p
    };
    let mut p = drop(None);
    let mut seen = 0;
    while !p.fallen() {
        p.advance(20.0);
        if let Some(v) = check_dragging(&p) {
            holds(&v);
            seen += 1;
        }
    }
    assert!(seen > 10 && p.turned > 0.2, "{seen} {}", p.turned);
    // At the edge, everything goes round with the hole, c·a/(2r_s·r₊).
    let mut p = drop(Some(Sabotage::Newton));
    p.advance(60.0);
    assert_eq!(check_dragging(&p).unwrap().state(), State::Broken);
}

#[test]
fn a_hole_that_spins_has_its_known_circles_of_light() {
    // For light in the plane, the closest circles are at
    // r_s(1 + cos(⅔ acos(∓a))): nearer with the spin, further against it.
    let a = FAST.spin;
    for (sign, dir) in [(-1.0, 1.0), (1.0, -1.0)] {
        let r = FAST.edge() * (1.0 + cos(2.0 / 3.0 * fs_core::math::acos(sign * a)));
        let (m, turn) = (0.5 * FAST.edge(), dir * FAST.turn());
        // L/E of that circle.
        let l = dir * (3.0 * (m * r).sqrt() - turn);
        // On the map, r and the distance differ a little.
        let far = (r * r + turn * turn).sqrt();
        let x = [0.0, far, 0.0, 0.0];
        let mut p = Path::flash(LARGE, V3::X * 9.0 * LARGE.edge(), V3::Y);
        // Choose p_x so that r does not change.
        let space = Space::Hole(FAST);
        let up = |px: f64| space.flow(&x, &[-1.0, px, l / far, 0.0]).0;
        let (at0, at1) = (up(0.0)[1], up(1.0)[1]);
        (p.space, p.x) = (space, x);
        p.p = [-1.0, -at0 / (at1 - at0), l / far, 0.0];
        assert!(space.energy(&p.x, &p.p).abs() < 1e-9, "{}", space.energy(&p.x, &p.p));
        p.clock = Clock::Map;
        p.advance(TAU * r / C);
        close(p.distance(), r, 1e-3);
        assert!(p.turned * dir > 2.0, "{}", p.turned);
    }
}

#[test]
fn rel_19_tides_grow_as_one_over_the_cube() {
    for hole in [LARGE, Hole::round(10.0 * SUN_MASS)] {
        for r in [1.5, 3.0, 10.0, 100.0] {
            let r = r * hole.edge();
            let found = tide(hole, r, 1e-4 * r, |_| {});
            // Hovering apart by a metre of r is more than a metre on a ruler, but
            // both fall alike, so the ratio is what a ruler finds.
            holds(&check_tide(hole, r, found, 2e-3));
            let wrong = tide(hole, r, 1e-4 * r, |p| p.sabotage = Some(Sabotage::Weak));
            assert_eq!(check_tide(hole, r, wrong, 2e-3).state(), State::Broken);
        }
    }
}

#[test]
fn falling_in_takes_a_short_time_on_the_own_clock() {
    // From rest at r₀ to the middle: π/2·√(r₀³/2GM), by the exact solution.
    let r = 5.0 * LARGE.edge();
    let mut p = Path::thrown(LARGE, V3::X * r, V3::ZERO);
    p.clock = Clock::Own;
    let says = PI / 2.0 * (r * r * r / (2.0 * LARGE.pull())).sqrt();
    p.advance(0.999 * says);
    assert!(!p.gone() && p.distance() < 0.2 * LARGE.edge(), "{}", p.distance() / LARGE.edge());
    p.advance(0.002 * says);
    assert!(p.gone());
}

#[test]
fn rel_20_and_wav_7_for_a_fast_traveller() {
    for v in [0.1, 0.5, 0.9, 0.99] {
        for i in 0..=12 {
            check_seen(v, PI * f64::from(i) / 12.0).iter().for_each(holds);
        }
        // Galileo's rule, in which only speeds add, is off by far more.
        let (way, _) = seen(V3::X * v, V3::Y);
        let old = atan2(1.0, v);
        assert!((atan2(way.y, way.x) - old).abs() > 1e-4);
    }
}

#[test]
fn rel_21_a_wave_of_gravity_stretches_one_arm_and_squeezes_the_other() {
    for size in [1e-3, 1e-6] {
        let space = Space::Wave { size, length: 1e6 };
        holds(&check_ripple(space, 4e3).unwrap());
        assert!(arms(space, 4e3) > 0.0);
        assert!(arms(Space::Flat, 4e3).abs() < 1e-5 * size.max(1e-6) * 4e3);
    }
}

#[test]
fn rel_22_what_the_orbit_loses_the_waves_carry_off() {
    let start = Pair::new([36.0 * SUN_MASS, 29.0 * SUN_MASS], 9e5);
    let mut p = start;
    let whole = start.left();
    p.advance(0.9 * whole);
    holds(&check_pair(&start, &p));
    close(p.left(), 0.1 * whole, 1e-3);
    let mut cheat = p;
    cheat.sent *= 0.99;
    assert_eq!(check_pair(&start, &cheat).state(), State::Broken);
}

#[test]
fn half_of_the_bending_of_light_comes_from_space_and_half_from_time() {
    // A star 200 times as heavy as the Sun, to leave many digits.
    let radius = 6.957e8;
    let all = Star::new(200.0 * SUN_MASS, radius);
    let bends = |star: Star| {
        let mut p = Path::flash(Space::Star(star), v3(-3e3 * radius, 1.5 * radius, 0.0), V3::X);
        p.fine = 0.01;
        p.advance(6e3 * radius / C);
        let w = p.w();
        atan2(-w.y, w.x)
    };
    let weak = 2.0 * all.edge() / (1.5 * radius);
    close(bends(all), weak, 5e-3);
    close(bends(Star { stretches: false, ..all }), 0.5 * weak, 5e-3);
    close(bends(Star { slows: false, ..all }), 0.5 * weak, 5e-3);
}

#[test]
fn a_tunnel_through_a_star_swings_things_as_newton_says() {
    let star = Star::new(EARTH_MASS, EARTH_RADIUS);
    let mut p = Path::thrown(Space::Star(star), V3::X * EARTH_RADIUS, V3::ZERO);
    // There and back in 84 minutes.
    let g = NATURE.g * EARTH_MASS / (EARTH_RADIUS * EARTH_RADIUS);
    p.advance(TAU * (EARTH_RADIUS / g).sqrt());
    assert!((p.r() - V3::X * EARTH_RADIUS).length() < 200.0, "{}", p.r());
}

#[test]
fn steps_are_of_the_fourth_order_near_a_hole_that_spins() {
    converges(4, 1e-4, 12, |n| {
        let mut p = Path::thrown(FAST, V3::X * 6.0 * FAST.edge(), v3(0.0, 0.3 * C, 0.1 * C));
        p.fine = 2.0 / n as f64;
        p.advance(3e3);
        p.energy_error()
    });
}

#[test]
fn a_look_past_a_hole_agrees_with_the_integral() {
    let far = 30.0 * LARGE.edge();
    let here = Frame::hovering(LARGE.into(), V3::X * far).unwrap();
    let slow = LARGE.slow(far).sqrt();
    for off in [0.12, 0.2, 0.4, 0.9] {
        let Seen::Sky(way) = look(&here, v3(-cos(off), sin(off), 0.0), None) else { panic!("{off}") };
        let found = atan2(way.y, -way.x);
        let says = PI - sweep(LARGE, far * sin(off) / slow, far).unwrap();
        assert!((found - says).abs() < 0.02, "{off}: {found} {says}");
    }
    // The dark disc is 3√3/2 radii wide.
    let edge = fs_core::math::asin(edge_of_light(LARGE) * slow / far);
    let dark = |off: f64| look(&here, v3(-cos(off), sin(off), 0.0), None) == Seen::Dark;
    assert!(dark(0.97 * edge) && !dark(1.03 * edge));
}

#[test]
fn a_hole_that_spins_is_dark_to_one_side_and_its_gas_comes_closer() {
    let here = Frame::hovering(FAST.into(), V3::X * 30.0 * FAST.edge()).unwrap();
    let edge = |side: f64| {
        let (mut a, mut b) = (0.0, 0.3);
        for _ in 0..20 {
            let off = 0.5 * (a + b);
            let dark = look(&here, v3(-cos(off), side * sin(off), 0.0), None) == Seen::Dark;
            if dark { a = off } else { b = off }
        }
        a
    };
    // Seen from +x, what comes towards us is on the −y side... of a spin about z.
    let (one, other) = (edge(1.0), edge(-1.0));
    assert!((one / other - 1.0).abs() > 0.5, "{one} {other}");
    close(last_circle(LARGE), 3.0 * LARGE.edge(), 1e-12);
    assert!(last_circle(FAST) < 1.0 * FAST.edge());
    close(circles_of_light(LARGE)[0], 1.5 * LARGE.edge(), 1e-12);
    // Gas on the side that comes towards us is brighter.
    let disc = Some(Disc { inner: 3.0 * LARGE.edge(), outer: 12.0 * LARGE.edge() });
    let here = Frame::hovering(LARGE.into(), v3(30.0, 0.0, 4.0) * LARGE.edge()).unwrap();
    let shift = |side: f64| match look(&here, v3(-30.0, side * 6.0, -4.2), disc) {
        Seen::Gas { shift, .. } => shift,
        other => panic!("{other:?}"),
    };
    assert!((shift(1.0) - 1.0) * (shift(-1.0) - 1.0) < 0.0, "{} {}", shift(1.0), shift(-1.0));
}
