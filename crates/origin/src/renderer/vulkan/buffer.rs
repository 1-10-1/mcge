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

    pub(super) fn staging(
        allocator: &Rc<Allocator>,
        bytes: &[u8],
    ) -> Result<Self, VulkanError> {
        let mut buffer = Self::writable(
            allocator,
            vk::DeviceSize::try_from(bytes.len())?,
            vk::BufferUsageFlags::TRANSFER_SRC,
        )?;

        buffer.write(bytes)?;

        Ok(buffer)
    }

    pub(super) fn upload(
        context: &Context,
        allocator: &Rc<Allocator>,
        bytes: &[u8],
        usage: vk::BufferUsageFlags,
    ) -> Result<Self, VulkanError> {
        let staging = Self::staging(allocator, bytes)?;

        let size = vk::DeviceSize::try_from(bytes.len())?;

        let buffer = Self::new(
            allocator,
            size,
            usage | vk::BufferUsageFlags::TRANSFER_DST,
            &AllocationCreateInfo {
                usage: MemoryUsage::AutoPreferDevice,
                ..Default::default()
            },
        )?;

        submit_upload(context, |device, cmd| {
            let regions = [vk::BufferCopy::default().size(size)];

            let visible = [vk::MemoryBarrier::default()
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::MEMORY_READ)];

            // SAFETY: Both buffers remain live until submission completes,
            // and the copy covers exactly their common size.
            unsafe {
                device.cmd_copy_buffer(
                    cmd,
                    staging.handle(),
                    buffer.handle(),
                    &regions,
                );

                device.cmd_pipeline_barrier(
                    cmd,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::ALL_COMMANDS,
                    vk::DependencyFlags::empty(),
                    &visible,
                    &[],
                    &[],
                );
            }
        })?;

        Ok(buffer)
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

pub(super) fn submit_upload(
    context: &Context,
    record: impl FnOnce(&ash::Device, vk::CommandBuffer),
) -> Result<(), VulkanError> {
    let device = &context.device.handle;

    let info = vk::CommandPoolCreateInfo::default()
        .queue_family_index(context.family)
        .flags(vk::CommandPoolCreateFlags::TRANSIENT);

    // SAFETY: The graphics queue belongs to this device. The pool owns
    // its command buffer and outlives the one pending submission.
    unsafe {
        let handle = device
            .create_command_pool(&info, None)
            .operation("create upload pool")?;

        let pool =
            object::CommandPool { handle, device: context.device.clone() };

        let alloc = vk::CommandBufferAllocateInfo::default()
            .command_pool(pool.handle)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);

        let commands = device
            .allocate_command_buffers(&alloc)
            .operation("allocate upload commands")?;

        let cmd = commands[0];

        let begin = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);

        device.begin_command_buffer(cmd, &begin).operation("begin upload")?;

        record(device, cmd);

        device.end_command_buffer(cmd).operation("end upload")?;

        let submits = [vk::SubmitInfo::default().command_buffers(&commands)];

        device
            .queue_submit(context.queue, &submits, vk::Fence::null())
            .operation("submit upload")?;

        loop {
            // A memory error does not establish completion. Keep resources live
            // until the queue completes or the device is lost.
            match device.queue_wait_idle(context.queue) {
                Err(
                    vk::Result::ERROR_OUT_OF_HOST_MEMORY
                    | vk::Result::ERROR_OUT_OF_DEVICE_MEMORY,
                ) => {
                    std::thread::yield_now();
                }
                result => return result.operation("wait for upload"),
            }
        }
    }
}
