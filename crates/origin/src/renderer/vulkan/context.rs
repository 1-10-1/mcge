use std::rc::Rc;

use ash::vk;
use glfw::PWindow;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use super::{
    error::{VulkanError, VulkanResultExt},
    object,
};

pub(crate) fn create_surface(
    window: &Rc<PWindow>,
) -> Result<object::Surface, VulkanError> {
    let display = window.display_handle()?.as_raw();

    let window_handle = window.window_handle()?.as_raw();

    let extensions = ash_window::enumerate_required_extensions(display)
        .operation("enumerate surface extensions")?;

    // SAFETY: The loader is retained until after the instance is
    // destroyed.
    let entry = unsafe { ash::Entry::load()? };

    let app_info = vk::ApplicationInfo::default()
        .application_name(c"Origin")
        .api_version(vk::API_VERSION_1_3);

    let instance_info = vk::InstanceCreateInfo::default()
        .application_info(&app_info)
        .enabled_extension_names(extensions);

    // SAFETY: The extension names and application info remain valid for
    // the call.
    let handle = unsafe { entry.create_instance(&instance_info, None) }
        .operation("create instance")?;

    let loader = ash::khr::surface::Instance::new(&entry, &handle);

    let instance = Rc::new(object::Instance { handle, entry });

    tracing::debug!("Vulkan instance created");

    // SAFETY: Both native handles come from the same live window. The
    // surface retains both the window and the instance used to create it.
    let handle = unsafe {
        ash_window::create_surface(
            &instance.entry,
            &instance.handle,
            display,
            window_handle,
            None,
        )
    }
    .operation("create surface")?;

    tracing::debug!("Vulkan surface created");

    Ok(object::Surface {
        handle,
        loader,
        _instance: instance,
        _window: window.clone(),
    })
}
