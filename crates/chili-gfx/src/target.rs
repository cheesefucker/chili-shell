use std::ffi::c_void;

use anyhow::{Context, Result};
use ash::vk;
use bytemuck::{bytes_of, cast_slice};

use crate::{
    memory::{Mapped, Ring},
    renderer::{FORMAT, Renderer, Trash, barrier, transition},
    scene::{Command, Damage, Output, Pass},
};

const SLOTS: usize = 2;

struct Slot {
    cmd: vk::CommandBuffer,
    acquired: vk::Semaphore,
    /// The value of the timeline when the last frame of this slot is done.
    done: u64,
    quads: Ring,
    uniforms: Ring,
}

/// A Wayland surface that Vulkan draws on.
pub struct Target {
    surface: vk::SurfaceKHR,
    swapchain: vk::SwapchainKHR,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    presented: Vec<vk::Semaphore>,
    /// What every image misses since it was drawn last; `None` for everything.
    owed: Vec<Option<Vec<[f32; 4]>>>,
    pool: vk::CommandPool,
    slots: Vec<Slot>,
    slot: usize,
    pub extent: vk::Extent2D,
    present_mode: vk::PresentModeKHR,
    stale: bool,
}

impl Target {
    /// `display` and `surface` are the `wl_display` and `wl_surface` pointers.
    pub fn new(renderer: &Renderer, display: *mut c_void, surface: *mut c_void) -> Result<Self> {
        let gpu = &renderer.gpu;
        let info = vk::WaylandSurfaceCreateInfoKHR::default()
            .display(display)
            .surface(surface);
        let surface = unsafe { gpu.wayland_fn.create_wayland_surface(&info, None) }?;
        let modes = unsafe {
            gpu.surface_fn
                .get_physical_device_surface_present_modes(gpu.physical, surface)
        }?;
        // Mailbox does not block on a hidden surface: the frames are paced by `wl_surface.frame`.
        let present_mode = [vk::PresentModeKHR::MAILBOX, vk::PresentModeKHR::IMMEDIATE]
            .into_iter()
            .find(|m| modes.contains(m))
            .unwrap_or(vk::PresentModeKHR::FIFO);
        let pool = unsafe {
            gpu.device.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(gpu.family)
                    .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER),
                None,
            )
        }?;
        let cmds = unsafe {
            gpu.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .command_buffer_count(SLOTS as u32),
            )
        }?;
        let mut slots = Vec::new();
        for cmd in cmds {
            slots.push(Slot {
                cmd,
                acquired: unsafe {
                    gpu.device
                        .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
                }?,
                done: 0,
                quads: Ring::new(vk::BufferUsageFlags::VERTEX_BUFFER),
                uniforms: Ring::new(vk::BufferUsageFlags::UNIFORM_BUFFER),
            });
        }
        Ok(Self {
            surface,
            swapchain: vk::SwapchainKHR::null(),
            images: Vec::new(),
            views: Vec::new(),
            presented: Vec::new(),
            owed: Vec::new(),
            pool,
            slots,
            slot: 0,
            extent: vk::Extent2D::default(),
            present_mode,
            stale: true,
        })
    }

    /// The size in buffer pixels; the swapchain is made again on the next frame.
    pub fn resize(&mut self, width: u32, height: u32) {
        if self.extent.width != width || self.extent.height != height {
            self.extent = vk::Extent2D { width, height };
            self.stale = true;
        }
    }

    fn rebuild(&mut self, renderer: &mut Renderer) -> Result<()> {
        let gpu = renderer.gpu.clone();
        for slot in &self.slots {
            renderer.wait(slot.done);
        }
        let caps = unsafe {
            gpu.surface_fn
                .get_physical_device_surface_capabilities(gpu.physical, self.surface)
        }?;
        let formats = unsafe {
            gpu.surface_fn
                .get_physical_device_surface_formats(gpu.physical, self.surface)
        }?;
        let format = formats
            .iter()
            .find(|f| f.format == FORMAT)
            .context("the surface does not take BGRA8")?;
        let alpha = if caps
            .supported_composite_alpha
            .contains(vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED)
        {
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED
        } else {
            vk::CompositeAlphaFlagsKHR::OPAQUE
        };
        let count = (caps.min_image_count + 1).max(3).min(if caps.max_image_count == 0 {
            u32::MAX
        } else {
            caps.max_image_count
        });
        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(self.surface)
            .min_image_count(count)
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_extent(self.extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(vk::SurfaceTransformFlagsKHR::IDENTITY)
            .composite_alpha(alpha)
            .present_mode(self.present_mode)
            .clipped(true)
            .old_swapchain(self.swapchain);
        let swapchain = unsafe { gpu.swapchain_fn.create_swapchain(&info, None) }?;
        self.destroy_swapchain(renderer);
        self.swapchain = swapchain;
        self.images = unsafe { gpu.swapchain_fn.get_swapchain_images(swapchain) }?;
        for &image in &self.images {
            let view = unsafe {
                gpu.device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(image)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(FORMAT)
                        .subresource_range(crate::renderer::color_range()),
                    None,
                )
            }?;
            self.views.push(view);
            self.presented.push(unsafe {
                gpu.device
                    .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
            }?);
            self.owed.push(None);
        }
        self.stale = false;
        Ok(())
    }

    fn destroy_swapchain(&mut self, renderer: &mut Renderer) {
        let gpu = renderer.gpu.clone();
        unsafe {
            for view in self.views.drain(..) {
                gpu.device.destroy_image_view(view, None);
            }
            for semaphore in self.presented.drain(..) {
                gpu.device.destroy_semaphore(semaphore, None);
            }
            if self.swapchain != vk::SwapchainKHR::null() {
                gpu.swapchain_fn.destroy_swapchain(self.swapchain, None);
                self.swapchain = vk::SwapchainKHR::null();
            }
        }
        self.images.clear();
        self.owed.clear();
    }

    /// Draws the passes and presents the last one, which goes to the screen. `scale` turns
    /// logical pixels into buffer pixels. Only `damage` is drawn on the screen if the image still
    /// holds its last frame. Returns false when nothing could be presented.
    pub fn render(
        &mut self,
        renderer: &mut Renderer,
        passes: &mut [Pass],
        scale: f32,
        damage: &Damage,
    ) -> Result<bool> {
        if self.extent.width == 0 || self.extent.height == 0 {
            return Ok(false);
        }
        if self.stale {
            self.rebuild(renderer)?;
        }
        let gpu = renderer.gpu.clone();
        let device = &gpu.device;
        let index = self.slot;
        self.slot = (self.slot + 1) % SLOTS;
        renderer.wait(self.slots[index].done);
        renderer.collect();

        let acquired = self.slots[index].acquired;
        let image = match unsafe {
            gpu.swapchain_fn
                .acquire_next_image(self.swapchain, u64::MAX, acquired, vk::Fence::null())
        } {
            Ok((image, suboptimal)) => {
                if suboptimal {
                    self.stale = true;
                }
                image as usize
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.stale = true;
                return Ok(false);
            }
            Err(error) => return Err(error.into()),
        };

        // This image misses the changes of the frames drawn on the others since it was drawn.
        let owed: Damage = match (self.owed[image].take(), damage) {
            (Some(mut old), Some(new)) => {
                old.extend_from_slice(new);
                Some(old)
            }
            _ => None,
        };
        for (other, debt) in self.owed.iter_mut().enumerate() {
            if other == image {
                continue;
            }
            match (debt.as_mut(), damage) {
                (Some(rects), Some(new)) => rects.extend_from_slice(new),
                _ => *debt = None,
            }
        }
        // Many small changes are drawn as their bounding box.
        let damage: Damage = owed.as_ref().map(|rects| {
            if rects.len() <= 6 {
                return rects.clone();
            }
            let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for r in rects {
                b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[0] + r[2]), b[3].max(r[1] + r[3])];
            }
            vec![[b[0], b[1], b[2] - b[0], b[3] - b[1]]]
        });
        let damage = &damage;
        let times = damage.as_ref().map_or(1, |r| r.len().max(1));
        // Everything the passes need goes into the buffers of this slot.
        let mut trash = Vec::<Mapped>::new();
        let effects: usize = passes
            .iter()
            .flat_map(|p| p.scene.commands.iter())
            .filter(|c| matches!(c, Command::Effect { .. }))
            .count();
        let quad_bytes: usize = passes.iter().map(|p| p.scene.quads.len() * 96 + 16).sum::<usize>()
            + effects * (24 * 6 * 24 + 16) * times;
        let align = gpu.limits.min_uniform_buffer_offset_alignment.max(16);
        let uniform_bytes: u64 = passes
            .iter()
            .flat_map(|p| p.scene.commands.iter())
            .map(|c| match c {
                Command::Effect { uniforms, .. } => {
                    ((uniforms.end - uniforms.start) as u64 + align) * times as u64
                }
                Command::Quads { .. } => 0,
            })
            .sum();
        {
            let slot = &mut self.slots[index];
            slot.quads.reserve(&gpu, quad_bytes as u64, &mut trash)?;
            slot.uniforms.reserve(&gpu, uniform_bytes.max(256), &mut trash)?;
            slot.quads.used = 0;
            slot.uniforms.used = 0;
        }
        for old in trash {
            renderer.throw(Trash::Buffer(old));
        }

        let cmd = self.slots[index].cmd;
        unsafe {
            device.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())?;
            device.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
        }
        renderer.record_uploads(cmd);

        let partial = damage.is_some();
        let mut regions = Vec::new();
        for pass in passes.iter_mut() {
            let on_screen = pass.output == Output::Screen;
            let (view, extent, pass_scale) = match pass.output {
                Output::Screen => {
                    barrier(
                        device,
                        cmd,
                        self.images[image],
                        if partial {
                            vk::ImageLayout::PRESENT_SRC_KHR
                        } else {
                            vk::ImageLayout::UNDEFINED
                        },
                        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    );
                    (self.views[image], self.extent, scale)
                }
                Output::Texture(id) => {
                    let texture = renderer.textures[id.0 as usize]
                        .as_mut()
                        .context("a pass draws into a removed texture")?;
                    transition(device, cmd, texture, vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
                    let extent = vk::Extent2D {
                        width: texture.width,
                        height: texture.height,
                    };
                    (texture.view, extent, texture.width as f32 / pass.size[0].max(1.0))
                }
            };
            let full = vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent,
            };
            let scissors: Vec<vk::Rect2D> = match (on_screen && partial, damage) {
                (true, Some(rects)) => rects
                    .iter()
                    .filter_map(|r| pixel_rect(r, pass.origin, pass_scale, extent))
                    .collect(),
                _ => vec![full],
            };
            if on_screen {
                regions = scissors.clone();
            }
            let attachment = [vk::RenderingAttachmentInfo::default()
                .image_view(view)
                .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(if pass.clear.is_some() && !(on_screen && partial) {
                    vk::AttachmentLoadOp::CLEAR
                } else {
                    vk::AttachmentLoadOp::LOAD
                })
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: pass.clear.unwrap_or([0.0; 4]),
                    },
                })];
            let info = vk::RenderingInfo::default()
                .render_area(full)
                .layer_count(1)
                .color_attachments(&attachment);
            unsafe {
                device.cmd_begin_rendering(cmd, &info);
                device.cmd_set_viewport(
                    cmd,
                    0,
                    &[vk::Viewport {
                        x: 0.0,
                        y: 0.0,
                        width: extent.width as f32,
                        height: extent.height as f32,
                        min_depth: 0.0,
                        max_depth: 1.0,
                    }],
                );
            }
            let quad_base = self.slots[index]
                .quads
                .push(cast_slice(&pass.scene.quads), 16);
            for scissor in &scissors {
                // A damaged region of the screen starts clear when the pass clears.
                if on_screen && partial && let Some(color) = pass.clear {
                    unsafe {
                        device.cmd_clear_attachments(
                            cmd,
                            &[vk::ClearAttachment {
                                aspect_mask: vk::ImageAspectFlags::COLOR,
                                color_attachment: 0,
                                clear_value: vk::ClearValue {
                                    color: vk::ClearColorValue { float32: color },
                                },
                            }],
                            &[vk::ClearRect {
                                rect: *scissor,
                                base_array_layer: 0,
                                layer_count: 1,
                            }],
                        );
                    }
                }
                self.draw(renderer, cmd, index, pass, quad_base, *scissor, pass_scale, extent, align)?;
            }
            unsafe { device.cmd_end_rendering(cmd) };
            match pass.output {
                Output::Screen => barrier(
                    device,
                    cmd,
                    self.images[image],
                    vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    vk::ImageLayout::PRESENT_SRC_KHR,
                ),
                Output::Texture(id) => {
                    if let Some(texture) = renderer.textures[id.0 as usize].as_mut() {
                        transition(device, cmd, texture, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
                    }
                }
            }
        }
        unsafe { device.end_command_buffer(cmd)? };

        renderer.submitted += 1;
        let value = renderer.submitted;
        self.slots[index].done = value;
        let waits = [vk::SemaphoreSubmitInfo::default()
            .semaphore(acquired)
            .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)];
        let signals = [
            vk::SemaphoreSubmitInfo::default()
                .semaphore(self.presented[image])
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS),
            vk::SemaphoreSubmitInfo::default()
                .semaphore(renderer.timeline)
                .value(value)
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS),
        ];
        let cmds = [vk::CommandBufferSubmitInfo::default().command_buffer(cmd)];
        let submit = vk::SubmitInfo2::default()
            .wait_semaphore_infos(&waits)
            .command_buffer_infos(&cmds)
            .signal_semaphore_infos(&signals);
        unsafe { device.queue_submit2(gpu.queue, &[submit], vk::Fence::null()) }?;

        let swapchains = [self.swapchain];
        let indices = [image as u32];
        let presented = [self.presented[image]];
        let rects: Vec<vk::RectLayerKHR> = regions
            .iter()
            .map(|r| vk::RectLayerKHR {
                offset: r.offset,
                extent: r.extent,
                layer: 0,
            })
            .collect();
        let region = [vk::PresentRegionKHR::default().rectangles(&rects)];
        let mut regions_info = vk::PresentRegionsKHR::default().regions(&region);
        let mut present = vk::PresentInfoKHR::default()
            .wait_semaphores(&presented)
            .swapchains(&swapchains)
            .image_indices(&indices);
        if gpu.incremental_present && partial {
            present = present.push_next(&mut regions_info);
        }
        match unsafe { gpu.swapchain_fn.queue_present(gpu.queue, &present) } {
            Ok(suboptimal) => {
                if suboptimal {
                    self.stale = true;
                }
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => self.stale = true,
            Err(error) => return Err(error.into()),
        }
        self.owed[image] = Some(Vec::new());
        Ok(true)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        renderer: &Renderer,
        cmd: vk::CommandBuffer,
        index: usize,
        pass: &Pass,
        quad_base: u64,
        scissor: vk::Rect2D,
        scale: f32,
        extent: vk::Extent2D,
        align: u64,
    ) -> Result<()> {
        let device = &renderer.gpu.device;
        let push_fn = &renderer.gpu.push_fn;
        let slot = &mut self.slots[index];
        let scene = &pass.scene;
        let push: [f32; 4] = [pass.size[0], pass.size[1], pass.origin[0], pass.origin[1]];
        let mut bound = None;
        for command in &scene.commands {
            match command {
                Command::Quads {
                    texture,
                    start,
                    count,
                } => {
                    unsafe {
                        device.cmd_set_scissor(cmd, 0, &[scissor]);
                        if bound != Some(0) {
                            device.cmd_bind_pipeline(
                                cmd,
                                vk::PipelineBindPoint::GRAPHICS,
                                renderer.quad_pipeline,
                            );
                            device.cmd_push_constants(
                                cmd,
                                renderer.quad_layout,
                                vk::ShaderStageFlags::VERTEX,
                                0,
                                bytes_of(&push),
                            );
                            device.cmd_bind_vertex_buffers(
                                cmd,
                                0,
                                &[slot.quads.buffer()],
                                &[quad_base],
                            );
                            bound = Some(0);
                        }
                        let image = [renderer.image_info(*texture)];
                        let write = vk::WriteDescriptorSet::default()
                            .dst_binding(0)
                            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                            .image_info(&image);
                        push_fn.cmd_push_descriptor_set(
                            cmd,
                            vk::PipelineBindPoint::GRAPHICS,
                            renderer.quad_layout,
                            0,
                            &[write],
                        );
                        device.cmd_draw(cmd, 4, *count, 0, *start);
                    }
                }
                Command::Effect {
                    effect,
                    rect,
                    uniforms,
                    textures,
                    clip,
                } => {
                    let mut bytes =
                        scene.bytes[uniforms.start as usize..uniforms.end as usize].to_vec();
                    let matrix = matrix(*rect, pass.size, pass.origin);
                    if bytes.len() >= 64 {
                        bytes[..64].copy_from_slice(bytes_of(&matrix));
                    }
                    let offset = slot.uniforms.push(&bytes, align);
                    let mut area = scissor;
                    if let Some(clip) = clip
                        && let Some(inner) = pixel_rect(clip, pass.origin, scale, extent)
                    {
                        area = intersect(area, inner);
                    }
                    let buffer = [vk::DescriptorBufferInfo::default()
                        .buffer(slot.uniforms.buffer())
                        .offset(offset)
                        .range(bytes.len() as u64)];
                    let images: Vec<[vk::DescriptorImageInfo; 1]> = textures
                        .iter()
                        .map(|t| [renderer.image_info(*t)])
                        .collect();
                    let mut writes = vec![
                        vk::WriteDescriptorSet::default()
                            .dst_binding(0)
                            .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                            .buffer_info(&buffer),
                    ];
                    for (i, image) in images.iter().enumerate() {
                        writes.push(
                            vk::WriteDescriptorSet::default()
                                .dst_binding(i as u32 + 1)
                                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                                .image_info(image),
                        );
                    }
                    let size: [f32; 2] = [rect[2], rect[3]];
                    let mesh = renderer.effects[effect.0 as usize].mesh;
                    let mut count = 4;
                    if let Some((columns, rows)) = mesh {
                        let vertices = grid(rect[2], rect[3], columns, rows);
                        count = vertices.len() as u32 / 6;
                        let at = slot.quads.push(cast_slice(&vertices), 16);
                        unsafe {
                            device.cmd_bind_vertex_buffers(cmd, 0, &[slot.quads.buffer()], &[at]);
                        }
                    }
                    unsafe {
                        device.cmd_set_scissor(cmd, 0, &[area]);
                        device.cmd_bind_pipeline(
                            cmd,
                            vk::PipelineBindPoint::GRAPHICS,
                            renderer.effects[effect.0 as usize].pipeline,
                        );
                        device.cmd_push_constants(
                            cmd,
                            renderer.effect_layout,
                            vk::ShaderStageFlags::VERTEX,
                            0,
                            bytes_of(&size),
                        );
                        push_fn.cmd_push_descriptor_set(
                            cmd,
                            vk::PipelineBindPoint::GRAPHICS,
                            renderer.effect_layout,
                            0,
                            &writes,
                        );
                        device.cmd_draw(cmd, count, 1, 0, 0);
                    }
                    bound = None;
                }
            }
        }
        Ok(())
    }

    pub fn destroy(mut self, renderer: &mut Renderer) {
        let gpu = renderer.gpu.clone();
        for slot in &self.slots {
            renderer.wait(slot.done);
        }
        self.destroy_swapchain(renderer);
        unsafe {
            for slot in &mut self.slots {
                gpu.device.destroy_semaphore(slot.acquired, None);
                slot.quads.destroy(&gpu);
                slot.uniforms.destroy(&gpu);
            }
            gpu.device.destroy_command_pool(self.pool, None);
            gpu.surface_fn.destroy_surface(self.surface, None);
        }
    }
}

fn intersect(a: vk::Rect2D, b: vk::Rect2D) -> vk::Rect2D {
    let x0 = a.offset.x.max(b.offset.x);
    let y0 = a.offset.y.max(b.offset.y);
    let x1 = (a.offset.x + a.extent.width as i32).min(b.offset.x + b.extent.width as i32);
    let y1 = (a.offset.y + a.extent.height as i32).min(b.offset.y + b.extent.height as i32);
    vk::Rect2D {
        offset: vk::Offset2D { x: x0, y: y0 },
        extent: vk::Extent2D {
            width: (x1 - x0).max(0) as u32,
            height: (y1 - y0).max(0) as u32,
        },
    }
}

/// A logical rectangle `[x, y, w, h]` in whole buffer pixels, inside the extent.
fn pixel_rect(r: &[f32; 4], origin: [f32; 2], scale: f32, extent: vk::Extent2D) -> Option<vk::Rect2D> {
    let x0 = (((r[0] - origin[0]) * scale).floor().max(0.0)) as u32;
    let y0 = (((r[1] - origin[1]) * scale).floor().max(0.0)) as u32;
    let x1 = (((r[0] + r[2] - origin[0]) * scale).ceil().max(0.0) as u32).min(extent.width);
    let y1 = (((r[1] + r[3] - origin[1]) * scale).ceil().max(0.0) as u32).min(extent.height);
    (x1 > x0 && y1 > y0).then(|| vk::Rect2D {
        offset: vk::Offset2D {
            x: x0 as i32,
            y: y0 as i32,
        },
        extent: vk::Extent2D {
            width: x1 - x0,
            height: y1 - y0,
        },
    })
}

/// Qt's `GridMesh` with one column: `qt_Vertex` in item pixels and `qt_MultiTexCoord0`.
fn grid(width: f32, height: f32, columns: u32, rows: u32) -> Vec<f32> {
    let mut out = Vec::with_capacity((columns * rows) as usize * 36);
    let point = |out: &mut Vec<f32>, u: f32, v: f32| {
        out.extend_from_slice(&[u * width, v * height, 0.0, 1.0, u, v]);
    };
    for row in 0..rows {
        let v0 = row as f32 / rows as f32;
        let v1 = (row + 1) as f32 / rows as f32;
        for column in 0..columns {
            let u0 = column as f32 / columns as f32;
            let u1 = (column + 1) as f32 / columns as f32;
            point(&mut out, u0, v0);
            point(&mut out, u1, v0);
            point(&mut out, u0, v1);
            point(&mut out, u1, v0);
            point(&mut out, u1, v1);
            point(&mut out, u0, v1);
        }
    }
    out
}

/// Qt's `qt_Matrix`: from the coordinates of the item to clip space.
fn matrix(rect: [f32; 4], size: [f32; 2], origin: [f32; 2]) -> [f32; 16] {
    let sx = 2.0 / size[0].max(1.0);
    let sy = 2.0 / size[1].max(1.0);
    [
        sx,
        0.0,
        0.0,
        0.0,
        0.0,
        sy,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
        (rect[0] - origin[0]) * sx - 1.0,
        (rect[1] - origin[1]) * sy - 1.0,
        0.0,
        1.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_beside_the_screen_has_no_pixels() {
        let extent = vk::Extent2D { width: 100, height: 50 };
        assert!(pixel_rect(&[140.0, 0.0, 20.0, 20.0], [0.0; 2], 1.0, extent).is_none());
        assert!(pixel_rect(&[0.0, 80.0, 20.0, 20.0], [0.0; 2], 1.0, extent).is_none());
        assert_eq!(pixel_rect(&[90.0, 0.0, 20.0, 20.0], [0.0; 2], 1.0, extent).map(|r| r.extent.width), Some(10));
    }
}
