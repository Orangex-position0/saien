mod app;
mod cli;
mod error;
mod plan;
mod template;
mod terminal;

use std::process::ExitCode;

fn main() -> ExitCode {
    let result = app::preview(cli::request()).and_then(|plan| terminal::preview(&plan));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}
