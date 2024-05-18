use std::process::ExitCode;

use glfw::{ClientApiHint, WindowHint, WindowMode};
use origin::{logging, renderer::vulkan::Instance};

fn main() -> ExitCode {
    let _logging = match logging::init() {
        Ok(guard) => guard,
        Err(error) => {
            eprintln!("failed to initialize logging: {error:#}");

            return ExitCode::FAILURE;
        }
    };

    let Ok(mut glfw) = glfw::init(|error, description| {
        tracing::error!(target: "glfw", ?error, %description, "GLFW error");
    }) else {
        return ExitCode::FAILURE;
    };

    glfw.window_hint(WindowHint::ClientApi(ClientApiHint::NoApi));

    let Some((window, _events)) =
        glfw.create_window(800, 600, "Origin", WindowMode::Windowed)
    else {
        return ExitCode::FAILURE;
    };

    let _instance = match Instance::new(&window) {
        Ok(instance) => instance,
        Err(error) => {
            tracing::error!(%error, "failed to create Vulkan instance");

            return ExitCode::FAILURE;
        }
    };

    while !window.should_close() {
        glfw.wait_events();
    }

    ExitCode::SUCCESS
}
