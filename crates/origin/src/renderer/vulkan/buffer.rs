use std::rc::Rc;

use ash::vk;
use vk_mem::{Alloc, AllocationCreateFlags, AllocationCreateInfo};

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

pub(super) struct Buffer {
    allocator: Rc<Allocator>,
    handle: vk::Buffer,
    allocation: vk_mem::Allocation,
    writable_bytes: vk::DeviceSize,
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: This is the original VMA pair. Uploads and renderer
        // teardown complete all queue use before releasing the owning
        // buffer.
        unsafe {
            self.allocator
                .memory
                .destroy_buffer(self.handle, &mut self.allocation);
        }
    }
}

impl Buffer {
    fn new(
        allocator: &Rc<Allocator>,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
        allocation_info: &AllocationCreateInfo,
    ) -> Result<Self, VulkanError> {
        if size == 0 {
            return Err(VulkanError::InvalidResource("empty buffer"));
        }

        let info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(usage | vk::BufferUsageFlags::SHADER_DEVICE_ADDRESS)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);

        // SAFETY: VMA creates and binds the buffer on the retained device.
        let (handle, allocation) =
            unsafe { allocator.memory.create_buffer(&info, allocation_info) }
                .operation("create buffer")?;

        let writable_bytes = if allocation_info
            .flags
            .contains(AllocationCreateFlags::HOST_ACCESS_SEQUENTIAL_WRITE)
        {
            size
        } else {
            0
        };

        Ok(Self {
            allocator: allocator.clone(),
            handle,
            allocation,
            writable_bytes,
        })
    }

    pub(super) const fn handle(&self) -> vk::Buffer {
        self.handle
    }

    pub(super) fn address(&self) -> vk::DeviceAddress {
        let info = vk::BufferDeviceAddressInfo::default().buffer(self.handle);

        // SAFETY: Buffer and memory were both created with device-address
        // support.
        unsafe { self.allocator.device.handle.get_buffer_device_address(&info) }
    }
}
