use crate::{error::Error, plan::GenerationPlan};
use std::{
    io::{self, Write},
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
    use crate::execution::{CleanupKind, CleanupStatus};
    let mut text = format!("error: {}\nCleanup results\n\n", failure.error);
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
    writer
        .write_all(text.as_bytes())
        .map_err(|e| Error::io("write diagnostics", Path::new("<stderr>"), e))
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
}
