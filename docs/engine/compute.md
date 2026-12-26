# Compute shaders

`crates/compute` is the one place that sets up work on the graphics card. A topic adds its shader and a file there; the simulation itself, on the processor, stays in its own crate under `crates/sims`.

| Item | Use |
| --- | --- |
| `supported(device)` | False on WebGL2. Then the processor does the work |
| `Kernel::new(device, module, entry, group, slots)` | One entry point. `slots` lists its bindings in order: `Uniform`, `Read` or `Write` |
| `kernel.bind(device, buffers)`, `kernel.run(pass, bound, items)` | Whole groups run, so the shader must ignore calls past the end |
| `storage`, `uniform` | Buffers with contents |
| `Gpu::open()` | A device without a window, on desktop, for tests and speed measurements |
| `gpu.read(buffer)` | Copies back and waits. For tests, not for every frame |

The gas shader, `gas.wgsl`, is described in [gas.md](gas.md).

## Rules

- **The processor's version is the reference.** It uses 64-bit numbers and gives the same bits everywhere. The shader is tested against it.
- **Shaders use 32-bit numbers** and may differ in the last digits between machines, so nothing that must replay exactly may depend on them.
- **Drawing reads the buffers directly.** In the app, the paint callback's `prepare` has the device, queue and encoder: run the kernels there.
- A pass may hold many runs. Each sees what the one before wrote.
- Tests start with `Gpu::for_test()`. Without a graphics card they say `SKIPPED`; with `FISHSTICKS_GPU=1`, as on the build server, that is a failure. Tests in one file share one device, because starting several side by side can crash the Vulkan loader.
- `gpu.is_software()` means the shader ran on the processor. The results count; the speed does not.
