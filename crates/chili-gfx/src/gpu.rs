use std::ffi::{CStr, c_void};

use anyhow::{Context, Result, bail};
use ash::{khr, vk};

/// The device everything is drawn with, shared by every surface.
pub struct Gpu {
    pub entry: ash::Entry,
    pub instance: ash::Instance,
    pub surface_fn: khr::surface::Instance,
    pub wayland_fn: khr::wayland_surface::Instance,
    pub physical: vk::PhysicalDevice,
    pub device: ash::Device,
    pub swapchain_fn: khr::swapchain::Device,
    pub push_fn: khr::push_descriptor::Device,
    pub queue: vk::Queue,
    pub family: u32,
    pub memory: vk::PhysicalDeviceMemoryProperties,
    pub limits: vk::PhysicalDeviceLimits,
    pub incremental_present: bool,
    pub name: String,
}

impl Gpu {
    /// `display` is the `wl_display` of the connection; `main_device` is the `dev_t` the
    /// compositor draws with, if it told it.
    pub fn new(display: *mut c_void, main_device: Option<u64>) -> Result<Self> {
        let entry = unsafe { ash::Entry::load() }.context("no Vulkan loader")?;
        let app = vk::ApplicationInfo::default()
            .application_name(c"chili-shell")
            .api_version(vk::API_VERSION_1_3);
        let extensions = [
            khr::surface::NAME.as_ptr(),
            khr::wayland_surface::NAME.as_ptr(),
        ];
        let mut layers = Vec::new();
        if std::env::var_os("CHILI_VALIDATE").is_some() {
            layers.push(c"VK_LAYER_KHRONOS_validation".as_ptr());
        }
        let info = vk::InstanceCreateInfo::default()
            .application_info(&app)
            .enabled_extension_names(&extensions)
            .enabled_layer_names(&layers);
        let instance = unsafe { entry.create_instance(&info, None) }.context("no Vulkan instance")?;
        let surface_fn = khr::surface::Instance::new(&entry, &instance);
        let wayland_fn = khr::wayland_surface::Instance::new(&entry, &instance);

        let (physical, family) = choose(&instance, &wayland_fn, display, main_device)?;
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        let name = unsafe { CStr::from_ptr(properties.device_name.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        let available = unsafe { instance.enumerate_device_extension_properties(physical) }?;
        let has = |wanted: &CStr| {
            available
                .iter()
                .any(|e| {
                let name = unsafe { CStr::from_ptr(e.extension_name.as_ptr()) };
                name == wanted
            })
        };
        let mut extensions = vec![khr::swapchain::NAME.as_ptr(), khr::push_descriptor::NAME.as_ptr()];
        let incremental_present = has(khr::incremental_present::NAME);
        if incremental_present {
            extensions.push(khr::incremental_present::NAME.as_ptr());
        }
        let priorities = [1.0];
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&priorities)];
        let mut features13 = vk::PhysicalDeviceVulkan13Features::default()
            .dynamic_rendering(true)
            .synchronization2(true);
        let info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queues)
            .enabled_extension_names(&extensions)
            .push_next(&mut features13);
        let device = unsafe { instance.create_device(physical, &info, None) }
            .context("cannot open the Vulkan device")?;
        let queue = unsafe { device.get_device_queue(family, 0) };
        let memory = unsafe { instance.get_physical_device_memory_properties(physical) };
        log::info!("drawing with {name}");
        Ok(Self {
            swapchain_fn: khr::swapchain::Device::new(&instance, &device),
            push_fn: khr::push_descriptor::Device::new(&instance, &device),
            entry,
            instance,
            surface_fn,
            wayland_fn,
            physical,
            device,
            queue,
            family,
            memory,
            limits: properties.limits,
            incremental_present,
            name,
        })
    }

    pub fn memory_type(&self, bits: u32, flags: vk::MemoryPropertyFlags) -> Result<u32> {
        (0..self.memory.memory_type_count)
            .find(|&i| {
                bits & (1 << i) != 0
                    && self.memory.memory_types[i as usize]
                        .property_flags
                        .contains(flags)
            })
            .context("no suitable GPU memory")
    }

    pub fn allocate(
        &self,
        requirements: vk::MemoryRequirements,
        flags: vk::MemoryPropertyFlags,
    ) -> Result<vk::DeviceMemory> {
        let info = vk::MemoryAllocateInfo::default()
            .allocation_size(requirements.size)
            .memory_type_index(self.memory_type(requirements.memory_type_bits, flags)?);
        Ok(unsafe { self.device.allocate_memory(&info, None) }?)
    }

    pub fn shader(&self, code: &[u8]) -> Result<vk::ShaderModule> {
        let words = ash::util::read_spv(&mut std::io::Cursor::new(code))?;
        let info = vk::ShaderModuleCreateInfo::default().code(&words);
        Ok(unsafe { self.device.create_shader_module(&info, None) }?)
    }

    pub fn wait_idle(&self) {
        unsafe {
            let _ = self.device.device_wait_idle();
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

/// The device of the compositor, so that frames do not travel between cards; else a discrete
/// one, else whatever presents.
fn choose(
    instance: &ash::Instance,
    wayland_fn: &khr::wayland_surface::Instance,
    display: *mut c_void,
    main_device: Option<u64>,
) -> Result<(vk::PhysicalDevice, u32)> {
    let devices = unsafe { instance.enumerate_physical_devices() }?;
    let mut best: Option<(i32, vk::PhysicalDevice, u32)> = None;
    for physical in devices {
        let properties = unsafe { instance.get_physical_device_properties(physical) };
        if properties.api_version < vk::API_VERSION_1_3 {
            continue;
        }
        let families =
            unsafe { instance.get_physical_device_queue_family_properties(physical) };
        let Some(family) = families.iter().enumerate().find_map(|(i, f)| {
            let presents = unsafe {
                wayland_fn.get_physical_device_wayland_presentation_support(
                    physical,
                    i as u32,
                    &mut *(display as *mut vk::wl_display),
                )
            };
            (f.queue_flags.contains(vk::QueueFlags::GRAPHICS) && presents).then_some(i as u32)
        }) else {
            continue;
        };
        let mut score = match properties.device_type {
            vk::PhysicalDeviceType::DISCRETE_GPU => 2,
            vk::PhysicalDeviceType::INTEGRATED_GPU => 1,
            _ => 0,
        };
        if let Some(dev) = main_device
            && same_drm(instance, physical, dev)
        {
            score += 10;
        }
        if best.is_none_or(|(s, _, _)| score > s) {
            best = Some((score, physical, family));
        }
    }
    match best {
        Some((_, physical, family)) => Ok((physical, family)),
        None => bail!("no Vulkan 1.3 device presents to Wayland"),
    }
}

fn same_drm(instance: &ash::Instance, physical: vk::PhysicalDevice, dev: u64) -> bool {
    let available = unsafe { instance.enumerate_device_extension_properties(physical) }
        .unwrap_or_default();
    let has = available.iter().any(|e| {
        let name = unsafe { CStr::from_ptr(e.extension_name.as_ptr()) };
        name == ash::ext::physical_device_drm::NAME
    });
    if !has {
        return false;
    }
    let mut drm = vk::PhysicalDeviceDrmPropertiesEXT::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut drm);
    unsafe { instance.get_physical_device_properties2(physical, &mut properties) };
    let major = ((dev >> 32) & 0xffff_f000) | ((dev >> 8) & 0xfff);
    let minor = ((dev >> 12) & 0xffff_ff00) | (dev & 0xff);
    let matches = |has: u32, ma: i64, mi: i64| has != 0 && ma as u64 == major && mi as u64 == minor;
    matches(drm.has_primary, drm.primary_major, drm.primary_minor)
        || matches(drm.has_render, drm.render_major, drm.render_minor)
}
