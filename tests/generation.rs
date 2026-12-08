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
fn rejects_unknown_policies_and_does_not_expose_fault_flags() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    for extra in [
        vec!["--on-error", "unknown"],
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

#[test]
fn default_and_explicit_ask_allow_success_without_a_terminal_or_input() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("template/files")).unwrap();
    fs::write(
        root.join("template/template.toml"),
        "schema_version=1\nname='example'",
    )
    .unwrap();
    fs::write(root.join("template/files/a"), b"abcdef").unwrap();
    for (name, extra) in [("default", vec![]), ("explicit", vec!["--on-error", "ask"])] {
        let result = Command::new(env!("CARGO_BIN_EXE_saien"))
            .current_dir(&root)
            .stdin(std::process::Stdio::null())
            .args(["generate", "template", "--output", name])
            .args(extra)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert!(result.stderr.is_empty());
        assert!(
            String::from_utf8_lossy(&result.stdout).contains("Created: 1 directories, 1 files")
        );
        assert_eq!(fs::read(root.join(name).join("a")).unwrap(), b"abcdef");
    }
}

#[cfg(unix)]
#[test]
fn noninteractive_ask_keeps_partial_writes_without_reading_open_input() {
    use std::{
        io::Write,
        process::Stdio,
        time::{Duration, Instant},
    };
    fn offer_clean(input: &mut impl Write) {
        // 子进程可以先退出；管道关闭不代替下方的退出码与文件检查。
        if let Err(error) = input.write_all(b"clean\n") {
            assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe, "{error}");
        }
    }
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("template/files")).unwrap();
    fs::write(
        root.join("template/template.toml"),
        "schema_version=1\nname='example'",
    )
    .unwrap();
    fs::write(root.join("template/files/a"), vec![b'x'; 8192]).unwrap();
    for (name, extra, delayed_input) in [
        ("default", vec![], false),
        ("explicit", vec!["--on-error", "ask"], false),
        ("delayed", vec![], true),
        ("explicit-delayed", vec!["--on-error", "ask"], true),
    ] {
        let mut child = Command::new("/bin/sh")
            .args(["-c", "trap '' XFSZ; ulimit -f 1; exec \"$@\"", "saien-test"])
            .arg(env!("CARGO_BIN_EXE_saien"))
            .args(["generate", "template", "--output", name])
            .args(extra)
            .current_dir(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        if !delayed_input {
            offer_clean(&mut input);
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if child.try_wait().unwrap().is_some() {
                break;
            }
            if Instant::now() >= deadline {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("noninteractive ask waited for input");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if delayed_input {
            offer_clean(&mut input);
        }
        let result = child.wait_with_output().unwrap();
        drop(input);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(result.stdout.is_empty(), "{result:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains("No usable interactive terminal"),
            "{stderr}"
        );
        assert!(stderr.contains("write file"), "{stderr}");
        assert!(stderr.contains("unfinished"), "{stderr}");
        assert!(!stderr.contains("Keep or clean"), "{stderr}");
        assert!(!stderr.contains("Cleanup results"), "{stderr}");
        let partial = fs::read(root.join(name).join("a")).unwrap();
        assert!(!partial.is_empty() && partial.len() < 8192);
        assert!(partial.iter().all(|&byte| byte == b'x'));
    }
}
