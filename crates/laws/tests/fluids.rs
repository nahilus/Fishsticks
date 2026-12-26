//! FLU-1 to FLU-6. See docs/laws/fluids.md.

use fs_core::math::{PI, exp};
use fs_core::{V3, v3};
use fs_fluids::{Column, Float, Flow, Pipe, Pump, Sabotage, Shape, Tank};
use fs_laws::harness::{close, converges};
use fs_laws::{State, Verdict, check_flow, check_path, check_pipe, check_tank};

const ACCURACY: f64 = 1e-3;
const G: f64 = 9.80665;

#[track_caller]
fn state(all: &[Verdict], id: &str, expected: State) {
    let v = all.iter().find(|v| v.law.id == id).unwrap_or_else(|| panic!("{id} is not decided"));
    println!("{id}: {:.3e} for {:.3e}, allowed {:.1e} {}", v.measured[0], v.expected[0], v.tolerance, v.unit);
    assert_eq!(v.state(), expected, "{v:?}");
}

// ---- at rest

#[test]
fn pressure_grows_with_depth_and_air_thins() {
    let water = Column::Constant { density: 1000.0 };
    close(water.pressure(101_325.0, G, -10.0, 3), 101_325.0 + 1000.0 * G * 10.0, 1e-14);
    // Air at 288 K: P falls as e^(−y/H), with H = P₀/ρ₀g.
    let air = Column::Gas { per_pascal: 1.225 / 101_325.0 };
    let exact = 101_325.0 * exp(-1.225 / 101_325.0 * G * 8000.0);
    converges(2, 1e-4, 20, |n| air.pressure(101_325.0, G, 8000.0, n as usize) / exact - 1.0);
}

fn tank() -> Tank {
    let mut t = Tank::new(0.12, 0.25, 1000.0, 1e-3);
    t.floats.push(Float::new(Shape::Block { side: 0.1, high: 0.1 }, 600.0, 0.1, 0.3));
    t.floats.push(Float::new(Shape::Ball { radius: 0.05 }, 917.0, 0.3, 0.1));
    t.floats.push(Float::new(Shape::Ball { radius: 0.03 }, 7870.0, 0.5, 0.2));
    t
}

#[test]
fn things_float_at_the_depth_archimedes_says() {
    let mut t = tank();
    let energy = t.energy();
    // The books of energy, while everything still moves.
    t.run(300);
    close(t.energy() + t.heat(), energy, 1e-4);
    state(&check_tank(&t, ACCURACY), "FLU-2", State::Holds);
    t.run(60_000);
    assert!(t.is_still());
    let all = check_tank(&t, ACCURACY);
    for id in ["FLU-1", "FLU-2", "MOM-1"] {
        state(&all, id, State::Holds);
    }
    let level = t.level();
    // What floats is under water by the ratio of the densities.
    close(t.displaced(0, level) / t.floats[0].shape.volume(), 0.6, 1e-4);
    close(t.displaced(1, level) / t.floats[1].shape.volume(), 0.917, 1e-4);
    // Iron rests on the floor, and the floor carries what the water does not.
    let iron = &t.floats[2];
    close(iron.floor, (7870.0 - 1000.0) * iron.shape.volume() * G, 1e-4);
}

#[test]
fn a_ball_feels_the_weight_of_the_water_it_replaces() {
    let short = |rings: u64| {
        let mut t = tank();
        t.floats[2].y = 0.05;
        t.rings = rings as usize;
        let level = t.level();
        t.buoyancy(2, level) / (1000.0 * G * t.displaced(2, level)) - 1.0
    };
    converges(2, 1e-3, 40, short);
}

#[test]
fn in_a_lift_things_float_as_deep_but_weigh_more() {
    let mut t = tank();
    t.run(60_000);
    let deep = t.displaced(0, t.level());
    t.lift = 3.0;
    t.run(60_000);
    close(t.displaced(0, t.level()), deep, 1e-4);
    let all = check_tank(&t, ACCURACY);
    state(&all, "FLU-2", State::FailsAsPredicted);
    state(&all, "FLU-1", State::FailsAsPredicted);
    close(t.scale(), t.weight() * (G + 3.0) / G, 1e-4);
}

// ---- in motion

/// Light oil in a channel 2 cm high and 8 cm long. `fine` cells make 1 mm. The
/// speed in cells per step shrinks with the cells, so every error shrinks alike.
fn channel(fine: usize, push: f64, viscosity: f64) -> Flow {
    let cell = 1e-3 / fine as f64;
    let mut flow = Flow::new([80 * fine, 20 * fine], cell, 900.0, viscosity, 1e-3 / (fine * fine) as f64);
    flow.set_pump(Some(Pump { from: 0, to: 10 * fine, rise: push }));
    flow
}

/// The walls close in smoothly to half the height, in the middle of the channel.
fn narrow(flow: &mut Flow) {
    flow.set_solids(|x, y| {
        let along = ((x - 0.045) / 0.02).abs().min(1.0);
        let wall = 0.005 * (1.0 - along * along) * (1.0 - along * along);
        u8::from(y < wall || y > 0.02 - wall)
    });
}

fn settle(flow: &mut Flow, seconds: f64) {
    flow.run((seconds / flow.step_size()) as u64);
}

#[test]
fn a_liquid_at_rest_presses_by_its_depth() {
    let mut flow = Flow::new([8, 40], 1e-3, 900.0, 0.5, 1e-4);
    flow.set_gravity(G);
    flow.run(60_000);
    let rise = flow.pressure(3, 5) - flow.pressure(3, 34);
    close(rise, 900.0 * G * 29e-3, 1e-3);
    assert!(flow.fastest() < 1e-9, "{}", flow.fastest());
}

#[test]
fn a_straight_channel_gives_the_parabola() {
    // Between flat plates the mean speed is ΔP H²/(12ηL).
    let mut flow = channel(1, 3.0, 0.05);
    let n = flow.size()[0];
    flow.set_pump(Some(Pump { from: 0, to: n, rise: 3.0 }));
    settle(&mut flow, 60.0);
    let mean = flow.between(10, 40).volume[0] / 0.02;
    // Adding up 20 cells of a parabola is itself off by 1/(2 × 20²).
    close(mean, 3.0 * 4e-4 / (12.0 * 0.05 * 0.08), 1.5e-3);
}

#[test]
fn a_narrow_channel_obeys_the_laws_of_flow() {
    let mut flow = channel(2, 6.0, 0.02);
    narrow(&mut flow);
    let start = flow.mass();
    let (a, b) = (40, 90);
    settle(&mut flow, 0.4);
    let early = check_flow(&flow, a, b, ACCURACY);
    state(&early, "FLU-6", State::FailsAsPredicted);
    settle(&mut flow, 20.0);
    close(flow.mass(), start, 1e-11);
    let all = check_flow(&flow, a, b, ACCURACY);
    state(&all, "FLU-3", State::Holds);
    state(&all, "FLU-6", State::Holds);
    // Half the opening, twice the mean speed.
    let s = flow.between(a, b);
    close(s.open[0] / s.open[1], 2.0, 1e-9);
    // To within what the liquid is squeezed.
    close(s.volume[0], s.volume[1], 1e-2);
    // Along the middle the pressure falls where the liquid is quick, and
    // viscosity takes its share.
    let path = flow.follow(v3(0.02, 0.01, 0.0), 0.025, V3::ZERO);
    let fell = flow.pressure(40, 20) - flow.pressure(90, 20);
    assert!(fell > 0.0);
    let v = check_path(&flow, &path, V3::ZERO, ACCURACY).unwrap();
    println!("Re = {:.0}", 900.0 * flow.fastest() * 0.01 / 0.02);
    state(&[v], "FLU-4", State::FailsAsPredicted);
    // From a boat, the flow is not steady and Bernoulli's sum changes more.
    let boat = v3(0.3, 0.0, 0.0);
    let path = flow.follow(v3(0.02, 0.01, 0.0), 0.025, boat);
    state(&[check_path(&flow, &path, boat, ACCURACY).unwrap()], "FLU-4", State::FailsAsPredicted);
}

#[test]
fn with_little_viscosity_bernoulli_holds_in_the_middle() {
    let mut flow = channel(2, 6.0, 0.007);
    narrow(&mut flow);
    settle(&mut flow, 8.0);
    let path = flow.follow(v3(0.035, 0.01, 0.0), 0.005, V3::ZERO);
    println!("{:.3} {:.3} {:.3} {:.3}", path.change, path.rubbed, path.hurried, path.scale);
    state(&[check_path(&flow, &path, V3::ZERO, ACCURACY).unwrap()], "FLU-4", State::Holds);
}

#[test]
fn liquid_turned_aside_pushes_what_turns_it() {
    // A slanted block sends the liquid down and is lifted.
    let mut flow = channel(2, 6.0, 0.02);
    flow.set_solids(|x, y| {
        let (dx, dy) = (x - 0.045, y - 0.011);
        let (along, across) = (0.94 * dx - 0.34 * dy, 0.34 * dx + 0.94 * dy);
        if along.abs() < 0.008 && across.abs() < 0.0015 { 2 } else { 0 }
    });
    settle(&mut flow, 15.0);
    state(&check_flow(&flow, 50, 140, ACCURACY), "FLU-6", State::Holds);
    let force = flow.force_on(2);
    println!("drag and lift: {force}");
    assert!(force.x > 0.0 && force.y > 0.2 * force.x);
}

/// A post in the way, also where a cross-section cuts it, in a narrow place,
/// and while the flow is still young.
#[test]
fn sections_through_a_post_keep_the_books() {
    for at in [0.03, 0.045, 0.0452, 0.05] {
        let mut flow = channel(1, 6.0, 0.04);
        flow.set_solids(|x, y| {
            let (dx, dy) = (x - at, y - 0.011);
            if dx * dx + dy * dy < 9e-6 { 2 } else { u8::from((x - 0.045).abs() < 0.01 && y < 0.004) }
        });
        for _ in 0..4 {
            settle(&mut flow, 1.0);
            for v in check_flow(&flow, 20, 45, ACCURACY) {
                assert_ne!(v.state(), State::Broken, "post at {at}: {v:?}");
            }
        }
    }
}

#[test]
fn finer_cells_come_closer() {
    let error = |fine: usize| {
        let mut flow = channel(fine, 4.0, 0.05);
        narrow(&mut flow);
        settle(&mut flow, 5.0);
        let path = flow.follow(v3(0.02, 0.01, 0.0), 0.03, V3::ZERO);
        let v = check_path(&flow, &path, V3::ZERO, 0.0).unwrap();
        let all = check_flow(&flow, 20 * fine, 45 * fine, 0.0);
        (v.residual() / path.scale, all[1].residual() / all[1].tolerance * v.tolerance)
    };
    let (coarse, fine) = (error(1), error(2));
    println!("{coarse:?} {fine:?}");
    assert!(fine.0 < coarse.0 / 2.5, "Bernoulli: {coarse:?} {fine:?}");
}

#[test]
fn sabotaged_flow_is_caught() {
    let run = |bug, seconds| {
        let mut flow = channel(1, 6.0, 0.05);
        narrow(&mut flow);
        settle(&mut flow, seconds);
        flow.sabotage = Some(bug);
        flow.run(1000);
        flow
    };
    state(&check_flow(&run(Sabotage::Leak, 2.0), 20, 60, ACCURACY), "FLU-3", State::Broken);
    state(&check_flow(&run(Sabotage::SoftWall, 2.0), 20, 60, ACCURACY), "FLU-6", State::Broken);
    let flow = run(Sabotage::Thick, 2.0);
    let path = flow.follow(v3(0.02, 0.01, 0.0), 0.03, V3::ZERO);
    state(&[check_path(&flow, &path, V3::ZERO, ACCURACY).unwrap()], "FLU-4", State::Broken);
}

#[test]
fn a_round_pipe_obeys_poiseuille() {
    let mut pipe = Pipe::new(2e-3, 0.5, 200.0, 1000.0, 1e-3, 100);
    pipe.settle();
    assert!(pipe.reynolds() < 2300.0);
    state(&[check_pipe(&pipe, ACCURACY)], "FLU-5", State::Holds);
    let exact = PI * 1.6e-11 * 200.0 / (8.0 * 1e-3 * 0.5);
    converges(2, 1e-3, 20, |rings| {
        let mut p = Pipe::new(2e-3, 0.5, 200.0, 1000.0, 1e-3, rings as usize);
        p.settle();
        p.flow() / exact - 1.0
    });
}

#[test]
fn a_fast_pipe_carries_less_than_poiseuille_says() {
    for drop in [300.0, 3000.0] {
        let mut pipe = Pipe::new(0.01, 1.0, drop, 1000.0, 1e-3, 400);
        pipe.settle();
        println!("Re = {:.0}", pipe.reynolds());
        state(&[check_pipe(&pipe, ACCURACY)], "FLU-5", State::FailsAsPredicted);
    }
}
