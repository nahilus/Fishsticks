//! How fast this machine follows a gas on the processor and the graphics card.
//!
//!     cargo run --release -p fs-compute --example gas_speed

use fs_compute::{Crowd, Gpu};
use fs_particles::{Gas, Setup};
use std::time::Instant;

fn gas(count: usize) -> Gas {
    let side = (count as f64 / 400.0).sqrt() * 1e-9;
    Setup::argon([32.0 * side, 25.0 * side, 0.0], count, 300.0).build()
}

/// Steps a second, over about two seconds.
fn rate(mut ten: impl FnMut()) -> f64 {
    ten();
    let (start, mut steps) = (Instant::now(), 0);
    while start.elapsed().as_secs_f64() < 2.0 {
        ten();
        steps += 10;
    }
    f64::from(steps) / start.elapsed().as_secs_f64()
}

fn main() {
    for count in [1000, 10_000, 100_000] {
        let mut gas = gas(count);
        println!("Processor, {count} molecules: {:.0} steps a second", rate(|| gas.run(10)));
    }
    let gpu = match Gpu::open() {
        Ok(gpu) => gpu,
        Err(why) => return println!("No graphics card to measure: {why}"),
    };
    println!("{} ({:?}, {:?})", gpu.info.name, gpu.info.device_type, gpu.info.backend);
    if gpu.is_software() {
        println!("This is a program on the processor. It says nothing about a graphics card's speed.");
    }
    for count in [10_000, 100_000, 1_000_000] {
        let crowd = Crowd::new(&gpu.device, &gpu.queue, &gas(count));
        let rate = rate(|| {
            gpu.submit(|pass| crowd.run(pass, 10));
            gpu.wait();
        });
        println!("Graphics, {count} molecules: {rate:.0} steps a second");
    }
}
