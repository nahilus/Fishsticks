//! A graphics card without a window, for tests and measurements.

use bytemuck::Pod;
use std::sync::OnceLock;

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
}

impl Gpu {
    /// The fastest device that runs compute shaders, or why there is none.
    pub fn open() -> Result<Self, String> {
        pollster::block_on(async {
            let instance = wgpu::Instance::default();
            let options = wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                ..Default::default()
            };
            let adapter = instance.request_adapter(&options).await.map_err(|e| e.to_string())?;
            // A large grid needs larger buffers than are promised everywhere.
            let asked = wgpu::DeviceDescriptor { required_limits: adapter.limits(), ..Default::default() };
            let (device, queue) = adapter.request_device(&asked).await.map_err(|e| e.to_string())?;
            if !crate::supported(&device) {
                return Err(format!("{} runs no compute shaders", adapter.get_info().name));
            }
            Ok(Self { device, queue, info: adapter.get_info() })
        })
    }

    /// For tests: `None` where there is no graphics card, said out loud. With
    /// `FISHSTICKS_GPU` set, as on the build server, there has to be one.
    ///
    /// Tests that run side by side share it. The Vulkan loader (seen with
    /// 1.4.341) can crash when one thread names an object, as wgpu does for
    /// each label, while another starts or drops a device.
    pub fn for_test() -> Option<&'static Self> {
        static SHARED: OnceLock<Result<Gpu, String>> = OnceLock::new();
        match SHARED.get_or_init(Self::open) {
            Ok(gpu) => Some(gpu),
            Err(why) if std::env::var_os("FISHSTICKS_GPU").is_some() => panic!("no graphics card: {why}"),
            Err(why) => {
                eprintln!("SKIPPED, no graphics card: {why}");
                None
            }
        }
    }

    /// Whether the "graphics card" is really a program on the processor. Its
    /// answers count, but its speed says nothing.
    pub fn is_software(&self) -> bool {
        self.info.device_type == wgpu::DeviceType::Cpu
    }

    /// Record passes and hand them over.
    pub fn submit(&self, record: impl FnOnce(&mut wgpu::ComputePass<'_>)) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        record(&mut encoder.begin_compute_pass(&Default::default()));
        self.queue.submit([encoder.finish()]);
    }

    /// Wait until everything handed over is done.
    pub fn wait(&self) {
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the graphics card answers");
    }

    /// Copy a buffer back. This waits, so it is for tests, not for every frame.
    pub fn read<T: Pod>(&self, buffer: &wgpu::Buffer) -> Vec<T> {
        let copy = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: buffer.size(),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(buffer, 0, &copy, 0, buffer.size());
        self.queue.submit([encoder.finish()]);
        copy.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("the buffer can be read"));
        self.wait();
        let bytes = copy.slice(..).get_mapped_range().expect("the buffer is mapped");
        bytemuck::pod_collect_to_vec(&bytes)
    }
}
