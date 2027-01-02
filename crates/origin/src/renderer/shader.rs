use std::{
    ffi::{CString, NulError},
    path::{Path, PathBuf},
};

use shader_slang::{self as slang, Downcast};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ShaderError {
    #[error("failed to create Slang global session")]
    GlobalSession,
    #[error("failed to create Slang compiler session")]
    Session,
    #[error("shader path {path:?} contains a NUL byte")]
    InvalidPath {
        path: PathBuf,
        #[source]
        source: NulError,
    },
}

pub struct ShaderCompiler {
    session: slang::Session,
    _global_session: slang::GlobalSession,
}

impl ShaderCompiler {
    pub(crate) fn new(directory: &Path) -> Result<Self, ShaderError> {
        let global =
            slang::GlobalSession::new().ok_or(ShaderError::GlobalSession)?;

        let target = [slang::TargetDesc::default()
            .format(slang::CompileTarget::Spirv)
            .profile(global.find_profile("spirv_1_5"))];

        let path = CString::new(directory.to_string_lossy().as_bytes())
            .map_err(|source| ShaderError::InvalidPath {
                path: directory.to_owned(),
                source,
            })?;

        let paths = [path.as_ptr()];

        let options =
            slang::CompilerOptions::default().vulkan_use_entry_point_name(true);

        let desc = slang::SessionDesc::default()
            .targets(&target)
            .search_paths(&paths)
            .options(&options);

        let session =
            global.create_session(&desc).ok_or(ShaderError::Session)?;

        tracing::debug!(
            directory = %directory.display(),
            "Slang session created"
        );

        Ok(Self { session, _global_session: global })
    }
}
