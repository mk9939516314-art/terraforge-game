use crate::vulkan_ctx::{RenderError, TrianglePipeline, TrianglePushConstants, VulkanContext};
use ash::vk;

pub struct SurfaceRenderer {
    surface_loader: ash::khr::surface::Instance,
    surface: vk::SurfaceKHR,
    swapchain_loader: ash::khr::swapchain::Device,
    swapchain: vk::SwapchainKHR,
    extent: vk::Extent2D,
    format: vk::Format,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    pipeline: TrianglePipeline,
    framebuffers: Vec<vk::Framebuffer>,
    cmd_buffers: Vec<vk::CommandBuffer>,
    image_available: vk::Semaphore,
    render_finished: vk::Semaphore,
    in_flight: vk::Fence,
}

impl SurfaceRenderer {
    pub fn new(
        ctx: &VulkanContext,
        surface: vk::SurfaceKHR,
        desired_width: u32,
        desired_height: u32,
    ) -> Result<Self, RenderError> {
        let surface_loader = ash::khr::surface::Instance::new(&ctx.entry, &ctx.instance);
        let swapchain_loader = ash::khr::swapchain::Device::new(&ctx.instance, &ctx.device);

        let (swapchain, extent, format, images, views) = Self::create_swapchain(
            ctx,
            &surface_loader,
            &swapchain_loader,
            surface,
            desired_width,
            desired_height,
            vk::SwapchainKHR::null(),
        )?;

        let pipeline = TrianglePipeline::new(ctx, format, vk::ImageLayout::PRESENT_SRC_KHR)?;
        let framebuffers = Self::create_framebuffers(ctx, &views, pipeline.render_pass, extent)?;

        let cmd_alloc = vk::CommandBufferAllocateInfo::default()
            .command_pool(ctx.command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(framebuffers.len() as u32);
        // SAFETY: device and command_pool are valid.
        let cmd_buffers = unsafe { ctx.device.allocate_command_buffers(&cmd_alloc)? };

        let sem_info = vk::SemaphoreCreateInfo::default();
        let fence_info = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
        // SAFETY: device is valid.
        let image_available = unsafe { ctx.device.create_semaphore(&sem_info, None)? };
        let render_finished = unsafe { ctx.device.create_semaphore(&sem_info, None)? };
        let in_flight = unsafe { ctx.device.create_fence(&fence_info, None)? };

        Ok(Self {
            surface_loader,
            surface,
            swapchain_loader,
            swapchain,
            extent,
            format,
            images,
            views,
            pipeline,
            framebuffers,
            cmd_buffers,
            image_available,
            render_finished,
            in_flight,
        })
    }

    #[allow(clippy::type_complexity)]
    fn create_swapchain(
        ctx: &VulkanContext,
        surface_loader: &ash::khr::surface::Instance,
        swapchain_loader: &ash::khr::swapchain::Device,
        surface: vk::SurfaceKHR,
        desired_width: u32,
        desired_height: u32,
        old_swapchain: vk::SwapchainKHR,
    ) -> Result<
        (
            vk::SwapchainKHR,
            vk::Extent2D,
            vk::Format,
            Vec<vk::Image>,
            Vec<vk::ImageView>,
        ),
        RenderError,
    > {
        // SAFETY: surface and physical_device are valid.
        let caps = unsafe {
            surface_loader.get_physical_device_surface_capabilities(ctx.physical_device, surface)?
        };
        let formats = unsafe {
            surface_loader.get_physical_device_surface_formats(ctx.physical_device, surface)?
        };
        let surface_format = formats
            .iter()
            .copied()
            .find(|f| {
                f.format == vk::Format::R8G8B8A8_UNORM || f.format == vk::Format::B8G8R8A8_UNORM
            })
            .unwrap_or(formats[0]);

        let extent = if caps.current_extent.width != u32::MAX {
            caps.current_extent
        } else {
            vk::Extent2D {
                width: desired_width
                    .clamp(caps.min_image_extent.width, caps.max_image_extent.width),
                height: desired_height
                    .clamp(caps.min_image_extent.height, caps.max_image_extent.height),
            }
        };

        let mut image_count = caps.min_image_count + 1;
        if caps.max_image_count > 0 && image_count > caps.max_image_count {
            image_count = caps.max_image_count;
        }

        let sc_info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface)
            .min_image_count(image_count)
            .image_format(surface_format.format)
            .image_color_space(surface_format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(caps.current_transform)
            .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true)
            .old_swapchain(old_swapchain);

        // SAFETY: swapchain_loader and sc_info are valid.
        let swapchain = unsafe { swapchain_loader.create_swapchain(&sc_info, None)? };
        let images = unsafe { swapchain_loader.get_swapchain_images(swapchain)? };

        let mut views = Vec::with_capacity(images.len());
        for &img in &images {
            let view_info = vk::ImageViewCreateInfo::default()
                .image(img)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(surface_format.format)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 1,
                });
            // SAFETY: device and img are valid.
            let view = unsafe { ctx.device.create_image_view(&view_info, None)? };
            views.push(view);
        }

        Ok((swapchain, extent, surface_format.format, images, views))
    }

    fn create_framebuffers(
        ctx: &VulkanContext,
        views: &[vk::ImageView],
        render_pass: vk::RenderPass,
        extent: vk::Extent2D,
    ) -> Result<Vec<vk::Framebuffer>, RenderError> {
        let mut fbs = Vec::with_capacity(views.len());
        for &view in views {
            let fb_info = vk::FramebufferCreateInfo::default()
                .render_pass(render_pass)
                .attachments(std::slice::from_ref(&view))
                .width(extent.width)
                .height(extent.height)
                .layers(1);
            // SAFETY: device and view are valid.
            fbs.push(unsafe { ctx.device.create_framebuffer(&fb_info, None)? });
        }
        Ok(fbs)
    }

    pub fn recreate(
        &mut self,
        ctx: &VulkanContext,
        width: u32,
        height: u32,
    ) -> Result<(), RenderError> {
        if width == 0 || height == 0 {
            return Ok(());
        }
        // SAFETY: Wait for device idle before recreating swapchain resources.
        unsafe {
            ctx.device.device_wait_idle()?;
            for &fb in &self.framebuffers {
                ctx.device.destroy_framebuffer(fb, None);
            }
            for &v in &self.views {
                ctx.device.destroy_image_view(v, None);
            }
        }

        let old_sc = self.swapchain;
        let (sc, extent, format, images, views) = Self::create_swapchain(
            ctx,
            &self.surface_loader,
            &self.swapchain_loader,
            self.surface,
            width,
            height,
            old_sc,
        )?;
        // SAFETY: old_sc is retired and idle.
        unsafe {
            self.swapchain_loader.destroy_swapchain(old_sc, None);
        }

        self.swapchain = sc;
        self.extent = extent;
        self.format = format;
        self.images = images;
        self.views = views;
        self.framebuffers =
            Self::create_framebuffers(ctx, &self.views, self.pipeline.render_pass, extent)?;
        Ok(())
    }

    pub fn draw_frame(&mut self, ctx: &VulkanContext, time: f32) -> Result<bool, RenderError> {
        // SAFETY: in_flight fence is valid.
        unsafe {
            ctx.device
                .wait_for_fences(&[self.in_flight], true, u64::MAX)?;
        }

        // SAFETY: swapchain and image_available semaphore are valid.
        let acquire = unsafe {
            self.swapchain_loader.acquire_next_image(
                self.swapchain,
                u64::MAX,
                self.image_available,
                vk::Fence::null(),
            )
        };
        let (img_idx, suboptimal) = match acquire {
            Ok(pair) => pair,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Ok(true),
            Err(e) => return Err(e.into()),
        };

        unsafe {
            ctx.device.reset_fences(&[self.in_flight])?;
        }

        let cmd = self.cmd_buffers[img_idx as usize];
        let fb = self.framebuffers[img_idx as usize];
        let extent = self.extent;

        unsafe {
            ctx.device
                .reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())?;
            let begin = vk::CommandBufferBeginInfo::default()
                .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
            ctx.device.begin_command_buffer(cmd, &begin)?;

            let clear = vk::ClearValue {
                color: vk::ClearColorValue {
                    float32: [0.06, 0.08, 0.13, 1.0],
                },
            };
            let rp_begin = vk::RenderPassBeginInfo::default()
                .render_pass(self.pipeline.render_pass)
                .framebuffer(fb)
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent,
                })
                .clear_values(std::slice::from_ref(&clear));
            ctx.device
                .cmd_begin_render_pass(cmd, &rp_begin, vk::SubpassContents::INLINE);
            ctx.device.cmd_bind_pipeline(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                self.pipeline.pipeline,
            );
            let viewport = vk::Viewport {
                x: 0.0,
                y: 0.0,
                width: extent.width as f32,
                height: extent.height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            };
            let scissor = vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent,
            };
            ctx.device.cmd_set_viewport(cmd, 0, &[viewport]);
            ctx.device.cmd_set_scissor(cmd, 0, &[scissor]);
            let pc = TrianglePushConstants {
                aspect: extent.width as f32 / extent.height.max(1) as f32,
                time,
            };
            ctx.device.cmd_push_constants(
                cmd,
                self.pipeline.layout,
                vk::ShaderStageFlags::VERTEX,
                0,
                bytemuck::bytes_of(&pc),
            );
            ctx.device.cmd_draw(cmd, 3, 1, 0, 0);
            ctx.device.cmd_end_render_pass(cmd);
            ctx.device.end_command_buffer(cmd)?;
        }

        let wait_sems = [self.image_available];
        let wait_stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
        let sig_sems = [self.render_finished];
        let submit = vk::SubmitInfo::default()
            .wait_semaphores(&wait_sems)
            .wait_dst_stage_mask(&wait_stages)
            .command_buffers(std::slice::from_ref(&cmd))
            .signal_semaphores(&sig_sems);

        // SAFETY: Command buffer, semaphores, and fence are valid.
        unsafe {
            ctx.device
                .queue_submit(ctx.graphics_queue, &[submit], self.in_flight)?;
        }

        let present_info = vk::PresentInfoKHR::default()
            .wait_semaphores(&sig_sems)
            .swapchains(std::slice::from_ref(&self.swapchain))
            .image_indices(std::slice::from_ref(&img_idx));

        // SAFETY: PresentInfoKHR references valid swapchain and semaphore.
        let needs_recreate = match unsafe {
            self.swapchain_loader
                .queue_present(ctx.graphics_queue, &present_info)
        } {
            Ok(sub) => sub || suboptimal,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => true,
            Err(e) => return Err(e.into()),
        };

        Ok(needs_recreate)
    }

    pub fn destroy(self, ctx: &VulkanContext) {
        // SAFETY: Wait for device idle before tearing down swapchain and surface.
        unsafe {
            let _ = ctx.device.device_wait_idle();
            ctx.device.destroy_fence(self.in_flight, None);
            ctx.device.destroy_semaphore(self.render_finished, None);
            ctx.device.destroy_semaphore(self.image_available, None);
            ctx.device
                .free_command_buffers(ctx.command_pool, &self.cmd_buffers);
            for fb in self.framebuffers {
                ctx.device.destroy_framebuffer(fb, None);
            }
            for v in self.views {
                ctx.device.destroy_image_view(v, None);
            }
            self.pipeline.destroy(&ctx.device);
            self.swapchain_loader
                .destroy_swapchain(self.swapchain, None);
            self.surface_loader.destroy_surface(self.surface, None);
        }
    }
}
