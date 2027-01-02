use std::rc::Rc;

use ash::vk;

use super::{
    error::{VulkanError, VulkanResultExt},
    object,
};

pub(super) struct Pipeline {
    pub(super) handle: object::GraphicsPipeline,
    _layout: object::PipelineLayout,
}

pub(super) fn create(
    device: &Rc<object::Device>,
    spirv: &[u32],
) -> Result<object::PipelineLayout, VulkanError> {
    let layout_info = vk::PipelineLayoutCreateInfo::default();

    // SAFETY: The layout info has no descriptor layouts or push
    // constants.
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

    let _stages = [
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::VERTEX)
            .module(module.handle)
            .name(c"vertMain"),
        vk::PipelineShaderStageCreateInfo::default()
            .stage(vk::ShaderStageFlags::FRAGMENT)
            .module(module.handle)
            .name(c"fragMain"),
    ];

    Ok(layout)
}
