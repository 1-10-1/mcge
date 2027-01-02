use std::rc::Rc;

use ash::vk;
use glfw::PWindow;

pub(super) struct Instance {
    pub(super) handle: ash::Instance,
    pub(super) entry: ash::Entry,
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: Instance children retain an Rc to this instance.
        unsafe { self.handle.destroy_instance(None) };
    }
}

pub(super) struct Surface {
    pub(super) handle: vk::SurfaceKHR,
    pub(super) loader: ash::khr::surface::Instance,
    pub(super) instance: Rc<Instance>,
    pub(super) window: Rc<PWindow>,
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: The surface belongs to the retained instance and its
        // window is still live.
        unsafe { self.loader.destroy_surface(self.handle, None) };
    }
}

pub(super) struct Device {
    pub(super) handle: ash::Device,
    pub(super) instance: Rc<Instance>,
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: The renderer waits before dropping its resources. The
        // retained instance stays live through device destruction.
        unsafe { self.handle.destroy_device(None) };
    }
}

pub(super) struct Swapchain {
    pub(super) handle: vk::SwapchainKHR,
    pub(super) loader: ash::khr::swapchain::Device,
    pub(super) _device: Rc<Device>,
    pub(super) _surface: Rc<Surface>,
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        // SAFETY: The retained device and surface outlive the swapchain.
        // Its image views are destroyed before this owner is dropped.
        unsafe { self.loader.destroy_swapchain(self.handle, None) };
    }
}

macro_rules! device_object {
    ($name:ident, $handle:ty, $destroy:ident) => {
        pub(super) struct $name {
            pub(super) handle: $handle,
            pub(super) device: Rc<Device>,
        }

        impl Drop for $name {
            fn drop(&mut self) {
                // SAFETY: The object belongs to the retained device and is
                // destroyed once.
                unsafe { self.device.handle.$destroy(self.handle, None) };
            }
        }
    };
}

device_object!(ImageView, vk::ImageView, destroy_image_view);
device_object!(PipelineLayout, vk::PipelineLayout, destroy_pipeline_layout);
device_object!(ShaderModule, vk::ShaderModule, destroy_shader_module);
device_object!(GraphicsPipeline, vk::Pipeline, destroy_pipeline);
device_object!(CommandPool, vk::CommandPool, destroy_command_pool);
device_object!(Semaphore, vk::Semaphore, destroy_semaphore);
device_object!(Fence, vk::Fence, destroy_fence);
