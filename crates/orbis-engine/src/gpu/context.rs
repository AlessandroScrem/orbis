use super::*;

use wgpu::*;

pub struct GpuContextRef<'a> {
    pub device: &'a Device,
    pub queue: &'a Queue,
}

pub struct GpuContext {
    instance: Instance,
    adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
}

impl Default for GpuContext {
    fn default() -> Self {
        let timer = std::time::Instant::now();
        info!("Initializing Gpu...");

        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());

        let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN));

        info!("Vulkan adapters found: {}", adapters.len());

        for (index, adapter) in adapters.iter().enumerate() {
            let info = adapter.get_info();

            info!(
                "Vulkan adapter {}: name={}, vendor={:#06x}, device={:#06x}, type={:?}, backend={:?}",
                index, info.name, info.vendor, info.device, info.device_type, info.backend,
            );
        }

        let adapter =
            pollster::block_on(instance.request_adapter(&RequestAdapterOptions::default()))
                .expect("unable to create adapter");

        let adapter_info = adapter.get_info();
        info!(
            "Selected GPU adapter: {} | vendor: {:#06x} | device: {:#06x} | type: {:?} | backend: {:?}",
            adapter_info.name,
            adapter_info.vendor,
            adapter_info.device,
            adapter_info.device_type,
            adapter_info.backend,
        );

        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))
                .expect("unable to create device");

        debug!("Device initialized in {} ms", timer.elapsed().as_millis());

        Self {
            instance,
            adapter,
            device,
            queue,
        }
    }
}

impl GpuContext {
    pub fn as_ref(&self) -> GpuContextRef<'_> {
        GpuContextRef {
            device: &self.device,
            queue: &self.queue,
        }
    }
    pub fn adapter(&self) -> &Adapter {
        &self.adapter
    }
    pub fn instance(&self) -> &Instance {
        &self.instance
    }
    pub fn get_adapter_string(&self) -> String {
        self.adapter.get_info().name
    }

    pub fn create_encoder(&self) -> CommandEncoder {
        self.device.create_command_encoder(&Default::default())
    }
}
