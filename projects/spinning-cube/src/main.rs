use std::process::ExitCode;

use origin::{application::Application, logging};

fn main() -> ExitCode {
    let _logging = match logging::init() {
        Ok(guard) => guard,
        Err(error) => {
            eprintln!("failed to initialize logging: {error:#}");

            return ExitCode::FAILURE;
        }
    };

    match Application::new().and_then(Application::run) {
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
