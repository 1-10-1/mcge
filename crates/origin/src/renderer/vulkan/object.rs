use std::rc::Rc;

use ash::vk;
use glfw::PWindow;

pub(super) struct Instance {
    pub(super) handle: ash::Instance,
    pub(super) entry: ash::Entry,
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: The surface retains the instance until it is destroyed.
        unsafe { self.handle.destroy_instance(None) };
    }
}

pub(crate) struct Surface {
    pub(super) handle: vk::SurfaceKHR,
    pub(super) loader: ash::khr::surface::Instance,
    pub(super) _instance: Rc<Instance>,
    pub(super) _window: Rc<PWindow>,
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: The surface belongs to the retained instance and its
        // window is still live.
        unsafe { self.loader.destroy_surface(self.handle, None) };
    }
}
