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

fn shader_module(
    device: &Rc<object::Device>,
    spirv: &[u32],
) -> Result<object::ShaderModule, VulkanError> {
    let module_info = vk::ShaderModuleCreateInfo::default().code(spirv);

    // SAFETY: The shader compiler provides SPIR-V for both shader stages.
    let handle =
        unsafe { device.handle.create_shader_module(&module_info, None) }
            .operation("create shader module")?;

    let module = object::ShaderModule { handle, device: device.clone() };

    Ok(module)
}
