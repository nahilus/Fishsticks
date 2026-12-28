//! Astronomy: AST-1 to AST-16, ENE-1 for stars, ROT-2 for galaxies and WAV-7
//! for starlight.

use fs_core::Random;
use fs_core::constants::{NATURE, SUN_MASS};
use fs_core::math::PI;
use fs_laws::{
    State, Verdict, check_dead, check_far, check_galaxy, check_growth, check_life, check_moon, check_motion,
    check_place, check_shift, check_star, check_stretch, check_tide, check_wink,
};
use fs_stars::life::Life;
use fs_stars::near::{self, LEAN, MOON_FAR, MOON_MASS, TILT};
use fs_stars::sky::{Far, Wink};
use fs_stars::{Galaxy, Near, PARSEC, SUN_RADIUS, Sabotage, Star, Universe, YEAR, galaxy, universe};

const ACCURACY: f64 = 1e-3;

#[track_caller]
fn is(all: &[Verdict], id: &str, state: State) {
    let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} was not checked"));
    assert_eq!(v.state(), state, "{id}: {v:?}");
}

fn sun() -> Star {
    let mut s = Star::gas(SUN_MASS, SUN_RADIUS, 0.61, 3.0, 40);
    s.settle();
    s
}

// ---- stars

#[test]
fn the_sun_stands_and_rings_when_it_is_squeezed() {
    let mut s = sun();
    let r = s.radius();
    s.go(2000.0, 10_000);
    is(&check_star(&s, ACCURACY), "AST-1", State::Holds);
    // 12 million degrees in the middle. The real one has 15, since helium has
    // gathered there.
    assert!((1.1e7..1.4e7).contains(&s.hottest()));
    s.hand = Some([0.8 * r, 5e-3]);
    s.go(1500.0, 10_000);
    assert!(s.work > 0.0 && s.radius() < 0.85 * r);
    s.hand = None;
    let mut seen = [false; 2];
    for _ in 0..60 {
        s.go(100.0, 10_000);
        let all = check_star(&s, ACCURACY);
        is(&all, "ENE-1", State::Holds);
        // It passes through balance now and then, but does not stop there.
        let v = all.iter().find(|v| v.law.id == "AST-1").unwrap();
        assert_ne!(v.state(), State::Broken, "{v:?}");
        if v.state() == State::FailsAsPredicted {
            seen[usize::from(v.expected[0] > 0.0)] = true;
        }
    }
    assert_eq!(seen, [true; 2], "it swings both ways");
}

#[test]
fn a_star_that_loses_heat_gets_hotter() {
    let mut s = sun();
    let (hot, r, heat) = (s.hottest(), s.radius(), s.energy());
    (s.cooling, s.calm) = (0.02, 0.5);
    s.go(20.0 * s.falls_in(), 100_000);
    assert!(s.heat < 0.0 && s.energy() < heat);
    assert!(s.radius() < 0.97 * r && s.hottest() > 1.03 * hot, "{} {}", s.radius() / r, s.hottest() / hot);
    is(&check_star(&s, ACCURACY), "ENE-1", State::Holds);
}

#[test]
fn without_pressure_it_falls_in_on_time() {
    let mut s = sun();
    s.swallow = 0.02 * SUN_RADIUS;
    s.let_push(false);
    let (start, from) = (s.time, s.radius());
    for _ in 0..14 {
        s.go(100.0, 10_000);
        is(&[check_motion(&s, from, s.time - start).unwrap()], "AST-2", State::Holds);
    }
}

#[test]
fn sabotage_of_stars_is_caught() {
    let mut s = sun();
    s.sabotage = Some(Sabotage::Heavy);
    // It breathes, and the books are right again whenever it is back.
    let broken =
        |s: &Star| check_star(s, ACCURACY).iter().any(|v| v.law.id == "ENE-1" && v.state() == State::Broken);
    assert!((0..10).any(|_| {
        s.go(200.0, 10_000);
        broken(&s)
    }));
    s = sun();
    s.sabotage = Some(Sabotage::Heavy);
    s.swallow = 0.02 * SUN_RADIUS;
    s.let_push(false);
    let from = s.radius();
    let start = s.time;
    s.go(1200.0, 10_000);
    is(&[check_motion(&s, from, s.time - start).unwrap()], "AST-2", State::Broken);
    s = sun();
    s.hand = Some([0.6 * s.radius(), 5e-3]);
    s.sabotage = Some(Sabotage::FreeSqueeze);
    assert!((0..10).any(|_| {
        s.go(400.0, 10_000);
        broken(&s)
    }));
}

#[test]
fn a_cold_cloud_falls_in_and_a_warm_one_does_not() {
    for (cold, makes) in [(10.0, true), (60.0, false)] {
        let mut c = Star::cloud(SUN_MASS, 1e15, cold, 1.7e-11, 40);
        c.swallow = 3e12;
        let whole = c.falls_in();
        for _ in 0..20 {
            c.go(0.1 * whole, 20_000);
            let all = check_star(&c, ACCURACY);
            is(&all, "ENE-1", State::Holds);
            assert!(all.iter().all(|v| v.state() != State::Broken), "{cold}: {all:?}");
        }
        assert_eq!(c.swallowed().is_some_and(|m| m > 0.9 * SUN_MASS), makes, "{cold} K");
    }
}

#[test]
fn a_core_that_grows_becomes_a_neutron_star_and_then_a_black_hole() {
    let mut s = Star::dead(1e11, 24);
    s.settle();
    is(&[check_dead(&s).unwrap()], "AST-3", State::Holds);
    (s.calm, s.cooling) = (2.0, 2.0);
    let rest = |s: &Star| s.rest.iter().sum::<f64>() / SUN_MASS;
    // Electrons hold 1.3 Suns.
    s.grow(1.3 / rest(&s));
    s.go(20.0 * s.falls_in(), 100_000);
    assert!(s.radius() > 1e6 && s.rho[0] < 1e13);
    // But not 1.45.
    s.grow(1.45 / rest(&s));
    let before = s.mass();
    while s.rho[0] < 1e17 && s.count < 200_000 {
        s.go(0.05 * s.falls_in(), 5000);
    }
    s.go(1.0, 60_000);
    assert!(s.rho[0] > 5e17 && s.gone == 0);
    // What binds it has left as neutrinos: a tenth of its mass or so.
    let lighter = 1.0 - s.mass() / before;
    assert!((0.05..0.15).contains(&lighter), "{lighter}");
    is(&check_star(&s, ACCURACY), "ENE-1", State::Holds);
    // Neutrons hold two Suns, and not three.
    for (goal, falls) in [(2.0, false), (3.0, true)] {
        s.grow(goal / rest(&s));
        for _ in 0..12 {
            s.go(s.falls_in(), 5000);
        }
        assert_eq!(s.gone > 0, falls, "{goal}");
        is(&check_star(&s, ACCURACY), "ENE-1", State::Holds);
    }
    is(&check_star(&s, ACCURACY), "AST-4", State::Holds);
}

#[test]
fn a_neutron_star_has_the_size_that_balance_asks_for() {
    let mut s = Star::dead(1e11, 24);
    (s.calm, s.cooling) = (2.0, 2.0);
    s.grow(1.6 * SUN_MASS / s.rest.iter().sum::<f64>());
    while s.count < 100_000 && check_dead(&s).is_none() {
        s.go(s.falls_in(), 2000);
    }
    is(&[check_dead(&s).expect("it has come to rest")], "AST-3", State::Holds);
}

#[test]
fn heavy_stars_live_on_the_same_fuel() {
    for i in 0..Life::COUNT {
        assert_eq!(check_life(Life::new(i)).state(), State::Holds, "{}", Life::new(i).mass());
    }
    assert!(Life::of(20.0).main() < 0.001 * Life::of(1.0).main());
}

// ---- from here

#[test]
fn two_ways_to_tell_how_far_a_star_is() {
    for parsecs in [1.3, 2.6, 7.7] {
        let mut f = Far::new(parsecs * PARSEC);
        for _ in 0..400 {
            f.step(0.005 * YEAR);
        }
        let all = check_far(&f);
        is(&all, "AST-5", State::Holds);
        is(&all, "AST-6", State::Holds);
        // Light that took no notice of distance would be found out.
        f.distance *= 1.5;
        is(&check_far(&f), "AST-5", State::Broken);
    }
}

#[test]
fn a_planet_hides_its_share() {
    let mut w = Wink::first();
    is(&check_wink(&w), "AST-8", State::FailsAsPredicted);
    let mut dice = Random::new(8);
    for _ in 0..40 {
        w.planet = dice.range(0.02, 0.15) * w.star;
        w.above = dice.range(0.0, 0.8);
        w.dims = [dice.range(0.2, 0.6), dice.range(0.0, 0.3)];
        assert!(check_wink(&w).iter().all(|v| v.state() != State::Broken), "{w:?} {:?}", check_wink(&w));
        w.dims = [0.0; 2];
        is(&check_wink(&w), "AST-8", State::Holds);
    }
}

#[test]
fn starlight_shifts_as_crests_say() {
    for part in [-0.9, -1e-3, 1e-4, 0.05, 0.5] {
        assert_eq!(check_shift(part * NATURE.c).state(), State::Holds);
    }
}

// ---- the large

#[test]
fn stars_stay_only_if_there_is_more_than_meets_the_eye() {
    let mut g = Galaxy::new(200);
    let dt = 1e6 * YEAR;
    (0..300).for_each(|_| g.step(dt));
    let all = check_galaxy(&g, ACCURACY);
    is(&all, "ROT-2", State::Holds);
    is(&all, "AST-9", State::Holds);
    assert_eq!(g.lost(), 0.0);
    // Without it they fly off.
    g.unseen = 0.0;
    g.restart();
    (0..600).for_each(|_| g.step(dt));
    let all = check_galaxy(&g, ACCURACY);
    is(&all, "ROT-2", State::Holds);
    is(&all, "AST-9", State::FailsAsPredicted);
    assert!(g.lost() > 0.2, "{}", g.lost());
    g.sabotage = Some(galaxy::Sabotage::Drift);
    (0..100).for_each(|_| g.step(dt));
    is(&check_galaxy(&g, ACCURACY), "ROT-2", State::Broken);
}

#[test]
fn space_grows_as_friedmann_says() {
    for (matter, dark) in [(0.315, 0.685), (1.0, 0.0), (0.3, 0.0), (2.0, 0.0), (0.05, 1.2)] {
        let mut u = Universe::new(matter, dark);
        let far = [1e24, 3e24, 1e26];
        for _ in 0..300 {
            let (a, dt) = (u.a, 5e7 * YEAR);
            u.step(dt);
            if u.crunched() {
                break;
            }
            let [x, y] = [a, u.a].map(|a| far.map(|d| d * a));
            let all = check_growth(&u, &x, &y, 0.0);
            is(&all, "AST-11", State::Holds);
            if u.a > 0.3 {
                // A short step, to measure speeds.
                let (a, dt) = (u.a, 1e5 * YEAR);
                u.step(dt);
                let [x, y] = [a, u.a].map(|a| far.map(|d| d * a));
                is(&check_growth(&u, &x, &y, dt), "AST-10", State::Holds);
            }
        }
    }
    // Two parts of matter and nothing else: it falls together again.
    let mut u = Universe::new(2.0, 0.0);
    (0..6000).for_each(|_| u.step(1e7 * YEAR));
    assert!(u.speed < 0.0 || u.crunched());
    let mut u = Universe::ours();
    u.sabotage = Some(universe::Sabotage::Heavy);
    (0..100).for_each(|_| u.step(5e7 * YEAR));
    is(&check_growth(&u, &[], &[], 0.0), "AST-11", State::Broken);
}

#[test]
fn light_from_far_away_is_stretched() {
    let u = Universe::ours();
    for from in [0.2, 0.5, 0.8] {
        let far = u.reach(from, 1.0);
        assert_eq!(check_stretch(&u, from, far).unwrap().state(), State::Holds);
    }
}

// ---- close by

#[test]
fn the_sun_and_the_moon_keep_their_hours() {
    let mut dice = Random::new(4);
    for _ in 0..100 {
        let (latitude, season) = (dice.range(-1.5, 1.5), dice.range(0.0, 2.0 * PI));
        for v in check_place(latitude, season, dice.range(0.0, 2.0) * TILT) {
            assert_eq!(v.state(), State::Holds, "{latitude} {season}: {v:?}");
        }
        let mut n = Near::new(dice.range(0.0, 2.0 * PI), season);
        n.lean = LEAN;
        assert_eq!(check_moon(&n).state(), State::Holds, "{n:?}");
    }
}

#[test]
fn tides_go_with_the_cube_of_the_distance() {
    assert_eq!(check_tide(MOON_MASS, MOON_FAR).state(), State::Holds);
    assert_eq!(check_tide(SUN_MASS, fs_stars::AU).state(), State::Holds);
    // A Moon only 12 radii away pulls the near side harder than the formula says.
    assert_eq!(check_tide(MOON_MASS, 12.0 * 6.371e6).state(), State::FailsAsPredicted);
    // The sea stands where the pull along the ground is zero: level ground of
    // the pull of the Earth and of the tide together.
    let (a, b) = (near::sea(0.0, 0.0, MOON_FAR, false), near::sea(PI / 2.0, 0.0, MOON_FAR, false));
    assert!(((a - b) / 0.54 - 1.0).abs() < 0.02, "{}", a - b);
}
