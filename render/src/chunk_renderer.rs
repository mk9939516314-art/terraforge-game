use crate::mesher::ChunkVertex;
use crate::vulkan_ctx::{RenderError, VulkanContext};
use ash::vk;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use terraforge_data::textures::{TEX_SIZE, TextureLayer, generate_core_texture_array};

pub const CHUNK_VERT_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/chunk.vert.spv"));
pub const CHUNK_FRAG_SPV: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/chunk.frag.spv"));

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ChunkPushConstants {
    pub view_proj: [f32; 16],
    pub sun_dir_time: [f32; 4],
    pub fog_color_dist: [f32; 4],
}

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

/// Renders greedy-meshed 3D voxel chunks to an offscreen RGBA8 image with Vulkan 1.1,
/// mipmapped texture array, depth buffer, AO, and fog.
pub fn render_offscreen_chunks(
    ctx: &VulkanContext,
    width: u32,
    height: u32,
    vertices: &[ChunkVertex],
    indices: &[u32],
    eye: Vec3,
    target: Vec3,
) -> Result<Vec<u8>, RenderError> {
    let color_format = vk::Format::R8G8B8A8_UNORM;
    let depth_format = find_depth_format(ctx);
    let layers = TextureLayer::Count as u32;
    let mip_levels = 5u32; // 16 -> 8 -> 4 -> 2 -> 1

    // 1. Create mipmapped 2D texture array
    let tex_data = generate_core_texture_array();
    let tex_img_info = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(vk::Format::R8G8B8A8_UNORM)
        .extent(vk::Extent3D {
            width: TEX_SIZE as u32,
            height: TEX_SIZE as u32,
            depth: 1,
        })
        .mip_levels(mip_levels)
        .array_layers(layers)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(
            vk::ImageUsageFlags::TRANSFER_SRC
                | vk::ImageUsageFlags::TRANSFER_DST
                | vk::ImageUsageFlags::SAMPLED,
        )
        .initial_layout(vk::ImageLayout::UNDEFINED);

    // SAFETY: device is valid.
    let tex_image = unsafe { ctx.device.create_image(&tex_img_info, None)? };
    let tex_reqs = unsafe { ctx.device.get_image_memory_requirements(tex_image) };
    let tex_mem_type = ctx.find_memory_type(
        tex_reqs.memory_type_bits,
        vk::MemoryPropertyFlags::DEVICE_LOCAL,
    )?;
    let tex_alloc = vk::MemoryAllocateInfo::default()
        .allocation_size(tex_reqs.size)
        .memory_type_index(tex_mem_type);
    let tex_mem = unsafe { ctx.device.allocate_memory(&tex_alloc, None)? };
    unsafe { ctx.device.bind_image_memory(tex_image, tex_mem, 0)? };

    // Staging buffer for texture upload
    let tex_stage_info = vk::BufferCreateInfo::default()
        .size(tex_data.len() as u64)
        .usage(vk::BufferUsageFlags::TRANSFER_SRC)
        .sharing_mode(vk::SharingMode::EXCLUSIVE);
    let tex_stage = unsafe { ctx.device.create_buffer(&tex_stage_info, None)? };
    let ts_reqs = unsafe { ctx.device.get_buffer_memory_requirements(tex_stage) };
    let ts_type = ctx.find_memory_type(
        ts_reqs.memory_type_bits,
        vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
    )?;
    let ts_mem = unsafe {
        ctx.device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(ts_reqs.size)
                .memory_type_index(ts_type),
            None,
        )?
    };
    unsafe {
        ctx.device.bind_buffer_memory(tex_stage, ts_mem, 0)?;
        let ptr = ctx.device.map_memory(
            ts_mem,
            0,
            tex_data.len() as u64,
            vk::MemoryMapFlags::empty(),
        )?;
        std::ptr::copy_nonoverlapping(tex_data.as_ptr(), ptr as *mut u8, tex_data.len());
        ctx.device.unmap_memory(ts_mem);
    }

    // Vertex & index buffers (host visible for simplicity in offscreen testbed)
    let vb_size = std::mem::size_of_val(vertices).max(4) as u64;
    let ib_size = std::mem::size_of_val(indices).max(4) as u64;
    let create_host_buf = |size: u64,
                           usage: vk::BufferUsageFlags,
                           bytes: &[u8]|
     -> Result<(vk::Buffer, vk::DeviceMemory), RenderError> {
        let info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: device is valid.
        let buf = unsafe { ctx.device.create_buffer(&info, None)? };
        let reqs = unsafe { ctx.device.get_buffer_memory_requirements(buf) };
        let mt = ctx.find_memory_type(
            reqs.memory_type_bits,
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
        )?;
        let mem = unsafe {
            ctx.device.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(reqs.size)
                    .memory_type_index(mt),
                None,
            )?
        };
        unsafe {
            ctx.device.bind_buffer_memory(buf, mem, 0)?;
            if !bytes.is_empty() {
                let p = ctx.device.map_memory(
                    mem,
                    0,
                    bytes.len() as u64,
                    vk::MemoryMapFlags::empty(),
                )?;
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), p as *mut u8, bytes.len());
                ctx.device.unmap_memory(mem);
            }
        }
        Ok((buf, mem))
    };

    let (vb, vb_mem) = create_host_buf(
        vb_size,
        vk::BufferUsageFlags::VERTEX_BUFFER,
        bytemuck::cast_slice(vertices),
    )?;
    let (ib, ib_mem) = create_host_buf(
        ib_size,
        vk::BufferUsageFlags::INDEX_BUFFER,
        bytemuck::cast_slice(indices),
    )?;

    // Upload texture mip 0 and generate mipmaps via blit
    let cmd_alloc = vk::CommandBufferAllocateInfo::default()
        .command_pool(ctx.command_pool)
        .level(vk::CommandBufferLevel::PRIMARY)
        .command_buffer_count(1);
    let upload_cmd = unsafe { ctx.device.allocate_command_buffers(&cmd_alloc)?[0] };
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
            .src_access_mask(vk::AccessFlags::empty())
            .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: mip_levels,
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

        let copy = vk::BufferImageCopy::default()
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
            });
        ctx.device.cmd_copy_buffer_to_image(
            upload_cmd,
            tex_stage,
            tex_image,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &[copy],
        );

        let mut mip_w = TEX_SIZE as i32;
        let mut mip_h = TEX_SIZE as i32;
        for m in 1..mip_levels {
            let barrier_prev = vk::ImageMemoryBarrier::default()
                .image(tex_image)
                .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::TRANSFER_READ)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: m - 1,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: layers,
                });
            ctx.device.cmd_pipeline_barrier(
                upload_cmd,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier_prev],
            );

            let next_w = (mip_w / 2).max(1);
            let next_h = (mip_h / 2).max(1);
            let blit = vk::ImageBlit::default()
                .src_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: m - 1,
                    base_array_layer: 0,
                    layer_count: layers,
                })
                .src_offsets([
                    vk::Offset3D { x: 0, y: 0, z: 0 },
                    vk::Offset3D {
                        x: mip_w,
                        y: mip_h,
                        z: 1,
                    },
                ])
                .dst_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: m,
                    base_array_layer: 0,
                    layer_count: layers,
                })
                .dst_offsets([
                    vk::Offset3D { x: 0, y: 0, z: 0 },
                    vk::Offset3D {
                        x: next_w,
                        y: next_h,
                        z: 1,
                    },
                ]);
            ctx.device.cmd_blit_image(
                upload_cmd,
                tex_image,
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                tex_image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[blit],
                vk::Filter::LINEAR,
            );

            let to_read = vk::ImageMemoryBarrier::default()
                .image(tex_image)
                .old_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
                .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
                .src_access_mask(vk::AccessFlags::TRANSFER_READ)
                .dst_access_mask(vk::AccessFlags::SHADER_READ)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    base_mip_level: m - 1,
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
            mip_w = next_w;
            mip_h = next_h;
        }

        let last_to_read = vk::ImageMemoryBarrier::default()
            .image(tex_image)
            .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
            .new_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL)
            .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
            .dst_access_mask(vk::AccessFlags::SHADER_READ)
            .subresource_range(vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: mip_levels - 1,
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
            &[last_to_read],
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
                    level_count: mip_levels,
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
                .mipmap_mode(vk::SamplerMipmapMode::LINEAR)
                .address_mode_u(vk::SamplerAddressMode::REPEAT)
                .address_mode_v(vk::SamplerAddressMode::REPEAT)
                .address_mode_w(vk::SamplerAddressMode::CLAMP_TO_EDGE)
                .min_lod(0.0)
                .max_lod(mip_levels as f32),
            None,
        )?
    };

    // Descriptor set
    let binding = vk::DescriptorSetLayoutBinding::default()
        .binding(0)
        .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
        .descriptor_count(1)
        .stage_flags(vk::ShaderStageFlags::FRAGMENT);
    let ds_layout = unsafe {
        ctx.device.create_descriptor_set_layout(
            &vk::DescriptorSetLayoutCreateInfo::default().bindings(std::slice::from_ref(&binding)),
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
    let img_info = vk::DescriptorImageInfo::default()
        .sampler(sampler)
        .image_view(tex_view)
        .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL);
    unsafe {
        ctx.device.update_descriptor_sets(
            &[vk::WriteDescriptorSet::default()
                .dst_set(ds)
                .dst_binding(0)
                .descriptor_type(vk::DescriptorType::COMBINED_IMAGE_SAMPLER)
                .image_info(std::slice::from_ref(&img_info))],
            &[],
        );
    }

    // Color & Depth render targets
    let create_rt_img = |fmt: vk::Format,
                         usage: vk::ImageUsageFlags,
                         aspect: vk::ImageAspectFlags|
     -> Result<(vk::Image, vk::DeviceMemory, vk::ImageView), RenderError> {
        let info = vk::ImageCreateInfo::default()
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
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let img = unsafe { ctx.device.create_image(&info, None)? };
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

    let (color_img, color_mem, color_view) = create_rt_img(
        color_format,
        vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC,
        vk::ImageAspectFlags::COLOR,
    )?;
    let (depth_img, depth_mem, depth_view) = create_rt_img(
        depth_format,
        vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
        vk::ImageAspectFlags::DEPTH,
    )?;

    let attachments = [
        vk::AttachmentDescription::default()
            .format(color_format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL),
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
    let rp = unsafe {
        ctx.device.create_render_pass(
            &vk::RenderPassCreateInfo::default()
                .attachments(&attachments)
                .subpasses(std::slice::from_ref(&subpass))
                .dependencies(std::slice::from_ref(&dep)),
            None,
        )?
    };
    let fb = unsafe {
        ctx.device.create_framebuffer(
            &vk::FramebufferCreateInfo::default()
                .render_pass(rp)
                .attachments(&[color_view, depth_view])
                .width(width)
                .height(height)
                .layers(1),
            None,
        )?
    };

    // Graphics pipeline
    let vert_mod = ctx.create_shader_module(CHUNK_VERT_SPV)?;
    let frag_mod = ctx.create_shader_module(CHUNK_FRAG_SPV)?;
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

    let binding_desc = vk::VertexInputBindingDescription::default()
        .binding(0)
        .stride(std::mem::size_of::<ChunkVertex>() as u32)
        .input_rate(vk::VertexInputRate::VERTEX);
    let attr_descs = [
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
    let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
        .vertex_binding_descriptions(std::slice::from_ref(&binding_desc))
        .vertex_attribute_descriptions(&attr_descs);
    let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
        .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
    let viewport_state = vk::PipelineViewportStateCreateInfo::default()
        .viewport_count(1)
        .scissor_count(1);
    let rasterizer = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::BACK)
        .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
        .line_width(1.0);
    let depth_stencil = vk::PipelineDepthStencilStateCreateInfo::default()
        .depth_test_enable(true)
        .depth_write_enable(true)
        .depth_compare_op(vk::CompareOp::LESS);
    let multisampling = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);
    let blend_att = vk::PipelineColorBlendAttachmentState::default()
        .color_write_mask(vk::ColorComponentFlags::RGBA)
        .blend_enable(false);
    let color_blending = vk::PipelineColorBlendStateCreateInfo::default()
        .attachments(std::slice::from_ref(&blend_att));
    let dyn_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
    let dyn_state = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);

    let push_range = vk::PushConstantRange::default()
        .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
        .offset(0)
        .size(std::mem::size_of::<ChunkPushConstants>() as u32);
    let pipe_layout = unsafe {
        ctx.device.create_pipeline_layout(
            &vk::PipelineLayoutCreateInfo::default()
                .set_layouts(std::slice::from_ref(&ds_layout))
                .push_constant_ranges(std::slice::from_ref(&push_range)),
            None,
        )?
    };
    let pipeline = unsafe {
        ctx.device
            .create_graphics_pipelines(
                vk::PipelineCache::null(),
                &[vk::GraphicsPipelineCreateInfo::default()
                    .stages(&stages)
                    .vertex_input_state(&vertex_input)
                    .input_assembly_state(&input_assembly)
                    .viewport_state(&viewport_state)
                    .rasterization_state(&rasterizer)
                    .depth_stencil_state(&depth_stencil)
                    .multisample_state(&multisampling)
                    .color_blend_state(&color_blending)
                    .dynamic_state(&dyn_state)
                    .layout(pipe_layout)
                    .render_pass(rp)
                    .subpass(0)],
                None,
            )
            .map_err(|(_, e)| e)?[0]
    };
    unsafe {
        ctx.device.destroy_shader_module(vert_mod, None);
        ctx.device.destroy_shader_module(frag_mod, None);
    }

    // Staging buffer for readback
    let byte_size = (width as u64) * (height as u64) * 4;
    let (read_buf, read_mem) = create_host_buf(byte_size, vk::BufferUsageFlags::TRANSFER_DST, &[])?;

    // Build Vulkan-clipped perspective view_proj (Y-down clip space)
    let mut proj = Mat4::perspective_rh(
        65.0f32.to_radians(),
        width as f32 / height as f32,
        0.1,
        256.0,
    );
    proj.y_axis = Vec4::new(proj.y_axis.x, -proj.y_axis.y, proj.y_axis.z, proj.y_axis.w);
    let view = Mat4::look_at_rh(eye, target, Vec3::Y);
    let view_proj = proj * view;

    let cmd = unsafe { ctx.device.allocate_command_buffers(&cmd_alloc)?[0] };
    unsafe {
        ctx.device.begin_command_buffer(
            cmd,
            &vk::CommandBufferBeginInfo::default()
                .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
        )?;
        let clears = [
            vk::ClearValue {
                color: vk::ClearColorValue {
                    float32: [0.54, 0.76, 0.94, 1.0], // Clear morning sky
                },
            },
            vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: 1.0,
                    stencil: 0,
                },
            },
        ];
        ctx.device.cmd_begin_render_pass(
            cmd,
            &vk::RenderPassBeginInfo::default()
                .render_pass(rp)
                .framebuffer(fb)
                .render_area(vk::Rect2D {
                    offset: vk::Offset2D { x: 0, y: 0 },
                    extent: vk::Extent2D { width, height },
                })
                .clear_values(&clears),
            vk::SubpassContents::INLINE,
        );
        ctx.device
            .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, pipeline);
        ctx.device.cmd_set_viewport(
            cmd,
            0,
            &[vk::Viewport {
                x: 0.0,
                y: 0.0,
                width: width as f32,
                height: height as f32,
                min_depth: 0.0,
                max_depth: 1.0,
            }],
        );
        ctx.device.cmd_set_scissor(
            cmd,
            0,
            &[vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: vk::Extent2D { width, height },
            }],
        );
        ctx.device.cmd_bind_descriptor_sets(
            cmd,
            vk::PipelineBindPoint::GRAPHICS,
            pipe_layout,
            0,
            &[ds],
            &[],
        );
        let pc = ChunkPushConstants {
            view_proj: view_proj.to_cols_array(),
            sun_dir_time: [0.45, 0.82, 0.35, 0.25],
            fog_color_dist: [0.68, 0.84, 0.96, 84.0],
        };
        ctx.device.cmd_push_constants(
            cmd,
            pipe_layout,
            vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
            0,
            bytemuck::bytes_of(&pc),
        );
        if !indices.is_empty() {
            ctx.device.cmd_bind_vertex_buffers(cmd, 0, &[vb], &[0]);
            ctx.device
                .cmd_bind_index_buffer(cmd, ib, 0, vk::IndexType::UINT32);
            ctx.device
                .cmd_draw_indexed(cmd, indices.len() as u32, 1, 0, 0, 0);
        }
        ctx.device.cmd_end_render_pass(cmd);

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

        let fence = ctx
            .device
            .create_fence(&vk::FenceCreateInfo::default(), None)?;
        ctx.device.queue_submit(
            ctx.graphics_queue,
            &[vk::SubmitInfo::default().command_buffers(&[cmd])],
            fence,
        )?;
        ctx.device.wait_for_fences(&[fence], true, u64::MAX)?;
        ctx.device.destroy_fence(fence, None);
        ctx.device.free_command_buffers(ctx.command_pool, &[cmd]);
    }

    let mut pixels = vec![0u8; byte_size as usize];
    unsafe {
        let p = ctx
            .device
            .map_memory(read_mem, 0, byte_size, vk::MemoryMapFlags::empty())?;
        std::ptr::copy_nonoverlapping(p as *const u8, pixels.as_mut_ptr(), byte_size as usize);
        ctx.device.unmap_memory(read_mem);
    }

    // Cleanup
    unsafe {
        ctx.device.destroy_buffer(read_buf, None);
        ctx.device.free_memory(read_mem, None);
        ctx.device.destroy_pipeline(pipeline, None);
        ctx.device.destroy_pipeline_layout(pipe_layout, None);
        ctx.device.destroy_framebuffer(fb, None);
        ctx.device.destroy_render_pass(rp, None);
        ctx.device.destroy_image_view(depth_view, None);
        ctx.device.destroy_image(depth_img, None);
        ctx.device.free_memory(depth_mem, None);
        ctx.device.destroy_image_view(color_view, None);
        ctx.device.destroy_image(color_img, None);
        ctx.device.free_memory(color_mem, None);
        ctx.device.destroy_descriptor_pool(ds_pool, None);
        ctx.device.destroy_descriptor_set_layout(ds_layout, None);
        ctx.device.destroy_sampler(sampler, None);
        ctx.device.destroy_image_view(tex_view, None);
        ctx.device.destroy_image(tex_image, None);
        ctx.device.free_memory(tex_mem, None);
        ctx.device.destroy_buffer(ib, None);
        ctx.device.free_memory(ib_mem, None);
        ctx.device.destroy_buffer(vb, None);
        ctx.device.free_memory(vb_mem, None);
    }

    Ok(pixels)
}

/// Live swapchain 3D voxel chunk renderer for Android GameActivity & desktop windows.
pub struct ChunkSurfaceRenderer {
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
    render_pass: vk::RenderPass,
    framebuffers: Vec<vk::Framebuffer>,
    tex_image: vk::Image,
    tex_mem: vk::DeviceMemory,
    tex_view: vk::ImageView,
    sampler: vk::Sampler,
    ds_layout: vk::DescriptorSetLayout,
    ds_pool: vk::DescriptorPool,
    ds: vk::DescriptorSet,
    pipe_layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    vb: vk::Buffer,
    vb_mem: vk::DeviceMemory,
    ib: vk::Buffer,
    ib_mem: vk::DeviceMemory,
    index_count: u32,
    cmd_buffers: Vec<vk::CommandBuffer>,
    image_available: vk::Semaphore,
    render_finished: vk::Semaphore,
    in_flight: vk::Fence,
}

impl ChunkSurfaceRenderer {
    pub fn new(
        ctx: &VulkanContext,
        surface: vk::SurfaceKHR,
        desired_width: u32,
        desired_height: u32,
        vertices: &[ChunkVertex],
        indices: &[u32],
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

        let attachments = [
            vk::AttachmentDescription::default()
                .format(format)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .final_layout(vk::ImageLayout::PRESENT_SRC_KHR),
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
        // SAFETY: device is valid.
        let render_pass = unsafe {
            ctx.device.create_render_pass(
                &vk::RenderPassCreateInfo::default()
                    .attachments(&attachments)
                    .subpasses(std::slice::from_ref(&subpass))
                    .dependencies(std::slice::from_ref(&dep)),
                None,
            )?
        };

        let framebuffers = Self::create_framebuffers(ctx, &views, depth_view, render_pass, extent)?;

        // Upload 16x16x12 texture array (mip 0)
        let layers = TextureLayer::Count as u32;
        let tex_data = generate_core_texture_array();
        let tex_img_info = vk::ImageCreateInfo::default()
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
            .initial_layout(vk::ImageLayout::UNDEFINED);
        let tex_image = unsafe { ctx.device.create_image(&tex_img_info, None)? };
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

        let create_host_buf = |size: u64,
                               usage: vk::BufferUsageFlags,
                               bytes: &[u8]|
         -> Result<(vk::Buffer, vk::DeviceMemory), RenderError> {
            let buf = unsafe {
                ctx.device.create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size)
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
                    let p = ctx.device.map_memory(
                        mem,
                        0,
                        bytes.len() as u64,
                        vk::MemoryMapFlags::empty(),
                    )?;
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), p as *mut u8, bytes.len());
                    ctx.device.unmap_memory(mem);
                }
            }
            Ok((buf, mem))
        };

        let (tex_stage, ts_mem) = create_host_buf(
            tex_data.len() as u64,
            vk::BufferUsageFlags::TRANSFER_SRC,
            &tex_data,
        )?;
        let (vb, vb_mem) = create_host_buf(
            std::mem::size_of_val(vertices).max(4) as u64,
            vk::BufferUsageFlags::VERTEX_BUFFER,
            bytemuck::cast_slice(vertices),
        )?;
        let (ib, ib_mem) = create_host_buf(
            std::mem::size_of_val(indices).max(4) as u64,
            vk::BufferUsageFlags::INDEX_BUFFER,
            bytemuck::cast_slice(indices),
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

        let vert_mod = ctx.create_shader_module(CHUNK_VERT_SPV)?;
        let frag_mod = ctx.create_shader_module(CHUNK_FRAG_SPV)?;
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
        let binding_desc = vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(std::mem::size_of::<ChunkVertex>() as u32)
            .input_rate(vk::VertexInputRate::VERTEX);
        let attr_descs = [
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
        let vertex_input = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(std::slice::from_ref(&binding_desc))
            .vertex_attribute_descriptions(&attr_descs);
        let input_assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport_state = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let rasterizer = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::BACK)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.0);
        let depth_stencil = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(true)
            .depth_write_enable(true)
            .depth_compare_op(vk::CompareOp::LESS);
        let multisampling = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let blend_att = vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)
            .blend_enable(false);
        let color_blending = vk::PipelineColorBlendStateCreateInfo::default()
            .attachments(std::slice::from_ref(&blend_att));
        let dyn_states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dyn_state = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dyn_states);
        let push_range = vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
            .offset(0)
            .size(std::mem::size_of::<ChunkPushConstants>() as u32);
        let pipe_layout = unsafe {
            ctx.device.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(std::slice::from_ref(&ds_layout))
                    .push_constant_ranges(std::slice::from_ref(&push_range)),
                None,
            )?
        };
        let pipeline = unsafe {
            ctx.device
                .create_graphics_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::GraphicsPipelineCreateInfo::default()
                        .stages(&stages)
                        .vertex_input_state(&vertex_input)
                        .input_assembly_state(&input_assembly)
                        .viewport_state(&viewport_state)
                        .rasterization_state(&rasterizer)
                        .depth_stencil_state(&depth_stencil)
                        .multisample_state(&multisampling)
                        .color_blend_state(&color_blending)
                        .dynamic_state(&dyn_state)
                        .layout(pipe_layout)
                        .render_pass(render_pass)
                        .subpass(0)],
                    None,
                )
                .map_err(|(_, e)| e)?[0]
        };
        unsafe {
            ctx.device.destroy_shader_module(vert_mod, None);
            ctx.device.destroy_shader_module(frag_mod, None);
        }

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
            render_pass,
            framebuffers,
            tex_image,
            tex_mem,
            tex_view,
            sampler,
            ds_layout,
            ds_pool,
            ds,
            pipe_layout,
            pipeline,
            vb,
            vb_mem,
            ib,
            ib_mem,
            index_count: indices.len() as u32,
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
        let swapchain = unsafe { swapchain_loader.create_swapchain(&sc_info, None)? };
        let images = unsafe { swapchain_loader.get_swapchain_images(swapchain)? };
        let mut views = Vec::with_capacity(images.len());
        for &img in &images {
            let view = unsafe {
                ctx.device.create_image_view(
                    &vk::ImageViewCreateInfo::default()
                        .image(img)
                        .view_type(vk::ImageViewType::TYPE_2D)
                        .format(surface_format.format)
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
            views.push(view);
        }
        Ok((swapchain, extent, surface_format.format, images, views))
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
            let fb = unsafe {
                ctx.device.create_framebuffer(
                    &vk::FramebufferCreateInfo::default()
                        .render_pass(render_pass)
                        .attachments(&[view, depth_view])
                        .width(extent.width)
                        .height(extent.height)
                        .layers(1),
                    None,
                )?
            };
            fbs.push(fb);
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
        self.framebuffers =
            Self::create_framebuffers(ctx, &self.views, self.depth_view, self.render_pass, extent)?;
        Ok(())
    }

    pub fn draw_frame(
        &mut self,
        ctx: &VulkanContext,
        eye: Vec3,
        target: Vec3,
        time: f32,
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
        let cmd = self.cmd_buffers[img_idx as usize];
        let fb = self.framebuffers[img_idx as usize];
        let extent = self.extent;

        let mut proj = Mat4::perspective_rh(
            65.0f32.to_radians(),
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
            let clears = [
                vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [0.54, 0.76, 0.94, 1.0],
                    },
                },
                vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue {
                        depth: 1.0,
                        stencil: 0,
                    },
                },
            ];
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
            ctx.device
                .cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.pipeline);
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
            ctx.device.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                self.pipe_layout,
                0,
                &[self.ds],
                &[],
            );
            let pc = ChunkPushConstants {
                view_proj: view_proj.to_cols_array(),
                sun_dir_time: [0.45, 0.82, 0.35, time],
                fog_color_dist: [0.68, 0.84, 0.96, 96.0],
            };
            ctx.device.cmd_push_constants(
                cmd,
                self.pipe_layout,
                vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                0,
                bytemuck::bytes_of(&pc),
            );
            if self.index_count > 0 {
                ctx.device.cmd_bind_vertex_buffers(cmd, 0, &[self.vb], &[0]);
                ctx.device
                    .cmd_bind_index_buffer(cmd, self.ib, 0, vk::IndexType::UINT32);
                ctx.device
                    .cmd_draw_indexed(cmd, self.index_count, 1, 0, 0, 0);
            }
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
            ctx.device.destroy_buffer(self.ib, None);
            ctx.device.free_memory(self.ib_mem, None);
            ctx.device.destroy_buffer(self.vb, None);
            ctx.device.free_memory(self.vb_mem, None);
            ctx.device.destroy_pipeline(self.pipeline, None);
            ctx.device.destroy_pipeline_layout(self.pipe_layout, None);
            ctx.device.destroy_descriptor_pool(self.ds_pool, None);
            ctx.device
                .destroy_descriptor_set_layout(self.ds_layout, None);
            ctx.device.destroy_sampler(self.sampler, None);
            ctx.device.destroy_image_view(self.tex_view, None);
            ctx.device.destroy_image(self.tex_image, None);
            ctx.device.free_memory(self.tex_mem, None);
            for fb in self.framebuffers {
                ctx.device.destroy_framebuffer(fb, None);
            }
            for v in self.views {
                ctx.device.destroy_image_view(v, None);
            }
            ctx.device.destroy_image_view(self.depth_view, None);
            ctx.device.destroy_image(self.depth_image, None);
            ctx.device.free_memory(self.depth_mem, None);
            ctx.device.destroy_render_pass(self.render_pass, None);
            self.swapchain_loader
                .destroy_swapchain(self.swapchain, None);
            self.surface_loader.destroy_surface(self.surface, None);
        }
    }
}
