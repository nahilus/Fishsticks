//! Stage 9: MAG-2 to MAG-7 and ELE-1 on Maxwell's equations themselves.

use fs_core::V3;
use fs_core::math::{TAU, cos};
use fs_fields::maxwell::{Antenna, Cloud, Edge, Grid, Region, wave_number};
use fs_laws::harness::{close, converges};
use fs_laws::{State, check_light};

const C: f64 = 299_792_458.0;
const X: V3 = V3::X;
const Z: V3 = V3::Z;

#[track_caller]
fn is(grid: &Grid, id: &str, state: State) {
    let all = check_light(grid);
    let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} was not checked"));
    assert_eq!(v.state(), state, "{id}: {v:?}");
}

/// Light meets two clouds of opposite charge in the same place, and parts them.
/// The box is one metre wide, whatever the number of cells.
fn meeting(n: usize) -> Grid {
    let mut g = Grid::new([2 * n, n, n], 1.0 / n as f64, Edge::Repeats, 0.5);
    let at = V3::new(1.0, 0.5, 0.5);
    let (q, m) = (2e-6, 1e-17);
    g.add_pair(Cloud::new(q, m, 0.12, at), Cloud::new(-q, m, 0.12, at));
    g.add_pulse(0, 0.5, 0.15, 0.0, 1e6);
    g
}

fn seconds(g: &mut Grid, t: f64) {
    g.run((t / g.step_size()).round() as u64);
}

#[test]
fn ele_1_and_mag_2_to_rounding() {
    let mut g = meeting(16);
    // The clouds pass through the sides of this box.
    let inner = Region { low: [12, 6, 5], high: [17, 9, 12] };
    let mut came = 0.0;
    let mut passed = 0.0;
    for _ in 0..120 {
        g.step();
        let more = g.brought(&inner);
        came += more;
        passed += more.abs();
    }
    assert!(passed > 1e-8, "{passed}");
    assert!((g.charge(&inner) - came).abs() < 1e-12 * passed, "{} {came}", g.charge(&inner));
    let (flux, size) = g.magnetic_flux(&inner);
    assert!(flux.abs() < 1e-13 * size);
    is(&g, "MAG-2", State::Holds);
}

#[test]
fn mag_2_catches_a_magnetic_charge() {
    let mut g = meeting(16);
    g.sabotage = true;
    g.run(20);
    is(&g, "MAG-2", State::Broken);
}

#[test]
fn mag_5_light_pushes_and_momentum_is_kept() {
    let after = |n: usize| {
        let mut g = meeting(n);
        let start = g.field_momentum();
        seconds(&mut g, 1.2 / C);
        let (all, clouds) = g.momentum_change();
        // Clouds alone gain some, along the way the light goes.
        assert!(clouds.x > 0.02 * start.x, "{clouds} {start}");
        is(&g, "MAG-5", State::Holds);
        is(&g, "MOM-2", State::FailsAsPredicted);
        all.length() / clouds.length()
    };
    let (rough, fine) = (after(12), after(24));
    assert!(fine < 0.02 && rough / fine > 3.0, "{rough} {fine}");
}

#[test]
fn mag_6_energy_with_clouds() {
    let after = |n: usize| {
        let mut g = meeting(n);
        seconds(&mut g, 1.2 / C);
        close(g.kinetic(), g.work_on_clouds(), 0.05);
        assert!(g.kinetic() > 0.02 * g.field_energy());
        is(&g, "MAG-6", State::Holds);
        let (error, _) = g.energy_error();
        error.abs() / g.kinetic()
    };
    let (rough, fine) = (after(12), after(24));
    assert!(fine < 0.02 && rough / fine > 3.0, "{rough} {fine}");
}

fn antenna(n: usize, edge: Edge) -> Grid {
    let mut g = Grid::new([n; 3], 2.0 / n as f64, edge, 0.9);
    let omega = TAU * C / 0.6;
    g.add_antenna(Antenna { at: V3::ONE, axis: Z, width: 0.08, peak: 1e-9, omega });
    g
}

#[test]
fn mag_6_what_an_antenna_puts_in_flows_out() {
    let after = |n: usize| {
        let mut g = antenna(n, Edge::Metal);
        let inner = Region { low: [n / 4; 3], high: [3 * n / 4; 3] };
        let mut out = 0.0;
        // Until just before the light reaches the walls and comes back.
        let steps = (1.2 / C / g.step_size()).round() as u64;
        for _ in 0..steps {
            let before = g.outflow(&inner);
            g.step();
            out += (before + g.outflow(&inner)) / 2.0 * g.step_size();
        }
        assert!(out > 0.1 * g.driven());
        (g.driven() - out - g.energy_in(&inner)) / g.driven()
    };
    let (rough, fine) = (after(24).abs(), after(48).abs());
    assert!(fine < 0.03 && rough / fine > 3.0, "{rough} {fine}");
}

#[test]
fn sides_that_soak_up_light_do_not_send_it_back() {
    let mut g = antenna(40, Edge::Fades(10));
    seconds(&mut g, 6.0 / C);
    is(&g, "MAG-6", State::Holds);
    // Compare with a box so large that nothing has come back yet.
    let mut wide = Grid::new([100; 3], 0.05, Edge::Metal, 0.9);
    let near = g.antennas()[0];
    wide.add_antenna(Antenna { at: V3::ONE * 2.5, ..near });
    let mut g = antenna(40, Edge::Fades(10));
    for grid in [&mut g, &mut wide] {
        seconds(grid, 3.0 / C);
    }
    let (a, b) = (g.field([26, 20, 20]).e, wide.field([56, 50, 50]).e);
    assert!((a - b).length() < 0.02 * b.length(), "{a} {b}");
}

#[test]
fn mag_7_light_from_an_antenna_has_e_equal_to_cb() {
    // Far off, E and cB are equal, at right angles, and E lies along the antenna.
    let mut g = Grid::new([80; 3], 0.05, Edge::Fades(12), 0.9);
    let omega = TAU * C / 0.6;
    g.add_antenna(Antenna { at: V3::ONE * 2.0, axis: Z, width: 0.08, peak: 1e-9, omega });
    seconds(&mut g, 3.0 / C);
    let (mut ee, mut bb, mut across, mut off) = (0.0, 0.0, 0.0, 0.0);
    let steps = (0.6 / C / g.step_size()).round() as u64;
    for _ in 0..steps {
        let f = g.field([40 + 25, 40, 40]);
        ee += f.e.length_squared();
        bb += f.b.length_squared();
        across += f.e.dot(f.b).abs();
        off += f.e.x * f.e.x + f.e.y * f.e.y;
        g.step();
    }
    assert!(off < 1e-3 * ee, "{off} {ee}");
    // E is read as the mean of two places a cell apart, which takes a little off.
    close((ee / bb).sqrt(), C * cos(TAU / 0.6 * 0.05 / 2.0), 0.01);
    assert!(across < 0.05 * (ee * bb).sqrt());
}

#[test]
fn mag_7_the_speed_of_light_comes_out() {
    // One wave in a box that repeats, for ten periods. The grid lags by the
    // amount theory predicts, and the lag goes as the square of the cell.
    let lag = |n: u64| {
        let n = n as usize;
        let mut g = Grid::new([n, 4, 4], 1.0 / n as f64, Edge::Repeats, 0.8);
        let k = wave_number(1, 1.0);
        let c = |s: f64| cos(k * s);
        g.add_pulse(0, 0.0, 1e9, k, 1.0);
        let omega = g.grid_frequency(k);
        let steps = (10.0 * TAU / omega / g.step_size()).round() as u64;
        g.run(steps);
        for i in 0..n {
            let expected = c(i as f64 / n as f64 - omega * g.time() / k);
            // B began half a step off its place on the grid's own wave.
            assert!((g.part(1, [i, 0, 0]) - expected).abs() < 3.0 / (n * n) as f64);
        }
        1.0 - omega / (k * C)
    };
    converges(2, 1e-3, 24, lag);
    // μ₀ε₀ was put in, and c comes out.
    let mut g = Grid::new([96, 4, 4], 1.0 / 96.0, Edge::Repeats, 0.8);
    g.add_pulse(0, 0.2, 0.08, 0.0, 1.0);
    let from = g.whereabouts(0);
    seconds(&mut g, 0.5 / C);
    close((g.whereabouts(0) - from) / g.time(), 1.0 / (g.nature().mu() * g.nature().epsilon).sqrt(), 5e-3);
    is(&g, "MAG-7", State::Holds);
    assert!(X.x == 1.0);
}

#[test]
fn stepping_a_copy_gives_the_same_bits() {
    let mut g = meeting(12);
    g.run(10);
    let mut copy = g.clone();
    g.run(20);
    copy.run(20);
    assert_eq!(g.digest(), copy.digest());
}
