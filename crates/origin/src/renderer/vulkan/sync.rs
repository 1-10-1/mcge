use std::rc::Rc;

use ash::vk;

use super::{
    error::{VulkanError, VulkanResultExt},
    object,
};

pub(super) struct FrameSync {
    pub(super) available: object::Semaphore,
    pub(super) fence: object::Fence,
}

pub(super) fn semaphore(
    device: &Rc<object::Device>,
) -> Result<object::Semaphore, VulkanError> {
    // SAFETY: The device is live and the default creation info is valid.
    let handle = unsafe {
        device
            .handle
            .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)
    }
    .operation("create semaphore")?;

    Ok(object::Semaphore { handle, device: device.clone() })
}

impl FrameSync {
    pub(super) fn new(
        device: &Rc<object::Device>,
    ) -> Result<Self, VulkanError> {
        let available = semaphore(device)?;

        let info = vk::FenceCreateInfo::default()
            .flags(vk::FenceCreateFlags::SIGNALED);

        // SAFETY: The device is live and the fence has a valid initial state.
        let handle = unsafe { device.handle.create_fence(&info, None) }
            .operation("create frame fence")?;

        let fence = object::Fence { handle, device: device.clone() };

        Ok(Self { available, fence })
    }
}
