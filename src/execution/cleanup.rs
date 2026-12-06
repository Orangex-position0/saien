use super::{CreatedEntry, CreatedKind, ExecutionRecord, WriteState};
use crate::{error::Error, plan};
use file_id::get_file_id;
use std::{
    fs,
    io::{self, Read},
    path::PathBuf,
};

#[derive(Debug, Default)]
pub(crate) struct CleanupReport {
    pub(crate) entries: Vec<CleanupEntry>,
}

#[derive(Debug)]
pub(crate) struct CleanupEntry {
    pub(crate) path: PathBuf,
    pub(crate) kind: CleanupKind,
    pub(crate) status: CleanupStatus,
}

#[derive(Debug)]
pub(crate) enum CleanupKind {
    Directory,
    File { unfinished: bool },
}

#[derive(Debug)]
pub(crate) enum CleanupStatus {
    Removed { already_absent: bool },
    Retained(String),
    DeletionFailed(Error),
}

pub(crate) fn clean(record: &ExecutionRecord) -> CleanupReport {
    clean_inner(
        record,
        #[cfg(test)]
        None,
    )
}

fn clean_inner(
    record: &ExecutionRecord,
    #[cfg(test)] fail_delete: Option<&std::path::Path>,
) -> CleanupReport {
    let mut candidates: Vec<_> = record.entries.iter().collect();
    candidates.sort_by_key(|entry| {
        (
            matches!(entry.kind, CreatedKind::Directory),
            std::cmp::Reverse(entry.path.components().count()),
        )
    });
    let mut report = CleanupReport::default();
    for entry in candidates {
        let status = match verify(entry) {
            Err(reason) => CleanupStatus::Retained(reason),
            Ok(Check::Absent) => CleanupStatus::Removed {
                already_absent: true,
            },
            Ok(Check::SafeToRemove) => {
                let result = remove(
                    entry,
                    #[cfg(test)]
                    fail_delete,
                );
                match result {
                    Ok(()) => CleanupStatus::Removed {
                        already_absent: false,
                    },
                    Err(error) => CleanupStatus::DeletionFailed(Error::io(
                        "remove created entry",
                        &entry.path,
                        error,
                    )),
                }
            }
        };
        report.entries.push(CleanupEntry {
            path: entry.path.clone(),
            kind: match &entry.kind {
                CreatedKind::Directory => CleanupKind::Directory,
                CreatedKind::File { state, .. } => CleanupKind::File {
                    unfinished: *state == WriteState::Incomplete,
                },
            },
            status,
        });
    }
    report
}

fn verify_identity(entry: &CreatedEntry) -> Result<Option<fs::Metadata>, String> {
    let Some(metadata) = plan::recheck_target(&entry.path).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let identity = entry.identity.ok_or("creation identity is unknown")?;
    let expected_type = match entry.kind {
        CreatedKind::Directory => metadata.is_dir(),
        CreatedKind::File { .. } => metadata.is_file(),
    };
    if !expected_type {
        return Err("entry type changed".into());
    }
    if get_file_id(&entry.path).map_err(|e| format!("cannot check identity: {e}"))? != identity {
        return Err("entry was replaced (identity changed)".into());
    }
    Ok(Some(metadata))
}

enum Check {
    Absent,
    SafeToRemove,
}

fn verify(entry: &CreatedEntry) -> Result<Check, String> {
    let Some(metadata) = verify_identity(entry)? else {
        return Ok(Check::Absent);
    };
    match &entry.kind {
        CreatedKind::File { written, .. } => {
            if metadata.len() != written.len() as u64 {
                return Err("file content was modified (length changed)".into());
            }
            let file =
                fs::File::open(&entry.path).map_err(|e| format!("cannot read content: {e}"))?;
            let mut current = Vec::new();
            file.take(written.len() as u64 + 1)
                .read_to_end(&mut current)
                .map_err(|e| format!("cannot check content: {e}"))?;
            if current != *written {
                return Err("file content was modified".into());
            }
        }
        CreatedKind::Directory => {
            let mut entries =
                fs::read_dir(&entry.path).map_err(|e| format!("cannot check directory: {e}"))?;
            match entries.next() {
                None => {}
                Some(Ok(_)) => return Err("directory is not empty".into()),
                Some(Err(e)) => return Err(format!("cannot inspect directory entry: {e}")),
            }
        }
    }
    Ok(match verify_identity(entry)? {
        Some(_) => Check::SafeToRemove,
        None => Check::Absent,
    })
}

fn remove(
    entry: &CreatedEntry,
    #[cfg(test)] fail_delete: Option<&std::path::Path>,
) -> io::Result<()> {
    #[cfg(test)]
    if fail_delete == Some(entry.path.as_path()) {
        return Err(io::Error::other("injected deletion failure"));
    }
    match entry.kind {
        CreatedKind::Directory => fs::remove_dir(&entry.path),
        CreatedKind::File { .. } => fs::remove_file(&entry.path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::execution::{self, Fault};

    fn fixture() -> (tempfile::TempDir, PathBuf, execution::ExecutionFailure) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::create_dir_all(root.join("template/files/nested/empty")).unwrap();
        fs::write(
            root.join("template/template.toml"),
            "schema_version=1\nname='cleanup'",
        )
        .unwrap();
        for name in ["a", "b", "c", "d", "e"] {
            fs::write(root.join("template/files").join(name), b"abcdef").unwrap();
        }
        let plan = plan::build(&root.join("template"), &root.join("out"), &[]).unwrap();
        let failure =
            execution::execute_with_fault(plan, Fault::PartialFile { index: 4, bytes: 3 })
                .unwrap_err();
        (temp, root, failure)
    }

    #[test]
    fn mixed_cleanup_preserves_changes_and_continues_after_deletion_failure() {
        let (_temp, root, failure) = fixture();
        fs::write(root.join("out/b"), b"ABCDEF").unwrap();
        fs::rename(root.join("out/c"), root.join("saved-c")).unwrap();
        fs::write(root.join("out/c"), b"abcdef").unwrap();
        fs::write(root.join("out/nested/external"), b"someone else's data").unwrap();
        let report = clean_inner(&failure.record, Some(&root.join("out/d")));
        assert_eq!(report.entries.len(), 8);
        let unique: std::collections::BTreeSet<_> =
            report.entries.iter().map(|e| &e.path).collect();
        assert_eq!(unique.len(), 8);
        let status = |path: &str| {
            &report
                .entries
                .iter()
                .find(|e| e.path == root.join(path))
                .unwrap()
                .status
        };
        for path in ["out/a", "out/e", "out/nested/empty"] {
            assert!(matches!(status(path), CleanupStatus::Removed { .. }));
            assert!(!root.join(path).exists());
        }
        assert!(
            matches!(status("out/b"), CleanupStatus::Retained(reason) if reason.contains("modified"))
        );
        assert!(
            matches!(status("out/c"), CleanupStatus::Retained(reason) if reason.contains("replaced"))
        );
        assert!(
            matches!(status("out/d"), CleanupStatus::DeletionFailed(error) if error.to_string().contains("injected deletion failure"))
        );
        for path in ["out", "out/nested"] {
            assert!(
                matches!(status(path), CleanupStatus::Retained(reason) if reason.contains("not empty"))
            );
        }
        assert_eq!(fs::read(root.join("out/b")).unwrap(), b"ABCDEF");
        assert_eq!(fs::read(root.join("out/c")).unwrap(), b"abcdef");
        assert_eq!(fs::read(root.join("out/d")).unwrap(), b"abcdef");
        assert_eq!(
            fs::read(root.join("out/nested/external")).unwrap(),
            b"someone else's data"
        );
        let mut sink = Vec::new();
        crate::terminal::cleaned(&failure, &report, &mut sink).unwrap();
        let text = String::from_utf8(sink).unwrap();
        assert!(text.contains("injected partial write failure"), "{text}");
        assert!(text.contains("injected deletion failure"), "{text}");
        assert!(
            text.contains("Cleanup: 3 removed, 4 retained, 1 deletion-failed"),
            "{text}"
        );
        assert!(text.contains("[unfinished file]"), "{text}");
        assert!(text.contains("Cleanup incomplete"), "{text}");
        assert!(!text.contains("All content created"), "{text}");
    }

    #[test]
    fn unknown_identity_is_retained_including_its_nonempty_parent() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let plan = crate::plan::GenerationPlan {
            output: root.join("out"),
            directories: vec![root.join("out")],
            files: vec![crate::plan::PlannedFile {
                relative: "a".into(),
                bytes: b"abcdef".to_vec(),
            }],
        };
        let failure = execution::execute_with_fault(plan, Fault::CreatedFile(0)).unwrap_err();
        let report = clean(&failure.record);
        assert_eq!(report.entries.len(), 2);
        assert!(
            report
                .entries
                .iter()
                .all(|entry| matches!(entry.status, CleanupStatus::Retained(_)))
        );
        assert!(report.entries.iter().any(|entry| matches!(entry.kind, CleanupKind::File { unfinished: true }) && matches!(&entry.status, CleanupStatus::Retained(reason) if reason.contains("unknown"))));
        assert_eq!(fs::read(root.join("out/a")).unwrap(), b"");
    }

    #[test]
    fn replaced_empty_directory_is_retained_even_when_its_path_matches() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let record = execution::execute(crate::plan::GenerationPlan {
            output: root.join("out"),
            directories: vec![root.join("out")],
            files: vec![],
        })
        .unwrap();
        fs::rename(root.join("out"), root.join("saved")).unwrap();
        fs::create_dir(root.join("out")).unwrap();
        let report = clean(&record);
        assert!(
            matches!(&report.entries[0].status, CleanupStatus::Retained(reason) if reason.contains("replaced"))
        );
        assert!(root.join("out").is_dir());
        assert!(root.join("saved").is_dir());
    }

    #[cfg(unix)]
    #[test]
    fn symlinked_file_and_parent_are_preserved_without_following_links() {
        for parent in [false, true] {
            let (_temp, root, failure) = fixture();
            fs::create_dir(root.join("external")).unwrap();
            fs::write(root.join("external/a"), b"abcdef").unwrap();
            if parent {
                fs::rename(root.join("out"), root.join("saved")).unwrap();
                std::os::unix::fs::symlink(root.join("external"), root.join("out")).unwrap();
            } else {
                fs::rename(root.join("out/a"), root.join("saved-a")).unwrap();
                std::os::unix::fs::symlink(root.join("external/a"), root.join("out/a")).unwrap();
            }
            let report = clean(&failure.record);
            assert_eq!(report.entries.len(), failure.record.entries.len());
            if parent {
                assert!(
                    report
                        .entries
                        .iter()
                        .all(|e| matches!(e.status, CleanupStatus::Retained(_)))
                );
                assert_eq!(fs::read(root.join("saved/a")).unwrap(), b"abcdef");
            }
            let link = root.join(if parent { "out" } else { "out/a" });
            assert!(fs::symlink_metadata(link).unwrap().file_type().is_symlink());
            assert_eq!(fs::read(root.join("external/a")).unwrap(), b"abcdef");
        }
    }

    #[test]
    fn absent_and_type_changed_entries_are_reported_without_deleting_replacements() {
        let (_temp, root, failure) = fixture();
        fs::remove_file(root.join("out/a")).unwrap();
        fs::remove_file(root.join("out/b")).unwrap();
        fs::create_dir(root.join("out/b")).unwrap();
        let report = clean(&failure.record);
        assert!(report.entries.iter().any(|e| e.path == root.join("out/a")
            && matches!(
                &e.status,
                CleanupStatus::Removed {
                    already_absent: true
                }
            )));
        assert!(report.entries.iter().any(|e| e.path == root.join("out/b") && matches!(&e.status, CleanupStatus::Retained(reason) if reason.contains("type changed"))));
        assert!(root.join("out/b").is_dir());
        assert!(!root.join("out/c").exists());
    }
    #[test]
    fn externally_absent_entries_are_not_reported_as_remaining_content() {
        for whole_tree in [false, true] {
            let (_temp, root, failure) = fixture();
            if whole_tree {
                fs::remove_dir_all(root.join("out")).unwrap();
            } else {
                fs::remove_file(root.join("out/a")).unwrap();
            }
            let report = clean(&failure.record);
            let mut sink = Vec::new();
            crate::terminal::cleaned(&failure, &report, &mut sink).unwrap();
            let text = String::from_utf8(sink).unwrap();
            assert!(text.contains("ALREADY ABSENT"), "{text}");
            assert!(text.contains("0 retained, 0 deletion-failed"), "{text}");
            assert!(text.contains("All content created"), "{text}");
            assert!(!text.contains("Cleanup incomplete"), "{text}");
            if !whole_tree {
                assert!(text.contains("FILE"), "{text}");
                assert!(text.contains("DIR"), "{text}");
            }
            assert!(!root.join("out").exists());
        }
    }
}
