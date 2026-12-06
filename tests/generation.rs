use std::{fs, process::Command};

#[test]
fn generates_the_rendered_plan_with_explicit_keep_policy() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("template/files/{{name}}/empty")).unwrap();
    fs::write(
        root.join("template/template.toml"),
        "schema_version=1\nname='example'\n[variables.name]\ndescription='Name'\ndefault='order'\n",
    )
    .unwrap();
    fs::write(
        root.join("template/files/{{name}}/{{name}}.txt.tmpl"),
        "Hello {{name}}\r\n",
    )
    .unwrap();
    fs::write(root.join("template/files/{{name}}/image.bin"), [0, 255, 10]).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args([
            "generate",
            "template",
            "--output",
            "out",
            "--on-error",
            "keep",
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(result.stderr.is_empty());
    assert_eq!(
        fs::read(root.join("out/order/order.txt")).unwrap(),
        b"Hello order\r\n"
    );
    assert_eq!(
        fs::read(root.join("out/order/image.bin")).unwrap(),
        [0, 255, 10]
    );
    assert!(root.join("out/order/empty").is_dir());
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert!(
        stdout.contains("Created: 3 directories, 2 files"),
        "{stdout}"
    );
}

#[test]
fn generates_two_modules_then_adds_a_feature_without_changing_existing_content() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("template/files/{{name}}")).unwrap();
    fs::write(
        root.join("template/template.toml"),
        "schema_version=1\nname='example'\n[variables.name]\ndescription='Name'\n",
    )
    .unwrap();
    fs::write(
        root.join("template/files/{{name}}/entry.txt.tmpl"),
        "module {{name}}",
    )
    .unwrap();
    for name in ["order", "customer"] {
        let result = Command::new(env!("CARGO_BIN_EXE_saien"))
            .current_dir(&root)
            .args([
                "generate",
                "template",
                "--output",
                "out",
                "--on-error",
                "keep",
                "--set",
            ])
            .arg(format!("name={name}"))
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            fs::read_to_string(root.join("out").join(name).join("entry.txt")).unwrap(),
            format!("module {name}")
        );
    }
    fs::create_dir_all(root.join("feature/files/{{name}}")).unwrap();
    fs::write(
        root.join("feature/template.toml"),
        "schema_version=1\nname='feature'\n[variables.name]\ndescription='Name'\n",
    )
    .unwrap();
    fs::write(
        root.join("feature/files/{{name}}/feature.txt"),
        "new feature",
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args([
            "generate",
            "feature",
            "--output",
            "out",
            "--on-error",
            "keep",
            "--set",
            "name=order",
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("Created: 0 directories, 1 files"));
    assert_eq!(
        fs::read(root.join("out/order/entry.txt")).unwrap(),
        b"module order"
    );
    assert_eq!(
        fs::read(root.join("out/customer/entry.txt")).unwrap(),
        b"module customer"
    );
    assert_eq!(
        fs::read(root.join("out/order/feature.txt")).unwrap(),
        b"new feature"
    );
}

#[test]
fn repeat_generation_fails_before_creating_any_other_new_entry() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("template/files")).unwrap();
    fs::write(
        root.join("template/template.toml"),
        "schema_version=1\nname='example'",
    )
    .unwrap();
    fs::write(root.join("template/files/z.txt"), "first version").unwrap();
    let args = [
        "generate",
        "template",
        "--output",
        "out",
        "--on-error",
        "keep",
    ];
    assert!(
        Command::new(env!("CARGO_BIN_EXE_saien"))
            .current_dir(&root)
            .args(args)
            .output()
            .unwrap()
            .status
            .success()
    );
    fs::write(root.join("template/files/z.txt"), "replacement").unwrap();
    fs::create_dir(root.join("template/files/a-new")).unwrap();
    fs::write(root.join("template/files/a-new/file"), "new").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert_eq!(fs::read(root.join("out/z.txt")).unwrap(), b"first version");
    assert!(!root.join("out/a-new").exists());
}

#[test]
fn rejects_unsupported_policies_before_writes_and_does_not_expose_fault_flags() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    for extra in [
        vec![],
        vec!["--on-error", "ask"],
        vec!["--on-error", "keep", "--fault", "write"],
    ] {
        let result = Command::new(env!("CARGO_BIN_EXE_saien"))
            .current_dir(&root)
            .args(["generate", "missing", "--output", "out"])
            .args(extra)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert!(!root.join("out").exists());
    }
}

#[cfg(unix)]
#[test]
fn does_not_copy_executable_permissions_from_source_files() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("template/files")).unwrap();
    fs::write(
        root.join("template/template.toml"),
        "schema_version=1\nname='example'",
    )
    .unwrap();
    let source = root.join("template/files/tool.sh");
    fs::write(&source, "echo example\n").unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o755)).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args([
            "generate",
            "template",
            "--output",
            "out",
            "--on-error",
            "keep",
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        fs::metadata(root.join("out/tool.sh"))
            .unwrap()
            .permissions()
            .mode()
            & 0o111,
        0
    );
}

#[test]
fn clean_policy_generates_successfully_and_leaves_successful_output_intact() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("template/files")).unwrap();
    fs::write(
        root.join("template/template.toml"),
        "schema_version=1\nname='example'",
    )
    .unwrap();
    fs::write(root.join("template/files/a.txt"), "created").unwrap();
    let args = [
        "generate",
        "template",
        "--output",
        "out",
        "--on-error",
        "clean",
    ];
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args(args)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(result.stderr.is_empty());
    assert_eq!(fs::read(root.join("out/a.txt")).unwrap(), b"created");
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(!String::from_utf8_lossy(&result.stderr).contains("Cleanup"));
    assert_eq!(fs::read(root.join("out/a.txt")).unwrap(), b"created");
}
