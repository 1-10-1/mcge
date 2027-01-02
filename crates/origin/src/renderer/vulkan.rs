use std::rc::Rc;

use ash::vk;
use glfw::PWindow;

mod buffer;
mod command;
mod context;
mod error;
mod object;
mod pipeline;
mod sync;

use error::{VulkanError, VulkanResultExt};

const FRAMES_IN_FLIGHT: usize = 2;
const ACQUIRE_TIMEOUT_NS: u64 = 50_000_000;

struct WaitForDevice(Rc<object::Device>);

impl WaitForDevice {
    fn idle(&self) -> Result<(), VulkanError> {
        // SAFETY: The device is retained by this guard and the renderer
        // has exclusive access to its queue on the application thread.
        unsafe { self.0.handle.device_wait_idle() }
            .operation("wait for device idle")
    }
}

impl Drop for WaitForDevice {
    fn drop(&mut self) {
        if let Err(error) = self.idle() {
            tracing::error!(%error, "Vulkan cleanup wait failed");
        }
    }
}

struct PresentationResources {
    frames: Vec<command::CommandResources>,
    render_finished: Vec<object::Semaphore>,
    pipeline: Rc<pipeline::Pipeline>,
    presentation: context::Presentation,
}

impl PresentationResources {
    fn new(
        context: &context::Context,
        presentation: context::Presentation,
        spirv: &[u32],
        positions: &buffer::Buffer,
        previous: Option<&Self>,
    ) -> Result<Self, VulkanError> {
        let format = presentation.format.format;

        let pipeline = match previous {
            Some(previous) if previous.presentation.format.format == format => {
                previous.pipeline.clone()
            }
            _ => Rc::new(pipeline::create(&context.device, format, spirv)?),
        };

        let frames = (0..FRAMES_IN_FLIGHT)
            .map(|_| {
                command::record(
                    context,
                    &presentation,
                    &pipeline,
                    positions.address(),
                )
            })
            .collect::<Result<Vec<_>, _>>()?;

        let render_finished = (0..presentation.images.len())
            .map(|_| sync::semaphore(&context.device))
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Self { frames, render_finished, pipeline, presentation })
    }
}

enum PresentationState {
    Ready,
    Recreate,
    Suspended,
}

pub struct Renderer {
    // Wait before dropping any resource that can be referenced by the queue.
    wait_for_device: WaitForDevice,
    presentation: Option<PresentationResources>,
    sync: [sync::FrameSync; FRAMES_IN_FLIGHT],
    positions: buffer::Buffer,
    current_frame: usize,
    presentation_state: PresentationState,
    spirv: Vec<u32>,
    context: context::Context,
}

impl Renderer {
    pub(crate) fn new(
        window: &Rc<PWindow>,
        spirv: Vec<u32>,
    ) -> Result<Self, VulkanError> {
        let context = context::create(window)?;

        let allocator = buffer::Allocator::new(&context)?;

        let vertices = [[0.0_f32, -0.6], [0.6, 0.6], [-0.6, 0.6]];
        let bytes = vertices.map(|position| position.map(f32::to_ne_bytes));

        let positions = buffer::Buffer::upload(
            &context,
            &allocator,
            bytes.as_flattened().as_flattened(),
            vk::BufferUsageFlags::STORAGE_BUFFER,
        )?;

        let sync = [
            sync::FrameSync::new(&context.device)?,
            sync::FrameSync::new(&context.device)?,
        ];

        let presentation =
            context::create_presentation(&context, vk::SwapchainKHR::null())?
                .map(|presentation| {
                    PresentationResources::new(
                        &context,
                        presentation,
                        &spirv,
                        &positions,
                        None,
                    )
                })
                .transpose()?;

        let presentation_state = if presentation.is_some() {
            PresentationState::Ready
        } else {
            PresentationState::Suspended
        };

        let wait_for_device = WaitForDevice(context.device.clone());

        Ok(Self {
            wait_for_device,
            presentation,
            sync,
            positions,
            current_frame: 0,
            presentation_state,
            spirv,
            context,
        })
    }

    pub(crate) fn framebuffer_changed(&mut self) {
        self.presentation_state = PresentationState::Recreate;
    }

    pub(crate) fn is_suspended(&self) -> bool {
        matches!(self.presentation_state, PresentationState::Suspended)
    }

    fn resize(&mut self) -> Result<(), VulkanError> {
        let old_swapchain = if let Some(previous) = &self.presentation {
            self.wait_for_device.idle()?;

            previous.presentation.swapchain.handle
        } else {
            vk::SwapchainKHR::null()
        };

        if let Some(presentation) =
            context::create_presentation(&self.context, old_swapchain)?
        {
            self.presentation = Some(PresentationResources::new(
                &self.context,
                presentation,
                &self.spirv,
                &self.positions,
                self.presentation.as_ref(),
            )?);
            self.presentation_state = PresentationState::Ready;
        } else {
            self.presentation_state = PresentationState::Suspended;
        }

        Ok(())
    }

    pub(crate) fn draw(&mut self) -> Result<(), VulkanError> {
        let (width, height) =
            self.context.surface.window.get_framebuffer_size();

        if width <= 0 || height <= 0 {
            self.presentation_state = PresentationState::Suspended;

            return Ok(());
        }

        if !matches!(self.presentation_state, PresentationState::Ready) {
            self.resize()?;
        }

        if self.is_suspended() {
            return Ok(());
        }

        let ready = match self.draw_frame() {
            Err(VulkanError::Call {
                result: vk::Result::ERROR_OUT_OF_DATE_KHR,
                ..
            }) => false,
            result => result?,
        };

        if !ready {
            self.presentation_state = PresentationState::Recreate;
        }

        Ok(())
    }

    fn draw_frame(&mut self) -> Result<bool, VulkanError> {
        let Some(resources) = &self.presentation else {
            return Ok(false);
        };

        let slot = self.current_frame;

        let sync = &self.sync[slot];

        let device = &self.context.device.handle;

        let swapchain = &resources.presentation.swapchain;

        let fence = [sync.fence.handle];

        // SAFETY: This slot's fence is initially signaled or attached to
        // its previous submission. The fence stays live through the wait.
        unsafe { device.wait_for_fences(&fence, true, u64::MAX) }
            .operation("wait for frame fence")?;

        // SAFETY: This slot's prior submission has completed its wait
        // on the acquire semaphore. The swapchain is live and current.
        let acquired = unsafe {
            swapchain.loader.acquire_next_image(
                swapchain.handle,
                ACQUIRE_TIMEOUT_NS,
                sync.available.handle,
                vk::Fence::null(),
            )
        };

        let (index, acquire_suboptimal) = match acquired {
            Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => {
                return Ok(true)
            }
            result => result.operation("acquire swapchain image")?,
        };

        let (command, finished) = usize::try_from(index)
            .ok()
            .and_then(|image| {
                resources.frames[slot]
                    .commands
                    .get(image)
                    .zip(resources.render_finished.get(image))
            })
            .ok_or(VulkanError::InvalidImageIndex(index))?;

        let waits = [sync.available.handle];

        let stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];

        let buffers = [*command];

        let signals = [finished.handle];

        let submit = [vk::SubmitInfo::default()
            .wait_semaphores(&waits)
            .wait_dst_stage_mask(&stages)
            .command_buffers(&buffers)
            .signal_semaphores(&signals)];

        // SAFETY: The slot's previous submission has finished, and a
        // new submission will use this fence.
        unsafe { device.reset_fences(&fence) }
            .operation("reset frame fence")?;

        // SAFETY: The command buffer belongs to this idle slot. The
        // acquire wait orders reuse of the image's present semaphore.
        unsafe { device.queue_submit(self.context.queue, &submit, fence[0]) }
            .operation("submit frame")?;

        let swapchains = [swapchain.handle];

        let indices = [index];

        let present = vk::PresentInfoKHR::default()
            .wait_semaphores(&signals)
            .swapchains(&swapchains)
            .image_indices(&indices);

        // SAFETY: This is the acquired image and its semaphore will be
        // signaled by the submission on this graphics/present queue.
        let present_suboptimal = unsafe {
            swapchain.loader.queue_present(self.context.queue, &present)
        }
        .operation("present frame")?;

        self.current_frame = (slot + 1) % FRAMES_IN_FLIGHT;

        Ok(!acquire_suboptimal && !present_suboptimal)
    }
}
