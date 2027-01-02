use std::rc::Rc;

use ash::vk;

use super::{
    context,
    error::{VulkanError, VulkanResultExt},
    object, pipeline,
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
    pipeline: &pipeline::Pipeline,
    positions: vk::DeviceAddress,
) -> Result<CommandResources, VulkanError> {
    let resources = CommandResources::new(context, presentation)?;

    let device = &context.device.handle;

    let extent = presentation.extent;

    let scissor = [vk::Rect2D { offset: vk::Offset2D::default(), extent }];

    let viewport = [vk::Viewport {
        x: 0.0,
        y: 0.0,
        width: extent.width as f32,
        height: extent.height as f32,
        min_depth: 0.0,
        max_depth: 1.0,
    }];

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
            .render_area(scissor[0])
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

        // SAFETY: The buffer is newly allocated. Presentation resources
        // retain the matching pipeline and image views until the pool drops.
        unsafe {
            device
                .begin_command_buffer(
                    command,
                    &vk::CommandBufferBeginInfo::default(),
                )
                .operation("begin draw command buffer")?;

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

            device.cmd_bind_pipeline(
                command,
                vk::PipelineBindPoint::GRAPHICS,
                pipeline.handle.handle,
            );

            device.cmd_set_viewport(command, 0, &viewport);
            device.cmd_set_scissor(command, 0, &scissor);

            device.cmd_push_constants(
                command,
                pipeline.layout.handle,
                vk::ShaderStageFlags::VERTEX,
                0,
                &positions.to_ne_bytes(),
            );

            device.cmd_draw(command, 3, 1, 0, 0);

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
                .operation("end draw command buffer")?;
        }
    }

    Ok(resources)
}
