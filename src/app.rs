use crate::{
    error::Error,
    execution::{self, CleanupReport, ExecutionFailure, ExecutionRecord},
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
    DuringExecution {
        failure: ExecutionFailure,
        cleanup: Option<CleanupReport>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Keep,
    Clean,
    Cancelled,
    Unavailable,
}

pub(crate) fn run(
    request: GenerateRequest,
    select: impl FnMut(&ExecutionFailure) -> Choice,
) -> Result<Outcome, Failure> {
    run_inner(
        request,
        select,
        #[cfg(test)]
        None,
    )
}

fn run_inner(
    request: GenerateRequest,
    mut select: impl FnMut(&ExecutionFailure) -> Choice,
    #[cfg(test)] fault: Option<execution::Fault>,
) -> Result<Outcome, Failure> {
    let plan = plan::build(&request.template, &request.output, &request.variables)
        .map_err(Failure::BeforeExecution)?;
    if request.dry_run {
        Ok(Outcome::Preview(plan))
    } else {
        #[cfg(test)]
        let result = match fault {
            Some(fault) => execution::execute_with_fault(plan, fault),
            None => execution::execute(plan),
        };
        #[cfg(not(test))]
        let result = execution::execute(plan);
        result.map(Outcome::Generated).map_err(|failure| {
            let choice = match request.on_error {
                FailurePolicy::Ask => select(&failure),
                FailurePolicy::Keep => Choice::Keep,
                FailurePolicy::Clean => Choice::Clean,
            };
            let cleanup = match choice {
                Choice::Clean => Some(execution::clean(&failure.record)),
                Choice::Keep | Choice::Cancelled | Choice::Unavailable => None,
            };
            Failure::DuringExecution { failure, cleanup }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn clean_failure_keeps_original_error_reports_all_removed_and_stays_failed() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::create_dir_all(root.join("template/files")).unwrap();
        fs::write(
            root.join("template/template.toml"),
            "schema_version=1\nname='example'",
        )
        .unwrap();
        fs::write(root.join("template/files/a"), b"abcdef").unwrap();
        fs::write(root.join("template/files/b"), b"abcdef").unwrap();
        for policy in [FailurePolicy::Clean, FailurePolicy::Keep] {
            let output = root.join(if policy == FailurePolicy::Clean {
                "clean"
            } else {
                "keep"
            });
            let result = run_inner(
                GenerateRequest {
                    template: root.join("template"),
                    output: output.clone(),
                    dry_run: false,
                    variables: vec![],
                    on_error: policy,
                },
                |_| panic!("explicit policy must not ask"),
                Some(execution::Fault::PartialFile { index: 1, bytes: 3 }),
            );
            let Err(Failure::DuringExecution { failure, cleanup }) = result else {
                panic!("generation must still fail")
            };
            assert_eq!(failure.error.exit_code(), 1);
            assert_eq!(failure.record.entries.len(), 3);
            let mut sink = Vec::new();
            if policy == FailurePolicy::Clean {
                let report = cleanup.unwrap();
                crate::terminal::cleaned(&failure, &report, &mut sink).unwrap();
                assert!(!output.exists());
                let text = String::from_utf8(sink).unwrap();
                assert!(text.contains("injected partial write failure"), "{text}");
                assert!(
                    text.contains("Cleanup: 3 removed, 0 retained, 0 deletion-failed"),
                    "{text}"
                );
                assert!(text.contains("All content created by this invocation has been cleaned. Generation failed."), "{text}");
            } else {
                assert!(cleanup.is_none());
                assert_eq!(fs::read(output.join("a")).unwrap(), b"abcdef");
                assert_eq!(fs::read(output.join("b")).unwrap(), b"abc");
            }
        }
    }

    #[test]
    fn preview_and_prewrite_errors_do_not_execute_or_clean() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::create_dir_all(root.join("template/files")).unwrap();
        fs::write(
            root.join("template/template.toml"),
            "schema_version=1\nname='example'",
        )
        .unwrap();
        fs::write(root.join("template/files/a"), b"abcdef").unwrap();
        let request = |dry_run| GenerateRequest {
            template: root.join("template"),
            output: root.join("out"),
            dry_run,
            variables: vec![],
            on_error: FailurePolicy::Clean,
        };
        assert!(matches!(
            run_inner(
                request(true),
                |_| panic!("preview must not ask"),
                Some(execution::Fault::CreatedFile(0))
            ),
            Ok(Outcome::Preview(_))
        ));
        assert!(!root.join("out").exists());
        fs::create_dir(root.join("out")).unwrap();
        fs::write(root.join("out/a"), b"original").unwrap();
        assert!(matches!(
            run_inner(
                request(false),
                |_| panic!("validation must not ask"),
                Some(execution::Fault::CreatedFile(0))
            ),
            Err(Failure::BeforeExecution(_))
        ));
        assert_eq!(fs::read(root.join("out/a")).unwrap(), b"original");
    }
    #[test]
    fn ask_interprets_each_choice_and_keeps_original_failure_context() {
        for choice in [
            Choice::Keep,
            Choice::Clean,
            Choice::Cancelled,
            Choice::Unavailable,
        ] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().canonicalize().unwrap();
            fs::create_dir_all(root.join("template/files")).unwrap();
            fs::write(
                root.join("template/template.toml"),
                "schema_version=1\nname='example'",
            )
            .unwrap();
            fs::write(root.join("template/files/a"), b"abcdef").unwrap();
            let mut calls = 0;
            let result = run_inner(
                GenerateRequest {
                    template: root.join("template"),
                    output: root.join("out"),
                    dry_run: false,
                    variables: vec![],
                    on_error: FailurePolicy::Ask,
                },
                |context| {
                    calls += 1;
                    assert!(
                        context
                            .error
                            .to_string()
                            .contains("injected partial write failure")
                    );
                    assert_eq!(context.record.entries.len(), 2);
                    assert_eq!(fs::read(root.join("out/a")).unwrap(), b"abc");
                    choice
                },
                Some(execution::Fault::PartialFile { index: 0, bytes: 3 }),
            );
            let Err(Failure::DuringExecution { failure, cleanup }) = result else {
                panic!("generation must remain failed")
            };
            assert_eq!(calls, 1);
            assert_eq!(failure.error.exit_code(), 1);
            assert_eq!(failure.record.entries.len(), 2);
            assert_eq!(cleanup.is_some(), choice == Choice::Clean);
            if choice == Choice::Clean {
                assert!(!root.join("out").exists());
            } else {
                assert_eq!(fs::read(root.join("out/a")).unwrap(), b"abc");
            }
        }
    }

    #[test]
    fn successful_preview_and_invalid_requests_never_ask_for_any_policy() {
        for policy in [
            FailurePolicy::Ask,
            FailurePolicy::Keep,
            FailurePolicy::Clean,
        ] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().canonicalize().unwrap();
            fs::create_dir_all(root.join("template/files")).unwrap();
            fs::write(
                root.join("template/template.toml"),
                "schema_version=1\nname='example'",
            )
            .unwrap();
            fs::write(root.join("template/files/a"), b"abcdef").unwrap();
            let request = |dry_run| GenerateRequest {
                template: root.join("template"),
                output: root.join("out"),
                dry_run,
                variables: vec![],
                on_error: policy,
            };
            assert!(matches!(
                run(request(true), |_| panic!("preview must not ask")),
                Ok(Outcome::Preview(_))
            ));
            assert!(!root.join("out").exists());
            assert!(matches!(
                run(request(false), |_| panic!("success must not ask")),
                Ok(Outcome::Generated(_))
            ));
            assert!(matches!(
                run(request(false), |_| panic!("conflict must not ask")),
                Err(Failure::BeforeExecution(_))
            ));
            assert_eq!(fs::read(root.join("out/a")).unwrap(), b"abcdef");
        }
    }
}
