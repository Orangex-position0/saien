use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("template/files")).unwrap();
    fs::write(
        root.join("template/template.toml"),
        "schema_version=1\nname='example'\n",
    )
    .unwrap();
    (temp, root)
}

fn preview(root: &std::path::Path, output: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(root)
        .args(["generate", "template", "--output", output, "--dry-run"])
        .output()
        .unwrap()
}

#[test]
fn rejects_structural_conflicts_before_a_successful_preview() {
    for case in [
        "final-name",
        "source-case",
        "target-case",
        "directory-case",
        "file-directory",
        "overlap",
        "ancestor-file",
    ] {
        let (_temp, root) = fixture();
        let source = root.join("template/files");
        fs::write(source.join("item"), "hello").unwrap();
        match case {
            "final-name" => fs::write(source.join("item.tmpl"), "text").unwrap(),
            "source-case" => {
                fs::write(source.join("Item.tmpl"), "text").unwrap();
            }
            "target-case" => {
                fs::create_dir(root.join("out")).unwrap();
                fs::write(root.join("out/ITEM"), "original").unwrap();
            }
            "directory-case" => fs::create_dir(root.join("OUT")).unwrap(),
            "file-directory" => {
                fs::create_dir(source.join("folder")).unwrap();
                fs::write(source.join("folder/child"), "child").unwrap();
                fs::create_dir(root.join("out")).unwrap();
                fs::write(root.join("out/folder"), "original").unwrap();
            }
            "overlap" => {}
            "ancestor-file" => fs::write(root.join("out"), "original").unwrap(),
            _ => unreachable!(),
        }
        let output = if case == "overlap" {
            "template/new"
        } else if case == "ancestor-file" {
            "out/child"
        } else {
            "out"
        };
        let result = preview(&root, output);
        assert_eq!(result.status.code(), Some(2), "{case}: {:?}", result);
        assert!(result.stdout.is_empty(), "{case}");
        if case == "target-case" {
            assert_eq!(fs::read(root.join("out/ITEM")).unwrap(), b"original");
            assert_eq!(fs::read_dir(root.join("out")).unwrap().count(), 1);
        } else {
            assert!(!root.join("out/item").exists(), "{case}");
        }
        assert!(!root.join("template/new").exists());
    }
}

#[test]
fn rejects_symlinks_without_following_or_mutating_them() {
    #[cfg(unix)]
    fn link(from: &std::path::Path, to: &std::path::Path) {
        std::os::unix::fs::symlink(from, to).unwrap();
    }
    #[cfg(windows)]
    fn link(from: &std::path::Path, to: &std::path::Path) {
        std::os::windows::fs::symlink_dir(from, to).unwrap();
    }
    for case in [
        "source-entry",
        "source-root",
        "target-parent",
        "target-dangling",
    ] {
        let (_temp, root) = fixture();
        let external = root.join("external");
        fs::create_dir(&external).unwrap();
        fs::write(external.join("original"), "keep").unwrap();
        let output = match case {
            "source-entry" => {
                link(&external, &root.join("template/files/link"));
                "out"
            }
            "source-root" => {
                fs::remove_dir(root.join("template/files")).unwrap();
                link(&external, &root.join("template/files"));
                "out"
            }
            "target-parent" => {
                link(&external, &root.join("link"));
                "link/out"
            }
            "target-dangling" => {
                link(&root.join("missing"), &root.join("out"));
                "out"
            }
            _ => unreachable!(),
        };
        let result = preview(&root, output);
        assert_eq!(result.status.code(), Some(2), "{case}: {:?}", result);
        assert!(result.stdout.is_empty());
        assert_eq!(fs::read(external.join("original")).unwrap(), b"keep");
        assert!(!external.join("out").exists());
    }
}

#[cfg(unix)]
#[test]
fn rejects_non_utf8_names_without_lossy_path_conversion() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let (_temp, root) = fixture();
    let invalid = root.join(OsString::from_vec(vec![0xff]));
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args(["generate", "template", "--output"])
        .arg(&invalid)
        .arg("--dry-run")
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("UTF-8"));
    assert!(result.stdout.is_empty());
    assert!(!root.join("out").exists());
}

#[test]
fn rejects_output_escape_after_a_text_filename_loses_its_marker() {
    let (_temp, root) = fixture();
    fs::write(root.join("template/files/...tmpl"), "escape").unwrap();
    let result = preview(&root, "out");
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(!root.join("out").exists());
}

#[cfg(unix)]
#[test]
fn preserves_literal_backslashes_that_are_valid_unix_names() {
    let (_temp, root) = fixture();
    fs::write(root.join("template/files/literal\\name.txt"), "plain").unwrap();
    let result = preview(&root, "out");
    assert!(result.status.success(), "{result:?}");
    assert!(!root.join("out").exists());
}

#[cfg(unix)]
#[test]
fn reports_an_overlong_output_component_as_validation_not_io_failure() {
    let (_temp, root) = fixture();
    let result = preview(&root, &"x".repeat(300));
    assert_eq!(result.status.code(), Some(2), "{result:?}");
    assert!(result.stdout.is_empty());
}

#[test]
fn handles_source_case_alias_without_allowing_output_overlap() {
    let (_temp, root) = fixture();
    let expected_code = if root.join("TEMPLATE").is_dir() { 2 } else { 1 };
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args([
            "generate",
            "TEMPLATE",
            "--output",
            "template/new",
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(expected_code), "{result:?}");
    assert!(result.stdout.is_empty());
    assert!(!root.join("template/new").exists());
}
