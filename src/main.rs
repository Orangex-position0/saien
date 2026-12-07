mod app;
mod cli;
mod error;
mod execution;
mod plan;
mod template;
mod terminal;

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut failure_presentation = terminal::FailurePresentation::default();
    let presentation = match app::run(cli::request(), |failure| {
        terminal::choose(failure, &mut failure_presentation)
    }) {
        Ok(app::Outcome::Preview(plan)) => terminal::preview(&plan),
        Ok(app::Outcome::Generated(record)) => terminal::generated(&record),
        Err(app::Failure::BeforeExecution(error)) => {
            eprintln!("error: {error}");
            return ExitCode::from(error.exit_code());
        }
        Err(app::Failure::DuringExecution { failure, cleanup }) => {
            let result = terminal::failure_result(
                &failure,
                cleanup.as_ref(),
                &failure_presentation,
                &mut std::io::stderr().lock(),
            );
            if let Err(error) = result {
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
