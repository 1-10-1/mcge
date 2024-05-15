use ash::vk;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum VulkanError {
    #[error("failed to load Vulkan: {0}")]
    Loader(#[from] ash::LoadingError),
    #[error("display handle unavailable: {0}")]
    DisplayHandle(#[from] raw_window_handle::HandleError),
    #[error("{operation} failed: {result}")]
    Call { operation: &'static str, result: vk::Result },
}
