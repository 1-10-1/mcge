use std::rc::Rc;

use ash::vk;

use super::{
    context::Context,
    error::{VulkanError, VulkanResultExt},
    object,
};

pub(super) struct Allocator {
    // VMA releases its Vulkan resources before the device reference is
    // dropped.
    pub(super) memory: vk_mem::Allocator,
    pub(super) device: Rc<object::Device>,
}

impl Allocator {
    pub(super) fn new(context: &Context) -> Result<Rc<Self>, VulkanError> {
        let device = &context.device;

        let mut info = vk_mem::AllocatorCreateInfo::new(
            &device.instance.handle,
            &device.handle,
            context.physical,
        );

        info.vulkan_api_version = vk::API_VERSION_1_3;

        info.flags = vk_mem::AllocatorCreateFlags::BUFFER_DEVICE_ADDRESS;

        // SAFETY: The allocator retains this device and its parent instance.
        let memory = unsafe { vk_mem::Allocator::new(info) }
            .operation("create Vulkan memory allocator")?;

        Ok(Rc::new(Self { memory, device: device.clone() }))
    }
}
