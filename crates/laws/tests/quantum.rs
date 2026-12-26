//! Stage 13: QUA-1 to QUA-11, on waves along a line and on a sheet, on atoms
//! and on light in packets.

use fs_core::constants::{ELECTRON_MASS as M, EV, NATURE};
use fs_core::math::{PI, exp};
use fs_core::{Complex, Random};
use fs_laws::harness::{close, converges};
use fs_laws::{
    State, Trap, Verdict, check_atom, check_barrier, check_glow, check_levels, check_line, check_screen,
    check_sheet, check_tube,
};
use fs_quantum::atom::HYDROGEN;
use fs_quantum::levels::{levels, through};
use fs_quantum::sheet::{SCREEN, SIZE, WALL, pick};
use fs_quantum::tube::METALS;
use fs_quantum::{Gaps, HBAR, Line, Sabotage, Sheet, Tube, glow};

const NM: f64 = 1e-9;
const FS: f64 = 1e-15;

#[track_caller]
fn is(all: &[Verdict], id: &str, state: State) {
    let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} was not checked"));
    assert_eq!(v.state(), state, "{id}: {v:?}");
}

fn momentum(energy: f64) -> f64 {
    (2.0 * M * energy * EV).sqrt()
}

/// An electron thrown at a hill, on a line with open ends.
fn thrown(energy: f64, height: f64, thick: f64) -> Line {
    let (n, side) = (1200, 0.025 * NM);
    let hill = |i: usize| {
        let x = (i + 1) as f64 * side - 15.0 * NM;
        if (0.0..thick).contains(&x) { height * EV } else { 0.0 }
    };
    let mut line = Line::new(M, side, 0.02 * FS, (0..n).map(hill).collect()).open_ends(200, 0.6 * EV);
    line.packet(9.0 * NM, 1.0 * NM, momentum(energy));
    line
}

// ---- along a line

#[test]
fn qua_1_2_3_4_hold_against_a_hill() {
    let mut line = thrown(1.0, 1.4, 0.3 * NM);
    for _ in 0..12 {
        (0..200).for_each(|_| line.step());
        for v in check_line(&line) {
            assert_eq!(v.state(), State::Holds, "{v:?}");
        }
    }
    // It has all left, some at each end.
    assert!(line.probability() < 0.05, "{}", line.probability());
    assert!(line.gone()[0] > 0.1 && line.gone()[1] > 0.1, "{:?}", line.gone());
}

#[test]
fn qua_1_2_3_4_hold_in_random_valleys() {
    let mut dice = Random::new(40);
    for _ in 0..12 {
        let (n, side) = (300, 0.02 * NM);
        let mut u = 0.0;
        let valley = (0..n).map(|_| {
            u += dice.range(-0.2, 0.2);
            u * EV
        });
        let mut line = Line::new(M, side, 0.03 * FS, valley.collect());
        line.packet(dice.range(2.0, 4.0) * NM, dice.range(0.2, 0.5) * NM, momentum(dice.range(0.0, 3.0)));
        (0..1500).for_each(|_| line.step());
        for v in check_line(&line) {
            assert_eq!(v.state(), State::Holds, "{v:?}");
        }
    }
}

#[test]
fn qua_2_fails_by_the_work_when_the_valley_is_changed() {
    let mut line = Line::new(M, 0.02 * NM, 0.03 * FS, vec![0.0; 300]);
    line.packet(3.0 * NM, 0.4 * NM, momentum(1.0));
    for k in 0..200 {
        let deep = f64::from(k) * 0.01;
        line.shape((0..300).map(|i| -deep * EV * (PI * i as f64 / 300.0).sin_ish()).collect());
        (0..5).for_each(|_| line.step());
    }
    let all = check_line(&line);
    is(&all, "QUA-2", State::FailsAsPredicted);
    let v = all.iter().find(|v| v.law.id == "QUA-2").unwrap();
    assert!(v.failure() > 100.0 * v.tolerance, "{v:?}");
    is(&all, "QUA-1", State::Holds);
    is(&all, "QUA-4", State::Holds);
}

trait Smooth {
    fn sin_ish(self) -> f64;
}
impl Smooth for f64 {
    fn sin_ish(self) -> f64 {
        fs_core::math::sin(self)
    }
}

#[test]
fn qua_3_is_equal_only_for_a_bell_at_its_narrowest() {
    let mut line = Line::new(M, 0.01 * NM, 0.02 * FS, vec![0.0; 2000]);
    line.packet(10.0 * NM, 0.5 * NM, 0.0);
    let product = |l: &Line| l.spread()[1] * l.momentum_spread()[1] / (HBAR / 2.0);
    close(product(&line), 1.0, 1e-4);
    (0..500).for_each(|_| line.step());
    // It spreads as σ√(1 + (ħt/2mσ²)²), and its momenta stay.
    let grown = HBAR * 10.0 * FS / (2.0 * M * 0.25 * NM * NM);
    close(product(&line), (1.0 + grown * grown).sqrt(), 1e-3);
    // Any other shape has more, even at rest.
    line.set(|x| Complex::from(exp(-(x - 10.0 * NM).abs() / NM)));
    assert!(product(&line) > 1.3, "{}", product(&line));
}

#[test]
fn qua_4_follows_newton_only_on_smooth_hills() {
    // On a spring, the middle swings as a ball would.
    let omega = 2.0e15;
    let (n, side) = (600, 0.01 * NM);
    let spring = |i: usize| {
        let x = (i + 1) as f64 * side - 3.005 * NM;
        0.5 * M * omega * omega * x * x
    };
    let mut line = Line::new(M, side, 0.005 * FS, (0..n).map(spring).collect());
    line.packet(3.805 * NM, 0.2 * NM, 0.0);
    (0..400).for_each(|_| line.step());
    let says = 0.8 * NM * fs_core::math::cos(omega * 2.0 * FS);
    assert!((line.spread()[0] - 3.005 * NM - says).abs() < 0.01 * NM, "{:?}", line.spread());
    // A ball with less energy than the hill never passes. Part of the wave does.
    let mut line = thrown(1.0, 1.4, 0.3 * NM);
    (0..2400).for_each(|_| line.step());
    assert!(line.gone()[1] > 0.1);
}

#[test]
fn steps_are_of_the_second_order() {
    // The phase of a level against e^(−iEt/ħ).
    let (n, side) = (200, 0.01 * NM);
    let level = levels(&vec![0.0; n], side, M, 3).pop().unwrap();
    let time = 2.0 * FS;
    converges(2, 1e-3, 40, |steps| {
        let mut line = Line::new(M, side, time / steps as f64, vec![0.0; n]);
        line.set(|x| level.wave[(x / side).round() as usize - 1].into());
        (0..steps).for_each(|_| line.step());
        let says = Complex::turned(-level.energy * time / HBAR);
        let sum: Complex = (line.psi().iter().zip(&level.wave))
            .fold(Complex::default(), |a, (z, w)| a + *z * *w * side);
        (sum - says).square().sqrt()
    });
}

/// Someone who moves along sees the same chances.
#[test]
fn a_moving_observer_finds_the_same_chances() {
    let speed = 2.0e5;
    let (n, side, steps) = (1600, 0.01 * NM, 400);
    let run = |at: f64, p: f64| {
        let mut line = Line::new(M, side, 0.02 * FS, vec![0.0; n]);
        line.packet(at, 0.6 * NM, p);
        (0..steps).for_each(|_| line.step());
        line
    };
    let p = momentum(0.5);
    let (rest, moving) = (run(6.0 * NM, p), run(6.0 * NM, p - M * speed));
    let gone = speed * 0.02 * FS * f64::from(steps);
    let (a, b) = (rest.spread(), moving.spread());
    assert!((a[0] - b[0] - gone).abs() < 0.003 * NM, "{a:?} {b:?}");
    close(a[1], b[1], 1e-3);
}

#[test]
fn sabotage_is_caught() {
    for (bug, id) in [
        (Sabotage::Forward, "QUA-1"),
        (Sabotage::Forward, "QUA-2"),
        (Sabotage::Shifted, "QUA-4"),
    ] {
        let hill = |i: usize| if (150..160).contains(&i) { 2.0 * EV } else { 0.0 };
        let mut line = Line::new(M, 0.02 * NM, 0.002 * FS, (0..300).map(hill).collect());
        line.packet(2.0 * NM, 0.3 * NM, momentum(2.0));
        line.sabotage = Some(bug);
        (0..400).for_each(|_| line.step());
        is(&check_line(&line), id, State::Broken);
    }
}

// ---- levels

fn found(energy: &[f64], trap: Trap, side: f64) -> Verdict {
    check_levels(&levels(energy, side, M, 6), trap, M, side).unwrap()
}

#[test]
fn qua_5_holds_in_a_box_and_is_lower_in_a_well() {
    let side = 0.01 * NM;
    for n in [80, 150, 300] {
        let v = found(&vec![0.0; n], Trap::Box { width: (n + 1) as f64 * side }, side);
        assert_eq!(v.state(), State::Holds, "{v:?}");
    }
    for height in [2.0, 6.0, 20.0] {
        let wall = |i: usize| if (300..400).contains(&i) { 0.0 } else { height * EV };
        let energy: Vec<f64> = (0..700).map(wall).collect();
        let v = found(&energy, Trap::Well { width: 100.0 * side, height: height * EV }, side);
        assert_eq!(v.state(), State::FailsAsPredicted, "{v:?}");
        assert!(v.measured[0] < -10.0, "{v:?}");
    }
}

#[test]
fn qua_6_holds_on_a_spring() {
    let (n, side) = (400, 0.01 * NM);
    for omega in [1.0e15, 2.0e15, 4.0e15] {
        let spring = |i: usize| {
            let x = (i as f64 - 199.5) * side;
            0.5 * M * omega * omega * x * x
        };
        let energy: Vec<f64> = (0..n).map(spring).collect();
        let v = found(&energy, Trap::Spring { omega, top: energy[0] }, side);
        assert_eq!(v.state(), State::Holds, "{v:?}");
    }
    // The wrong shape is noticed.
    let v = found(&vec![0.0; n], Trap::Spring { omega: 1.0e15, top: 10.0 * EV }, side);
    assert_eq!(v.state(), State::Broken);
}

#[test]
fn qua_7_holds_for_hydrogen() {
    for (n, l) in [(1, 0), (2, 0), (2, 1), (3, 0), (3, 2), (4, 1)] {
        let v = check_atom(HYDROGEN.energy(n), HYDROGEN.solved(n, l));
        assert_eq!(v.state(), State::Holds, "{n} {l}: {v:?}");
        assert!(v.tolerance < 0.2, "{v:?}");
    }
    assert_eq!(check_atom(HYDROGEN.energy(2), HYDROGEN.solved(3, 0)).state(), State::Broken);
    close(HYDROGEN.energy(1) / EV, -13.598, 1e-4);
    // The red line of hydrogen. Air shortens it to 656.28 nm.
    close(HYDROGEN.light(3, 2), 656.47e-9, 1e-4);
}

// ---- barriers

fn wall(height: f64, thick: f64, side: f64) -> Vec<f64> {
    vec![height * EV; (thick / side).round() as usize]
}

#[test]
fn qua_8_holds_for_thick_barriers_and_fails_for_thin_ones() {
    let side = 0.005 * NM;
    for (height, energy, thick, state) in [
        (5.0, 1.0, 0.5, State::Holds),
        (2.0, 1.0, 0.8, State::Holds),
        (5.0, 1.0, 0.05, State::FailsAsPredicted),
        (1.2, 1.0, 0.2, State::FailsAsPredicted),
    ] {
        let v = check_barrier(|l| wall(height, l, side), side, M, height * EV, thick * NM, energy * EV);
        let v = v.unwrap();
        assert_eq!(v.state(), state, "{height} {energy} {thick}: {v:?}");
    }
    // Half the slope would be noticed.
    let v = check_barrier(|l| wall(5.0, l / 2.0, side), side, M, 5.0 * EV, 0.5 * NM, EV).unwrap();
    assert_eq!(v.state(), State::Broken);
}

#[test]
fn a_long_wave_passes_as_steady_waves_do() {
    // A packet of nearly one energy.
    let (n, side) = (4000, 0.02 * NM);
    let hill = |i: usize| if (2000..2015).contains(&i) { 1.5 * EV } else { 0.0 };
    let energy: Vec<f64> = (0..n).map(hill).collect();
    let mut line = Line::new(M, side, 0.03 * FS, energy.clone());
    line.packet(25.0 * NM, 4.0 * NM, momentum(1.0));
    (0..1700).for_each(|_| line.step());
    close(line.between(40.3 * NM, 81.0 * NM), through(&energy, side, M, EV), 0.05);
}

// ---- on a sheet

fn gaps(watched: bool) -> Gaps {
    Gaps { width: 1.2 * NM, apart: 4.0 * NM, open: [true, true], watched }
}

fn flown(gaps: Gaps) -> Sheet {
    let mut s = Sheet::new(M, 1.2 * NM, 12.0, gaps);
    (0..620).for_each(|_| s.step());
    s
}

#[test]
fn qua_1_holds_on_the_sheet_and_watching_ends_the_stripes() {
    let (free, watched) = std::thread::scope(|s| {
        let a = s.spawn(|| flown(gaps(false)));
        let b = s.spawn(|| flown(gaps(true)));
        (a.join().unwrap(), b.join().unwrap())
    });
    for s in [&free, &watched] {
        assert_eq!(check_sheet(s).state(), State::Holds, "{:?}", check_sheet(s));
        assert!(s.probability() < 0.02, "{}", s.probability());
    }
    // Dark stripes between bright ones, and none when something knows the way.
    let dip = |s: &Sheet| {
        let c = s.caught();
        let middle = SIZE[1] / 2;
        let top = c[middle - 4..middle + 4].iter().copied().fold(0.0, f64::max);
        c[middle..middle + 40].iter().copied().fold(f64::MAX, f64::min) / top
    };
    assert!(dip(&free) < 0.25, "{}", dip(&free));
    assert!(dip(&watched) > 0.5, "{}", dip(&watched));
    // The first stripe is where the ways differ by one wave.
    let c = free.caught();
    let first = (SIZE[1] / 2 + 24..SIZE[1]).max_by(|&a, &b| c[a].total_cmp(&c[b])).unwrap();
    let far = (SCREEN - WALL[1]) as f64 * free.side();
    let way = |y: f64| (y * y + far * far).sqrt();
    let y = free.height(first);
    let waves = (way(y + 2.0 * NM) - way(y - 2.0 * NM)) / (1.2 * NM);
    assert!((waves - 1.0).abs() < 0.15, "{waves}");
}

#[test]
fn qua_9_holds_over_many_tries_and_catches_the_wrong_chances() {
    let chances = flown(gaps(false)).caught().to_vec();
    let whole: f64 = chances.iter().sum();
    let throw = |from: &[f64], seed| {
        let mut dice = Random::new(seed);
        let mut found = vec![0; from.len()];
        for _ in 0..4000 {
            if let Some(i) = pick(from, &mut dice, from.iter().sum()) {
                found[i] += 1;
            }
        }
        found
    };
    for seed in 0..40 {
        let v = check_screen(&throw(&chances, seed), &chances).unwrap();
        assert_eq!(v.state(), State::Holds, "{v:?}");
    }
    let even = vec![whole / chances.len() as f64; chances.len()];
    assert_eq!(check_screen(&throw(&even, 1), &chances).unwrap().state(), State::Broken);
}

// ---- light in packets

#[test]
fn qua_10_holds_for_electrons_out_of_metal() {
    for metal in METALS {
        for nm in [180.0, 300.0, 450.0, 620.0] {
            for volts in [-1.0, 0.0, 2.0] {
                let mut tube = Tube::new(metal, nm * NM, 39);
                tube.volts = volts;
                (0..3000).for_each(|_| tube.step());
                let frees = tube.photon() > metal.frees * EV;
                assert_eq!(tube.count() > 0, frees, "{} {nm}", metal.name);
                if frees {
                    let v = check_tube(&tube).unwrap();
                    assert_eq!(v.state(), State::Holds, "{v:?}");
                }
            }
        }
    }
}

#[test]
fn brighter_light_frees_more_electrons_but_not_faster_ones() {
    let run = |bright: f64, volts: f64| {
        let mut tube = Tube::new(METALS[0], 400.0 * NM, 5);
        (tube.bright, tube.volts) = (bright, volts);
        (0..6000).for_each(|_| tube.step());
        tube
    };
    let (dim, bright) = (run(1e9, 0.0), run(6e9, 0.0));
    assert!(bright.count() > 4 * dim.count());
    close(dim.fastest(), bright.fastest(), 0.05);
    // A little more than hf − φ stops them all, and a little less does not.
    let stop = dim.left_over() / EV;
    assert_eq!(run(6e9, -1.02 * stop).current(), 0.0);
    assert!(run(6e9, -0.5 * stop).current() > 0.0);
}

#[test]
fn qua_11_holds_from_ice_to_the_hottest_stars() {
    for t in [77.0, 300.0, 1500.0, 5772.0, 40_000.0] {
        assert_eq!(check_glow(t).state(), State::Holds, "{:?}", check_glow(t));
        // Stefan's law, with its constant from the others.
        let n = NATURE;
        let k4 = n.k_b * n.k_b * n.k_b * n.k_b;
        let sigma = 2.0 * PI * PI * PI * PI * PI * k4 / (15.0 * n.h * n.h * n.h * n.c * n.c);
        close(glow::power(t), sigma * t * t * t * t, 1e-3);
    }
}
