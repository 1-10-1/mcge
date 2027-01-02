use std::{fmt, path::Path, rc::Rc};

use anyhow::{Context, Result};
use glfw::{ClientApiHint, WindowEvent, WindowHint, WindowMode};

use crate::renderer::{shader::ShaderCompiler, vulkan::Renderer};

pub struct Application {
    renderer: Renderer,
    window: Rc<glfw::PWindow>,
    events: glfw::GlfwReceiver<(f64, WindowEvent)>,
    glfw: glfw::Glfw,
}

impl fmt::Debug for Application {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Application").finish_non_exhaustive()
    }
}

impl Application {
    pub fn new(shader_directory: &Path) -> Result<Self> {
        tracing::info!(
            shader_directory = %shader_directory.display(),
            "initializing application"
        );

        let compiler = ShaderCompiler::new(shader_directory)
            .context("create shader compiler")?;

        let spirv = compiler
            .compile("triangle", &["vertMain", "fragMain"])
            .context("compile triangle shader")?;

        let mut glfw = glfw::init(|error, description| {
            tracing::error!(target: "glfw", ?error, %description, "GLFW error");
        })
        .context("initialize GLFW")?;

        tracing::debug!("GLFW initialized");

        glfw.window_hint(WindowHint::ClientApi(ClientApiHint::NoApi));

        let (mut window, events) = glfw
            .create_window(800, 600, "Origin", WindowMode::Windowed)
            .context("create window")?;

        window.set_framebuffer_size_polling(true);

        tracing::info!("window created");

        let window = Rc::new(window);

        let renderer = Renderer::new(&window, spirv)
            .context("initialize Vulkan renderer")?;

        Ok(Self { renderer, window, events, glfw })
    }

    pub fn run(mut self) -> Result<()> {
        while !self.window.should_close() {
            if self.renderer.is_suspended() {
                self.glfw.wait_events();
            } else {
                self.glfw.poll_events();
            }

            if self.window.should_close() {
                break;
            }

            let mut framebuffer_changed = false;

            for (_, event) in glfw::flush_messages(&self.events) {
                framebuffer_changed |=
                    matches!(event, WindowEvent::FramebufferSize(_, _));
            }

            if framebuffer_changed {
                self.renderer.framebuffer_changed();
            }

            self.renderer.draw().context("draw Vulkan frame")?;
        }

        tracing::info!("window closed");

        Ok(())
    }
}
