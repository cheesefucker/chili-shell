pub mod gpu;
pub mod memory;
pub mod renderer;
pub mod scene;
pub mod target;

pub mod shaders {
    include!(concat!(env!("OUT_DIR"), "/shaders.rs"));
}

pub use ash::vk;
pub use gpu::Gpu;
pub use renderer::Renderer;
pub use scene::*;
pub use target::Target;
