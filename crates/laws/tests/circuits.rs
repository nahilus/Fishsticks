//! CIR-1 to CIR-9. See docs/laws/circuits.md.

use fs_circuits::presets::{self, SETTINGS};
use fs_circuits::{Circuit, Core, Kind, Kind::*, Linear, ROOM, SPARK, Sabotage, Spot};
use fs_core::Random;
use fs_core::math::{TAU, cos, exp, sin};
use fs_laws::harness::{close, converges};
use fs_laws::{CircuitStart, State, Verdict, check_circuit, check_one_plate, check_twin};
use fs_waves::Driven;

const ACCURACY: f64 = 1e-3;

fn check(start: &CircuitStart, c: &Circuit) -> Vec<Verdict> {
    check_circuit(start, c, ACCURACY)
}

fn find(all: &[Verdict], id: &str) -> Verdict {
    all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} is not decided")).clone()
}

#[track_caller]
fn state(all: &[Verdict], id: &str, expected: State) {
    let v = find(all, id);
    assert_eq!(v.state(), expected, "{v:?}");
}

#[track_caller]
fn sound(all: &[Verdict]) {
    let bad = all.iter().find(|v| v.state() == State::Broken);
    assert!(bad.is_none(), "{bad:?}");
}

const fn ohms(ohms: f64) -> Kind {
    Resistor { ohms }
}

const fn battery(emf: f64) -> Kind {
    Battery { emf, inside: 0.5 }
}

fn wire(cells: f64) -> f64 {
    Wire.resistance(cells).unwrap()
}

/// Parts one after another around a rectangle, five cells for each.
fn ring(h: f64, parts: &[Kind]) -> Circuit {
    let n = parts.len() as i32;
    let spot = |i: i32| if i == n { [0, 0] } else { [5 * i, 5 * i * (n - i)] };
    let all: Vec<_> = parts.iter().zip(0..).map(|(&k, i)| (k, spot(i), spot(i + 1))).collect();
    Circuit::new(h).with(&all)
}

// ---- junctions, loops, Ohm

#[test]
fn resistors_in_series_and_side_by_side() {
    let c = ring(1e-3, &[battery(9.0), ohms(10.0), ohms(20.0)]);
    close(c.flow(0), 9.0 / 30.5, 1e-14);
    close(c.drop(1), 10.0 * 9.0 / 30.5, 1e-13);
    let side = [
        (battery(9.0), [0, 0], [0, 1]),
        (ohms(10.0), [0, 1], [0, 0]),
        (ohms(20.0), [0, 1], [0, 0]),
        (ohms(30.0), [0, 1], [0, 0]),
    ];
    let c = Circuit::new(1e-3).with(&side);
    let whole = 1.0 / (1.0 / 10.0 + 1.0 / 20.0 + 1.0 / 30.0);
    close(c.flow(0), 9.0 / (0.5 + whole), 1e-14);
    close(c.flow(1) / c.flow(2), 2.0, 1e-14);
}

/// Two batteries and three branches, solved by hand with Kirchhoff's rules.
#[test]
fn two_loops_by_hand() {
    let c = presets::two_batteries().circuit;
    let (r1, r2, r3) = (20.5 + wire(4.0), 10.5 + wire(8.0), 40.0 + wire(0.0));
    let (e1, e2) = (12.0, 6.0);
    // V between the two junctions.
    let v = (e1 / r1 + e2 / r2) / (1.0 / r1 + 1.0 / r2 + 1.0 / r3);
    // The wire at the foot of the first loop is 4 cells long, as is the one on top.
    let first = (e1 - v) / r1;
    close(c.flow(0), first, 2e-3);
    close(c.flow(3), v / r3, 2e-3);
    assert!(c.flow(6) < 0.0, "the weaker battery is being charged");
}

#[test]
fn a_lamp_does_not_obey_ohms_law() {
    let mut s = presets::lamps();
    let start = CircuitStart::of(&s.circuit);
    for p in 0..s.circuit.len() {
        s.circuit.flip(p);
    }
    let cold = s.circuit.flow(9);
    s.circuit.run(3000);
    let c = &s.circuit;
    let all = check(&start, c);
    sound(&all);
    let v = find(&all, "CIR-3");
    assert_eq!(v.state(), State::FailsAsPredicted);
    assert!(v.failure() > 1e6 * v.tolerance);
    // Cold, it takes many times the current.
    assert!(cold > 6.0 * c.flow(9), "{cold} then {}", c.flow(9));
    // Nearly 3 W side by side, and much less than a quarter of that is light in series.
    assert!(c.light(9) > 2.2 && c.light(9) < 3.0, "{}", c.light(9));
    assert!(c.light(3) < 0.4 * c.light(9));
    // Steady: what goes in comes out.
    close(c.power(9), c.light(9), 1e-6);
}

/// The voltmeters touch the same two points and disagree.
#[test]
fn loops_fail_around_a_changing_magnet() {
    let s = presets::around_a_magnet();
    let mut c = s.circuit;
    let start = CircuitStart::of(&c);
    c.run(10);
    let all = check(&start, &c);
    sound(&all);
    let v = find(&all, "CIR-2");
    assert_eq!(v.state(), State::FailsAsPredicted);
    assert!(v.failure() >= 1.0 - 1e-9);
    let (left, right) = (c.own_drop(8), c.own_drop(12));
    // 1 V drives 1 mA through 1000 Ω: 0.1 V on one side and −0.9 V on the other.
    close(left.abs(), 0.1, 1e-3);
    close(right.abs(), 0.9, 1e-3);
    close((left - right).abs(), 1.0, 1e-9);
    // Without the magnet they agree.
    c.set_core(None);
    c.set(0, battery(5.0));
    c.run(1);
    state(&check(&CircuitStart::of(&c), &c), "CIR-2", State::Holds);
    close(c.own_drop(8), c.own_drop(12), 1e-3);
}

/// A loop not around the core feels nothing.
#[test]
fn only_loops_around_the_core_feel_it() {
    let mut c = ring(1e-3, &[ohms(1.0), ohms(2.0), ohms(3.0)]);
    c.set_core(Some(Core { at: [100.0, 3.0], rate: 5.0 }));
    assert!(c.flow(0).abs() < 1e-14);
    state(&check(&CircuitStart::of(&c), &c), "CIR-2", State::Holds);
    let around = [(ohms(1.0), [0, 0], [4, 0]), (ohms(1.0), [4, 0], [0, 4]), (ohms(1.0), [0, 4], [0, 0])];
    let mut c = Circuit::new(1e-3).with(&around);
    c.set_core(Some(Core { at: [1.0, 1.0], rate: 6.0 }));
    // Flux grows out of the table, so by Lenz's rule the current goes clockwise.
    close(c.flow(0), -2.0, 1e-13);
}

#[test]
fn charge_builds_up_on_one_plate() {
    let mut s = presets::charging();
    s.circuit.flip(1);
    s.circuit.care = None;
    s.circuit.run(100);
    let before = s.circuit.held(3);
    s.circuit.step();
    let v = check_one_plate(&s.circuit, 3, before);
    assert_eq!(v.state(), State::FailsAsPredicted, "{v:?}");
    assert!(v.failure() > 1e6 * v.tolerance);
}

// ---- in time

fn rc(steps: u64) -> f64 {
    let mut c = ring(0.3 / steps as f64, &[battery(10.0), ohms(99.5), Capacitor { farads: 1e-3 }]);
    c.care = None;
    c.run(steps);
    c.held(2) / 1e-3 - 10.0 * (1.0 - exp(-3.0))
}

fn rl(steps: u64) -> f64 {
    let mut c = ring(0.3 / steps as f64, &[battery(10.0), ohms(1.5), Coil { henries: 0.2, ohms: 0.0 }]);
    c.care = None;
    c.run(steps);
    c.held(2) - 5.0 * (1.0 - exp(-3.0))
}

fn rlc(steps: u64) -> f64 {
    let (l, r, f) = (0.5, 2.0, 0.02);
    let mut c = ring(1.0 / steps as f64, &[ohms(r), Coil { henries: l, ohms: 0.0 }, Capacitor { farads: f }]);
    c.hold(2, 0.1);
    c.care = None;
    c.run(steps);
    let g = r / (2.0 * l);
    let w = (1.0 / (l * f) - g * g).sqrt();
    c.held(2) - 0.1 * exp(-g) * (cos(w) + g / w * sin(w))
}

#[test]
fn stores_follow_their_formulas() {
    converges(2, 1e-4, 100, rc);
    converges(2, 1e-4, 100, rl);
    converges(2, 1e-5, 200, rlc);
}

/// Steps that are cut where needed do as well, whatever the time constants.
#[test]
fn a_step_may_be_far_longer_than_the_time_constant() {
    for r in [1e-3, 1.0, 1e3] {
        // The time constant goes from 0.25 µs to 0.25 s. The step is 10 ms.
        let mut c = ring(
            1e-2,
            &[ohms(r / 2.0), Capacitor { farads: 5e-4 }, ohms(r / 2.0), Capacitor { farads: 5e-4 }],
        );
        c.hold(1, 5e-3);
        let start = CircuitStart::of(&c);
        c.run(1000);
        // Half of 25 mJ is left, however good the wire.
        close(c.energy(), 0.0125, 1e-5);
        close(c.tally.heat.get(), 0.0125, 1e-5);
        let all = check(&start, &c);
        sound(&all);
        let energy = find(&all, "CIR-4");
        assert!(energy.residual() < 1e-12, "{energy:?}");
    }
}

#[test]
fn too_much_resistance_stops_the_swinging() {
    let build = |r: f64| {
        let mut c = ring(1e-3, &[ohms(r), Coil { henries: 1.0, ohms: 0.0 }, Capacitor { farads: 0.01 }]);
        c.hold(2, 0.01);
        c
    };
    // 2√(L/C) = 20 Ω.
    let mut c = build(5.0);
    let start = CircuitStart::of(&c);
    c.run(700);
    state(&check(&start, &c), "CIR-6", State::Holds);
    let line = Linear::of(&c, 1).unwrap();
    let (gamma, square) = line.swing().unwrap();
    close(gamma, 2.5, 1e-9);
    close(square, 100.0 - 6.25, 1e-9);
    let mut c = build(50.0);
    let start = CircuitStart::of(&c);
    c.run(200);
    let v = find(&check(&start, &c), "CIR-6");
    assert_eq!(v.state(), State::FailsAsPredicted, "{v:?}");
    assert!(v.failure() > 10.0 * v.tolerance);
}

#[test]
fn an_ideal_loop_swings_for_ever() {
    let mut c = ring(1e-3, &[Coil { henries: 1.0, ohms: 0.0 }, Capacitor { farads: 0.02 }]);
    c.hold(1, 0.1);
    let before = c.energy();
    c.run(50_000);
    close(c.energy(), before, 1e-11);
}

#[test]
fn a_switch_that_cuts_a_coil_off_makes_a_spark() {
    let mut s = presets::coil();
    let c = &mut s.circuit;
    let start = CircuitStart::of(c);
    c.flip(1);
    c.run(4000);
    let (current, stored) = (c.flow(4), c.energy());
    close(current, 0.5, 2e-3);
    state(&check(&start, c), "CIR-5", State::Holds);
    let heat = c.tally.heat.get();
    c.flip(1);
    assert!(c.sparks(1));
    close(c.drop(1), SPARK + current, 1e-9);
    c.run(20);
    assert!(!c.sparks(1) && c.flow(4).abs() < 1e-9);
    // The field's energy went into the spark and the resistors.
    assert!(c.tally.heat.get() - heat > 0.99 * stored);
    let all = check(&start, c);
    sound(&all);
    assert!(find(&all, "CIR-4").residual() < 1e-9);
}

// ---- alternating

/// Amplitude and lag of the current over the last whole swing.
fn swing(c: &mut Circuit, p: usize, f: f64) -> (f64, f64) {
    let n = (1.0 / f / c.step_size()).round() as u64;
    let (mut s, mut k) = (0.0, 0.0);
    for _ in 0..n {
        c.step();
        let (t, i) = (c.now().time, c.flow(p));
        s += i * sin(TAU * f * t) * 2.0 / n as f64;
        k += i * cos(TAU * f * t) * 2.0 / n as f64;
    }
    ((s * s + k * k).sqrt(), fs_core::math::atan2(-k, s))
}

#[test]
fn impedance_and_resonance() {
    let (l, r, farads) = (0.1, 10.0, 1e-4);
    for f in [20.0, 50.0, 125.0] {
        let supply = Supply { emf: 10.0, frequency: f, phase: 0.0, inside: 1e-3 };
        let mut c = ring(5e-5, &[supply, ohms(r), Coil { henries: l, ohms: 0.0 }, Capacitor { farads }]);
        let start = CircuitStart::of(&c);
        c.run(200);
        let early = find(&check(&start, &c), "CIR-7");
        assert_eq!(early.state(), State::FailsAsPredicted, "{early:?}");
        assert!(early.failure() > 10.0 * early.tolerance);
        c.run(12_000);
        state(&check(&start, &c), "CIR-7", State::Holds);
        let (most, lag) = swing(&mut c, 0, f);
        let x = TAU * f * l - 1.0 / (TAU * f * farads);
        let z = (r * r + x * x).sqrt();
        close(most, 10.0 / z, 1e-3);
        close(lag.tan(), x / r, 1e-2);
        // Average power: I²R/2, which is ½ V I cos φ.
        let before = c.tally.work.get();
        c.run((10.0 / f / c.step_size()).round() as u64);
        close((c.tally.work.get() - before) * f / 10.0, 5.0 * most * cos(lag), 2e-3);
    }
}

#[test]
fn a_transformer_trades_voltage_for_current() {
    let mut s = presets::power_line();
    let start = CircuitStart::of(&s.circuit);
    s.circuit.run(10_000);
    let c = &mut s.circuit;
    let all = check(&start, c);
    sound(&all);
    state(&all, "CIR-9", State::Holds);
    let before = |c: &Circuit| [c.passed(6), c.tally.heat.get()];
    let _ = before(c);
    let (mut through, mut direct, mut lamp) = (0.0, 0.0, [0.0; 2]);
    for _ in 0..1000 {
        c.step();
        through += c.flow(6) * c.flow(6) * 10.0 / 1000.0;
        direct += c.flow(16) * c.flow(16) * 10.0 / 1000.0;
        lamp[0] += c.light(12) / 1000.0;
        lamp[1] += c.light(18) / 1000.0;
    }
    assert!(through < 0.05 * direct, "{through} W and {direct} W lost in the line");
    assert!(lamp[0] > 1.5 * lamp[1], "{lamp:?}");
}

#[test]
fn diodes_let_current_through_one_way() {
    let mut s = presets::rectifier();
    let start = CircuitStart::of(&s.circuit);
    let c = &mut s.circuit;
    c.run(500);
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for _ in 0..200 {
        c.step();
        assert!((5..9).all(|p| c.flow(p) > -1e-9));
        (low, high) = (low.min(c.flow(12)), high.max(c.flow(12)));
    }
    // Two diodes take about 0.7 V each from the peak of 12 V.
    assert!(high * 100.0 > 10.0 && high * 100.0 < 11.0, "{high}");
    // Less than ΔV = I T/2C of ripple.
    assert!(low > 0.0 && (high - low) * 100.0 < high * 0.01 / 1e-3, "{low} to {high}");
    sound(&check(&start, c));
}

// ---- a mass on a spring

#[test]
fn a_circuit_and_a_mass_on_a_spring_do_the_same() {
    let (l, r, farads, emf, f) = (0.8, 0.5, 0.05, 2.0, 0.7);
    let supply = Supply { emf, frequency: f, phase: 0.0, inside: 0.1 };
    let gap = |steps: u64| {
        let h = 5.0 / steps as f64;
        let mut c = ring(h, &[supply, ohms(r), Coil { henries: l, ohms: 0.0 }, Capacitor { farads }]);
        c.care = None;
        c.hold(3, 0.02);
        let mut twin = Driven::new(l, 1.0 / farads, r + 0.1, emf, f, h).from(0.02, 0.0);
        (0..steps).for_each(|_| {
            c.step();
            twin.step();
        });
        let v = check_twin(c.held(3), twin.x(), 0.1, 5.0 * 0.8, h * 0.8, ACCURACY);
        assert_eq!(v.state(), State::Holds, "{v:?}");
        // Energy too, store by store.
        close(c.held(2) * c.held(2) * l / 2.0, twin.kinetic(), 1e-2);
        c.held(3) - twin.x()
    };
    converges(2, 1e-5, 2000, gap);
}

// ---- anything at all

fn anything(r: &mut Random) -> Circuit {
    let mut c = Circuit::new(1e-3);
    let spot = |r: &mut Random| -> Spot { [r.range(0.0, 4.0) as i32, r.range(0.0, 4.0) as i32] };
    for _ in 0..16 {
        let (a, b) = (spot(r), spot(r));
        if a == b {
            continue;
        }
        let kind = match r.range(0.0, 12.0) as u32 {
            0 | 1 => Wire,
            2 => Battery { emf: r.range(1.0, 20.0), inside: r.range(0.01, 1.0) },
            3 => Supply { emf: r.range(1.0, 20.0), frequency: r.range(1.0, 60.0), phase: 1.0, inside: 0.1 },
            4 | 5 => ohms(r.range(0.1, 1000.0)),
            6 => Capacitor { farads: r.range(1e-6, 1e-2) },
            7 => Coil { henries: r.range(1e-3, 2.0), ohms: r.range(0.0, 1.0) },
            8 => Kind::lamp(r.range(2.0, 20.0), r.range(0.5, 20.0)),
            9 => Diode,
            10 => Switch { closed: r.range(0.0, 1.0) > 0.5 },
            _ => Voltmeter,
        };
        c.add(kind, a, b);
    }
    c
}

#[test]
fn laws_hold_in_random_circuits() {
    for seed in 0..60 {
        let mut c = anything(&mut Random::new(seed));
        let start = CircuitStart::of(&c);
        sound(&check(&start, &c));
        for round in 0..4 {
            c.run(25);
            let all = check(&start, &c);
            let bad = all.iter().find(|v| v.state() == State::Broken);
            assert!(bad.is_none(), "seed {seed}, round {round}: {bad:?}");
            let energy = find(&all, "CIR-4");
            assert!(energy.residual() < 1e-3 * energy.tolerance, "seed {seed}: {energy:?}");
            (0..c.len()).filter(|p| p % 3 == round).for_each(|p| c.flip(p));
        }
    }
}

/// No joint is special: with parts laid in another order, another joint counts
/// as zero, and everything between two points stays the same.
#[test]
fn only_differences_of_potential_matter() {
    let s = presets::two_batteries().circuit;
    let parts: Vec<_> = (0..s.len()).map(|p| (s.kind(p), s.spots(p)[0], s.spots(p)[1])).collect();
    let back: Vec<_> = parts.iter().rev().copied().collect();
    let t = Circuit::new(1e-3).with(&back);
    assert_ne!(s.joints()[0], t.joints()[0]);
    for p in 0..s.len() {
        let q = s.len() - 1 - p;
        assert!((s.drop(p) - t.drop(q)).abs() < 1e-13 && (s.flow(p) - t.flow(q)).abs() < 1e-12);
    }
    let v = s.potential([0, 2], [8, 2]).unwrap();
    let w = t.potential([0, 2], [8, 2]).unwrap();
    assert!((v - w).abs() < 1e-13);
    assert_eq!(s.potential([0, 2], [50, 50]), None);
}

#[test]
fn every_setting_keeps_the_laws() {
    for (name, build) in SETTINGS {
        let mut c = build().circuit;
        let start = CircuitStart::of(&c);
        for _ in 0..3 {
            c.run(200);
            let bad = check(&start, &c).into_iter().find(|v| v.state() == State::Broken);
            assert!(bad.is_none(), "{name}: {bad:?}");
            (0..c.len()).for_each(|p| c.flip(p));
        }
    }
}

// ---- building by hand

#[test]
fn a_joint_on_a_wire_is_joined_to_it() {
    let mut c = Circuit::new(1e-3).with(&[(battery(3.0), [0, 0], [0, 4]), (Wire, [0, 4], [8, 4])]);
    c.add(ohms(6.0), [4, 4], [4, 0]);
    c.add(Wire, [4, 0], [0, 0]);
    assert_eq!(c.len(), 5);
    close(c.flow(0), 3.0 / (6.5 + wire(8.0)), 1e-12);
    // Pulling the wire off stops it.
    c.place(3, [4, 0], [1, 1]);
    assert!(c.flow(0).abs() < 1e-11);
}

#[test]
fn a_coil_that_is_unplugged_stops() {
    let mut s = presets::coil();
    let c = &mut s.circuit;
    c.flip(1);
    c.run(2000);
    assert!(c.held(4) > 0.3);
    c.remove(3);
    assert!(c.held(4).abs() < 1e-9, "{}", c.held(4));
    sound(&check(&CircuitStart::of(c), c));
}

#[test]
fn a_source_goes_on_from_where_it_is_when_its_frequency_changes() {
    let mut s = presets::tuning();
    s.circuit.run(123);
    let Supply { emf, phase, inside, .. } = s.circuit.kind(0) else { panic!() };
    let t = s.circuit.time();
    let before = s.circuit.kind(0).emf(t);
    s.circuit.set(0, Supply { emf, phase, inside, frequency: 77.0 });
    close(s.circuit.kind(0).emf(t), before, 1e-9);
}

#[test]
fn a_cold_filament_is_at_room_temperature() {
    let mut c = ring(1e-3, &[Kind::lamp(6.0, 3.0), ohms(1.0)]);
    c.run(10);
    close(c.held(0), ROOM, 1e-12);
}

// ---- deliberate bugs

#[test]
fn sabotage_is_caught() {
    let broken = |bug: Sabotage, setting: fn() -> presets::Setting, id: &str| {
        let mut c = setting().circuit;
        (0..c.len()).for_each(|p| c.flip(p));
        c.sabotage = Some(bug);
        let start = CircuitStart::of(&c);
        c.run(300);
        let all = check_circuit(&start, &c, 1e-6);
        assert!(
            all.iter().any(|v| v.law.id == id && v.state() == State::Broken),
            "{id} should have caught {bug:?}: {all:?}"
        );
    };
    broken(Sabotage::Leak, presets::two_batteries, "CIR-1");
    broken(Sabotage::WeakCoil, presets::swinging, "CIR-2");
    broken(Sabotage::WrongOhms, presets::ohm, "CIR-3");
    broken(Sabotage::WrongOhms, presets::ohm, "CIR-2");
    broken(Sabotage::LateHeat, presets::swinging, "CIR-4");
}
