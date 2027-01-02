use std::rc::Rc;

use ash::vk;
use glfw::PWindow;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use super::{
    error::{VulkanError, VulkanResultExt},
    object,
};

pub(super) struct Context {
    pub(super) device: Rc<object::Device>,
    pub(super) surface: Rc<object::Surface>,
    pub(super) physical: vk::PhysicalDevice,
    pub(super) properties: vk::PhysicalDeviceProperties,
    pub(super) queue: vk::Queue,
    pub(super) family: u32,
}

pub(super) fn create(window: &Rc<PWindow>) -> Result<Context, VulkanError> {
    let surface = Rc::new(create_surface(window)?);

    let PhysicalDevice { handle: physical, properties, family } =
        select_physical_device(&surface)?;

    let name = properties
        .device_name_as_c_str()
        .map_or_else(|_| "unnamed device".into(), |s| s.to_string_lossy());

    tracing::info!(
        device = %name,
        queue_family = family,
        "Vulkan device selected"
    );

    let priorities = [1.0];

    let queue_infos = [vk::DeviceQueueCreateInfo::default()
        .queue_family_index(family)
        .queue_priorities(&priorities)];

    let device_extensions = [ash::khr::swapchain::NAME.as_ptr()];

    let core = vk::PhysicalDeviceFeatures::default()
        .multi_draw_indirect(true)
        .shader_int64(true);

    let mut vulkan11 = vk::PhysicalDeviceVulkan11Features::default()
        .shader_draw_parameters(true);

    let mut vulkan12 = vk::PhysicalDeviceVulkan12Features::default()
        .runtime_descriptor_array(true)
        .shader_sampled_image_array_non_uniform_indexing(true)
        .buffer_device_address(true);

    let mut vulkan13 = vk::PhysicalDeviceVulkan13Features::default()
        .synchronization2(true)
        .dynamic_rendering(true);

    let device_info = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queue_infos)
        .enabled_extension_names(&device_extensions)
        .enabled_features(&core)
        .push_next(&mut vulkan11)
        .push_next(&mut vulkan12)
        .push_next(&mut vulkan13);

    let instance = surface.instance.clone();

    // SAFETY: The physical device, queue family, and enabled features
    // were checked during selection. The create info borrows live data.
    let handle =
        unsafe { instance.handle.create_device(physical, &device_info, None) }
            .operation("create logical device")?;

    let device = Rc::new(object::Device { handle, instance });

    tracing::debug!("Vulkan logical device created");

    // SAFETY: Queue zero was requested above.
    let queue = unsafe { device.handle.get_device_queue(family, 0) };

    Ok(Context { device, surface, physical, properties, queue, family })
}

fn create_surface(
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

    Ok(object::Surface { handle, loader, instance, window: window.clone() })
}

struct PhysicalDevice {
    handle: vk::PhysicalDevice,
    properties: vk::PhysicalDeviceProperties,
    family: u32,
}

fn select_physical_device(
    surface: &object::Surface,
) -> Result<PhysicalDevice, VulkanError> {
    let instance = &surface.instance.handle;

    // SAFETY: The surface retains the live instance used for all queries.
    let devices = unsafe { instance.enumerate_physical_devices() }
        .operation("enumerate physical devices")?;

    let mut rejections = Vec::new();

    for physical in devices {
        // SAFETY: The physical device was enumerated from this instance.
        let properties =
            unsafe { instance.get_physical_device_properties(physical) };

        let name = properties
            .device_name_as_c_str()
            .map_or_else(|_| "unnamed device".into(), |s| s.to_string_lossy());

        let mut reject = |reason: &str| {
            tracing::debug!(
                device = %name,
                reason,
                "Vulkan device rejected"
            );

            rejections.push(format!("{name}: {reason}"));
        };

        if properties.api_version < vk::API_VERSION_1_3 {
            reject("requires Vulkan 1.3");

            continue;
        }

        // SAFETY: The physical device belongs to the live instance.
        let extensions =
            unsafe { instance.enumerate_device_extension_properties(physical) }
                .operation("enumerate device extensions")?;

        if !extensions.iter().any(|extension| {
            extension.extension_name_as_c_str().ok()
                == Some(ash::khr::swapchain::NAME)
        }) {
            reject("missing VK_KHR_swapchain");

            continue;
        }

        let mut vulkan11 = vk::PhysicalDeviceVulkan11Features::default();

        let mut vulkan12 = vk::PhysicalDeviceVulkan12Features::default();

        let mut vulkan13 = vk::PhysicalDeviceVulkan13Features::default();

        let mut features = vk::PhysicalDeviceFeatures2::default()
            .push_next(&mut vulkan11)
            .push_next(&mut vulkan12)
            .push_next(&mut vulkan13);

        // SAFETY: The device belongs to the instance and the feature
        // chain points to live output structs.
        unsafe {
            instance.get_physical_device_features2(physical, &mut features);
        };

        let missing: Vec<_> = [
            ("multiDrawIndirect", features.features.multi_draw_indirect),
            ("shaderInt64", features.features.shader_int64),
            ("shaderDrawParameters", vulkan11.shader_draw_parameters),
            ("runtimeDescriptorArray", vulkan12.runtime_descriptor_array),
            (
                "shaderSampledImageArrayNonUniformIndexing",
                vulkan12.shader_sampled_image_array_non_uniform_indexing,
            ),
            ("bufferDeviceAddress", vulkan12.buffer_device_address),
            ("synchronization2", vulkan13.synchronization2),
            ("dynamicRendering", vulkan13.dynamic_rendering),
        ]
        .into_iter()
        .filter_map(|(name, supported)| {
            (supported == vk::FALSE).then_some(name)
        })
        .collect();

        if !missing.is_empty() {
            reject(&format!("unsupported features: {}", missing.join(", ")));

            continue;
        }

        // SAFETY: The physical device belongs to the live instance.
        let queues = unsafe {
            instance.get_physical_device_queue_family_properties(physical)
        };

        for (index, queue) in queues.iter().enumerate() {
            if !queue.queue_flags.contains(vk::QueueFlags::GRAPHICS) {
                continue;
            }

            let family = u32::try_from(index)?;

            // SAFETY: The family belongs to the enumerated device, and
            // the device and surface belong to the same live instance.
            let present = unsafe {
                surface.loader.get_physical_device_surface_support(
                    physical,
                    family,
                    surface.handle,
                )
            }
            .operation("query presentation support")?;

            if present {
                return Ok(PhysicalDevice {
                    handle: physical,
                    properties,
                    family,
                });
            }
        }

        reject("no graphics queue can present to this surface");
    }

    let reason = if rejections.is_empty() {
        String::from("no physical devices enumerated")
    } else {
        format!("\n   - {}", rejections.join("\n   - "))
    };

    Err(VulkanError::NoGraphicsDevice(reason))
}

struct SurfaceConfig {
    format: vk::SurfaceFormatKHR,
    extent: vk::Extent2D,
    image_count: u32,
    transform: vk::SurfaceTransformFlagsKHR,
    composite_alpha: vk::CompositeAlphaFlagsKHR,
}

fn surface_config(
    context: &Context,
) -> Result<Option<SurfaceConfig>, VulkanError> {
    let (width, height) = context.surface.window.get_framebuffer_size();

    let width = u32::try_from(width).unwrap_or(0);

    let height = u32::try_from(height).unwrap_or(0);

    if width == 0 || height == 0 {
        return Ok(None);
    }

    // SAFETY: The physical device and surface belong to the same live
    // instance.
    let caps = unsafe {
        context.surface.loader.get_physical_device_surface_capabilities(
            context.physical,
            context.surface.handle,
        )
    }
    .operation("query surface capabilities")?;

    let extent = if caps.current_extent.width == u32::MAX {
        vk::Extent2D {
            width: width.clamp(
                caps.min_image_extent.width,
                caps.max_image_extent.width,
            ),
            height: height.clamp(
                caps.min_image_extent.height,
                caps.max_image_extent.height,
            ),
        }
    } else {
        caps.current_extent
    };

    if extent.width == 0 || extent.height == 0 {
        return Ok(None);
    }

    if !caps
        .supported_usage_flags
        .contains(vk::ImageUsageFlags::COLOR_ATTACHMENT)
    {
        return Err(VulkanError::NoSurfaceColorAttachment);
    }

    // SAFETY: The physical device and surface belong to the same live
    // instance.
    let formats = unsafe {
        context.surface.loader.get_physical_device_surface_formats(
            context.physical,
            context.surface.handle,
        )
    }
    .operation("query surface formats")?;

    let format = formats
        .iter()
        .copied()
        .find(|format| format.format == vk::Format::B8G8R8A8_SRGB)
        .or_else(|| formats.first().copied())
        .ok_or(VulkanError::NoSurfaceFormats)?;

    let mut image_count = caps.min_image_count.saturating_add(1);

    if caps.max_image_count != 0 {
        image_count = image_count.min(caps.max_image_count);
    }

    let composite_alpha = [
        vk::CompositeAlphaFlagsKHR::OPAQUE,
        vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
        vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
        vk::CompositeAlphaFlagsKHR::INHERIT,
    ]
    .into_iter()
    .find(|flag| caps.supported_composite_alpha.contains(*flag))
    .ok_or(VulkanError::NoCompositeAlpha)?;

    Ok(Some(SurfaceConfig {
        format,
        extent,
        image_count,
        transform: caps.current_transform,
        composite_alpha,
    }))
}

fn create_swapchain(
    context: &Context,
    config: &SurfaceConfig,
    old_swapchain: vk::SwapchainKHR,
) -> Result<Rc<object::Swapchain>, VulkanError> {
    let loader = ash::khr::swapchain::Device::new(
        &context.device.instance.handle,
        &context.device.handle,
    );

    let info = vk::SwapchainCreateInfoKHR::default()
        .surface(context.surface.handle)
        .min_image_count(config.image_count)
        .image_format(config.format.format)
        .image_color_space(config.format.color_space)
        .image_extent(config.extent)
        .image_array_layers(1)
        .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
        .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
        .pre_transform(config.transform)
        .composite_alpha(config.composite_alpha)
        .present_mode(vk::PresentModeKHR::FIFO)
        .clipped(true)
        .old_swapchain(old_swapchain);

    // SAFETY: The settings were queried for this surface. A non-null
    // old swapchain is the live swapchain for the same device and
    // surface.
    let handle = unsafe { loader.create_swapchain(&info, None) }
        .operation("create swapchain")?;

    Ok(Rc::new(object::Swapchain {
        handle,
        loader,
        _device: context.device.clone(),
        _surface: context.surface.clone(),
    }))
}

// Views must be dropped before the swapchain that owns their images.
pub(super) struct Presentation {
    pub(super) views: Vec<object::ImageView>,
    pub(super) images: Vec<vk::Image>,
    pub(super) swapchain: Rc<object::Swapchain>,
    pub(super) format: vk::SurfaceFormatKHR,
    pub(super) extent: vk::Extent2D,
}

pub(super) fn create_presentation(
    context: &Context,
    old_swapchain: vk::SwapchainKHR,
) -> Result<Option<Presentation>, VulkanError> {
    let Some(config) = surface_config(context)? else {
        return Ok(None);
    };

    let swapchain = create_swapchain(context, &config, old_swapchain)?;

    // SAFETY: The swapchain is live and belongs to the retained device.
    let images =
        unsafe { swapchain.loader.get_swapchain_images(swapchain.handle) }
            .operation("get swapchain images")?;

    let mut views = Vec::with_capacity(images.len());

    for &image in &images {
        let info = vk::ImageViewCreateInfo::default()
            .image(image)
            .view_type(vk::ImageViewType::TYPE_2D)
            .format(config.format.format)
            .subresource_range(
                vk::ImageSubresourceRange::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .level_count(1)
                    .layer_count(1),
            );

        // SAFETY: Each image belongs to the live swapchain on this device.
        let handle =
            unsafe { context.device.handle.create_image_view(&info, None) }
                .operation("create image view")?;

        views
            .push(object::ImageView { handle, device: context.device.clone() });
    }

    tracing::debug!(
        width = config.extent.width,
        height = config.extent.height,
        image_count = images.len(),
        "Vulkan swapchain created"
    );

    Ok(Some(Presentation {
        views,
        images,
        swapchain,
        format: config.format,
        extent: config.extent,
    }))
}
