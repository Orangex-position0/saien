use crate::{
    error::Error,
    execution::{self, ExecutionFailure, ExecutionRecord},
    plan::{self, GenerationPlan},
};
use std::{path::PathBuf, str::FromStr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FailurePolicy {
    Ask,
    Keep,
    Clean,
}

impl FromStr for FailurePolicy {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "ask" => Ok(Self::Ask),
            "keep" => Ok(Self::Keep),
            "clean" => Ok(Self::Clean),
            _ => Err("expected ask, keep or clean".to_owned()),
        }
    }
}

pub(crate) struct GenerateRequest {
    pub(crate) template: PathBuf,
    pub(crate) output: PathBuf,
    pub(crate) dry_run: bool,
    pub(crate) variables: Vec<String>,
    pub(crate) on_error: FailurePolicy,
}

pub(crate) enum Outcome {
    Preview(GenerationPlan),
    Generated(ExecutionRecord),
}

#[derive(Debug)]
pub(crate) enum Failure {
    BeforeExecution(Error),
    DuringExecution(ExecutionFailure),
}

pub(crate) fn run(request: GenerateRequest) -> Result<Outcome, Failure> {
    if !request.dry_run && request.on_error != FailurePolicy::Keep {
        return Err(Failure::BeforeExecution(Error::validation(
            &request.output,
            "this failure policy is not supported yet; formal generation requires --on-error keep",
        )));
    }
    let plan = plan::build(&request.template, &request.output, &request.variables)
        .map_err(Failure::BeforeExecution)?;
    if request.dry_run {
        Ok(Outcome::Preview(plan))
    } else {
        execution::execute(plan)
            .map(Outcome::Generated)
            .map_err(Failure::DuringExecution)
    }
}
