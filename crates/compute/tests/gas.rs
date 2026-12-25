//! The gas on the graphics card against the one on the processor, and against
//! the laws. See docs/laws/heat-gases.md.

use fs_compute::{Crowd, Gpu};
use fs_core::V3;
use fs_particles::{ARGON, Gas, Kind, Setup, Speeds};

const NM: f64 = 1e-9;

fn gas(count: usize, speeds: Speeds) -> Gas {
    let side = (count as f64 / 400.0).sqrt();
    let mut setup = Setup::argon([32.0 * NM * side, 25.0 * NM * side, 0.0], count, 300.0);
    setup.speeds = speeds;
    setup.build()
}

fn run(gpu: &Gpu, crowd: &Crowd, steps: u32) {
    for _ in 0..steps / 50 {
        gpu.submit(|pass| crowd.run(pass, 50));
    }
}

fn kinetic(gpu: &Gpu, crowd: &Crowd) -> f64 {
    gpu.read::<[i32; 2]>(crowd.momenta()).into_iter().map(|p| crowd.kinetic(p)).sum()
}

#[test]
fn it_follows_the_processor_until_chaos_parts_them() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut gas = gas(2000, Speeds::Settled);
    let crowd = Crowd::new(&gpu.device, &gpu.queue, &gas);
    run(&gpu, &crowd, 100);
    gas.run(100);
    let (unit, _) = crowd.units();
    let places = gpu.read::<[i32; 2]>(crowd.places());
    let far = |i: usize| {
        let [x, y] = places[i].map(|x| f64::from(x) * unit);
        (gas.place(i) - fs_core::v3(x, y, 0.0)).length()
    };
    let worst = (0..gas.len()).map(far).fold(0.0, f64::max);
    println!("{}: {:.1e} diameters apart", gpu.info.name, worst / gas.diameter());
    assert!(worst < 0.01 * gas.diameter());
}

#[test]
fn it_runs_backwards_to_the_same_bits() {
    let Some(gpu) = Gpu::for_test() else { return };
    let crowd = Crowd::new(&gpu.device, &gpu.queue, &gas(2000, Speeds::Settled));
    let start = gpu.read::<[i32; 2]>(crowd.places());
    run(&gpu, &crowd, 1000);
    let there = gpu.read::<[i32; 2]>(crowd.places());
    assert_ne!(there, start);
    let back: Vec<[i32; 2]> = gpu.read::<[i32; 2]>(crowd.momenta()).iter().map(|p| p.map(|x| -x)).collect();
    gpu.queue.write_buffer(crowd.momenta(), 0, bytemuck::cast_slice(&back));
    run(&gpu, &crowd, 1000);
    assert_eq!(gpu.read::<[i32; 2]>(crowd.places()), start);
}

#[test]
fn it_keeps_energy_and_finds_the_spread_of_speeds() {
    let Some(gpu) = Gpu::for_test() else { return };
    let gas = gas(20_000, Speeds::Alike);
    let total = gas.kinetic(V3::ZERO) + gas.potential();
    let crowd = Crowd::new(&gpu.device, &gpu.queue, &gas);
    run(&gpu, &crowd, 6000);
    // KIN-3: at first all have the mean energy. Later the share above x times
    // the mean is e^(−x) in the plane.
    let mean = kinetic(&gpu, &crowd) / crowd.len() as f64;
    let each = gpu.read::<[i32; 2]>(crowd.momenta());
    for x in [0.25, 0.5, 1.0, 2.0, 3.0] {
        let above = each.iter().filter(|&&p| crowd.kinetic(p) > x * mean).count() as f64 / each.len() as f64;
        let expected = fs_core::math::exp(-x);
        let error = (expected * (1.0 - expected) / each.len() as f64).sqrt();
        println!("above {x}: {above:.4}, expected {expected:.4} ± {error:.4}");
        assert!((above - expected).abs() < 5.0 * error);
    }
    // THE-1 with no heat and no work. The pairs hold a little of the energy.
    let pairs = gas.pair_energy(300.0) + gas.wall_energy(300.0);
    let now = mean * crowd.len() as f64 + pairs;
    println!("energy {:.5} of what it was", now / total);
    assert!((now / total - 1.0).abs() < 0.002);
}

#[test]
fn it_keeps_momentum_to_the_last_digit() {
    let Some(gpu) = Gpu::for_test() else { return };
    // Far from the walls on the left and right, so nothing outside pushes along x.
    let kinds = vec![Kind::new(ARGON, 2000).within(0.3, 0.6)];
    let gas = Setup::of([200.0 * NM, 60.0 * NM, 0.0], kinds, 300.0).build();
    let crowd = Crowd::new(&gpu.device, &gpu.queue, &gas);
    let along = || gpu.read::<[i32; 2]>(crowd.momenta()).iter().map(|p| i64::from(p[0])).sum::<i64>();
    let before = along();
    run(&gpu, &crowd, 500);
    assert_eq!(along(), before);
}
