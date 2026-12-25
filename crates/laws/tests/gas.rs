//! THE-1, THE-2 and KIN-1 to KIN-5 in a gas of molecules.
//! See docs/laws/heat-gases.md.

use fs_core::math::{ln, pow};
use fs_core::{V3, v3};
use fs_laws::harness::{close, converges};
use fs_laws::{State, Verdict, check_gas};
use fs_particles::{ARGON, Gas, HELIUM, Kind, Mean, Sabotage, Setup, Speeds, Watch};

const T: f64 = 300.0;
const NM: f64 = 1e-9;
const ACCURACY: f64 = 1e-3;

fn planar(count: usize) -> Setup {
    Setup::argon([40.0 * NM, 25.0 * NM, 0.0], count, T)
}

/// The same density in less room, so that walls are hit more often.
fn small() -> Setup {
    Setup::argon([16.0 * NM, 10.0 * NM, 0.0], 64, T)
}

fn solid(count: usize) -> Setup {
    Setup::argon([9.0 * NM, 8.0 * NM, 8.0 * NM], count, T)
}

fn watch(gas: &mut Gas, steps: u64) -> Watch {
    let mut w = Watch::open(gas);
    follow(gas, &mut w, steps);
    w
}

fn follow(gas: &mut Gas, w: &mut Watch, steps: u64) {
    for _ in 0..steps {
        gas.step();
        w.enter(gas);
    }
}

fn find(w: &Watch, gas: &Gas, by: V3, id: &str) -> Verdict {
    let all = check_gas(w, gas, by, ACCURACY);
    all.into_iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} is not decided"))
}

#[track_caller]
fn state(w: &Watch, gas: &Gas, by: V3, id: &str, expected: State) {
    let v = find(w, gas, by, id);
    println!("{id}: off by {:.2e}, allowed {:.2e} {}", v.residual(), v.tolerance, v.unit);
    assert_eq!(v.state(), expected, "{v:?}");
}

const TRAIN: V3 = v3(300.0, -120.0, 0.0);

#[test]
fn a_gas_in_equilibrium_obeys_every_law() {
    for setup in [planar(400), solid(500)] {
        let mut gas = setup.build();
        let w = watch(&mut gas, 60_000);
        for id in ["MOM-1", "THE-1", "THE-2", "KIN-1", "KIN-3"] {
            state(&w, &gas, V3::ZERO, id, State::Holds);
        }
        for id in ["MOM-1", "THE-1"] {
            state(&w, &gas, TRAIN, id, State::Holds);
        }
    }
}

#[test]
fn pressure_times_room_is_nkt_to_a_percent() {
    let mut gas = small().build();
    let w = watch(&mut gas, 1_500_000);
    let v = find(&w, &gas, V3::ZERO, "KIN-1");
    println!("off by {:.2e}, allowed {:.2e}", v.residual(), v.tolerance);
    assert_eq!(v.state(), State::Holds, "{v:?}");
    let nkt = gas.len() as f64 * gas.boltzmann() * T;
    assert!(v.tolerance < 0.03 * nkt);
    // Without the room that molecules take, it would be visibly wrong.
    assert!(gas.crowding(T) * nkt > 1.5 * v.tolerance);
}

#[test]
fn energy_error_shrinks_with_the_step_squared() {
    // A short run, so that no chaos hides the rate.
    let error = |n: u64| {
        let mut setup = planar(60);
        setup.step *= 40.0 / n as f64;
        let mut gas = setup.build();
        let start = gas.kinetic(V3::ZERO) + gas.potential();
        // Squares do not cancel, and the energy only wobbles.
        let mut sum = 0.0;
        for _ in 0..10 * n {
            gas.step();
            sum += pow((gas.kinetic(V3::ZERO) + gas.potential()) / start - 1.0, 2.0);
        }
        (sum / (10 * n) as f64).sqrt()
    };
    converges(2, 1e-3, 20, error);
}

#[test]
fn walls_at_one_temperature_set_the_mean_energy() {
    let kinds = vec![Kind::new(ARGON, 150), Kind::new(HELIUM * 4.0, 150)];
    let mut gas = Setup::of([40.0 * NM, 25.0 * NM, 0.0], kinds, T).build();
    gas.warm_all(Some(1.5 * T));
    let mut settle = Watch::open(&gas);
    follow(&mut gas, &mut settle, 60_000);
    state(&settle, &gas, V3::ZERO, "THE-1", State::Holds);
    state(&settle, &gas, V3::ZERO, "THE-2", State::Holds);
    let w = watch(&mut gas, 200_000);
    for id in ["THE-1", "KIN-1", "KIN-2", "KIN-3"] {
        state(&w, &gas, V3::ZERO, id, State::Holds);
    }
    // A bottle on a train is not hotter.
    state(&w, &gas, TRAIN, "KIN-2", State::FailsAsPredicted);
}

#[test]
fn light_and_heavy_molecules_come_to_share_energy_alike() {
    let kinds = vec![Kind::new(ARGON, 200), Kind::new(HELIUM * 2.0, 200)];
    let mut gas = Setup::of([40.0 * NM, 25.0 * NM, 0.0], kinds, T).build();
    let w = watch(&mut gas, 200_000);
    state(&w, &gas, V3::ZERO, "KIN-2", State::Holds);
}

#[test]
fn spinning_and_shaking_molecules_hold_half_kt_for_each_way() {
    let mut gas =
        Setup::of([40.0 * NM, 25.0 * NM, 0.0], vec![Kind::new(ARGON, 150).pairs()], T).build();
    gas.warm_all(Some(T));
    gas.run(60_000);
    let (mut along, mut spin, mut shake) = (Mean::default(), Mean::default(), Mean::default());
    let half = 0.5 * gas.boltzmann() * T;
    for _ in 0..8000 {
        gas.run(25);
        let mut sums = [0.0; 3];
        for i in (0..gas.len()).step_by(2) {
            let j = gas.partner(i).unwrap();
            let m = gas.mass_of(i);
            let (sum, apart) = (gas.velocity(i) + gas.velocity(j), gas.velocity(i) - gas.velocity(j));
            let line = (gas.place(i) - gas.place(j)).normalize();
            let out = apart.dot(line);
            sums[0] += m * sum.length_squared() / 4.0;
            sums[1] += m * (apart.length_squared() - out * out) / 4.0;
            sums[2] += m * out * out / 4.0;
        }
        let each = sums.map(|s| s / (gas.len() / 2) as f64 / half);
        along.add(each[0]);
        spin.add(each[1]);
        shake.add(each[2]);
    }
    for (mean, ways) in [(&along, 2.0), (&spin, 1.0), (&shake, 1.0)] {
        println!("{:.4} ± {:.4}, expected {ways}", mean.get(), mean.error());
        assert!((mean.get() - ways).abs() < 5.0 * mean.error() + 2e-3 * ways);
    }
}

#[test]
fn equal_speeds_spread_towards_maxwell_and_boltzmann() {
    let mut setup = planar(1000);
    setup.speeds = Speeds::Alike;
    let mut gas = setup.build();
    // At first everyone has the mean energy, which is 2 in units of ½kT.
    let shape = |gas: &Gas| {
        let mean = gas.kinetic(V3::ZERO) / gas.len() as f64;
        (0..gas.len()).map(|i| pow(gas.kinetic_of(i) / mean, 2.0)).sum::<f64>() / gas.len() as f64
    };
    // ⟨K²⟩/⟨K⟩² is 1 for equal speeds and 1 + 2/d in equilibrium.
    close(shape(&gas), 1.0, 1e-6);
    let mut last = 1.0;
    for _ in 0..3 {
        gas.run(400);
        let now = shape(&gas);
        assert!(now > last, "{now} after {last}");
        last = now;
    }
    let w = watch(&mut gas, 60_000);
    close(shape(&gas), 2.0, 5.0 * (20.0f64 / 1000.0).sqrt());
    state(&w, &gas, V3::ZERO, "KIN-3", State::Holds);
}

#[test]
fn crowded_molecules_raise_the_pressure_by_their_size() {
    let mut gas = Setup::argon([20.0 * NM, 20.0 * NM, 0.0], 400, T).build();
    let w = watch(&mut gas, 60_000);
    state(&w, &gas, V3::ZERO, "KIN-1", State::FailsAsPredicted);
}

const HOT: f64 = 1.8 * T;

/// Heat a gas by its walls, wait, and compare the energy with the rise in T.
fn heat_capacity(setup: Setup) -> (f64, f64) {
    let mut gas = setup.build();
    let mut mean_at = |t: f64| {
        gas.warm_all(Some(t));
        gas.run(40_000);
        let mut energy = Mean::default();
        let before = gas.heat();
        let energy_before = gas.kinetic(V3::ZERO) + gas.potential();
        for _ in 0..25_000 {
            gas.run(20);
            // What the walls gave, not what the molecules have.
            energy.add(energy_before + gas.heat() - before);
        }
        (energy.get(), energy.error())
    };
    let (low, high) = (mean_at(T), mean_at(HOT));
    let scale = gas.boltzmann() * (HOT - T) * gas.len() as f64;
    ((high.0 - low.0) / scale, (high.1 * high.1 + low.1 * low.1).sqrt() / scale)
}

#[test]
fn heat_capacity_counts_the_ways_to_move() {
    let little = Setup::argon([5.0 * NM; 3], 80, T);
    for setup in [small(), little] {
        let probe = setup.build();
        let extra = |t: f64| probe.pair_energy(t) + probe.wall_energy(t);
        let scale = probe.boltzmann() * (HOT - T) * probe.len() as f64;
        let expected = probe.directions() as f64 / 2.0 + (extra(HOT) - extra(T)) / scale;
        let (found, error) = heat_capacity(setup);
        println!("C_V = {found:.4} ± {error:.4} Nk, expected {expected:.4}");
        assert!((found - expected).abs() < 5.0 * error + 0.005);
    }
    // Two atoms on a stiff bond: two ways to go, one to spin, and one to shake,
    // which holds as much again in the bond. Per atom that is 5/4.
    let pairs = Setup::of([16.0 * NM, 10.0 * NM, 0.0], vec![Kind::new(ARGON, 32).pairs()], T);
    let (found, error) = heat_capacity(pairs);
    println!("pairs: C_V = {found:.4} ± {error:.4} Nk per atom");
    assert!((found - 1.25).abs() < 5.0 * error + 0.03);
}

#[test]
fn slow_squeezing_follows_the_adiabat() {
    for setup in [planar(400), solid(500)] {
        let mut gas = setup.build();
        let thermal = (gas.boltzmann() * T / ARGON).sqrt();
        let mut w = Watch::open(&gas);
        gas.move_piston(0.7 * gas.side(0), 0.06 * thermal);
        follow(&mut gas, &mut w, 100_000);
        assert!(gas.temperature() > 1.2 * T);
        for id in ["MOM-1", "THE-1", "THE-2", "KIN-5"] {
            state(&w, &gas, V3::ZERO, id, State::Holds);
        }
        state(&w, &gas, TRAIN, "THE-1", State::Holds);
    }
}

#[test]
fn a_piston_pulled_away_too_fast_takes_no_work() {
    let mut gas = planar(400).build();
    let thermal = (gas.boltzmann() * T / ARGON).sqrt();
    let mut w = Watch::open(&gas);
    gas.move_piston(1.6 * gas.side(0), 12.0 * thermal);
    follow(&mut gas, &mut w, 60_000);
    close(gas.temperature(), T, 0.02);
    state(&w, &gas, V3::ZERO, "KIN-5", State::FailsAsPredicted);
    state(&w, &gas, V3::ZERO, "THE-2", State::Holds);
}

#[test]
fn a_gas_let_into_an_empty_half_gains_nk_ln_2() {
    let mut setup = planar(400);
    setup.kinds[0] = Kind::new(ARGON, 400).within(0.0, 0.5);
    let mut gas = setup.build();
    gas.divide(Some(20.0 * NM));
    gas.run(2000);
    gas.divide(None);
    let w = watch(&mut gas, 20_000);
    let gained = (gas.disorder(8, 4) - w.disorder) / 400.0;
    // Eight columns of four hold 400 molecules in lumps, which costs a little.
    close(gained, ln(2.0), 0.08);
    state(&w, &gas, V3::ZERO, "THE-2", State::Holds);
}

#[test]
fn time_turned_round_makes_entropy_fall() {
    let mut setup = planar(400);
    setup.kinds[0] = Kind::new(ARGON, 400).within(0.0, 0.5);
    let mut gas = setup.build();
    let start = gas.clone();
    gas.run(20_000);
    gas.reverse();
    let w = watch(&mut gas, 20_000);
    gas.reverse();
    // Every molecule is back, to the last bit.
    for i in 0..gas.len() {
        assert_eq!((gas.place(i), gas.velocity(i)), (start.place(i), start.velocity(i)));
    }
    // The law is about likelihood. This start was not likely.
    state(&w, &gas, V3::ZERO, "THE-2", State::Broken);
}

#[test]
fn a_few_molecules_often_gather_on_one_side() {
    // N molecules are all in the left half for 1/2^N of the time.
    for n in [2, 4] {
        let mut gas = Setup::argon([12.0 * NM, 8.0 * NM, 0.0], n, T).build();
        gas.warm_all(Some(T));
        let mut left = Mean::default();
        for _ in 0..60_000 {
            gas.run(20);
            let half = gas.side(0) / 2.0;
            left.add(f64::from(u8::from((0..n).all(|i| gas.place(i).x < half))));
        }
        let expected = pow(0.5, n as f64);
        println!("{n}: {:.4} ± {:.4}, expected {expected:.4}", left.get(), left.error());
        assert!((left.get() - expected).abs() < 5.0 * left.error());
    }
}

#[test]
fn air_thins_with_height() {
    // FLU-1 outside its scope: density falls by e for each kT/mg of height.
    let mut gas = planar(300).build();
    let k = gas.boltzmann();
    let high = 12.0 * NM;
    gas.set_pull(k * T / ARGON / high);
    gas.warm_all(Some(T));
    let w = Watch::open(&gas);
    gas.run(60_000);
    let (mut low, mut middle) = (Mean::default(), Mean::default());
    let within = |gas: &Gas, a: f64| {
        (0..gas.len()).filter(|&i| (a..a + 4.0).contains(&(gas.place(i).y / NM))).count() as f64
    };
    for _ in 0..8000 {
        gas.run(25);
        low.add(within(&gas, 5.0));
        middle.add(within(&gas, 15.0));
    }
    let found = ln(low.get() / middle.get()) * high / (10.0 * NM);
    let error = (pow(low.error() / low.get(), 2.0) + pow(middle.error() / middle.get(), 2.0)).sqrt() * 1.2;
    println!("ln ratio × H/Δy = {found:.4} ± {error:.4}");
    // Below the other the gas is denser, and there each molecule has less room.
    assert!((found - 1.0).abs() < 5.0 * error + 2.0 * gas.crowding(T));
    state(&w, &gas, V3::ZERO, "THE-1", State::Holds);
    state(&w, &gas, V3::ZERO, "MOM-1", State::Holds);
}

#[test]
fn sabotage_is_caught() {
    let run = |bug: Sabotage| {
        let mut gas = planar(200).build();
        gas.sabotage = Some(bug);
        gas.warm(2, Some(1.5 * T));
        let mut w = Watch::open(&gas);
        gas.move_piston(0.7 * gas.side(0), 100.0);
        follow(&mut gas, &mut w, 20_000);
        (gas, w)
    };
    let (gas, w) = run(Sabotage::OneSided);
    state(&w, &gas, V3::ZERO, "MOM-1", State::Broken);
    for bug in [Sabotage::LostWork, Sabotage::LostHeat] {
        let (gas, w) = run(bug);
        state(&w, &gas, V3::ZERO, "THE-1", State::Broken);
    }
    let mut gas = planar(200).build();
    gas.sabotage = Some(Sabotage::WrongWall);
    gas.warm_all(Some(T));
    gas.run(40_000);
    let w = watch(&mut gas, 60_000);
    state(&w, &gas, V3::ZERO, "KIN-2", State::Broken);
}

#[test]
fn threads_do_not_change_a_bit() {
    let many = || Setup::argon([200.0 * NM, 150.0 * NM, 0.0], 12_000, T).build();
    let (mut a, mut b) = (many(), many());
    a.run(50);
    b.run(50);
    assert_eq!(a.digest(), b.digest());
    let p = a.momentum(V3::ZERO) - a.impulse_from_walls();
    let start = many().momentum(V3::ZERO);
    assert!((p - start).length() <= 1e-15 * start.length());
}
