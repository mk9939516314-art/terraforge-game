use ash::vk;
use bytemuck::{Pod, Zeroable};
use std::ffi::{CStr, c_void};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use thiserror::Error;

pub const TRIANGLE_VERT_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/triangle.vert.spv"));
pub const TRIANGLE_FRAG_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/triangle.frag.spv"));

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct TrianglePushConstants {
    pub aspect: f32,
    pub time: f32,
}

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("Vulkan loading failed: {0}")]
    Loading(#[from] ash::LoadingError),
    #[error("Vulkan API error: {0}")]
    Vk(#[from] vk::Result),
    #[error("No suitable Vulkan physical device found")]
    NoDevice,
    #[error("No suitable memory type found")]
    NoMemoryType,
    #[error("Invalid SPIR-V byte length")]
    InvalidSpirv,
}

unsafe extern "system" fn vulkan_debug_callback(
    message_severity: vk::DebugUtilsMessageSeverityFlagsEXT,
    _message_type: vk::DebugUtilsMessageTypeFlagsEXT,
    p_callback_data: *const vk::DebugUtilsMessengerCallbackDataEXT<'_>,
    user_data: *mut c_void,
) -> vk::Bool32 {
    // SAFETY: p_callback_data is guaranteed non-null by the Vulkan spec during callback invocation.
    let msg = unsafe {
        if !p_callback_data.is_null() && !(*p_callback_data).p_message.is_null() {
            CStr::from_ptr((*p_callback_data).p_message).to_string_lossy()
        } else {
            std::borrow::Cow::Borrowed("<null>")
        }
    };

    if message_severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::ERROR) {
        log::error!("[Vulkan Validation] {msg}");
        if !user_data.is_null() {
            // SAFETY: user_data points to the Arc's AtomicUsize owned by VulkanContext.
            let counter = unsafe { &*(user_data as *const AtomicUsize) };
            counter.fetch_add(1, Ordering::Relaxed);
        }
    } else if message_severity.contains(vk::DebugUtilsMessageSeverityFlagsEXT::WARNING) {
        log::warn!("[Vulkan Validation] {msg}");
    }
    vk::FALSE
}

pub struct VulkanContext {
    pub entry: ash::Entry,
    pub instance: ash::Instance,
    pub physical_device: vk::PhysicalDevice,
    pub graphics_family: u32,
    pub device: ash::Device,
    pub graphics_queue: vk::Queue,
    pub command_pool: vk::CommandPool,
    pub device_name: String,
    debug_utils: Option<ash::ext::debug_utils::Instance>,
    debug_messenger: vk::DebugUtilsMessengerEXT,
    validation_errors: Arc<AtomicUsize>,
}

impl VulkanContext {
    pub fn new(
        enable_validation: bool,
        extra_instance_exts: &[*const std::ffi::c_char],
        require_swapchain: bool,
    ) -> Result<Self, RenderError> {
        // SAFETY: Loading libvulkan from the system loader.
        let entry = unsafe { ash::Entry::load()? };

        let app_name = c"TerraForge";
        let engine_name = c"TerraForgeEngine";
        let app_info = vk::ApplicationInfo::default()
            .application_name(app_name)
            .application_version(vk::make_api_version(0, 0, 1, 0))
            .engine_name(engine_name)
            .engine_version(vk::make_api_version(0, 0, 1, 0))
            .api_version(vk::API_VERSION_1_1);

        // SAFETY: Enumerating instance layers and extensions is safe on a loaded entry.
        let avail_layers = unsafe {
            entry
                .enumerate_instance_layer_properties()
                .unwrap_or_default()
        };
        let avail_exts = unsafe {
            entry
                .enumerate_instance_extension_properties(None)
                .unwrap_or_default()
        };

        let validation_layer = c"VK_LAYER_KHRONOS_validation";
        let has_validation_layer = enable_validation
            && avail_layers.iter().any(|l| {
                l.layer_name_as_c_str()
                    .map(|n| n == validation_layer)
                    .unwrap_or(false)
            });
        let has_debug_utils = enable_validation
            && avail_exts.iter().any(|e| {
                e.extension_name_as_c_str()
                    .map(|n| n == ash::ext::debug_utils::NAME)
                    .unwrap_or(false)
            });

        let mut layers = Vec::new();
        if has_validation_layer {
            layers.push(validation_layer.as_ptr());
        }

        let mut extensions: Vec<*const std::ffi::c_char> = extra_instance_exts.to_vec();
        if has_debug_utils {
            extensions.push(ash::ext::debug_utils::NAME.as_ptr());
        }

        let create_info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_layer_names(&layers)
            .enabled_extension_names(&extensions);

        // SAFETY: create_info references valid C strings and slices for the duration of this call.
        let instance = unsafe { entry.create_instance(&create_info, None)? };

        let validation_errors = Arc::new(AtomicUsize::new(0));
        let (debug_utils, debug_messenger) = if has_debug_utils {
            let loader = ash::ext::debug_utils::Instance::new(&entry, &instance);
            let info = vk::DebugUtilsMessengerCreateInfoEXT::default()
                .message_severity(
                    vk::DebugUtilsMessageSeverityFlagsEXT::ERROR
                        | vk::DebugUtilsMessageSeverityFlagsEXT::WARNING,
                )
                .message_type(
                    vk::DebugUtilsMessageTypeFlagsEXT::GENERAL
                        | vk::DebugUtilsMessageTypeFlagsEXT::VALIDATION
                        | vk::DebugUtilsMessageTypeFlagsEXT::PERFORMANCE,
                )
                .pfn_user_callback(Some(vulkan_debug_callback))
                .user_data(Arc::as_ptr(&validation_errors) as *mut c_void);
            // SAFETY: debug_utils messenger is destroyed before instance in Drop.
            let messenger = unsafe { loader.create_debug_utils_messenger(&info, None)? };
            (Some(loader), messenger)
        } else {
            (None, vk::DebugUtilsMessengerEXT::null())
        };

        // SAFETY: Enumerating physical devices on a valid instance.
        let pdevs = unsafe { instance.enumerate_physical_devices()? };
        let mut best: Option<(i32, vk::PhysicalDevice, u32, String)> = None;

        for pdev in pdevs {
            // SAFETY: Querying physical device properties and queue families.
            let props = unsafe { instance.get_physical_device_properties(pdev) };
            let qfamilies = unsafe { instance.get_physical_device_queue_family_properties(pdev) };
            let Some(gf) = qfamilies
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            else {
                continue;
            };
            let score = match props.device_type {
                vk::PhysicalDeviceType::DISCRETE_GPU => 100,
                vk::PhysicalDeviceType::INTEGRATED_GPU => 50,
                vk::PhysicalDeviceType::VIRTUAL_GPU => 25,
                vk::PhysicalDeviceType::CPU => 10,
                _ => 1,
            };
            let name = props
                .device_name_as_c_str()
                .map(|c| c.to_string_lossy().into_owned())
                .unwrap_or_else(|_| "Unknown GPU".to_owned());
            if best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                best = Some((score, pdev, gf as u32, name));
            }
        }

        let (_, physical_device, graphics_family, device_name) =
            best.ok_or(RenderError::NoDevice)?;

        let queue_priorities = [1.0f32];
        let queue_info = vk::DeviceQueueCreateInfo::default()
            .queue_family_index(graphics_family)
            .queue_priorities(&queue_priorities);
        let queue_infos = [queue_info];

        let mut dev_exts = Vec::new();
        if require_swapchain {
            dev_exts.push(ash::khr::swapchain::NAME.as_ptr());
        }

        let dev_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_infos)
            .enabled_extension_names(&dev_exts);

        // SAFETY: physical_device and dev_info are valid.
        let device = unsafe { instance.create_device(physical_device, &dev_info, None)? };
        // SAFETY: graphics_family index was verified above.
        let graphics_queue = unsafe { device.get_device_queue(graphics_family, 0) };

        let pool_info = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(graphics_family);
        // SAFETY: device is valid.
        let command_pool = unsafe { device.create_command_pool(&pool_info, None)? };

        Ok(Self {
            entry,
            instance,
            physical_device,
            graphics_family,
            device,
            graphics_queue,
            command_pool,
            device_name,
            debug_utils,
            debug_messenger,
            validation_errors,
        })
    }

    #[must_use]
    pub fn validation_error_count(&self) -> usize {
        self.validation_errors.load(Ordering::Relaxed)
    }

    pub fn find_memory_type(
        &self,
        type_filter: u32,
        properties: vk::MemoryPropertyFlags,
    ) -> Result<u32, RenderError> {
        // SAFETY: physical_device is valid.
        let mem_props = unsafe {
            self.instance
                .get_physical_device_memory_properties(self.physical_device)
        };
        for i in 0..mem_props.memory_type_count {
            if (type_filter & (1 << i)) != 0
                && mem_props.memory_types[i as usize]
                    .property_flags
                    .contains(properties)
            {
                return Ok(i);
            }
        }
        Err(RenderError::NoMemoryType)
    }

    pub fn create_shader_module(&self, spv_bytes: &[u8]) -> Result<vk::ShaderModule, RenderError> {
        if !spv_bytes.len().is_multiple_of(4) {
            return Err(RenderError::InvalidSpirv);
        }
        let words: Vec<u32> = spv_bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect();
        let info = vk::ShaderModuleCreateInfo::default().code(&words);
        // SAFETY: words is 4-byte aligned SPIR-V bytecode.
        Ok(unsafe { self.device.create_shader_module(&info, None)? })
    }
}

impl Drop for VulkanContext {
    fn drop(&mut self) {
        // SAFETY: Wait for device idle before tearing down Vulkan objects in reverse creation order.
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_command_pool(self.command_pool, None);
            self.device.destroy_device(None);
            if let Some(loader) = &self.debug_utils
                && self.debug_messenger != vk::DebugUtilsMessengerEXT::null()
            {
                loader.destroy_debug_utils_messenger(self.debug_messenger, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}

pub struct TrianglePipeline {
    pub render_pass: vk::RenderPass,
    pub layout: vk::PipelineLayout,
    pub pipeline: vk::Pipeline,
}

impl TrianglePipeline {
    pub fn new(
        ctx: &VulkanContext,
        color_format: vk::Format,
        final_layout: vk::ImageLayout,
    ) -> Result<Self, RenderError> {
        let color_attachment = vk::AttachmentDescription::default()
            .format(color_format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
            .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(final_layout);

        let color_ref = vk::AttachmentReference::default()
            .attachment(0)
            .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);

        let subpass = vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(std::slice::from_ref(&color_ref));

        let dependency = vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .dst_subpass(0)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE);

        let rp_info = vk::RenderPassCreateInfo::default()
            .attachments(std::slice::from_ref(&color_attachment))
            .subpasses(std::slice::from_ref(&subpass))
            .dependencies(std::slice::from_ref(&dependency));

        // SAFETY: device and rp_info are valid.
        let render_pass = unsafe { ctx.device.create_render_pass(&rp_info, None)? };

        let vert_mod = ctx.create_shader_module(TRIANGLE_VERT_SPV)?;
        let frag_mod = ctx.create_shader_module(TRIANGLE_FRAG_SPV)?;

        let entry_name = c"main";
        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(vert_mod)
                .name(entry_name),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(frag_mod)
                .name(entry_name),
        ];

        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();
        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport_state = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let rasterizer = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .front_face(vk::FrontFace::CLOCKWISE)
            .line_width(1.0);
        let multisampling = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let color_blend_attachment = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)
            .blend_enable(false);
        let color_blending = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(std::slice::from_ref(&color_blend_attachment));
        let dynamic_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic_state =
            vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamic_states);

        let push_range = vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX)
            .offset(0)
            .size(std::mem::size_of::<TrianglePushConstants>() as u32);
        let layout_info = vk::PipelineLayoutCreateInfo::default()
            .push_constant_ranges(std::slice::from_ref(&push_range));
        // SAFETY: device is valid.
        let layout = unsafe { ctx.device.create_pipeline_layout(&layout_info, None)? };

        let pipe_info = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&vertex_input)
            .input_assembly_state(&input_assembly)
            .viewport_state(&viewport_state)
            .rasterization_state(&rasterizer)
            .multisample_state(&multisampling)
            .color_blend_state(&color_blending)
            .dynamic_state(&dynamic_state)
            .layout(layout)
            .render_pass(render_pass)
            .subpass(0);

        // SAFETY: All pipeline state structs and shader modules are valid.
        let pipelines = unsafe {
            ctx.device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[pipe_info], None)
                .map_err(|(_, e)| e)?
        };
        let pipeline = pipelines[0];

        // SAFETY: Shader modules are no longer needed after pipeline creation.
        unsafe {
            ctx.device.destroy_shader_module(vert_mod, None);
            ctx.device.destroy_shader_module(frag_mod, None);
        }

        Ok(Self {
            render_pass,
            layout,
            pipeline,
        })
    }

    pub fn destroy(&self, device: &ash::Device) {
        // SAFETY: Caller ensures GPU is idle before destroying pipeline resources.
        unsafe {
            device.destroy_pipeline(self.pipeline, None);
            device.destroy_pipeline_layout(self.layout, None);
            device.destroy_render_pass(self.render_pass, None);
        }
    }
}

/// Renders the Milestone 2 Vulkan triangle to an offscreen RGBA8 buffer (for headless CI / lavapipe).
pub fn render_offscreen_triangle(
    ctx: &VulkanContext,
    width: u32,
    height: u32,
    time: f32,
) -> Result<Vec<u8>, RenderError> {
    let format = vk::Format::R8G8B8A8_UNORM;
    let pipe = TrianglePipeline::new(ctx, format, vk::ImageLayout::TRANSFER_SRC_OPTIMAL)?;

    let img_info = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(format)
        .extent(vk::Extent3D {
            width,
            height,
            depth: 1,
        })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC)
        .initial_layout(vk::ImageLayout::UNDEFINED);

    // SAFETY: device is valid.
    let image = unsafe { ctx.device.create_image(&img_info, None)? };
    let img_reqs = unsafe { ctx.device.get_image_memory_requirements(image) };
    let img_mem_type = ctx.find_memory_type(
        img_reqs.memory_type_bits,
        vk::MemoryPropertyFlags::DEVICE_LOCAL,
    )?;
    let img_alloc = vk::MemoryAllocateInfo::default()
        .allocation_size(img_reqs.size)
        .memory_type_index(img_mem_type);
    let img_mem = unsafe { ctx.device.allocate_memory(&img_alloc, None)? };
    unsafe { ctx.device.bind_image_memory(image, img_mem, 0)? };

    let view_info = vk::ImageViewCreateInfo::default()
        .image(image)
        .view_type(vk::ImageViewType::TYPE_2D)
        .format(format)
        .subresource_range(vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: 0,
            level_count: 1,
            base_array_layer: 0,
            layer_count: 1,
        });
    let view = unsafe { ctx.device.create_image_view(&view_info, None)? };

    let fb_info = vk::FramebufferCreateInfo::default()
        .render_pass(pipe.render_pass)
        .attachments(std::slice::from_ref(&view))
        .width(width)
        .height(height)
        .layers(1);
    let framebuffer = unsafe { ctx.device.create_framebuffer(&fb_info, None)? };

    let byte_size = (width as u64) * (height as u64) * 4;
    let buf_info = vk::BufferCreateInfo::default()
        .size(byte_size)
        .usage(vk::BufferUsageFlags::TRANSFER_DST)
        .sharing_mode(vk::SharingMode::EXCLUSIVE);
    let staging_buf = unsafe { ctx.device.create_buffer(&buf_info, None)? };
    let buf_reqs = unsafe { ctx.device.get_buffer_memory_requirements(staging_buf) };
    let buf_mem_type = ctx.find_memory_type(
        buf_reqs.memory_type_bits,
        vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
    )?;
    let buf_alloc = vk::MemoryAllocateInfo::default()
        .allocation_size(buf_reqs.size)
        .memory_type_index(buf_mem_type);
    let staging_mem = unsafe { ctx.device.allocate_memory(&buf_alloc, None)? };
    unsafe { ctx.device.bind_buffer_memory(staging_buf, staging_mem, 0)? };

    let cmd_alloc = vk::CommandBufferAllocateInfo::default()
        .command_pool(ctx.command_pool)
        .level(vk::CommandBufferLevel::PRIMARY)
        .command_buffer_count(1);
    let cmd = unsafe { ctx.device.allocate_command_buffers(&cmd_alloc)?[0] };

    let begin_info =
        vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
    unsafe {
        ctx.device.begin_command_buffer(cmd, &begin_info)?;

        let clear = vk::ClearValue {
            color: vk::ClearColorValue {
                float32: [0.06, 0.08, 0.13, 1.0], // Deep twilight sky
            },
        };
        let rp_begin = vk::RenderPassBeginInfo::default()
            .render_pass(pipe.render_pass)
            .framebuffer(framebuffer)
            .render_area(vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: vk::Extent2D { width, height },
            })
            .clear_values(std::slice::from_ref(&clear));
        ctx.device
            .cmd_begin_render_pass(cmd, &rp_begin, vk::SubpassContents::INLINE);
        ctx.device
            .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, pipe.pipeline);
        let viewport = vk::Viewport {
            x: 0.0,
            y: 0.0,
            width: width as f32,
            height: height as f32,
            min_depth: 0.0,
            max_depth: 1.0,
        };
        let scissor = vk::Rect2D {
            offset: vk::Offset2D { x: 0, y: 0 },
            extent: vk::Extent2D { width, height },
        };
        ctx.device.cmd_set_viewport(cmd, 0, &[viewport]);
        ctx.device.cmd_set_scissor(cmd, 0, &[scissor]);
        let pc = TrianglePushConstants {
            aspect: width as f32 / height.max(1) as f32,
            time,
        };
        ctx.device.cmd_push_constants(
            cmd,
            pipe.layout,
            vk::ShaderStageFlags::VERTEX,
            0,
            bytemuck::bytes_of(&pc),
        );
        ctx.device.cmd_draw(cmd, 3, 1, 0, 0);
        ctx.device.cmd_end_render_pass(cmd);

        let copy_region = vk::BufferImageCopy::default()
            .image_subresource(vk::ImageSubresourceLayers {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                mip_level: 0,
                base_array_layer: 0,
                layer_count: 1,
            })
            .image_extent(vk::Extent3D {
                width,
                height,
                depth: 1,
            });
        ctx.device.cmd_copy_image_to_buffer(
            cmd,
            image,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            staging_buf,
            &[copy_region],
        );
        ctx.device.end_command_buffer(cmd)?;
    }

    let fence = unsafe {
        ctx.device
            .create_fence(&vk::FenceCreateInfo::default(), None)?
    };
    let submit = vk::SubmitInfo::default().command_buffers(std::slice::from_ref(&cmd));
    unsafe {
        ctx.device
            .queue_submit(ctx.graphics_queue, &[submit], fence)?;
        ctx.device.wait_for_fences(&[fence], true, u64::MAX)?;
    }

    let mut pixels = vec![0u8; byte_size as usize];
    unsafe {
        let ptr = ctx
            .device
            .map_memory(staging_mem, 0, byte_size, vk::MemoryMapFlags::empty())?;
        std::ptr::copy_nonoverlapping(ptr as *const u8, pixels.as_mut_ptr(), byte_size as usize);
        ctx.device.unmap_memory(staging_mem);
    }

    // SAFETY: Fence has signaled, GPU work is complete.
    unsafe {
        ctx.device.destroy_fence(fence, None);
        ctx.device.free_command_buffers(ctx.command_pool, &[cmd]);
        ctx.device.destroy_buffer(staging_buf, None);
        ctx.device.free_memory(staging_mem, None);
        ctx.device.destroy_framebuffer(framebuffer, None);
        ctx.device.destroy_image_view(view, None);
        ctx.device.destroy_image(image, None);
    }
    pipe.destroy(&ctx.device);

    Ok(pixels)
}
