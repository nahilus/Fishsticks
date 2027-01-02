//! Running simulations on the graphics card: one place that sets up compute
//! shaders, for every topic. See docs/engine/compute.md.

mod gas;
mod kernel;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod sound;

pub use gas::Crowd;
pub use kernel::{Kernel, Slot, storage, uniform};
#[cfg(not(target_arch = "wasm32"))]
pub use native::Gpu;
pub use sound::{MOST_STEPS, Sound};

/// Whether this device runs compute shaders. WebGL2 does not, and then the
/// processor has to do the work.
pub fn supported(device: &wgpu::Device) -> bool {
    let limits = device.limits();
    limits.max_compute_workgroups_per_dimension > 0 && limits.max_storage_buffers_per_shader_stage > 0
}
