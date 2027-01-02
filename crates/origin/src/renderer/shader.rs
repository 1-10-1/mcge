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
    #[error("failed to load shader: {0}")]
    Load(#[source] slang::Error),
    #[error("shader entry point '{0}' not found")]
    MissingEntrypoint(String),
    #[error("failed to compose shader: {0}")]
    Compose(#[source] slang::Error),
    #[error("failed to link shader: {0}")]
    Link(#[source] slang::Error),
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

    pub(crate) fn link(
        &self,
        module_name: &str,
        entrypoints: &[&str],
    ) -> Result<(), ShaderError> {
        tracing::info!(module = module_name, ?entrypoints, "compiling shader");

        let module =
            self.session.load_module(module_name).map_err(ShaderError::Load)?;

        let mut components = vec![module.downcast().clone()];

        for &name in entrypoints {
            let entrypoint =
                module.find_entry_point_by_name(name).ok_or_else(|| {
                    ShaderError::MissingEntrypoint(name.to_owned())
                })?;

            components.push(entrypoint.downcast().clone());
        }

        let _program = self
            .session
            .create_composite_component_type(&components)
            .map_err(ShaderError::Compose)?
            .link()
            .map_err(ShaderError::Link)?;

        Ok(())
    }
}
