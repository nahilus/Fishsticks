//! How fast this machine steps wave grids. The desktop target is a step of a
//! 4096² grid in each of 60 frames a second (docs/app/platforms.md).
//!
//!     cargo run --release -p fs-compute --example speed

use fs_compute::{Gpu, Sound};
use fs_core::{V3, v3};
use fs_waves::{Room, Sheet, Speaker};
use std::time::Instant;

const TARGET: f64 = 60.0;

fn room() -> Room {
    let mut room = Room::empty([40.0, 40.0]);
    for y in [-3.0, 3.0] {
        let start = v3(-5.0, y, 0.0);
        let (velocity, frequency) = (V3::ZERO, 500.0);
        room.speakers.push(Speaker { start, velocity, frequency, phase: 0.0, flow: 1e-3, radius: 0.2 });
    }
    room
}

fn main() {
    let room = room();
    let mut sheet = Sheet::new(room.clone(), 256);
    let start = Instant::now();
    (0..200).for_each(|_| sheet.step());
    println!("Processor, one core, 256²: {:.0} steps a second", 200.0 / start.elapsed().as_secs_f64());

    let gpu = match Gpu::open() {
        Ok(gpu) => gpu,
        Err(why) => return println!("No graphics card to measure: {why}"),
    };
    println!("{} ({:?}, {:?})", gpu.info.name, gpu.info.device_type, gpu.info.backend);
    for side in [1024, 2048, 4096] {
        let bytes = 4 * u64::from(side) * u64::from(side);
        if bytes > gpu.device.limits().max_storage_buffer_binding_size {
            println!("{side}²: too large for this device");
            continue;
        }
        let mut sound = Sound::new(&gpu.device, &room, side);
        let mut frame = |steps: usize| {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            sound.run(&gpu.queue, &mut encoder, &room, steps);
            gpu.queue.submit([encoder.finish()]);
            gpu.wait();
        };
        frame(1);
        let (start, mut steps) = (Instant::now(), 0);
        while start.elapsed().as_secs_f64() < 2.0 {
            frame(8);
            steps += 8;
        }
        let rate = f64::from(steps) / start.elapsed().as_secs_f64();
        let met = if side < 4096 {
            ""
        } else if gpu.is_software() {
            ". This is a program on the processor, so it says nothing about the target"
        } else if rate >= TARGET {
            ". Target met"
        } else {
            ". Target missed"
        };
        println!("{side}²: {rate:.0} steps a second{met}");
    }
}
