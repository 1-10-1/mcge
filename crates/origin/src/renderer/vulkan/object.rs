use std::fmt;

use ash::vk;
use raw_window_handle::HasDisplayHandle;

use super::error::VulkanError;

pub struct Instance {
    handle: ash::Instance,
    _entry: ash::Entry,
}

impl fmt::Debug for Instance {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Instance").finish_non_exhaustive()
    }
}

impl Instance {
    pub fn new(window: &impl HasDisplayHandle) -> Result<Self, VulkanError> {
        // SAFETY: The loader is retained until after the instance is
        // destroyed.
        let entry = unsafe { ash::Entry::load()? };

        let display = window.display_handle()?.as_raw();

        let extensions = ash_window::enumerate_required_extensions(display)
            .map_err(|result| VulkanError::Call {
                operation: "enumerate surface extensions",
                result,
            })?;

        let app_info = vk::ApplicationInfo::default()
            .application_name(c"Origin")
            .api_version(vk::API_VERSION_1_3);

        let instance_info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_extension_names(extensions);

        // SAFETY: The extension names and application info remain valid for
        // the call.
        let handle = unsafe { entry.create_instance(&instance_info, None) }
            .map_err(|result| VulkanError::Call {
                operation: "create instance",
                result,
            })?;

        Ok(Self { handle, _entry: entry })
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: The instance has no children and its loader is still live.
        unsafe { self.handle.destroy_instance(None) };
    }
}
