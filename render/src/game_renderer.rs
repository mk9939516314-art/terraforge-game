use crate::chunk_renderer::{CHUNK_FRAG_SPV, CHUNK_VERT_SPV, ChunkPushConstants};
use crate::entity_hud::{
    ENTITY_FRAG_SPV, ENTITY_VERT_SPV, EntityPushConstants, EntityVertex, HUD_FRAG_SPV,
    HUD_VERT_SPV, HudVertex,
};
use crate::mesher::ChunkVertex;
use crate::vulkan_ctx::{RenderError, VulkanContext};
use ash::vk;
use glam::{Mat4, Vec3, Vec4};
use terraforge_data::textures::{TEX_SIZE, TextureLayer, generate_core_texture_array};

fn find_depth_format(ctx: &VulkanContext) -> vk::Format {
    for fmt in [
        vk::Format::D32_SFLOAT,
        vk::Format::D24_UNORM_S8_UINT,
        vk::Format::D16_UNORM,
    ] {
        // SAFETY: physical_device is valid.
        let props = unsafe {
            ctx.instance
                .get_physical_device_format_properties(ctx.physical_device, fmt)
        };
        if props
            .optimal_tiling_features
            .contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT)
        {
            return fmt;
        }
    }
    vk::Format::D32_SFLOAT
}

fn create_host_buf(
    ctx: &VulkanContext,
    size: u64,
    usage: vk::BufferUsageFlags,
    bytes: &[u8],
) -> Result<(vk::Buffer, vk::DeviceMemory), RenderError> {
    // SAFETY: device is valid.
    let buf = unsafe {
        ctx.device.create_buffer(
            &vk::BufferCreateInfo::default()
                .size(size.max(64))
                .usage(usage)
                .sharing_mode(vk::SharingMode::EXCLUSIVE),
            None,
        )?
    };
    let req = unsafe { ctx.device.get_buffer_memory_requirements(buf) };
    let mt = ctx.find_memory_type(
        req.memory_type_bits,
        vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
    )?;
    let mem = unsafe {
        ctx.device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(req.size)
                .memory_type_index(mt),
            None,
        )?
    };
    unsafe {
        ctx.device.bind_buffer_memory(buf, mem, 0)?;
        if !bytes.is_empty() {
            let p =
                ctx.device
                    .map_memory(mem, 0, bytes.len() as u64, vk::MemoryMapFlags::empty())?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p as *mut u8, bytes.len());
            ctx.device.unmap_memory(mem);
        }
    }
    Ok((buf, mem))
}

struct DynamicMeshBuf {
    vb: vk::Buffer,
    vb_mem: vk::DeviceMemory,
    vb_cap: u64,
    ib: vk::Buffer,
    ib_mem: vk::DeviceMemory,
    ib_cap: u64,
    index_count: u32,
}

impl DynamicMeshBuf {
    fn new(ctx: &VulkanContext, init_vb: u64, init_ib: u64) -> Result<Self, RenderError> {
        let (vb, vb_mem) = create_host_buf(ctx, init_vb, vk::BufferUsageFlags::VERTEX_BUFFER, &[])?;
        let (ib, ib_mem) = create_host_buf(ctx, init_ib, vk::BufferUsageFlags::INDEX_BUFFER, &[])?;
        Ok(Self {
            vb,
            vb_mem,
            vb_cap: init_vb.max(64),
            ib,
            ib_mem,
            ib_cap: init_ib.max(64),
            index_count: 0,
        })
    }

    fn upload<V: bytemuck::Pod>(
        &mut self,
        ctx: &VulkanContext,
        verts: &[V],
        indices: &[u32],
    ) -> Result<(), RenderError> {
        let v_bytes: &[u8] = bytemuck::cast_slice(verts);
        let i_bytes: &[u8] = bytemuck::cast_slice(indices);
        if (v_bytes.len() as u64) > self.vb_cap {
            unsafe {
                ctx.device.destroy_buffer(self.vb, None);
                ctx.device.free_memory(self.vb_mem, None);
            }
            let cap = (v_bytes.len() as u64).next_power_of_two();
            let (vb, vb_mem) = create_host_buf(ctx, cap, vk::BufferUsageFlags::VERTEX_BUFFER, &[])?;
            self.vb = vb;
            self.vb_mem = vb_mem;
            self.vb_cap = cap;
        }
        if (i_bytes.len() as u64) > self.ib_cap {
            unsafe {
                ctx.device.destroy_buffer(self.ib, None);
                ctx.device.free_memory(self.ib_mem, None);
            }
            let cap = (i_bytes.len() as u64).next_power_of_two();
            let (ib, ib_mem) = create_host_buf(ctx, cap, vk::BufferUsageFlags::INDEX_BUFFER, &[])?;
            self.ib = ib;
            self.ib_mem = ib_mem;
            self.ib_cap = cap;
        }
        unsafe {
            if !v_bytes.is_empty() {
                let p = ctx.device.map_memory(
                    self.vb_mem,
                    0,
                    v_bytes.len() as u64,
                    vk::MemoryMapFlags::empty(),
                )?;
                std::ptr::copy_nonoverlapping(v_bytes.as_ptr(), p as *mut u8, v_bytes.len());
                ctx.device.unmap_memory(self.vb_mem);
            }
            if !i_bytes.is_empty() {
                let p = ctx.device.map_memory(
                    self.ib_mem,
                    0,
                    i_bytes.len() as u64,
                    vk::MemoryMapFlags::empty(),
                )?;
                std::ptr::copy_nonoverlapping(i_bytes.as_ptr(), p as *mut u8, i_bytes.len());
                ctx.device.unmap_memory(self.ib_mem);
            }
        }
        self.index_count = indices.len() as u32;
        Ok(())
    }

    fn destroy(self, ctx: &VulkanContext) {
        unsafe {
            ctx.device.destroy_buffer(self.ib, None);
            ctx.device.free_memory(self.ib_mem, None);
            ctx.device.destroy_buffer(self.vb, None);
            ctx.device.free_memory(self.vb_mem, None);
        }
    }
}

struct SharedGamePipelines {
    render_pass: vk::RenderPass,
    tex_image: vk::Image,
    tex_mem: vk::DeviceMemory,
    tex_view: vk::ImageView,
    sampler: vk::Sampler,
    ds_layout: vk::DescriptorSetLayout,
    ds_pool: vk::DescriptorPool,
    ds: vk::DescriptorSet,
    chunk_layout: vk::PipelineLayout,
    chunk_pipe: vk::Pipeline,
    entity_layout: vk::PipelineLayout,
    entity_pipe: vk::Pipeline,
    hud_layout: vk::PipelineLayout,
    hud_pipe: vk::Pipeline,
}

impl SharedGamePipelines {
    fn new(
        ctx: &VulkanContext,
        color_format: vk::Format,
        depth_format: vk::Format,
        final_layout: vk::ImageLayout,
    ) -> Result<Self, RenderError> {
        let attachments = [
            vk::AttachmentDescription::default()
                .format(color_format)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .final_layout(final_layout),
            vk::AttachmentDescription::default()
                .format(depth_format)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::DONT_CARE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .final_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL),
        ];
        let color_ref = vk::AttachmentReference::default()
            .attachment(0)
            .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL);
        let depth_ref = vk::AttachmentReference::default()
            .attachment(1)
            .layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL);
        let subpass = vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(std::slice::from_ref(&color_ref))
            .depth_stencil_attachment(&depth_ref);
        let dep = vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .dst_subpass(0)
            .src_stage_mask(
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                    | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS,
            )
            .dst_stage_mask(
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                    | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS,
            )
            .dst_access_mask(
                vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                    | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
            );
        let render_pass = unsafe {
            ctx.device.create_render_pass(
                &vk::RenderPassCreateInfo::default()
                    .attachments(&attachments)
                    .subpasses(std::slice::from_ref(&subpass))
                    .dependencies(std::slice::from_ref(&dep)),
                None,
            )?
        };

        // Texture array
        let layers = TextureLayer::Count as u32;
        let tex_data = generate_core_texture_array();
        let tex_image = unsafe {
            ctx.device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(vk::Format::R8G8B8A8_UNORM)
                    .extent(vk::Extent3D {
                        width: TEX_SIZE as u32,
                        height: TEX_SIZE as u32,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(layers)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::SAMPLED)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            )?
        };
        let tex_reqs = unsafe { ctx.device.get_image_memory_requirements(tex_image) };
        let tex_mt = ctx.find_memory_type(
            tex_reqs.memory_type_bits,
            vk::MemoryPropertyFlags::DEVICE_LOCAL,
        )?;
        let tex_mem = unsafe {
            ctx.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(tex_reqs.size)
                    .memory_type_index(tex_mt),
                None,
            )?
        };
        unsafe { ctx.device.bind_image_memory(tex_image, tex_mem, 0)? };

        let (tex_stage, ts_mem) = create_host_buf(
            ctx,
            tex_data.len() as u64,
            vk::BufferUsageFlags::TRANSFER_SRC,
            &tex_data,
        )?;
        let upload_cmd = unsafe {
            ctx.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(ctx.command_pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?[0]
        };
        unsafe {
            ctx.device.begin_command_buffer(
                upload_cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let to_dst = vk::ImageMemoryBarrier::default()
                .image(tex_image)
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: layers,
                });
            ctx.device.cmd_pipeline_barrier(
                upload_cmd,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_dst],
            );
            ctx.device.cmd_copy_buffer_to_image(
                upload_cmd,
                tex_stage,
                tex_image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[vk::BufferImageCopy::default()
                    .image_subresource(vk::ImageSubresourceLayers {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        mip_level: 0,
                        base_array_layer: 0,
                        layer_count: layers,
                    })
                    .image_extent(vk::Extent3D {
                        width: TEX_SIZE as u32,
                        height: TEX_SIZE as u32,
                        depth: 1,
                    })],
            );
            let to_read = vk::ImageMemoryBarrier::default()
                .image(tex_image)
                .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::SHADER_READ)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: layers,
                });
            ctx.device.cmd_pipeline_barrier(
                upload_cmd,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::FRAGMENT_SHADER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_read],
            );
            ctx.device.end_command_buffer(upload_cmd)?;
            let f = ctx
                .device
                .create_fence(&vk::FenceCreateInfo::default(), None)?;
            ctx.device.queue_submit(
                ctx.graphics_queue,
                &[vk::SubmitInfo::default().command_buffers(&[upload_cmd])],
                f,
            )?;
            ctx.device.wait_for_fences(&[f], true, u64::MAX)?;
            ctx.device.destroy_fence(f, None);
            ctx.device
                .free_command_buffers(ctx.command_pool, &[upload_cmd]);
            ctx.device.destroy_buffer(tex_stage, None);
            ctx.device.free_memory(ts_mem, None);
        }

        let tex_view = unsafe {
            ctx.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(tex_image)
                    .view_type(vk::ImageViewType::TYPE_2D_ARRAY)
                    .format(vk::Format::R8G8B8A8_UNORM)
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: layers,
                    }),
                None,
            )?
        };
        let sampler = unsafe {
            ctx.device.create_sampler(
                &vk::SamplerCreateInfo::default()
                    .mag_filter(vk::Filter::NEAREST)
                    .min_filter(vk::Filter::NEAREST)
                    .mipmap_mode(vk::SamplerMipmapMode::NEAREST)
                    .address_mode_u(vk::SamplerAddressMode::REPEAT)
                    .address_mode_v(vk::SamplerAddressMode::REPEAT)
                    .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE),
                None,
            )?
        };

        let binding = vk::DescriptorSetLayoutBinding::default()
            .binding(0)
            .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT);
        let ds_layout = unsafe {
            ctx.device.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default()
                    .bindings(std::slice::from_ref(&binding)),
                None,
            )?
        };
        let pool_size = vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
            .descriptor_count(1);
        let ds_pool = unsafe {
            ctx.device.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(std::slice::from_ref(&pool_size)),
                None,
            )?
        };
        let ds = unsafe {
            ctx.device.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(ds_pool)
                    .set_layouts(std::slice::from_ref(&ds_layout)),
            )?[0]
        };
        let ds_img = vk::DescriptorImageInfo::default()
            .sampler(sampler)
            .image_view(tex_view)
            .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
        unsafe {
            ctx.device.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(ds)
                    .dst_binding(0)
                    .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                    .image_info(std::slice::from_ref(&ds_img))],
                &[],
            );
        }

        let entry_name = c"main";
        let dyn_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dyn_state = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);
        let viewport_state = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let multisampling = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);

        // 1. Chunk pipeline
        let cv = ctx.create_shader_module(CHUNK_VERT_SPV)?;
        let cf = ctx.create_shader_module(CHUNK_FRAG_SPV)?;
        let c_stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(cv)
                .name(entry_name),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(cf)
                .name(entry_name),
        ];
        let c_bind = vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(std::mem::size_of::<ChunkVertex>() as u32)
            .input_rate(vk::VertexInputRate::VERTEX);
        let c_attrs = [
            vk::VertexInputAttributeDescription::default()
                .location(0)
                .binding(0)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(0),
            vk::VertexInputAttributeDescription::default()
                .location(1)
                .binding(0)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(12),
            vk::VertexInputAttributeDescription::default()
                .location(2)
                .binding(0)
                .format(vk::Format::R32G32_SFLOAT)
                .offset(24),
            vk::VertexInputAttributeDescription::default()
                .location(3)
                .binding(0)
                .format(vk::Format::R32_UINT)
                .offset(32),
            vk::VertexInputAttributeDescription::default()
                .location(4)
                .binding(0)
                .format(vk::Format::R32_UINT)
                .offset(36),
        ];
        let c_vi = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(std::slice::from_ref(&c_bind))
            .vertex_attribute_descriptions(&c_attrs);
        let c_rast = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::BACK)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let c_depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(true)
            .depth_write_enable(true)
            .depth_compare_op(vk::CompareOp::LESS);
        let opaque_blend = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)
            .blend_enable(false);
        let c_blend = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(std::slice::from_ref(&opaque_blend));
        let c_push = vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
            .offset(0)
            .size(std::mem::size_of::<ChunkPushConstants>() as u32);
        let chunk_layout = unsafe {
            ctx.device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(std::slice::from_ref(&ds_layout))
                    .push_constant_ranges(std::slice::from_ref(&c_push)),
                None,
            )?
        };
        let chunk_pipe = unsafe {
            ctx.device
                .create_graphics_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::GraphicsPipelineCreateInfo::default()
                        .stages(&c_stages)
                        .vertex_input_state(&c_vi)
                        .input_assembly_state(&input_assembly)
                        .viewport_state(&viewport_state)
                        .rasterization_state(&c_rast)
                        .depth_stencil_state(&c_depth)
                        .multisample_state(&multisampling)
                        .color_blend_state(&c_blend)
                        .dynamic_state(&dyn_state)
                        .layout(chunk_layout)
                        .render_pass(render_pass)
                        .subpass(0)],
                    None,
                )
                .map_err(|(_, e)| e)?[0]
        };
        unsafe {
            ctx.device.destroy_shader_module(cv, None);
            ctx.device.destroy_shader_module(cf, None);
        }

        // 2. Entity pipeline (alpha blend + depth test)
        let ev = ctx.create_shader_module(ENTITY_VERT_SPV)?;
        let ef = ctx.create_shader_module(ENTITY_FRAG_SPV)?;
        let e_stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(ev)
                .name(entry_name),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(ef)
                .name(entry_name),
        ];
        let e_bind = vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(std::mem::size_of::<EntityVertex>() as u32)
            .input_rate(vk::VertexInputRate::VERTEX);
        let e_attrs = [
            vk::VertexInputAttributeDescription::default()
                .location(0)
                .binding(0)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(0),
            vk::VertexInputAttributeDescription::default()
                .location(1)
                .binding(0)
                .format(vk::Format::R32G32B32_SFLOAT)
                .offset(12),
            vk::VertexInputAttributeDescription::default()
                .location(2)
                .binding(0)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .offset(24),
        ];
        let e_vi = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(std::slice::from_ref(&e_bind))
            .vertex_attribute_descriptions(&e_attrs);
        let alpha_blend = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)
            .blend_enable(true)
            .src_color_blend_factor(vk::BlendFactor::SRC_ALPHA)
            .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
            .color_blend_op(vk::BlendOp::ADD)
            .src_alpha_blend_factor(vk::BlendFactor::ONE)
            .dst_alpha_blend_factor(vk::BlendFactor::ZERO)
            .alpha_blend_op(vk::BlendOp::ADD);
        let e_blend = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(std::slice::from_ref(&alpha_blend));
        let e_push = vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX)
            .offset(0)
            .size(std::mem::size_of::<EntityPushConstants>() as u32);
        let entity_layout = unsafe {
            ctx.device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .push_constant_ranges(std::slice::from_ref(&e_push)),
                None,
            )?
        };
        let entity_pipe = unsafe {
            ctx.device
                .create_graphics_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::GraphicsPipelineCreateInfo::default()
                        .stages(&e_stages)
                        .vertex_input_state(&e_vi)
                        .input_assembly_state(&input_assembly)
                        .viewport_state(&viewport_state)
                        .rasterization_state(&c_rast)
                        .depth_stencil_state(&c_depth)
                        .multisample_state(&multisampling)
                        .color_blend_state(&e_blend)
                        .dynamic_state(&dyn_state)
                        .layout(entity_layout)
                        .render_pass(render_pass)
                        .subpass(0)],
                    None,
                )
                .map_err(|(_, e)| e)?[0]
        };
        unsafe {
            ctx.device.destroy_shader_module(ev, None);
            ctx.device.destroy_shader_module(ef, None);
        }

        // 3. HUD pipeline (alpha blend, no depth test, no culling)
        let hv = ctx.create_shader_module(HUD_VERT_SPV)?;
        let hf = ctx.create_shader_module(HUD_FRAG_SPV)?;
        let h_stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(hv)
                .name(entry_name),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(hf)
                .name(entry_name),
        ];
        let h_bind = vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(std::mem::size_of::<HudVertex>() as u32)
            .input_rate(vk::VertexInputRate::VERTEX);
        let h_attrs = [
            vk::VertexInputAttributeDescription::default()
                .location(0)
                .binding(0)
                .format(vk::Format::R32G32_SFLOAT)
                .offset(0),
            vk::VertexInputAttributeDescription::default()
                .location(1)
                .binding(0)
                .format(vk::Format::R32G32B32A32_SFLOAT)
                .offset(8),
        ];
        let h_vi = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(std::slice::from_ref(&h_bind))
            .vertex_attribute_descriptions(&h_attrs);
        let h_rast = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .line_width(1.0);
        let h_depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(false)
            .depth_write_enable(false);
        let hud_layout = unsafe {
            ctx.device
                .create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)?
        };
        let hud_pipe = unsafe {
            ctx.device
                .create_graphics_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::GraphicsPipelineCreateInfo::default()
                        .stages(&h_stages)
                        .vertex_input_state(&h_vi)
                        .input_assembly_state(&input_assembly)
                        .viewport_state(&viewport_state)
                        .rasterization_state(&h_rast)
                        .depth_stencil_state(&h_depth)
                        .multisample_state(&multisampling)
                        .color_blend_state(&e_blend)
                        .dynamic_state(&dyn_state)
                        .layout(hud_layout)
                        .render_pass(render_pass)
                        .subpass(0)],
                    None,
                )
                .map_err(|(_, e)| e)?[0]
        };
        unsafe {
            ctx.device.destroy_shader_module(hv, None);
            ctx.device.destroy_shader_module(hf, None);
        }

        Ok(Self {
            render_pass,
            tex_image,
            tex_mem,
            tex_view,
            sampler,
            ds_layout,
            ds_pool,
            ds,
            chunk_layout,
            chunk_pipe,
            entity_layout,
            entity_pipe,
            hud_layout,
            hud_pipe,
        })
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn record_draw_commands(
        &self,
        ctx: &VulkanContext,
        cmd: vk::CommandBuffer,
        fb: vk::Framebuffer,
        extent: vk::Extent2D,
        sky_color: [f32; 4],
        view_proj: Mat4,
        sun_dir: Vec3,
        time: f32,
        chunks: &DynamicMeshBuf,
        entities: &DynamicMeshBuf,
        hud: &DynamicMeshBuf,
    ) -> Result<(), RenderError> {
        let clears = [
            vk::ClearValue {
                color: vk::ClearColorValue { float32: sky_color },
            },
            vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: 1.0,
                    stencil: 0,
                },
            },
        ];
        unsafe {
            ctx.device.cmd_begin_render_pass(
                cmd,
                &vk::RenderPassBeginInfo::default()
                    .render_pass(self.render_pass)
                    .framebuffer(fb)
                    .render_area(vk::Rect2D {
                        offset: vk::Offset2D { x: 0, y: 0 },
                        extent,
                    })
                    .clear_values(&clears),
                vk::SubpassContents::INLINE,
            );
            ctx.device.cmd_set_viewport(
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
            ctx.device.cmd_set_scissor(
                cmd,
                0,
                &[vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent,
                }],
            );

            if chunks.index_count > 0 {
                ctx.device
                    .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.chunk_pipe);
                ctx.device.cmd_bind_descriptor_sets(
                    cmd,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.chunk_layout,
                    0,
                    &[self.ds],
                    &[],
                );
                let pc = ChunkPushConstants {
                    view_proj: view_proj.to_cols_array(),
                    sun_dir_time: [sun_dir.x, sun_dir.y, sun_dir.z, time],
                    fog_color_dist: [sky_color[0], sky_color[1], sky_color[2], 72.0],
                };
                ctx.device.cmd_push_constants(
                    cmd,
                    self.chunk_layout,
                    vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                    0,
                    bytemuck::bytes_of(&pc),
                );
                ctx.device
                    .cmd_bind_vertex_buffers(cmd, 0, &[chunks.vb], &[0]);
                ctx.device
                    .cmd_bind_index_buffer(cmd, chunks.ib, 0, vk::IndexType::UINT32);
                ctx.device
                    .cmd_draw_indexed(cmd, chunks.index_count, 1, 0, 0, 0);
            }

            if entities.index_count > 0 {
                ctx.device.cmd_bind_pipeline(
                    cmd,
                    vk::PipelineBindPoint::GRAPHICS,
                    self.entity_pipe,
                );
                let epc = EntityPushConstants {
                    view_proj: view_proj.to_cols_array(),
                    sun_dir: [sun_dir.x, sun_dir.y, sun_dir.z, 0.0],
                };
                ctx.device.cmd_push_constants(
                    cmd,
                    self.entity_layout,
                    vk::ShaderStageFlags::VERTEX,
                    0,
                    bytemuck::bytes_of(&epc),
                );
                ctx.device
                    .cmd_bind_vertex_buffers(cmd, 0, &[entities.vb], &[0]);
                ctx.device
                    .cmd_bind_index_buffer(cmd, entities.ib, 0, vk::IndexType::UINT32);
                ctx.device
                    .cmd_draw_indexed(cmd, entities.index_count, 1, 0, 0, 0);
            }

            if hud.index_count > 0 {
                ctx.device
                    .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.hud_pipe);
                ctx.device.cmd_bind_vertex_buffers(cmd, 0, &[hud.vb], &[0]);
                ctx.device
                    .cmd_bind_index_buffer(cmd, hud.ib, 0, vk::IndexType::UINT32);
                ctx.device
                    .cmd_draw_indexed(cmd, hud.index_count, 1, 0, 0, 0);
            }

            ctx.device.cmd_end_render_pass(cmd);
        }
        Ok(())
    }

    fn destroy(&self, ctx: &VulkanContext) {
        unsafe {
            ctx.device.destroy_pipeline(self.hud_pipe, None);
            ctx.device.destroy_pipeline_layout(self.hud_layout, None);
            ctx.device.destroy_pipeline(self.entity_pipe, None);
            ctx.device.destroy_pipeline_layout(self.entity_layout, None);
            ctx.device.destroy_pipeline(self.chunk_pipe, None);
            ctx.device.destroy_pipeline_layout(self.chunk_layout, None);
            ctx.device.destroy_descriptor_pool(self.ds_pool, None);
            ctx.device
                .destroy_descriptor_set_layout(self.ds_layout, None);
            ctx.device.destroy_sampler(self.sampler, None);
            ctx.device.destroy_image_view(self.tex_view, None);
            ctx.device.destroy_image(self.tex_image, None);
            ctx.device.free_memory(self.tex_mem, None);
            ctx.device.destroy_render_pass(self.render_pass, None);
        }
    }
}

/// Live swapchain renderer for Android & desktop: chunks + animated creatures + first-person hand + 2D touch HUD.
pub struct GameSurfaceRenderer {
    surface_loader: ash::khr::surface::Instance,
    surface: vk::SurfaceKHR,
    swapchain_loader: ash::khr::swapchain::Device,
    swapchain: vk::SwapchainKHR,
    pub extent: vk::Extent2D,
    format: vk::Format,
    depth_format: vk::Format,
    images: Vec<vk::Image>,
    views: Vec<vk::ImageView>,
    depth_image: vk::Image,
    depth_mem: vk::DeviceMemory,
    depth_view: vk::ImageView,
    framebuffers: Vec<vk::Framebuffer>,
    pipes: SharedGamePipelines,
    chunks_buf: DynamicMeshBuf,
    entities_buf: DynamicMeshBuf,
    hud_buf: DynamicMeshBuf,
    cmd_buffers: Vec<vk::CommandBuffer>,
    image_available: vk::Semaphore,
    render_finished: vk::Semaphore,
    in_flight: vk::Fence,
}

impl GameSurfaceRenderer {
    pub fn new(
        ctx: &VulkanContext,
        surface: vk::SurfaceKHR,
        desired_width: u32,
        desired_height: u32,
    ) -> Result<Self, RenderError> {
        let surface_loader = ash::khr::surface::Instance::new(&ctx.entry, &ctx.instance);
        let swapchain_loader = ash::khr::swapchain::Device::new(&ctx.instance, &ctx.device);
        let depth_format = find_depth_format(ctx);

        let (swapchain, extent, format, images, views) = Self::create_swapchain(
            ctx,
            &surface_loader,
            &swapchain_loader,
            surface,
            desired_width,
            desired_height,
            vk::SwapchainKHR::null(),
        )?;
        let (depth_image, depth_mem, depth_view) = Self::create_depth(ctx, depth_format, extent)?;
        let pipes =
            SharedGamePipelines::new(ctx, format, depth_format, vk::ImageLayout::PRESENT_SRC_KHR)?;
        let framebuffers =
            Self::create_framebuffers(ctx, &views, depth_view, pipes.render_pass, extent)?;

        let chunks_buf = DynamicMeshBuf::new(ctx, 1024 * 1024, 512 * 1024)?;
        let entities_buf = DynamicMeshBuf::new(ctx, 128 * 1024, 64 * 1024)?;
        let hud_buf = DynamicMeshBuf::new(ctx, 128 * 1024, 64 * 1024)?;

        let cmd_buffers = unsafe {
            ctx.device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(ctx.command_pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(framebuffers.len() as u32),
            )?
        };
        let sem_info = vk::SemaphoreCreateInfo::default();
        let fence_info = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);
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
            depth_format,
            images,
            views,
            depth_image,
            depth_mem,
            depth_view,
            framebuffers,
            pipes,
            chunks_buf,
            entities_buf,
            hud_buf,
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
        let caps = unsafe {
            surface_loader.get_physical_device_surface_capabilities(ctx.physical_device, surface)?
        };
        let formats = unsafe {
            surface_loader.get_physical_device_surface_formats(ctx.physical_device, surface)?
        };
        let sf = formats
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
        let pre_transform = if caps
            .supported_transforms
            .contains(vk::SurfaceTransformFlagsKHR::IDENTITY)
        {
            vk::SurfaceTransformFlagsKHR::IDENTITY
        } else {
            caps.current_transform
        };
        let swapchain = unsafe {
            swapchain_loader.create_swapchain(
                &vk::SwapchainCreateInfoKHR::default()
                    .surface(surface)
                    .min_image_count(image_count)
                    .image_format(sf.format)
                    .image_color_space(sf.color_space)
                    .image_extent(extent)
                    .image_array_layers(1)
                    .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
                    .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .pre_transform(pre_transform)
                    .composite_alpha(vk::CompositeAlphaFlagsKHR::OPAQUE)
                    .present_mode(vk::PresentModeKHR::FIFO)
                    .clipped(true)
                    .old_swapchain(old_swapchain),
                None,
            )?
        };
        let images = unsafe { swapchain_loader.get_swapchain_images(swapchain)? };
        let mut views = Vec::with_capacity(images.len());
        for &img in &images {
            let v = unsafe {
                ctx.device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(img)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(sf.format)
                        .subresource_range(vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: 1,
                        }),
                    None,
                )?
            };
            views.push(v);
        }
        Ok((swapchain, extent, sf.format, images, views))
    }

    fn create_depth(
        ctx: &VulkanContext,
        depth_format: vk::Format,
        extent: vk::Extent2D,
    ) -> Result<(vk::Image, vk::DeviceMemory, vk::ImageView), RenderError> {
        let img = unsafe {
            ctx.device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(depth_format)
                    .extent(vk::Extent3D {
                        width: extent.width.max(1),
                        height: extent.height.max(1),
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            )?
        };
        let req = unsafe { ctx.device.get_image_memory_requirements(img) };
        let mt =
            ctx.find_memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        let mem = unsafe {
            ctx.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(mt),
                None,
            )?
        };
        unsafe { ctx.device.bind_image_memory(img, mem, 0)? };
        let view = unsafe {
            ctx.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(img)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(depth_format)
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: vk::ImageAspectFlags::DEPTH,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    }),
                None,
            )?
        };
        Ok((img, mem, view))
    }

    fn create_framebuffers(
        ctx: &VulkanContext,
        views: &[vk::ImageView],
        depth_view: vk::ImageView,
        render_pass: vk::RenderPass,
        extent: vk::Extent2D,
    ) -> Result<Vec<vk::Framebuffer>, RenderError> {
        let mut fbs = Vec::with_capacity(views.len());
        for &view in views {
            fbs.push(unsafe {
                ctx.device.create_framebuffer(
                    &vk::FramebufferCreateInfo::default()
                        .render_pass(render_pass)
                        .attachments(&[view, depth_view])
                        .width(extent.width)
                        .height(extent.height)
                        .layers(1),
                    None,
                )?
            });
        }
        Ok(fbs)
    }

    pub fn update_chunks(
        &mut self,
        ctx: &VulkanContext,
        verts: &[ChunkVertex],
        indices: &[u32],
    ) -> Result<(), RenderError> {
        unsafe {
            ctx.device
                .wait_for_fences(&[self.in_flight], true, u64::MAX)?;
        }
        self.chunks_buf.upload(ctx, verts, indices)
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
        unsafe {
            ctx.device.device_wait_idle()?;
            for &fb in &self.framebuffers {
                ctx.device.destroy_framebuffer(fb, None);
            }
            for &v in &self.views {
                ctx.device.destroy_image_view(v, None);
            }
            ctx.device.destroy_image_view(self.depth_view, None);
            ctx.device.destroy_image(self.depth_image, None);
            ctx.device.free_memory(self.depth_mem, None);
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
        unsafe {
            self.swapchain_loader.destroy_swapchain(old_sc, None);
        }
        let (depth_image, depth_mem, depth_view) =
            Self::create_depth(ctx, self.depth_format, extent)?;
        self.swapchain = sc;
        self.extent = extent;
        self.format = format;
        self.images = images;
        self.views = views;
        self.depth_image = depth_image;
        self.depth_mem = depth_mem;
        self.depth_view = depth_view;
        self.framebuffers = Self::create_framebuffers(
            ctx,
            &self.views,
            self.depth_view,
            self.pipes.render_pass,
            extent,
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_frame(
        &mut self,
        ctx: &VulkanContext,
        eye: Vec3,
        target: Vec3,
        sky_color: [f32; 4],
        sun_dir: Vec3,
        time: f32,
        entity_verts: &[EntityVertex],
        entity_indices: &[u32],
        hud_verts: &[HudVertex],
        hud_indices: &[u32],
    ) -> Result<bool, RenderError> {
        unsafe {
            ctx.device
                .wait_for_fences(&[self.in_flight], true, u64::MAX)?;
        }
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

        self.entities_buf
            .upload(ctx, entity_verts, entity_indices)?;
        self.hud_buf.upload(ctx, hud_verts, hud_indices)?;

        let cmd = self.cmd_buffers[img_idx as usize];
        let fb = self.framebuffers[img_idx as usize];
        let extent = self.extent;

        let mut proj = Mat4::perspective_rh(
            68.0f32.to_radians(),
            extent.width as f32 / extent.height.max(1) as f32,
            0.1,
            256.0,
        );
        proj.y_axis = Vec4::new(proj.y_axis.x, -proj.y_axis.y, proj.y_axis.z, proj.y_axis.w);
        let view_proj = proj * Mat4::look_at_rh(eye, target, Vec3::Y);

        unsafe {
            ctx.device
                .reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty())?;
            ctx.device.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            self.pipes.record_draw_commands(
                ctx,
                cmd,
                fb,
                extent,
                sky_color,
                view_proj,
                sun_dir,
                time,
                &self.chunks_buf,
                &self.entities_buf,
                &self.hud_buf,
            )?;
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
        unsafe {
            ctx.device
                .queue_submit(ctx.graphics_queue, &[submit], self.in_flight)?;
        }
        let present_info = vk::PresentInfoKHR::default()
            .wait_semaphores(&sig_sems)
            .swapchains(std::slice::from_ref(&self.swapchain))
            .image_indices(std::slice::from_ref(&img_idx));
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
        unsafe {
            let _ = ctx.device.device_wait_idle();
            ctx.device.destroy_fence(self.in_flight, None);
            ctx.device.destroy_semaphore(self.render_finished, None);
            ctx.device.destroy_semaphore(self.image_available, None);
            ctx.device
                .free_command_buffers(ctx.command_pool, &self.cmd_buffers);
            self.hud_buf.destroy(ctx);
            self.entities_buf.destroy(ctx);
            self.chunks_buf.destroy(ctx);
            self.pipes.destroy(ctx);
            for fb in self.framebuffers {
                ctx.device.destroy_framebuffer(fb, None);
            }
            for v in self.views {
                ctx.device.destroy_image_view(v, None);
            }
            ctx.device.destroy_image_view(self.depth_view, None);
            ctx.device.destroy_image(self.depth_image, None);
            ctx.device.free_memory(self.depth_mem, None);
            self.swapchain_loader
                .destroy_swapchain(self.swapchain, None);
            self.surface_loader.destroy_surface(self.surface, None);
        }
    }
}

/// Offscreen full-game render (chunks + entities + hand + 2D HUD) for desktop-testbed verification.
#[allow(clippy::too_many_arguments)]
pub fn render_offscreen_game(
    ctx: &VulkanContext,
    width: u32,
    height: u32,
    eye: Vec3,
    target: Vec3,
    chunk_verts: &[ChunkVertex],
    chunk_indices: &[u32],
    entity_verts: &[EntityVertex],
    entity_indices: &[u32],
    hud_verts: &[HudVertex],
    hud_indices: &[u32],
) -> Result<Vec<u8>, RenderError> {
    let color_format = vk::Format::R8G8B8A8_UNORM;
    let depth_format = find_depth_format(ctx);
    let extent = vk::Extent2D { width, height };
    let pipes = SharedGamePipelines::new(
        ctx,
        color_format,
        depth_format,
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
    )?;

    let create_rt = |fmt: vk::Format,
                     usage: vk::ImageUsageFlags,
                     aspect: vk::ImageAspectFlags|
     -> Result<(vk::Image, vk::DeviceMemory, vk::ImageView), RenderError> {
        let img = unsafe {
            ctx.device.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(fmt)
                    .extent(vk::Extent3D {
                        width,
                        height,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            )?
        };
        let req = unsafe { ctx.device.get_image_memory_requirements(img) };
        let mt =
            ctx.find_memory_type(req.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
        let mem = unsafe {
            ctx.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(req.size)
                    .memory_type_index(mt),
                None,
            )?
        };
        unsafe { ctx.device.bind_image_memory(img, mem, 0)? };
        let view = unsafe {
            ctx.device.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(img)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(fmt)
                    .subresource_range(vk::ImageSubresourceRange {
                        aspect_mask: aspect,
                        base_mip_level: 0,
                        level_count: 1,
                        base_array_layer: 0,
                        layer_count: 1,
                    }),
                None,
            )?
        };
        Ok((img, mem, view))
    };

    let (color_img, color_mem, color_view) = create_rt(
        color_format,
        vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        vk::ImageAspectFlags::COLOR,
    )?;
    let (depth_img, depth_mem, depth_view) = create_rt(
        depth_format,
        vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
        vk::ImageAspectFlags::DEPTH,
    )?;
    let fb = unsafe {
        ctx.device.create_framebuffer(
            &vk::FramebufferCreateInfo::default()
                .render_pass(pipes.render_pass)
                .attachments(&[color_view, depth_view])
                .width(width)
                .height(height)
                .layers(1),
            None,
        )?
    };

    let mut chunks_buf = DynamicMeshBuf::new(ctx, 1024 * 1024, 512 * 1024)?;
    let mut entities_buf = DynamicMeshBuf::new(ctx, 128 * 1024, 64 * 1024)?;
    let mut hud_buf = DynamicMeshBuf::new(ctx, 128 * 1024, 64 * 1024)?;
    chunks_buf.upload(ctx, chunk_verts, chunk_indices)?;
    entities_buf.upload(ctx, entity_verts, entity_indices)?;
    hud_buf.upload(ctx, hud_verts, hud_indices)?;

    let byte_size = (width as u64) * (height as u64) * 4;
    let (read_buf, read_mem) =
        create_host_buf(ctx, byte_size, vk::BufferUsageFlags::TRANSFER_DST, &[])?;

    let mut proj = Mat4::perspective_rh(
        68.0f32.to_radians(),
        width as f32 / height as f32,
        0.1,
        256.0,
    );
    proj.y_axis = Vec4::new(proj.y_axis.x, -proj.y_axis.y, proj.y_axis.z, proj.y_axis.w);
    let view_proj = proj * Mat4::look_at_rh(eye, target, Vec3::Y);

    let cmd = unsafe {
        ctx.device.allocate_command_buffers(
            &vk::CommandBufferAllocateInfo::default()
                .command_pool(ctx.command_pool)
                .level(vk::CommandBufferLevel::PRIMARY)
                .command_buffer_count(1),
        )?[0]
    };
    unsafe {
        ctx.device.begin_command_buffer(
            cmd,
            &vk::CommandBufferBeginInfo::default()
                .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
        )?;
        pipes.record_draw_commands(
            ctx,
            cmd,
            fb,
            extent,
            [0.54, 0.76, 0.94, 1.0],
            view_proj,
            Vec3::new(0.45, 0.82, 0.35),
            0.25,
            &chunks_buf,
            &entities_buf,
            &hud_buf,
        )?;
        ctx.device.cmd_copy_image_to_buffer(
            cmd,
            color_img,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
            read_buf,
            &[vk::BufferImageCopy::default()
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
                })],
        );
        ctx.device.end_command_buffer(cmd)?;
        let f = ctx
            .device
            .create_fence(&vk::FenceCreateInfo::default(), None)?;
        ctx.device.queue_submit(
            ctx.graphics_queue,
            &[vk::SubmitInfo::default().command_buffers(&[cmd])],
            f,
        )?;
        ctx.device.wait_for_fences(&[f], true, u64::MAX)?;
        ctx.device.destroy_fence(f, None);
        ctx.device.free_command_buffers(ctx.command_pool, &[cmd]);
    }

    let mut pixels = vec![0u8; byte_size as usize];
    unsafe {
        let p = ctx
            .device
            .map_memory(read_mem, 0, byte_size, vk::MemoryMapFlags::empty())?;
        std::ptr::copy_nonoverlapping(p as *const u8, pixels.as_mut_ptr(), byte_size as usize);
        ctx.device.unmap_memory(read_mem);

        ctx.device.destroy_buffer(read_buf, None);
        ctx.device.free_memory(read_mem, None);
        hud_buf.destroy(ctx);
        entities_buf.destroy(ctx);
        chunks_buf.destroy(ctx);
        ctx.device.destroy_framebuffer(fb, None);
        ctx.device.destroy_image_view(depth_view, None);
        ctx.device.destroy_image(depth_img, None);
        ctx.device.free_memory(depth_mem, None);
        ctx.device.destroy_image_view(color_view, None);
        ctx.device.destroy_image(color_img, None);
        ctx.device.free_memory(color_mem, None);
        pipes.destroy(ctx);
    }

    Ok(pixels)
}
