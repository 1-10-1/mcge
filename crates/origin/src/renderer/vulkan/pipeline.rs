use std::rc::Rc;

use ash::vk;

use super::{
    error::{VulkanError, VulkanResultExt},
    object,
};

pub(super) struct Pipeline {
    pub(super) handle: object::GraphicsPipeline,
    pub(super) layout: object::PipelineLayout,
}

pub(super) fn create(
    device: &Rc<object::Device>,
    format: vk::Format,
    spirv: &[u32],
) -> Result<Pipeline, VulkanError> {
    let ranges = [vk::PushConstantRange::default()
        .stage_flags(vk::ShaderStageFlags::VERTEX)
        .size(8)];

    let layout_info =
        vk::PipelineLayoutCreateInfo::default().push_constant_ranges(&ranges);

    // SAFETY: The range covers the vertex shader's single device address.
    let handle =
        unsafe { device.handle.create_pipeline_layout(&layout_info, None) }
            .operation("create pipeline layout")?;

    let layout = object::PipelineLayout { handle, device: device.clone() };

    let module_info = vk::ShaderModuleCreateInfo::default().code(spirv);

    // SAFETY: The shader compiler provides SPIR-V for both shader stages.
    let handle =
        unsafe { device.handle.create_shader_module(&module_info, None) }
            .operation("create shader module")?;

    let module = object::ShaderModule { handle, device: device.clone() };

    let stages = [
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::VERTEX)
            .module(module.handle)
            .name(c"vertMain"),
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::FRAGMENT)
            .module(module.handle)
            .name(c"fragMain"),
    ];

    let vertex_input = vk::PipelineVertexInputStateCreateInfo::default();

    let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
        .topology(vk::PrimitiveTopology::TRIANGLE_LIST);

    let viewport = vk::PipelineViewportStateCreateInfo::default()
        .viewport_count(1)
        .scissor_count(1);

    let dynamic_states =
        [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];

    let dynamic = vk::PipelineDynamicStateCreateInfo::default()
        .dynamic_states(&dynamic_states);

    let raster = vk::PipelineRasterizationStateCreateInfo::default()
        .polygon_mode(vk::PolygonMode::FILL)
        .cull_mode(vk::CullModeFlags::NONE)
        .front_face(vk::FrontFace::CLOCKWISE)
        .line_width(1.0);

    let multisample = vk::PipelineMultisampleStateCreateInfo::default()
        .rasterization_samples(vk::SampleCountFlags::TYPE_1);

    let blend_attachments = [vk::PipelineColorBlendAttachmentState::default()
        .color_write_mask(vk::ColorComponentFlags::RGBA)];

    let blend = vk::PipelineColorBlendStateCreateInfo::default()
        .attachments(&blend_attachments);

    let color_formats = [format];

    let mut rendering = vk::PipelineRenderingCreateInfo::default()
        .color_attachment_formats(&color_formats);

    let pipeline_info = [vk::GraphicsPipelineCreateInfo::default()
        .stages(&stages)
        .vertex_input_state(&vertex_input)
        .input_assembly_state(&assembly)
        .viewport_state(&viewport)
        .dynamic_state(&dynamic)
        .rasterization_state(&raster)
        .multisample_state(&multisample)
        .color_blend_state(&blend)
        .layout(layout.handle)
        .push_next(&mut rendering)];

    // SAFETY: The pipeline state, layout and shader module remain live
    // through creation.
    let pipelines = unsafe {
        device.handle.create_graphics_pipelines(
            vk::PipelineCache::null(),
            &pipeline_info,
            None,
        )
    }
    .map_err(|(pipelines, result)| {
        for handle in pipelines {
            // SAFETY: These are null handles or belong to this device.
            unsafe { device.handle.destroy_pipeline(handle, None) };
        }

        result
    })
    .operation("create graphics pipeline")?;

    let handle = pipelines.into_iter().next().ok_or(VulkanError::NoPipeline)?;

    let handle = object::GraphicsPipeline { handle, device: device.clone() };

    Ok(Pipeline { handle, layout })
}
