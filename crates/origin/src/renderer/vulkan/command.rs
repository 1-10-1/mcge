use std::rc::Rc;

use ash::vk;

use super::{
    context,
    error::{VulkanError, VulkanResultExt},
    object,
};

pub(super) struct CommandResources {
    _pool: object::CommandPool,
    pub(super) commands: Vec<vk::CommandBuffer>,
}

impl CommandResources {
    pub(super) fn new(
        context: &context::Context,
        presentation: &context::Presentation,
    ) -> Result<Self, VulkanError> {
        let device = &context.device;

        let count = u32::try_from(presentation.images.len())
            .map_err(VulkanError::CommandBufferCount)?;

        let pool_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(context.family);

        // SAFETY: The selected queue family belongs to the live device.
        let handle =
            unsafe { device.handle.create_command_pool(&pool_info, None) }
                .operation("create command pool")?;

        let pool = object::CommandPool { handle, device: Rc::clone(device) };

        let allocate = vk::CommandBufferAllocateInfo::default()
            .command_pool(pool.handle)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(count);

        // SAFETY: This pool belongs to the live device. Dropping the
        // pool frees any command buffers allocated from it.
        let commands =
            unsafe { device.handle.allocate_command_buffers(&allocate) }
                .operation("allocate command buffers")?;

        Ok(Self { _pool: pool, commands })
    }
}
