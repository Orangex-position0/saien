mod cleanup;
pub(crate) use cleanup::{CleanupKind, CleanupReport, CleanupStatus, clean};

use crate::{
    error::Error,
    plan::{self, GenerationPlan},
};
use file_id::{FileId, get_file_id};
use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Default)]
pub(crate) struct ExecutionRecord {
    pub(crate) entries: Vec<CreatedEntry>,
}

#[derive(Debug)]
pub(crate) struct CreatedEntry {
    pub(crate) path: PathBuf,
    pub(crate) identity: Option<FileId>,
    pub(crate) kind: CreatedKind,
}

#[derive(Debug)]
pub(crate) enum CreatedKind {
    Directory,
    File { written: Vec<u8>, state: WriteState },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WriteState {
    Incomplete,
    Complete,
}

#[derive(Debug)]
pub(crate) struct ExecutionFailure {
    pub(crate) error: Error,
    pub(crate) record: ExecutionRecord,
}

pub(crate) fn execute(plan: GenerationPlan) -> Result<ExecutionRecord, ExecutionFailure> {
    execute_inner(
        plan,
        #[cfg(test)]
        None,
    )
}

fn execute_inner(
    plan: GenerationPlan,
    #[cfg(test)] fault: Option<Fault>,
) -> Result<ExecutionRecord, ExecutionFailure> {
    let mut record = ExecutionRecord::default();
    match write_plan(
        &plan,
        &mut record,
        #[cfg(test)]
        fault,
    ) {
        Ok(()) => Ok(record),
        Err(error) => Err(ExecutionFailure { error, record }),
    }
}

fn recheck(path: &Path) -> Result<Option<fs::Metadata>, Error> {
    plan::recheck_target(path)
        .map_err(|error| Error::io("recheck target", path, io::Error::other(error)))
}

fn write_plan(
    plan: &GenerationPlan,
    record: &mut ExecutionRecord,
    #[cfg(test)] fault: Option<Fault>,
) -> Result<(), Error> {
    for directory in &plan.directories {
        match recheck(directory)? {
            Some(metadata) if metadata.is_dir() => continue,
            Some(_) => {
                return Err(Error::io(
                    "create directory",
                    directory,
                    io::Error::from(io::ErrorKind::AlreadyExists),
                ));
            }
            None => {}
        }
        match fs::create_dir(directory) {
            Ok(()) => {
                record.entries.push(CreatedEntry {
                    path: directory.clone(),
                    identity: None,
                    kind: CreatedKind::Directory,
                });
                let identity = get_file_id(directory)
                    .map_err(|e| Error::io("read created directory identity", directory, e))?;
                record
                    .entries
                    .last_mut()
                    .expect("directory recorded")
                    .identity = Some(identity);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                if !recheck(directory)?.is_some_and(|metadata| metadata.is_dir()) {
                    return Err(Error::io("create directory", directory, error));
                }
            }
            Err(error) => return Err(Error::io("create directory", directory, error)),
        }
    }
    for planned in &plan.files {
        #[cfg(test)]
        let file_index = record
            .entries
            .iter()
            .filter(|entry| matches!(entry.kind, CreatedKind::File { .. }))
            .count();
        let target = plan.output.join(&planned.relative);
        if recheck(&target)?.is_some() {
            return Err(Error::io(
                "create file",
                &target,
                io::Error::from(io::ErrorKind::AlreadyExists),
            ));
        }
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
            .map_err(|e| Error::io("create file", &target, e))?;
        record.entries.push(CreatedEntry {
            path: target.clone(),
            identity: None,
            kind: CreatedKind::File {
                written: Vec::new(),
                state: WriteState::Incomplete,
            },
        });
        #[cfg(test)]
        if fault == Some(Fault::CreatedFile(file_index)) {
            return Err(Error::io(
                "write file",
                &target,
                io::Error::other("injected failure after file creation"),
            ));
        }
        let entry = record.entries.last_mut().expect("file recorded");
        entry.identity = Some(
            get_file_id(&target)
                .map_err(|e| Error::io("read created file identity", &target, e))?,
        );
        let CreatedKind::File { written, state } = &mut entry.kind else {
            unreachable!("new entry is a file")
        };
        while written.len() < planned.bytes.len() {
            let end = planned.bytes.len();
            #[cfg(test)]
            let end = match fault {
                Some(Fault::PartialFile { index, bytes }) if index == file_index => {
                    if written.len() >= bytes {
                        return Err(Error::io(
                            "write file",
                            &target,
                            io::Error::other("injected partial write failure"),
                        ));
                    }
                    end.min(bytes)
                }
                _ => end,
            };
            match file.write(&planned.bytes[written.len()..end]) {
                Ok(0) => {
                    return Err(Error::io(
                        "write file",
                        &target,
                        io::Error::from(io::ErrorKind::WriteZero),
                    ));
                }
                Ok(count) => {
                    written.extend_from_slice(&planned.bytes[written.len()..written.len() + count])
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(Error::io("write file", &target, error)),
            }
        }
        file.flush()
            .map_err(|e| Error::io("flush file", &target, e))?;
        *state = WriteState::Complete;
    }
    Ok(())
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    CreatedFile(usize),
    PartialFile { index: usize, bytes: usize },
}

#[cfg(test)]
pub(crate) fn execute_with_fault(
    plan: GenerationPlan,
    fault: Fault,
) -> Result<ExecutionRecord, ExecutionFailure> {
    execute_inner(plan, Some(fault))
}

#[cfg(test)]
mod tests {
    use super::{CreatedKind, Fault, WriteState, execute_with_fault};
    use crate::plan::{self, GenerationPlan};
    use std::{fs, path::PathBuf};

    fn fixture() -> (tempfile::TempDir, PathBuf, GenerationPlan) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::create_dir_all(root.join("template/files")).unwrap();
        fs::write(
            root.join("template/template.toml"),
            "schema_version=1\nname='example'",
        )
        .unwrap();
        fs::write(root.join("template/files/a.txt"), "first").unwrap();
        fs::write(root.join("template/files/b.txt"), "second").unwrap();
        fs::write(root.join("template/files/c.txt"), "third").unwrap();
        let plan = plan::build(&root.join("template"), &root.join("out"), &[]).unwrap();
        (temp, root, plan)
    }

    #[test]
    fn records_new_files_before_writing_and_retains_exact_partial_bytes() {
        for fault in [
            Fault::CreatedFile(0),
            Fault::PartialFile { index: 1, bytes: 3 },
        ] {
            let (_temp, root, plan) = fixture();
            let failure = execute_with_fault(plan, fault).unwrap_err();
            assert_eq!(failure.error.exit_code(), 1);
            let entry = failure.record.entries.last().unwrap();
            let CreatedKind::File { written, state } = &entry.kind else {
                panic!("expected unfinished file")
            };
            assert_eq!(*state, WriteState::Incomplete);
            match fault {
                Fault::CreatedFile(_) => {
                    assert_eq!(entry.path, root.join("out/a.txt"));
                    assert!(written.is_empty());
                    assert!(entry.identity.is_none());
                    assert!(!root.join("out/b.txt").exists());
                }
                Fault::PartialFile { .. } => {
                    assert_eq!(entry.path, root.join("out/b.txt"));
                    assert_eq!(written, b"sec");
                    assert!(entry.identity.is_some());
                    assert_eq!(fs::read(root.join("out/a.txt")).unwrap(), b"first");
                }
            }
            assert_eq!(fs::read(&entry.path).unwrap(), *written);
            assert!(!root.join("out/c.txt").exists());
        }
    }

    #[test]
    fn uses_owned_plan_bytes_and_never_records_reused_directories() {
        let (_temp, root, plan) = fixture();
        fs::create_dir(root.join("out")).unwrap();
        fs::write(root.join("template/files/a.txt"), "changed after plan").unwrap();
        let record = super::execute(plan).unwrap();
        assert_eq!(record.entries.len(), 3);
        assert_eq!(fs::read(root.join("out/a.txt")).unwrap(), b"first");
        for entry in &record.entries {
            let CreatedKind::File { written, state } = &entry.kind else {
                panic!("reused directory recorded")
            };
            assert_eq!(*state, WriteState::Complete);
            assert_eq!(
                entry.identity,
                Some(file_id::get_file_id(&entry.path).unwrap())
            );
            assert_eq!(*written, fs::read(&entry.path).unwrap());
        }
    }

    #[test]
    fn a_first_creation_conflict_returns_an_empty_record_and_keeps_the_other_file() {
        let (_temp, root, plan) = fixture();
        fs::create_dir(root.join("out")).unwrap();
        fs::write(root.join("out/a.txt"), "other process").unwrap();
        let failure = super::execute(plan).unwrap_err();
        assert_eq!(failure.error.exit_code(), 1);
        assert!(std::error::Error::source(&failure.error).is_some());
        assert!(failure.record.entries.is_empty());
        assert_eq!(fs::read(root.join("out/a.txt")).unwrap(), b"other process");
        assert!(!root.join("out/b.txt").exists());
    }

    #[test]
    fn retains_prior_creations_when_a_later_target_becomes_occupied() {
        let (_temp, root, plan) = fixture();
        fs::create_dir(root.join("out")).unwrap();
        fs::write(root.join("out/b.txt"), "other process").unwrap();
        let failure = super::execute(plan).unwrap_err();
        assert_eq!(failure.record.entries.len(), 1);
        assert_eq!(failure.record.entries[0].path, root.join("out/a.txt"));
        assert_eq!(fs::read(root.join("out/a.txt")).unwrap(), b"first");
        assert_eq!(fs::read(root.join("out/b.txt")).unwrap(), b"other process");
        assert!(!root.join("out/c.txt").exists());
    }

    #[test]
    fn detects_a_case_alias_directory_created_after_planning() {
        let (_temp, root, plan) = fixture();
        fs::create_dir(root.join("OUT")).unwrap();
        let failure = super::execute(plan).unwrap_err();
        assert_eq!(failure.error.exit_code(), 1);
        assert!(failure.record.entries.is_empty());
        assert_eq!(fs::read_dir(root.join("OUT")).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_parent_replaced_with_a_symlink_after_planning() {
        let (_temp, root, plan) = fixture();
        fs::create_dir(root.join("external")).unwrap();
        fs::write(root.join("external/original"), "keep").unwrap();
        std::os::unix::fs::symlink(root.join("external"), root.join("out")).unwrap();
        let failure = super::execute(plan).unwrap_err();
        assert_eq!(failure.error.exit_code(), 1);
        assert!(failure.record.entries.is_empty());
        assert_eq!(fs::read_dir(root.join("external")).unwrap().count(), 1);
        assert_eq!(fs::read(root.join("external/original")).unwrap(), b"keep");
    }
}

#[cfg(test)]
mod cleanup_tests {
    use super::*;

    #[test]
    fn cleans_complete_and_partial_files_and_new_parents_but_preserves_originals() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::create_dir(root.join("original")).unwrap();
        fs::write(root.join("original/keep"), "original").unwrap();
        let plan = GenerationPlan {
            output: root.join("original/new/output"),
            directories: vec![root.join("original/new"), root.join("original/new/output")],
            files: vec![
                crate::plan::PlannedFile {
                    relative: "a".into(),
                    bytes: b"first".to_vec(),
                },
                crate::plan::PlannedFile {
                    relative: "b".into(),
                    bytes: b"second".to_vec(),
                },
            ],
        };
        let failure =
            execute_with_fault(plan, Fault::PartialFile { index: 1, bytes: 3 }).unwrap_err();
        let report = clean(&failure.record);
        assert_eq!(report.entries.len(), 4);
        assert!(
            report
                .entries
                .iter()
                .all(|entry| matches!(entry.status, CleanupStatus::Removed { .. }))
        );
        assert!(!root.join("original/new").exists());
        assert_eq!(fs::read(root.join("original/keep")).unwrap(), b"original");
    }
}
