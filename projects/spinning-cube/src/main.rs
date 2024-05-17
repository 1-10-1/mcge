use std::process::ExitCode;

use glfw::{ClientApiHint, WindowHint, WindowMode};
use origin::renderer::vulkan::Instance;

fn main() -> ExitCode {
    let Ok(mut glfw) = glfw::init(|error, description| {
        eprintln!("GLFW {error:?}: {description}");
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
            eprintln!("{error}");

            return ExitCode::FAILURE;
        }
    };

    while !window.should_close() {
        glfw.wait_events();
    }

    ExitCode::SUCCESS
}
