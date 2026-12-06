mod app;
mod cli;
mod error;
mod execution;
mod plan;
mod template;
mod terminal;

use std::process::ExitCode;

fn main() -> ExitCode {
    let presentation = match app::run(cli::request()) {
        Ok(app::Outcome::Preview(plan)) => terminal::preview(&plan),
        Ok(app::Outcome::Generated(record)) => terminal::generated(&record),
        Err(app::Failure::BeforeExecution(error)) => {
            eprintln!("error: {error}");
            return ExitCode::from(error.exit_code());
        }
        Err(app::Failure::DuringExecution(failure)) => {
            if let Err(error) = terminal::retained(&failure, &mut std::io::stderr().lock()) {
                eprintln!("error presenting failure: {error}");
            }
            return ExitCode::FAILURE;
        }
    };
    match presentation {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}
