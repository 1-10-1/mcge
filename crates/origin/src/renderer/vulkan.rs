use std::rc::Rc;

use ash::vk;
use glfw::PWindow;

mod context;
mod error;
mod object;

use error::VulkanError;

pub(crate) struct Renderer {
    presentation: Option<context::Presentation>,
    context: context::Context,
}

impl Renderer {
    pub(crate) fn new(window: &Rc<PWindow>) -> Result<Self, VulkanError> {
        let context = context::create(window)?;

        let presentation =
            context::create_presentation(&context, vk::SwapchainKHR::null())?;

        Ok(Self { presentation, context })
    }
}
