use crate::{error::Error, plan::GenerationPlan};
use std::{
    io::{self, BufRead, IsTerminal, Write},
    path::Path,
};

pub(crate) fn preview(plan: &GenerationPlan) -> Result<(), Error> {
    let mut text = format!(
        "Preview (not written)\nOutput: {}\n\n",
        plan.output.display()
    );
    for directory in &plan.directories {
        text.push_str(&format!("DIR  {}\n", directory.display()));
    }
    for file in &plan.files {
        text.push_str(&format!(
            "FILE {} ({} bytes)\n",
            file.relative.display(),
            file.bytes.len()
        ));
    }
    text.push_str(&format!(
        "\nPlanned new: {} directories, {} files\n",
        plan.directories.len(),
        plan.files.len()
    ));
    io::stdout()
        .lock()
        .write_all(text.as_bytes())
        .map_err(|e| Error::io("write output", Path::new("<stdout>"), e))
}

pub(crate) fn generated(record: &crate::execution::ExecutionRecord) -> Result<(), Error> {
    let text = creation_list(record, "Generated", "Created");
    io::stdout()
        .lock()
        .write_all(text.as_bytes())
        .map_err(|e| Error::io("write output", Path::new("<stdout>"), e))
}

pub(crate) fn retained(
    failure: &crate::execution::ExecutionFailure,
    writer: &mut impl Write,
) -> Result<(), Error> {
    let text = format!(
        "error: {}\n{}",
        failure.error,
        creation_list(&failure.record, "Created content retained", "Remaining")
    );
    writer
        .write_all(text.as_bytes())
        .map_err(|e| Error::io("write diagnostics", Path::new("<stderr>"), e))
}

pub(crate) fn cleaned(
    failure: &crate::execution::ExecutionFailure,
    report: &crate::execution::CleanupReport,
    writer: &mut impl Write,
) -> Result<(), Error> {
    let text = format!("error: {}\n{}", failure.error, cleanup_list(report));
    writer
        .write_all(text.as_bytes())
        .map_err(|e| Error::io("write diagnostics", Path::new("<stderr>"), e))
}

fn cleanup_list(report: &crate::execution::CleanupReport) -> String {
    use crate::execution::{CleanupKind, CleanupStatus};
    let mut text = "Cleanup results\n\n".to_owned();
    let (mut removed, mut retained, mut failed, mut absent) = (0, 0, 0, 0);
    for entry in &report.entries {
        let (kind, unfinished) = match entry.kind {
            CleanupKind::Directory => ("DIR", ""),
            CleanupKind::File { unfinished } => {
                ("FILE", if unfinished { " [unfinished file]" } else { "" })
            }
        };
        let (label, reason) = match &entry.status {
            CleanupStatus::Removed { already_absent } => {
                if *already_absent {
                    absent += 1;
                    ("ALREADY ABSENT", String::new())
                } else {
                    removed += 1;
                    ("REMOVED", String::new())
                }
            }
            CleanupStatus::Retained(reason) => {
                retained += 1;
                ("RETAINED", format!(": {reason}"))
            }
            CleanupStatus::DeletionFailed(error) => {
                failed += 1;
                ("DELETE FAILED", format!(": {error}"))
            }
        };
        text.push_str(&format!(
            "{label} {kind} {}{unfinished}{reason}\n",
            entry.path.display()
        ));
    }
    text.push_str(&format!(
        "\nCleanup: {removed} removed, {retained} retained, {failed} deletion-failed\n"
    ));
    if absent > 0 {
        text.push_str(&format!("Already absent: {absent} (not removed by this invocation; no remaining content at these paths)\n"));
    }
    if retained == 0 && failed == 0 {
        text.push_str(
            "All content created by this invocation has been cleaned. Generation failed.\n",
        );
    } else {
        text.push_str(
            "Cleanup incomplete; remaining locations are listed above. Generation failed.\n",
        );
    }
    text
}

fn creation_list(record: &crate::execution::ExecutionRecord, title: &str, summary: &str) -> String {
    use crate::execution::{CreatedKind, WriteState};
    let mut text = format!("{title}\n\n");
    let mut directories = 0;
    let mut files = 0;
    for entry in &record.entries {
        let unknown = if entry.identity.is_none() {
            " [identity unknown]"
        } else {
            ""
        };
        match &entry.kind {
            CreatedKind::Directory => {
                directories += 1;
                text.push_str(&format!("DIR  {}{unknown}\n", entry.path.display()));
            }
            CreatedKind::File { written, state } => {
                files += 1;
                let unfinished = match state {
                    WriteState::Incomplete => " unfinished",
                    WriteState::Complete => "",
                };
                text.push_str(&format!(
                    "FILE {} ({} bytes written){unfinished}{unknown}\n",
                    entry.path.display(),
                    written.len()
                ));
            }
        }
    }
    if record.entries.is_empty() {
        text.push_str("No content was created.\n");
    }
    text.push_str(&format!(
        "\n{summary}: {directories} directories, {files} files\n"
    ));
    text
}

#[derive(Default)]
pub(crate) struct FailurePresentation {
    context_shown: bool,
    choice: Option<crate::app::Choice>,
    selection_error: Option<Error>,
}

pub(crate) fn choose(
    failure: &crate::execution::ExecutionFailure,
    presentation: &mut FailurePresentation,
) -> crate::app::Choice {
    let stdin = io::stdin();
    let stderr = io::stderr();
    choose_with_io(
        failure,
        stdin.is_terminal() && stderr.is_terminal(),
        &mut stdin.lock(),
        &mut stderr.lock(),
        presentation,
    )
}

fn choose_with_io(
    failure: &crate::execution::ExecutionFailure,
    interactive: bool,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    presentation: &mut FailurePresentation,
) -> crate::app::Choice {
    let choice = if interactive {
        match choose_interactive(failure, reader, writer, presentation) {
            Ok(choice) => choice,
            Err(error) => {
                presentation.selection_error = Some(Error::io(
                    "request failure choice",
                    Path::new("<terminal>"),
                    error,
                ));
                crate::app::Choice::Cancelled
            }
        }
    } else {
        crate::app::Choice::Unavailable
    };
    presentation.choice = Some(choice);
    choice
}

fn choose_interactive(
    failure: &crate::execution::ExecutionFailure,
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    presentation: &mut FailurePresentation,
) -> io::Result<crate::app::Choice> {
    let text = format!(
        "error: {}\n{}",
        failure.error,
        creation_list(&failure.record, "Created before failure", "Created")
    );
    writer.write_all(text.as_bytes())?;
    presentation.context_shown = true;
    read_choice(reader, writer)
}

fn read_choice(
    reader: &mut impl BufRead,
    writer: &mut impl Write,
) -> io::Result<crate::app::Choice> {
    use crate::app::Choice;
    loop {
        writer
            .write_all(b"Keep or clean created content? [k]eep / [c]lean / [q]cancel (keep): ")?;
        writer.flush()?;
        let mut line = String::new();
        match reader.read_line(&mut line) {
            Ok(0) => return Ok(Choice::Cancelled),
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {
                return Ok(Choice::Cancelled);
            }
            Err(error) => return Err(error),
        }
        match line.trim().to_ascii_lowercase().as_str() {
            "k" | "keep" => return Ok(Choice::Keep),
            "c" | "clean" => return Ok(Choice::Clean),
            "q" | "cancel" | "\u{1b}" => return Ok(Choice::Cancelled),
            _ => writer.write_all(b"Enter k (keep), c (clean), or q (cancel and keep).\n")?,
        }
    }
}

pub(crate) fn failure_result(
    failure: &crate::execution::ExecutionFailure,
    cleanup: Option<&crate::execution::CleanupReport>,
    presentation: &FailurePresentation,
    writer: &mut impl Write,
) -> Result<(), Error> {
    use crate::app::Choice;
    let notice = match presentation.choice {
        Some(Choice::Keep) => "Choice: keep created content.\n",
        Some(Choice::Clean) => "Choice: clean created content.\n",
        Some(Choice::Cancelled) => "Choice cancelled; created content retained.\n",
        Some(Choice::Unavailable) => "No usable interactive terminal; created content retained.\n",
        None => "",
    };
    let mut text = notice.to_owned();
    if let Some(error) = &presentation.selection_error {
        text.push_str(&format!("error selecting failure action: {error}\n"));
    }
    writer
        .write_all(text.as_bytes())
        .map_err(|e| Error::io("write diagnostics", Path::new("<stderr>"), e))?;
    if !presentation.context_shown {
        return match cleanup {
            Some(report) => cleaned(failure, report, writer),
            None => retained(failure, writer),
        };
    }
    let text = match cleanup {
        Some(report) => cleanup_list(report),
        None if failure.record.entries.is_empty() => {
            "No content was created. Generation failed.\n".to_owned()
        }
        None => {
            "All created content listed above remains retained. Generation failed.\n".to_owned()
        }
    };
    writer
        .write_all(text.as_bytes())
        .map_err(|e| Error::io("write diagnostics", Path::new("<stderr>"), e))
}

#[cfg(test)]
mod tests {
    use crate::{
        execution::{self, Fault},
        plan,
    };
    use std::fs;

    #[test]
    fn failure_diagnostics_keep_the_original_error_and_actual_unfinished_entries() {
        for fault in [
            Fault::CreatedFile(0),
            Fault::PartialFile { index: 1, bytes: 3 },
        ] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().canonicalize().unwrap();
            fs::create_dir_all(root.join("template/files")).unwrap();
            fs::write(
                root.join("template/template.toml"),
                "schema_version=1\nname='example'",
            )
            .unwrap();
            for name in ["a.txt", "b.txt", "c.txt"] {
                fs::write(root.join("template/files").join(name), "abcdef").unwrap();
            }
            let plan = plan::build(&root.join("template"), &root.join("out"), &[]).unwrap();
            let failure = execution::execute_with_fault(plan, fault).unwrap_err();
            let mut sink = Vec::new();
            super::retained(&failure, &mut sink).unwrap();
            let text = String::from_utf8(sink).unwrap();
            assert!(text.contains("injected"), "{text}");
            assert!(text.contains("retained"), "{text}");
            assert!(text.contains("unfinished"), "{text}");
            assert!(!text.contains("c.txt"), "{text}");
            match fault {
                Fault::CreatedFile(_) => assert!(
                    text.contains("identity unknown") && text.contains("0 bytes written"),
                    "{text}"
                ),
                Fault::PartialFile { .. } => assert!(
                    text.contains("3 bytes written")
                        && text.contains("Remaining: 1 directories, 2 files"),
                    "{text}"
                ),
            }
        }
    }
    #[test]
    fn choice_input_accepts_actions_retries_invalid_lines_and_cancels_on_eof() {
        use crate::app::Choice;
        for (input, expected) in [
            ("k\n", Choice::Keep),
            (" keep \r\n", Choice::Keep),
            ("CLEAN\n", Choice::Clean),
            ("c\n", Choice::Clean),
            ("q\n", Choice::Cancelled),
            ("cancel\n", Choice::Cancelled),
            ("\u{1b}\n", Choice::Cancelled),
            ("", Choice::Cancelled),
            ("invalid\n\nclean\n", Choice::Clean),
            ("invalid\n", Choice::Cancelled),
        ] {
            let mut output = Vec::new();
            let choice = super::read_choice(&mut input.as_bytes(), &mut output).unwrap();
            assert_eq!(choice, expected, "input {input:?}");
            assert!(String::from_utf8_lossy(&output).contains("[k]eep / [c]lean / [q]cancel"));
        }
    }

    #[test]
    fn interactive_results_do_not_repeat_the_original_error_or_creation_list() {
        use crate::app::Choice;
        for (input, expected) in [
            ("keep\n", Choice::Keep),
            ("clean\n", Choice::Clean),
            ("q\n", Choice::Cancelled),
            ("", Choice::Cancelled),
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
            let plan = plan::build(&root.join("template"), &root.join("out"), &[]).unwrap();
            let failure =
                execution::execute_with_fault(plan, Fault::PartialFile { index: 0, bytes: 3 })
                    .unwrap_err();
            let mut presentation = super::FailurePresentation::default();
            let mut output = Vec::new();
            let choice = super::choose_with_io(
                &failure,
                true,
                &mut input.as_bytes(),
                &mut output,
                &mut presentation,
            );
            assert_eq!(choice, expected);
            assert_eq!(fs::read(root.join("out/a")).unwrap(), b"abc");
            let cleanup = if choice == Choice::Clean {
                Some(execution::clean(&failure.record))
            } else {
                None
            };
            super::failure_result(&failure, cleanup.as_ref(), &presentation, &mut output).unwrap();
            let text = String::from_utf8(output).unwrap();
            assert_eq!(
                text.matches("injected partial write failure").count(),
                1,
                "{text}"
            );
            assert_eq!(text.matches("3 bytes written").count(), 1, "{text}");
            assert!(text.contains("Generation failed"), "{text}");
            if choice == Choice::Clean {
                assert!(
                    text.contains("All content created by this invocation has been cleaned"),
                    "{text}"
                );
            } else {
                assert!(text.contains("retained"), "{text}");
            }
        }
    }

    #[test]
    fn unusable_terminal_does_not_read_even_a_clean_command() {
        let failure = execution::ExecutionFailure {
            error: crate::error::Error::io(
                "create",
                std::path::Path::new("out"),
                std::io::Error::other("original failure"),
            ),
            record: execution::ExecutionRecord::default(),
        };
        let mut input = "clean\n".as_bytes();
        let mut output = Vec::new();
        let mut presentation = super::FailurePresentation::default();
        assert_eq!(
            super::choose_with_io(&failure, false, &mut input, &mut output, &mut presentation),
            crate::app::Choice::Unavailable
        );
        assert_eq!(input, b"clean\n");
        assert!(output.is_empty());
        super::failure_result(&failure, None, &presentation, &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("No usable interactive terminal"), "{text}");
        assert_eq!(text.matches("original failure").count(), 1, "{text}");
        assert!(!text.contains("Keep or clean"), "{text}");
    }
    #[test]
    fn unreadable_choice_preserves_content_and_reports_selection_error() {
        let failure = execution::ExecutionFailure {
            error: crate::error::Error::io(
                "write",
                std::path::Path::new("out"),
                std::io::Error::other("original write failure"),
            ),
            record: execution::ExecutionRecord::default(),
        };
        let mut input = &b"\xff\n"[..];
        let mut output = Vec::new();
        let mut presentation = super::FailurePresentation::default();
        assert_eq!(
            super::choose_with_io(&failure, true, &mut input, &mut output, &mut presentation),
            crate::app::Choice::Cancelled
        );
        super::failure_result(&failure, None, &presentation, &mut output).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("Choice cancelled"), "{text}");
        assert!(text.contains("error selecting failure action"), "{text}");
        assert_eq!(text.matches("original write failure").count(), 1, "{text}");
        assert!(!text.contains("Cleanup results"), "{text}");
    }
}
