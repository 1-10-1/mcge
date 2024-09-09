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

pub(super) fn record(
    context: &context::Context,
    presentation: &context::Presentation,
) -> Result<CommandResources, VulkanError> {
    let resources = CommandResources::new(context, presentation)?;

    let device = &context.device.handle;

    for ((&command, &image), view) in resources
        .commands
        .iter()
        .zip(&presentation.images)
        .zip(&presentation.views)
    {
        let range = vk::ImageSubresourceRange::default()
            .aspect_mask(vk::ImageAspectFlags::COLOR)
            .level_count(1)
            .layer_count(1);

        let to_color = [vk::ImageMemoryBarrier::default()
            .old_layout(vk::ImageLayout::UNDEFINED)
            .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(range)
            .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)];

        let colors = [vk::RenderingAttachmentInfo::default()
            .image_view(view.handle)
            .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .load_op(vk::AttachmentLoadOp::CLEAR)
            .store_op(vk::AttachmentStoreOp::STORE)
            .clear_value(vk::ClearValue {
                color: vk::ClearColorValue { float32: [0.03, 0.12, 0.24, 1.0] },
            })];

        let rendering = vk::RenderingInfo::default()
            .render_area(vk::Rect2D {
                offset: vk::Offset2D::default(),
                extent: presentation.extent,
            })
            .layer_count(1)
            .color_attachments(&colors);

        let to_present = [vk::ImageMemoryBarrier::default()
            .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
            .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
            .image(image)
            .subresource_range(range)
            .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)];

        // SAFETY: The buffer is newly allocated. The presentation owns
        // the referenced image and view for the command buffer's lifetime.
        unsafe {
            device
                .begin_command_buffer(
                    command,
                    &vk::CommandBufferBeginInfo::default(),
                )
                .operation("begin clear command buffer")?;

            // The acquire semaphore is also waited at COLOR_ATTACHMENT_OUTPUT.
            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &to_color,
            );

            device.cmd_begin_rendering(command, &rendering);
            device.cmd_end_rendering(command);

            device.cmd_pipeline_barrier(
                command,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &to_present,
            );

            device
                .end_command_buffer(command)
                .operation("end clear command buffer")?;
        }
    }

    Ok(resources)
}
