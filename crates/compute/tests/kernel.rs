//! The shared setup, on the smallest shader that uses all of it.

use fs_compute::{Gpu, Kernel, Slot, storage, uniform};

const SHADER: &str = "
@group(0) @binding(0) var<uniform> add: vec4u;
@group(0) @binding(1) var<storage, read> old: array<u32>;
@group(0) @binding(2) var<storage, read_write> new_: array<u32>;

@compute @workgroup_size(64)
fn step(@builtin(global_invocation_id) id: vec3u) {
    if id.x < arrayLength(&old) {
        new_[id.x] = old[id.x] * 2u + add.x;
    }
}";

#[test]
fn runs_in_one_pass_happen_in_order() {
    let Some(gpu) = Gpu::for_test() else { return };
    let source = wgpu::ShaderSource::Wgsl(SHADER.into());
    let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source });
    let slots = [Slot::Uniform, Slot::Read, Slot::Write];
    let kernel = Kernel::new(&gpu.device, &module, "step", [64, 1, 1], &slots);
    let start: Vec<u32> = (0..1000).collect();
    let add = uniform(&gpu.device, "add", &[1u32, 0, 0, 0]);
    let (a, b) = (storage(&gpu.device, "a", &start), storage(&gpu.device, "b", &[0u32; 1000]));
    let there = kernel.bind(&gpu.device, &[&add, &a, &b]);
    let back = kernel.bind(&gpu.device, &[&add, &b, &a]);
    gpu.submit(|pass| {
        for _ in 0..3 {
            kernel.run(pass, &there, [1000, 1, 1]);
            kernel.run(pass, &back, [1000, 1, 1]);
        }
    });
    let expected: Vec<u32> = start.iter().map(|x| x * 64 + 63).collect();
    assert_eq!(gpu.read::<u32>(&a), expected);
}
