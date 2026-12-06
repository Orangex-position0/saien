use std::{fs, process::Command};

#[test]
fn rejects_invalid_or_variable_dependent_descriptors_before_writes() {
    for descriptor in [
        "name='example'",
        "schema_version=2\nname='example'",
        "schema_version=1\nname='  '",
        "schema_version='1'\nname='example'",
        "schema_version=1\nname=123",
        "schema_version=1\nname='example'\ndescription=1",
        "schema_version=1\nname='example'\nunknown=true",
        "schema_version=1\nname='example'\n[variables.name]\ndescription='Name'",
        "this is not TOML",
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::create_dir_all(root.join("template/files")).unwrap();
        fs::write(root.join("template/template.toml"), descriptor).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_saien"))
            .current_dir(&root)
            .args(["generate", "template", "--output", "out", "--dry-run"])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2), "{descriptor}: {result:?}");
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
        assert!(!root.join("out").exists());
    }
}

#[test]
fn distinguishes_read_failures_from_validation_errors() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir(root.join("empty-template")).unwrap();
    for source in ["missing", "empty-template"] {
        let result = Command::new(env!("CARGO_BIN_EXE_saien"))
            .current_dir(&root)
            .args(["generate", source, "--output", "out", "--dry-run"])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains(source));
        if source == "empty-template" {
            assert!(String::from_utf8_lossy(&result.stderr).contains("template.toml"));
        }
        assert!(!root.join("out").exists());
    }
}

#[test]
fn explicitly_rejects_generation_and_variable_arguments() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    for args in [
        vec!["generate", "missing", "--output", "out"],
        vec![
            "generate",
            "missing",
            "--output",
            "out",
            "--dry-run",
            "--set",
            "name=order",
        ],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_saien"))
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&result.stderr).contains("not supported"));
        assert!(result.stdout.is_empty());
        assert!(!root.join("out").exists());
    }
}

#[test]
fn rejects_text_placeholders_and_invalid_utf8_but_accepts_binary_resources() {
    for (name, content, code) in [
        ("bad.txt.tmpl", vec![0xff], 2),
        ("name.txt.tmpl", b"{{name}}".to_vec(), 2),
        ("{{name}}.txt", b"plain".to_vec(), 2),
        ("image.bin", vec![0xff, 0x00, 0xfe], 0),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::create_dir_all(root.join("template/files")).unwrap();
        fs::write(
            root.join("template/template.toml"),
            "schema_version=1\nname='example'\n[variables]\n",
        )
        .unwrap();
        fs::write(root.join("template/files").join(name), content).unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_saien"))
            .current_dir(&root)
            .args(["generate", "template", "--output", "out", "--dry-run"])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(code), "{name}: {result:?}");
        assert!(!root.join("out").exists());
    }
}

#[test]
fn help_version_and_required_options_follow_the_cli_contract() {
    for option in ["--help", "--version"] {
        let result = Command::new(env!("CARGO_BIN_EXE_saien"))
            .arg(option)
            .output()
            .unwrap();
        assert!(result.status.success());
        assert!(!result.stdout.is_empty());
        assert!(result.stderr.is_empty());
    }
    for args in [
        vec!["generate"],
        vec!["generate", "example", "--dry-run"],
        vec![
            "generate",
            "example",
            "--output",
            "out",
            "--on-error",
            "invalid",
        ],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_saien"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(!result.stderr.is_empty());
        assert!(result.stdout.is_empty());
    }
}
