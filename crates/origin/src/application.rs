use std::{fmt, rc::Rc};

use anyhow::{Context, Result};
use glfw::{ClientApiHint, WindowHint, WindowMode};

use crate::renderer::vulkan::{self, Surface};

pub struct Application {
    _surface: Surface,
    window: Rc<glfw::PWindow>,
    glfw: glfw::Glfw,
}

impl fmt::Debug for Application {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Application").finish_non_exhaustive()
    }
}

impl Application {
    pub fn new() -> Result<Self> {
        tracing::info!("initializing application");

        let mut glfw = glfw::init(|error, description| {
            tracing::error!(target: "glfw", ?error, %description, "GLFW error");
        })
        .context("initialize GLFW")?;

        tracing::debug!("GLFW initialized");

        glfw.window_hint(WindowHint::ClientApi(ClientApiHint::NoApi));

        let (window, _events) = glfw
            .create_window(800, 600, "Origin", WindowMode::Windowed)
            .context("create window")?;

        tracing::info!("window created");

        let window = Rc::new(window);

        let surface = vulkan::create_surface(&window)
            .context("initialize Vulkan presentation surface")?;

        Ok(Self { _surface: surface, window, glfw })
    }

    pub fn run(mut self) {
        while !self.window.should_close() {
            self.glfw.wait_events();
        }

        tracing::info!("window closed");
    }
}
