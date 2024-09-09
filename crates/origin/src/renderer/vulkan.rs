use std::rc::Rc;

use ash::vk;
use glfw::PWindow;

mod command;
mod context;
mod error;
mod object;
mod sync;

use error::VulkanError;

const FRAMES_IN_FLIGHT: usize = 2;

pub(crate) struct Renderer {
    presentation: Option<context::Presentation>,
    sync: [sync::FrameSync; FRAMES_IN_FLIGHT],
    context: context::Context,
}

impl Renderer {
    pub(crate) fn new(window: &Rc<PWindow>) -> Result<Self, VulkanError> {
        let context = context::create(window)?;

        let sync = [
            sync::FrameSync::new(&context.device)?,
            sync::FrameSync::new(&context.device)?,
        ];

        let presentation =
            context::create_presentation(&context, vk::SwapchainKHR::null())?;

        Ok(Self { presentation, sync, context })
    }

    pub(crate) fn resize(&mut self) -> Result<(), VulkanError> {
        let old_swapchain = self
            .presentation
            .as_ref()
            .map_or(vk::SwapchainKHR::null(), |previous| {
                previous.swapchain.handle
            });

        // No images have been acquired or submitted, so the previous
        // presentation can be dropped as soon as a replacement is ready.
        if let Some(presentation) =
            context::create_presentation(&self.context, old_swapchain)?
        {
            self.presentation = Some(presentation);
        }

        Ok(())
    }
}
