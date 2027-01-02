use std::rc::Rc;

use ash::vk;
use vk_mem::{Alloc, AllocationCreateFlags, AllocationCreateInfo, MemoryUsage};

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

    pub(super) fn writable(
        allocator: &Rc<Allocator>,
        size: vk::DeviceSize,
        usage: vk::BufferUsageFlags,
    ) -> Result<Self, VulkanError> {
        Self::new(
            allocator,
            size,
            usage,
            &AllocationCreateInfo {
                usage: MemoryUsage::AutoPreferHost,
                flags: AllocationCreateFlags::HOST_ACCESS_SEQUENTIAL_WRITE,
                ..Default::default()
            },
        )
    }

    pub(super) fn write(&mut self, bytes: &[u8]) -> Result<(), VulkanError> {
        let size = vk::DeviceSize::try_from(bytes.len())?;

        if size > self.writable_bytes {
            return Err(VulkanError::InvalidResource(
                "write exceeds mapped buffer capacity",
            ));
        }

        if bytes.is_empty() {
            return Ok(());
        }

        let memory = &self.allocator.memory;

        // SAFETY: The capacity is nonzero only for host-accessible
        // allocations. The slice fits, does not alias mapped GPU
        // memory, and earlier GPU readers have completed. Always
        // unmap after a successful map.
        unsafe {
            let mapped = memory
                .map_memory(&mut self.allocation)
                .operation("map upload buffer")?;

            std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped, bytes.len());

            let flush = memory.flush_allocation(&self.allocation, 0, size);

            memory.unmap_memory(&mut self.allocation);

            flush.operation("flush upload buffer")?;
        }

        Ok(())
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
