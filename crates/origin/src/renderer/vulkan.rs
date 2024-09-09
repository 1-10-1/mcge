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

struct PresentationResources {
    frames: Vec<command::CommandResources>,
    render_finished: Vec<object::Semaphore>,
    presentation: context::Presentation,
}

impl PresentationResources {
    fn new(
        context: &context::Context,
        presentation: context::Presentation,
    ) -> Result<Self, VulkanError> {
        let frames = (0..FRAMES_IN_FLIGHT)
            .map(|_| command::CommandResources::new(context, &presentation))
            .collect::<Result<Vec<_>, _>>()?;

        let render_finished = (0..presentation.images.len())
            .map(|_| sync::semaphore(&context.device))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self { frames, render_finished, presentation })
    }
}

pub(crate) struct Renderer {
    presentation: Option<PresentationResources>,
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
            context::create_presentation(&context, vk::SwapchainKHR::null())?
                .map(|presentation| {
                    PresentationResources::new(&context, presentation)
                })
                .transpose()?;

        Ok(Self { presentation, sync, context })
    }

    pub(crate) fn resize(&mut self) -> Result<(), VulkanError> {
        let old_swapchain = self
            .presentation
            .as_ref()
            .map_or(vk::SwapchainKHR::null(), |previous| {
                previous.presentation.swapchain.handle
            });

        // No images have been acquired or submitted, so the previous
        // presentation can be dropped as soon as a replacement is ready.
        if let Some(presentation) =
            context::create_presentation(&self.context, old_swapchain)?
        {
            self.presentation =
                Some(PresentationResources::new(&self.context, presentation)?);
        }

        Ok(())
    }
}
