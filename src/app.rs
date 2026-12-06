use crate::{
    error::Error,
    plan::{self, GenerationPlan},
};
use std::path::PathBuf;

pub(crate) struct GenerateRequest {
    pub(crate) template: PathBuf,
    pub(crate) output: PathBuf,
    pub(crate) dry_run: bool,
    pub(crate) variables: Vec<String>,
}

pub(crate) fn preview(request: GenerateRequest) -> Result<GenerationPlan, Error> {
    if !request.dry_run {
        return Err(Error::validation(
            &request.output,
            "formal generation is not supported in this slice; use --dry-run",
        ));
    }
    if !request.variables.is_empty() {
        return Err(Error::validation(
            &request.template,
            "variables are not supported in this slice",
        ));
    }
    plan::build(&request.template, &request.output)
}
