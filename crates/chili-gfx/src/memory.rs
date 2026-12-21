use anyhow::Result;
use ash::vk;

use crate::gpu::Gpu;

/// A buffer that the processor writes and the GPU reads.
pub struct Mapped {
    pub buffer: vk::Buffer,
    pub memory: vk::DeviceMemory,
    pub size: u64,
    pub pointer: *mut u8,
}

impl Mapped {
    pub fn new(gpu: &Gpu, size: u64, usage: vk::BufferUsageFlags) -> Result<Self> {
        let size = size.max(256);
        let info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        let device = &gpu.device;
        unsafe {
            let buffer = device.create_buffer(&info, None)?;
            let requirements = device.get_buffer_memory_requirements(buffer);
            let memory = gpu.allocate(
                requirements,
                vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
            )?;
            device.bind_buffer_memory(buffer, memory, 0)?;
            let pointer = device.map_memory(memory, 0, size, vk::MemoryMapFlags::empty())? as *mut u8;
            Ok(Self {
                buffer,
                memory,
                size,
                pointer,
            })
        }
    }

    pub fn write(&self, offset: u64, bytes: &[u8]) {
        assert!(offset + bytes.len() as u64 <= self.size);
        unsafe {
            std::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                self.pointer.add(offset as usize),
                bytes.len(),
            );
        }
    }

    pub fn destroy(&self, gpu: &Gpu) {
        unsafe {
            gpu.device.destroy_buffer(self.buffer, None);
            gpu.device.free_memory(self.memory, None);
        }
    }
}

/// A buffer that grows when a frame needs more, and is filled from the start every frame.
pub struct Ring {
    pub mapped: Option<Mapped>,
    pub used: u64,
    usage: vk::BufferUsageFlags,
}

impl Ring {
    pub fn new(usage: vk::BufferUsageFlags) -> Self {
        Self {
            mapped: None,
            used: 0,
            usage,
        }
    }

    /// Makes room for `size` bytes; the old buffer goes to `garbage` because a frame may use it.
    pub fn reserve(&mut self, gpu: &Gpu, size: u64, garbage: &mut Vec<Mapped>) -> Result<()> {
        if self.mapped.as_ref().is_some_and(|m| m.size >= size) {
            return Ok(());
        }
        let grown = size.next_power_of_two().max(64 * 1024);
        if let Some(old) = self.mapped.replace(Mapped::new(gpu, grown, self.usage)?) {
            garbage.push(old);
        }
        Ok(())
    }

    pub fn push(&mut self, bytes: &[u8], align: u64) -> u64 {
        let offset = self.used.div_ceil(align) * align;
        self.mapped
            .as_ref()
            .expect("reserved before")
            .write(offset, bytes);
        self.used = offset + bytes.len() as u64;
        offset
    }

    pub fn buffer(&self) -> vk::Buffer {
        self.mapped.as_ref().map_or(vk::Buffer::null(), |m| m.buffer)
    }

    pub fn destroy(&mut self, gpu: &Gpu) {
        if let Some(mapped) = self.mapped.take() {
            mapped.destroy(gpu);
        }
    }
}
