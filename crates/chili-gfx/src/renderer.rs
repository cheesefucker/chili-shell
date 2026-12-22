use std::{collections::HashMap, mem::size_of, sync::Arc};

use anyhow::{Context, Result};
use ash::vk;

use crate::{
    gpu::Gpu,
    memory::Mapped,
    scene::{EffectId, Quad, TextureId},
    shaders,
};

pub const FORMAT: vk::Format = vk::Format::B8G8R8A8_UNORM;

pub struct Texture {
    pub image: vk::Image,
    pub memory: vk::DeviceMemory,
    pub view: vk::ImageView,
    pub width: u32,
    pub height: u32,
    pub format: vk::Format,
    pub layout: vk::ImageLayout,
    pub renderable: bool,
}

pub(crate) enum Trash {
    Buffer(Mapped),
    Texture(Texture),
}

pub(crate) struct Upload {
    pub texture: TextureId,
    pub region: [u32; 4],
    pub staging: Mapped,
}

pub(crate) struct Effect {
    pub pipeline: vk::Pipeline,
    /// Drawn as a grid of columns and rows with its own vertex shader.
    pub mesh: Option<(u32, u32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Input {
    Quads,
    Nothing,
    Mesh,
}

/// Columns and rows of the grid that a wire is bent over.
pub const WIRE_CELLS: (u32, u32) = (40, 1);

/// Pipelines, textures and the clock of submissions, shared by the surfaces.
pub struct Renderer {
    /// Counts the frames that did not come out: what they drew into textures is not there.
    pub lost: u64,
    /// Counts the writes into textures: the same names may show something else after one.
    pub written: u64,
    pub gpu: Arc<Gpu>,
    pub(crate) sampler: vk::Sampler,
    pub(crate) nearest: vk::Sampler,
    pub(crate) set_layout: vk::DescriptorSetLayout,
    quad_set_layout: vk::DescriptorSetLayout,
    pub(crate) quad_layout: vk::PipelineLayout,
    pub(crate) quad_pipeline: vk::Pipeline,
    pub(crate) effect_layout: vk::PipelineLayout,
    pub(crate) effects: Vec<Effect>,
    effect_names: HashMap<&'static str, EffectId>,
    effect_vert: vk::ShaderModule,
    pub(crate) textures: Vec<Option<Texture>>,
    free: Vec<u32>,
    pub(crate) uploads: Vec<Upload>,
    pub(crate) garbage: Vec<(u64, Trash)>,
    pub(crate) timeline: vk::Semaphore,
    pub(crate) submitted: u64,
    pub(crate) white: TextureId,
    /// Textures sampled pixel by pixel, without smoothing.
    pub(crate) sharp: Vec<bool>,
}

impl Renderer {
    pub fn new(gpu: Arc<Gpu>) -> Result<Self> {
        let device = &gpu.device;
        let sampler = sampler_of(device, vk::Filter::LINEAR)?;
        let nearest = sampler_of(device, vk::Filter::NEAREST)?;
        let mut bindings = vec![
            vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT),
        ];
        for binding in 1..=4 {
            bindings.push(
                vk::DescriptorSetLayoutBinding::default()
                    .binding(binding)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .descriptor_count(1)
                    .stage_flags(vk::ShaderStageFlags::FRAGMENT),
            );
        }
        let info = vk::DescriptorSetLayoutCreateInfo::default()
            .flags(vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR)
            .bindings(&bindings);
        let set_layout = unsafe { device.create_descriptor_set_layout(&info, None) }?;

        let quad_binding = [vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT)];
        let info = vk::DescriptorSetLayoutCreateInfo::default()
            .flags(vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR)
            .bindings(&quad_binding);
        let quad_set_layout = unsafe { device.create_descriptor_set_layout(&info, None) }?;
        let quad_layout = layout(device, quad_set_layout, 16)?;
        let effect_layout = layout(device, set_layout, 8)?;

        let quad_vert = gpu.shader(shaders::QUAD_VERT)?;
        let quad_frag = gpu.shader(shaders::QUAD_FRAG)?;
        let quad_pipeline = pipeline(device, quad_layout, quad_vert, quad_frag, Input::Quads)?;
        unsafe {
            device.destroy_shader_module(quad_vert, None);
            device.destroy_shader_module(quad_frag, None);
        }
        let effect_vert = gpu.shader(shaders::EFFECT_VERT)?;

        let mut timeline_type = vk::SemaphoreTypeCreateInfo::default()
            .semaphore_type(vk::SemaphoreType::TIMELINE)
            .initial_value(0);
        let info = vk::SemaphoreCreateInfo::default().push_next(&mut timeline_type);
        let timeline = unsafe { device.create_semaphore(&info, None) }?;

        let mut renderer = Self {
            lost: 0,
            written: 0,
            gpu: gpu.clone(),
            sampler,
            nearest,
            set_layout,
            quad_set_layout,
            quad_layout,
            quad_pipeline,
            effect_layout,
            effects: Vec::new(),
            effect_names: HashMap::new(),
            effect_vert,
            textures: Vec::new(),
            free: Vec::new(),
            uploads: Vec::new(),
            garbage: Vec::new(),
            timeline,
            submitted: 0,
            white: TextureId(0),
            sharp: Vec::new(),
        };
        renderer.white = renderer.texture(1, 1, vk::Format::R8G8B8A8_UNORM, false)?;
        renderer.write(renderer.white, [0, 0, 1, 1], &[255; 4])?;
        Ok(renderer)
    }

    /// The pipeline of a fragment shader compiled into `shaders`, made the first time it is asked.
    pub fn effect(&mut self, name: &'static str, code: &[u8]) -> Result<EffectId> {
        if let Some(id) = self.effect_names.get(name) {
            return Ok(*id);
        }
        let frag = self.gpu.shader(code)?;
        let pipeline = pipeline(
            &self.gpu.device,
            self.effect_layout,
            self.effect_vert,
            frag,
            Input::Nothing,
        );
        unsafe { self.gpu.device.destroy_shader_module(frag, None) };
        let id = EffectId(self.effects.len() as u32);
        self.effects.push(Effect {
            pipeline: pipeline.with_context(|| format!("effect {name}"))?,
            mesh: None,
        });
        self.effect_names.insert(name, id);
        Ok(id)
    }

    /// Builds every effect at once: one that is built when it is first seen makes the frame late.
    pub fn warm_up(&mut self) -> Result<()> {
        for (name, code) in shaders::PLAIN {
            self.effect(name, code)?;
        }
        self.mesh_effect("tube", shaders::TUBE_VERT, shaders::TUBE_FRAG)?;
        self.grid_effect("wire", shaders::WIRE_VERT, shaders::WIRE_FRAG, WIRE_CELLS)?;
        Ok(())
    }

    /// An effect with its own vertex shader, drawn over a grid as Qt's `GridMesh`.
    pub fn mesh_effect(&mut self, name: &'static str, vert: &[u8], frag: &[u8]) -> Result<EffectId> {
        self.grid_effect(name, vert, frag, (1, 24))
    }

    /// The same over a grid of this many columns and rows.
    pub fn grid_effect(&mut self, name: &'static str, vert: &[u8], frag: &[u8], cells: (u32, u32)) -> Result<EffectId> {
        if let Some(id) = self.effect_names.get(name) {
            return Ok(*id);
        }
        let vert = self.gpu.shader(vert)?;
        let frag = self.gpu.shader(frag)?;
        let pipeline = pipeline(&self.gpu.device, self.effect_layout, vert, frag, Input::Mesh);
        unsafe {
            self.gpu.device.destroy_shader_module(vert, None);
            self.gpu.device.destroy_shader_module(frag, None);
        }
        let id = EffectId(self.effects.len() as u32);
        self.effects.push(Effect {
            pipeline: pipeline.with_context(|| format!("effect {name}"))?,
            mesh: Some(cells),
        });
        self.effect_names.insert(name, id);
        Ok(id)
    }

    pub fn texture(
        &mut self,
        width: u32,
        height: u32,
        format: vk::Format,
        renderable: bool,
    ) -> Result<TextureId> {
        let gpu = &self.gpu;
        let device = &gpu.device;
        let mut usage = vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST;
        if renderable {
            usage |= vk::ImageUsageFlags::COLOR_ATTACHMENT;
        }
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D {
                width: width.max(1),
                height: height.max(1),
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(usage)
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let texture = unsafe {
            let image = device.create_image(&info, None)?;
            let requirements = device.get_image_memory_requirements(image);
            let memory = gpu.allocate(requirements, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            device.bind_image_memory(image, memory, 0)?;
            let view = device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(color_range()),
                None,
            )?;
            Texture {
                image,
                memory,
                view,
                width: width.max(1),
                height: height.max(1),
                format,
                layout: vk::ImageLayout::UNDEFINED,
                renderable,
            }
        };
        let index = match self.free.pop() {
            Some(index) => {
                self.textures[index as usize] = Some(texture);
                self.sharp[index as usize] = false;
                index
            }
            None => {
                self.textures.push(Some(texture));
                self.sharp.push(false);
                self.textures.len() as u32 - 1
            }
        };
        Ok(TextureId(index))
    }

    pub fn set_sharp(&mut self, id: TextureId, sharp: bool) {
        self.sharp[id.0 as usize] = sharp;
    }

    pub fn size(&self, id: TextureId) -> (u32, u32) {
        let texture = self.textures[id.0 as usize].as_ref().expect("live texture");
        (texture.width, texture.height)
    }

    /// Fills a region with tightly packed pixels before the next frame draws.
    pub fn write(&mut self, id: TextureId, region: [u32; 4], pixels: &[u8]) -> Result<()> {
        self.written += 1;
        let staging = Mapped::new(
            &self.gpu,
            pixels.len() as u64,
            vk::BufferUsageFlags::TRANSFER_SRC,
        )?;
        staging.write(0, pixels);
        self.uploads.push(Upload {
            texture: id,
            region,
            staging,
        });
        Ok(())
    }

    pub fn remove(&mut self, id: TextureId) {
        if let Some(texture) = self.textures[id.0 as usize].take() {
            self.uploads.retain(|u| u.texture != id);
            self.garbage.push((self.submitted, Trash::Texture(texture)));
            self.free.push(id.0);
        }
    }

    pub(crate) fn completed(&self) -> u64 {
        unsafe { self.gpu.device.get_semaphore_counter_value(self.timeline) }.unwrap_or(0)
    }

    pub(crate) fn wait(&self, value: u64) {
        if value == 0 {
            return;
        }
        let semaphores = [self.timeline];
        let values = [value];
        let info = vk::SemaphoreWaitInfo::default()
            .semaphores(&semaphores)
            .values(&values);
        unsafe {
            let _ = self.gpu.device.wait_semaphores(&info, u64::MAX);
        }
    }

    /// Frees what no frame on the way uses any more.
    pub(crate) fn collect(&mut self) {
        let done = self.completed();
        let gpu = self.gpu.clone();
        let mut kept = Vec::new();
        for (when, trash) in self.garbage.drain(..) {
            if when > done {
                kept.push((when, trash));
            } else {
                destroy(&gpu, trash);
            }
        }
        self.garbage = kept;
    }

    pub(crate) fn throw(&mut self, trash: Trash) {
        self.garbage.push((self.submitted + 1, trash));
    }

    /// Copies the pending pixels; called at the start of a command buffer.
    pub(crate) fn record_uploads(&mut self, cmd: vk::CommandBuffer) {
        let uploads = std::mem::take(&mut self.uploads);
        let device = self.gpu.device.clone();
        for upload in uploads {
            let Some(texture) = self.textures[upload.texture.0 as usize].as_mut() else {
                continue;
            };
            transition(&device, cmd, texture, vk::ImageLayout::TRANSFER_DST_OPTIMAL);
            let [x, y, w, h] = upload.region;
            let copy = vk::BufferImageCopy::default()
                .image_subresource(
                    vk::ImageSubresourceLayers::default()
                        .aspect_mask(vk::ImageAspectFlags::COLOR)
                        .layer_count(1),
                )
                .image_offset(vk::Offset3D {
                    x: x as i32,
                    y: y as i32,
                    z: 0,
                })
                .image_extent(vk::Extent3D {
                    width: w,
                    height: h,
                    depth: 1,
                });
            unsafe {
                device.cmd_copy_buffer_to_image(
                    cmd,
                    upload.staging.buffer,
                    texture.image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &[copy],
                );
            }
            transition(&device, cmd, texture, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
            self.garbage
                .push((self.submitted + 1, Trash::Buffer(upload.staging)));
        }
    }

    pub(crate) fn image_info(&self, id: Option<TextureId>) -> vk::DescriptorImageInfo {
        let id = id.unwrap_or(self.white);
        let texture = self.textures[id.0 as usize]
            .as_ref()
            .or(self.textures[self.white.0 as usize].as_ref())
            .expect("the white texture");
        let sampler = if self.sharp.get(id.0 as usize).copied().unwrap_or(false) {
            self.nearest
        } else {
            self.sampler
        };
        vk::DescriptorImageInfo::default()
            .sampler(sampler)
            .image_view(texture.view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.gpu.wait_idle();
        let gpu = self.gpu.clone();
        for (_, trash) in self.garbage.drain(..) {
            destroy(&gpu, trash);
        }
        for upload in self.uploads.drain(..) {
            upload.staging.destroy(&gpu);
        }
        for texture in self.textures.drain(..).flatten() {
            destroy(&gpu, Trash::Texture(texture));
        }
        let device = &gpu.device;
        unsafe {
            for effect in &self.effects {
                device.destroy_pipeline(effect.pipeline, None);
            }
            device.destroy_pipeline(self.quad_pipeline, None);
            device.destroy_shader_module(self.effect_vert, None);
            device.destroy_pipeline_layout(self.quad_layout, None);
            device.destroy_pipeline_layout(self.effect_layout, None);
            device.destroy_descriptor_set_layout(self.set_layout, None);
            device.destroy_descriptor_set_layout(self.quad_set_layout, None);
            device.destroy_sampler(self.sampler, None);
            device.destroy_sampler(self.nearest, None);
            device.destroy_semaphore(self.timeline, None);
        }
    }
}

fn destroy(gpu: &Gpu, trash: Trash) {
    match trash {
        Trash::Buffer(mapped) => mapped.destroy(gpu),
        Trash::Texture(texture) => unsafe {
            gpu.device.destroy_image_view(texture.view, None);
            gpu.device.destroy_image(texture.image, None);
            gpu.device.free_memory(texture.memory, None);
        },
    }
}

pub(crate) fn color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .level_count(1)
        .layer_count(1)
}

/// Moves a texture to another layout, waiting for everything that touched it before.
pub(crate) fn transition(
    device: &ash::Device,
    cmd: vk::CommandBuffer,
    texture: &mut Texture,
    layout: vk::ImageLayout,
) {
    if texture.layout == layout {
        return;
    }
    barrier(device, cmd, texture.image, texture.layout, layout);
    texture.layout = layout;
}

pub(crate) fn barrier(
    device: &ash::Device,
    cmd: vk::CommandBuffer,
    image: vk::Image,
    from: vk::ImageLayout,
    to: vk::ImageLayout,
) {
    let all = vk::PipelineStageFlags2::ALL_COMMANDS;
    let access = vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE;
    let barriers = [vk::ImageMemoryBarrier2::default()
        .src_stage_mask(all)
        .src_access_mask(access)
        .dst_stage_mask(all)
        .dst_access_mask(access)
        .old_layout(from)
        .new_layout(to)
        .image(image)
        .subresource_range(color_range())];
    let info = vk::DependencyInfo::default().image_memory_barriers(&barriers);
    unsafe { device.cmd_pipeline_barrier2(cmd, &info) };
}

fn sampler_of(device: &ash::Device, filter: vk::Filter) -> Result<vk::Sampler> {
    let info = vk::SamplerCreateInfo::default()
        .mag_filter(filter)
        .min_filter(filter)
        .address_mode_u(vk::SamplerAddressMode::CLAMP_TO_EDGE)
        .address_mode_v(vk::SamplerAddressMode::CLAMP_TO_EDGE)
        .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE);
    Ok(unsafe { device.create_sampler(&info, None) }?)
}

fn layout(
    device: &ash::Device,
    set: vk::DescriptorSetLayout,
    push: u32,
) -> Result<vk::PipelineLayout> {
    let sets = [set];
    let ranges = [vk::PushConstantRange::default()
        .stage_flags(vk::ShaderStageFlags::VERTEX)
        .size(push)];
    let info = vk::PipelineLayoutCreateInfo::default()
        .set_layouts(&sets)
        .push_constant_ranges(&ranges);
    Ok(unsafe { device.create_pipeline_layout(&info, None) }?)
}

fn pipeline(
    device: &ash::Device,
    layout: vk::PipelineLayout,
    vert: vk::ShaderModule,
    frag: vk::ShaderModule,
    input: Input,
) -> Result<vk::Pipeline> {
    let stages = [
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::VERTEX)
            .module(vert)
            .name(c"main"),
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::FRAGMENT)
            .module(frag)
            .name(c"main"),
    ];
    let bindings = [vk::VertexInputBindingDescription::default()
        .binding(0)
        .stride(size_of::<Quad>() as u32)
        .input_rate(vk::VertexInputRate::INSTANCE)];
    let attributes: Vec<_> = (0..6)
        .map(|i| {
            vk::VertexInputAttributeDescription::default()
                .location(i)
                .binding(0)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .offset(i * 16)
        })
        .collect();
    let mesh_bindings = [vk::VertexInputBindingDescription::default()
        .binding(0)
        .stride(24)
        .input_rate(vk::VertexInputRate::VERTEX)];
    let mesh_attributes = [
        vk::VertexInputAttributeDescription::default()
            .location(0)
            .binding(0)
            .format(vk::Format::R32G32B32A32_SFLOAT)
            .offset(0),
        vk::VertexInputAttributeDescription::default()
            .location(1)
            .binding(0)
            .format(vk::Format::R32G32_SFLOAT)
            .offset(16),
    ];
    let vertex = match input {
        Input::Quads => vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&bindings)
            .vertex_attribute_descriptions(&attributes),
        Input::Mesh => vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&mesh_bindings)
            .vertex_attribute_descriptions(&mesh_attributes),
        Input::Nothing => vk::PipelineVertexInputStateCreateInfo::default(),
    };
    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default().topology(
        if input == Input::Mesh {
            vk::PrimitiveTopology::TRIANGLE_LIST
        } else {
            vk::PrimitiveTopology::TRIANGLE_STRIP
        },
    );
    let viewport = vk::PipelineViewportStateCreateInfo::default()
        .viewport_count(1)
        .scissor_count(1);
    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::NONE)
        .line_width(1.0);
    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let blend = [vk::PipelineColorBlendAttachmentState::default()
        .blend_enable(true)
        .src_color_blend_factor(vk::BlendFactor::ONE)
        .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .color_blend_op(vk::BlendOp::ADD)
        .src_alpha_blend_factor(vk::BlendFactor::ONE)
        .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
        .alpha_blend_op(vk::BlendOp::ADD)
        .color_write_mask(vk::ColorComponentFlags::RGBA)];
    let blend = vk::PipelineColorBlendStateCreateInfo::default().attachments(&blend);
    let dynamic = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic);
    let formats = [FORMAT];
    let mut rendering = vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
    let info = vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&vertex)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .color_blend_state(&blend)
        .dynamic_state(&dynamic)
        .layout(layout)
        .push_next(&mut rendering);
    let pipelines = unsafe {
        device.create_graphics_pipelines(vk::PipelineCache::null(), &[info], None)
    }
    .map_err(|(_, error)| error)?;
    Ok(pipelines[0])
}
