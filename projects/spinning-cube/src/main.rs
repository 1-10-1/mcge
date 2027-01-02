use std::{path::Path, process::ExitCode};

use origin::{application::Application, logging};

fn main() -> ExitCode {
    let _logging = match logging::init() {
        Ok(guard) => guard,
        Err(error) => {
            eprintln!("failed to initialize logging: {error:#}");

            return ExitCode::FAILURE;
        }
    };

    let shaders = Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders");

    match Application::new(&shaders).and_then(Application::run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(
                error = %format_args!("{error:#}"),
                "application failed"
            );

            ExitCode::FAILURE
        }
    }
}
