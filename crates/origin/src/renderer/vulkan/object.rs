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

pub(crate) struct Surface {
    pub(super) handle: vk::SurfaceKHR,
    pub(super) loader: ash::khr::surface::Instance,
    pub(super) instance: Rc<Instance>,
    pub(super) _window: Rc<PWindow>,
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
        // SAFETY: No work is submitted to the device yet, and the
        // retained instance stays live through destruction.
        unsafe { self.handle.destroy_device(None) };
    }
}
