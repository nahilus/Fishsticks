//! THE-1 to THE-5 for conduction and engines. See docs/laws/heat-gases.md.

use fs_core::Random;
use fs_core::math::{PI, cos, exp, ln};
use fs_heat::{Cycle, Cylinder, Edge, Engine, Pin, Plate, SOLIDS, Sabotage};
use fs_laws::harness::{close, converges};
use fs_laws::{PlateStart, State, Verdict, check_cylinder, check_plate};

const ACCURACY: f64 = 1e-3;

fn find(all: &[Verdict], id: &str) -> Verdict {
    all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} is not decided")).clone()
}

#[track_caller]
fn state(all: &[Verdict], id: &str, expected: State) {
    let v = find(all, id);
    assert_eq!(v.state(), expected, "{v:?}");
}

/// Copper, then glass, then iron, between two baths.
fn wall() -> Plate {
    let mut p = Plate::new([30, 3], 1e-3, 0.01, SOLIDS[0], 300.0, 0.05);
    for x in 10..20 {
        (0..3).for_each(|y| p.set_material(x, y, SOLIDS[3]));
    }
    for x in 20..30 {
        (0..3).for_each(|y| p.set_material(x, y, SOLIDS[2]));
    }
    p.set_edge(0, Edge::Held(373.0));
    p.set_edge(1, Edge::Held(273.0));
    p
}

#[test]
fn steady_heat_flow_follows_the_layers() {
    let mut p = wall();
    let start = PlateStart::of(&p);
    p.run(20);
    let early = check_plate(&start, &p, ACCURACY);
    state(&early, "THE-4", State::FailsAsPredicted);
    assert!(find(&early, "THE-4").failure() > 10.0 * find(&early, "THE-4").tolerance);
    p.run(20_000);
    let late = check_plate(&start, &p, ACCURACY);
    for id in ["THE-1", "THE-2", "THE-4"] {
        state(&late, id, State::Holds);
    }
    // ΔT over the sum of L/kA, by hand.
    let area = 3e-3 * 0.01;
    let r = [401.0, 0.8, 80.0].map(|k| 0.01 / (k * area)).iter().sum::<f64>();
    close(p.power(0), 100.0 / r, 1e-7);
    close(-p.power(1), 100.0 / r, 1e-7);
}

/// A bar with insulated ends and temperature 300 + 50 cos(πx/L) relaxes as
/// e^(−α(π/L)²t). This tests the equation, not only the books.
fn wave(cells: usize, steps: u64) -> f64 {
    let (long, time) = (0.1, 20.0);
    let m = SOLIDS[0];
    let cell = long / cells as f64;
    let mut p = Plate::new([cells, 1], cell, 0.01, m, 300.0, time / steps as f64);
    let shape = |x: usize| cos(PI * (x as f64 + 0.5) / cells as f64);
    (0..cells).for_each(|x| p.set_temperature(x, 0, 300.0 + 50.0 * shape(x)));
    p.run(steps);
    let left = exp(-m.conductivity / m.capacity * PI * PI / (long * long) * time);
    (p.temperature(0, 0) - 300.0) / shape(0) / (50.0 * left) - 1.0
}

#[test]
fn uneven_heat_spreads_at_the_rate_of_the_heat_equation() {
    converges(1, 1e-2, 200, |n| wave(200, n));
    // Finer cells at a step so small that only the cells matter.
    let exact = |cells: usize| wave(cells, 40_000) - wave(320, 40_000);
    let (coarse, fine) = (exact(5), exact(10));
    assert!(coarse / fine > 3.2 && coarse / fine < 5.0, "{coarse:e} became {fine:e}");
}

#[test]
fn no_new_hottest_spot_appears_and_nothing_is_lost() {
    for seed in 0..5 {
        let mut r = Random::new(seed);
        let mut p = Plate::new([24, 16], 2e-3, 0.005, SOLIDS[1], 300.0, 2.0);
        for y in 0..16 {
            for x in 0..24 {
                p.set_temperature(x, y, r.range(200.0, 900.0));
                p.set_material(x, y, SOLIDS[r.bits() as usize % 5]);
            }
        }
        let start = PlateStart::of(&p);
        let (energy, mut last, mut order) = (p.energy(), p.range(), p.entropy());
        for _ in 0..50 {
            p.step();
            let (low, high) = p.range();
            assert!(low >= last.0 - 1e-9 && high <= last.1 + 1e-9);
            assert!(p.entropy() >= order);
            (last, order) = ((low, high), p.entropy());
        }
        close(p.energy(), energy, 1e-13);
        state(&check_plate(&start, &p, ACCURACY), "THE-1", State::Holds);
    }
}

#[test]
fn flames_and_ice_keep_the_books() {
    let mut p = Plate::new([20, 20], 2e-3, 0.005, SOLIDS[2], 293.0, 0.2);
    p.pins_mut().push(Pin { cell: [4, 5], temperature: 900.0 });
    p.pins_mut().push(Pin { cell: [15, 12], temperature: 273.0 });
    let start = PlateStart::of(&p);
    p.run(500);
    let all = check_plate(&start, &p, ACCURACY);
    state(&all, "THE-1", State::Holds);
    state(&all, "THE-2", State::Holds);
    assert!(p.heat().0 > 100.0);
}

#[test]
fn sabotaged_heat_is_caught() {
    let run = |bug| {
        let mut p = wall();
        p.sabotage = Some(bug);
        let start = PlateStart::of(&p);
        p.run(40);
        check_plate(&start, &p, ACCURACY)
    };
    state(&run(Sabotage::Doubled), "THE-1", State::Broken);
    let mut p = Plate::new([10, 1], 1e-3, 0.01, SOLIDS[2], 300.0, 1e-3);
    p.set_temperature(4, 0, 400.0);
    p.sabotage = Some(Sabotage::Backwards);
    let start = PlateStart::of(&p);
    p.run(10);
    state(&check_plate(&start, &p, ACCURACY), "THE-2", State::Broken);
}

/// One mole in a litre or more.
fn engine(kind: Engine, period: f64, steps: u64) -> Cylinder {
    // An Otto engine squeezed more than this would pump heat the other way.
    let ratio = if kind == Engine::Otto { 2.0 } else { 3.0 };
    let cycle = Cycle { engine: kind, hot: 600.0, cold: 300.0, least: 1e-3, ratio, period };
    Cylinder::new(8.314, 20.0, cycle, period / steps as f64)
}

#[test]
fn every_engine_stays_below_the_carnot_limit() {
    for kind in [Engine::Carnot, Engine::Stirling, Engine::Otto] {
        for period in [2.0, 20.0, 200.0] {
            let mut c = engine(kind, period, 2000);
            let (energy, entropy) = (c.energy(), c.entropy());
            c.run(80_000);
            let all = check_cylinder(&c, energy, entropy, ACCURACY);
            for id in ["THE-1", "THE-2", "THE-3", "THE-5"] {
                state(&all, id, State::Holds);
            }
            // What is missing from the limit is the entropy that was made:
            // e = 1 − T_c/T_h − T_c S/Q_h.
            let lap = c.last_lap().unwrap();
            let lost = 300.0 * lap.made / lap.heat[0];
            assert!((lap.efficiency() - (0.5 - lost)).abs() < 1e-3, "{kind:?} {period}: {lap:?}");
            // Heat from a hotter body: ∫dQ/T with the body's own temperature is
            // less than the gas gains.
            let [hot, cold] = c.heat();
            assert!(hot / 600.0 + cold / 300.0 < c.entropy() - entropy);
        }
    }
}

#[test]
fn a_slower_carnot_engine_comes_as_close_as_you_like() {
    let short = |period: f64| {
        let mut c = engine(Engine::Carnot, period, 16_000);
        c.run(80_000);
        0.5 - c.last_lap().unwrap().efficiency()
    };
    let (quick, slow) = (short(400.0), short(800.0));
    assert!(quick > 0.0 && slow < 0.01, "{quick} {slow}");
    // The shortfall is in proportion to the speed.
    close(quick / slow, 2.0, 0.1);
}

#[test]
fn a_patient_otto_engine_reaches_its_own_limit() {
    // 1 − r^(1−γ), once the gas has time to reach both temperatures.
    let mut c = engine(Engine::Otto, 400.0, 4000);
    c.run(20_000);
    close(c.last_lap().unwrap().efficiency(), 1.0 - exp(-ln(2.0) * 2.0 / 3.0), 1e-3);
}

#[test]
fn engine_books_close_as_the_step_squared() {
    let error = |steps: u64| {
        let mut c = engine(Engine::Stirling, 5.0, steps);
        let energy = c.energy();
        c.run(steps * 3 / 10);
        let [hot, cold] = c.heat();
        (c.energy() - energy - hot - cold - c.work()) / c.work()
    };
    converges(2, 1e-4, 400, error);
}
