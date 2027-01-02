use ash::vk;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum VulkanError {
    #[error("failed to load Vulkan: {0}")]
    Loader(#[from] ash::LoadingError),
    #[error("native window or display handle unavailable: {0}")]
    WindowHandle(#[from] raw_window_handle::HandleError),
    #[error("{operation} failed: {result}")]
    Call { operation: &'static str, result: vk::Result },
    #[error("no suitable Vulkan graphics device: {0}")]
    NoGraphicsDevice(String),
    #[error("invalid GPU resource: {0}")]
    InvalidResource(&'static str),
    #[error("invalid size or queue index: {0}")]
    IntegerConversion(#[from] std::num::TryFromIntError),
    #[error("invalid command buffer count: {0}")]
    CommandBufferCount(#[source] std::num::TryFromIntError),
    #[error("surface has no formats")]
    NoSurfaceFormats,
    #[error("surface has no supported composite alpha mode")]
    NoCompositeAlpha,
    #[error("surface images do not support color attachments")]
    NoSurfaceColorAttachment,
    #[error("swapchain returned invalid image index {0}")]
    InvalidImageIndex(u32),
    #[error("pipeline creation returned no pipeline")]
    NoPipeline,
}

pub(super) trait VulkanResultExt<T> {
    fn operation(self, operation: &'static str) -> Result<T, VulkanError>;
}

impl<T> VulkanResultExt<T> for Result<T, vk::Result> {
    fn operation(self, operation: &'static str) -> Result<T, VulkanError> {
        self.map_err(|result| VulkanError::Call { operation, result })
    }
}
