use crate::app::{FailurePolicy, GenerateRequest};
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about = "Preview or generate local file templates")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Generate {
        template: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long)]
        dry_run: bool,
        #[arg(long = "set")]
        variables: Vec<String>,
        #[arg(long, default_value = "ask")]
        on_error: FailurePolicy,
    },
}

pub(crate) fn request() -> GenerateRequest {
    match Cli::parse().command {
        Command::Generate {
            template,
            output,
            dry_run,
            variables,
            on_error,
        } => GenerateRequest {
            template,
            output,
            dry_run,
            variables,
            on_error,
        },
    }
}
