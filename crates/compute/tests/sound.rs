//! The shader against the processor, on the same grid and on a finer one.

use fs_compute::{Gpu, MOST_STEPS, Sound};
use fs_core::{V3, v3};
use fs_waves::{Pocket, Room, Sheet, Speaker, Wall};

fn room() -> Room {
    let mut room = Room::empty([6.0, 4.0]);
    let speaker = Speaker {
        start: V3::ZERO,
        velocity: V3::ZERO,
        frequency: 500.0,
        begin: 0.0,
        flow: 1e-3,
        radius: 0.2,
    };
    room.speakers = vec![
        Speaker { start: v3(-1.5, 0.5, 0.0), ..speaker },
        Speaker { start: v3(-1.5, -0.6, 0.0), velocity: v3(60.0, 0.0, 0.0), ..speaker },
    ];
    room.walls.push(Wall { a: v3(0.5, -1.6, 0.0), b: v3(0.5, -0.2, 0.0), thick: 0.15 });
    room.pockets.push(Pocket { at: v3(0.6, 0.9, 0.0), radius: 0.5, warmth: 0.6 });
    room
}

fn run(gpu: &Gpu, sound: &mut Sound, room: &Room, steps: usize) {
    for from in (0..steps).step_by(MOST_STEPS) {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        sound.run(&gpu.queue, &mut encoder, room, MOST_STEPS.min(steps - from));
        gpu.queue.submit([encoder.finish()]);
    }
}

fn largest(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn the_shader_agrees_with_the_processor() {
    let Some(gpu) = Gpu::for_test() else { return };
    for closed in [false, true] {
        let room = Room { closed, ..room() };
        let mut sheet = Sheet::new(room.clone(), 120);
        let mut sound = Sound::new(&gpu.device, &room, 120);
        assert_eq!(sound.step_size(), sheet.step_size());
        run(&gpu, &mut sound, &room, 301);
        (0..301).for_each(|_| sheet.step());
        let psi = gpu.read::<f32>(sound.psi());
        assert_eq!(psi.len(), sheet.psi().len());
        let off = largest(psi.iter().zip(sheet.psi()).map(|(a, b)| f64::from(*a) - b));
        let size = largest(sheet.psi().iter().copied());
        // 32-bit numbers, and 16 bits for the speed in each cell.
        assert!(size > 0.0 && off < 1e-3 * size, "off by {:e} of the largest", off / size);
    }
}

#[test]
fn starting_again_gives_the_same() {
    let Some(gpu) = Gpu::for_test() else { return };
    let room = room();
    let mut sound = Sound::new(&gpu.device, &room, 120);
    run(&gpu, &mut sound, &room, 100);
    let first = gpu.read::<f32>(sound.psi());
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    sound.restart(&mut encoder);
    gpu.queue.submit([encoder.finish()]);
    run(&gpu, &mut sound, &room, 100);
    assert_eq!(first, gpu.read::<f32>(sound.psi()));
}

#[test]
fn a_finer_grid_comes_to_the_same_sound() {
    let Some(gpu) = Gpu::for_test() else { return };
    // Nothing with an edge, which each grid would place a little differently.
    let mut room = room();
    room.walls.clear();
    room.pockets.clear();
    let mut coarse = Sheet::new(room.clone(), 120);
    let mut fine = Sound::new(&gpu.device, &room, 480);
    (0..200).for_each(|_| coarse.step());
    run(&gpu, &mut fine, &room, 800);
    let psi = gpu.read::<f32>(fine.psi());
    let mut off = 0.0f64;
    for j in 0..80 {
        for i in 0..120 {
            // The middle of a coarse cell is a corner of four fine ones.
            let at = |a: usize, b: usize| f64::from(psi[(4 * j + a) * 480 + 4 * i + b]);
            let four = (at(1, 1) + at(1, 2) + at(2, 1) + at(2, 2)) / 4.0;
            off = off.max((four - coarse.psi()[j * 120 + i]).abs());
        }
    }
    let size = largest(coarse.psi().iter().copied());
    assert!(off < 0.12 * size, "off by {:e} of the largest", off / size);
}
