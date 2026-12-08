use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("template/files")).unwrap();
    fs::write(root.join("template/template.toml"), "schema_version=1\nname='acceptance'\n[variables.name]\ndescription='Name'\ndefault='中文'\n").unwrap();
    (temp, root)
}

fn run(root: &Path, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(root)
        .args(["generate", "template", "--output", "out"])
        .args(extra)
        .output()
        .unwrap()
}

#[test]
fn mixed_newlines_binary_and_script_resources_preserve_bytes_without_execution() {
    let (_temp, root) = fixture();
    let files = root.join("template/files");
    let text = "中文 {{name}}\r\nLF\n最后一行";
    fs::write(files.join("{{name}}.txt.tmpl"), text).unwrap();
    fs::write(files.join("raw.bin"), [0, 255, 13, 10, 0, 10]).unwrap();
    let shell = b"printf unexpected > should-not-exist\n";
    let batch = b"@echo unexpected>should-not-exist\r\n";
    fs::write(files.join("post-generate.sh"), shell).unwrap();
    fs::write(files.join("post-generate.cmd"), batch).unwrap();
    for policy in ["ask", "keep", "clean"] {
        let result = run(&root, &["--dry-run", "--on-error", policy]);
        assert!(result.status.success(), "{result:?}");
        assert!(!root.join("out").exists());
        assert!(!root.join("should-not-exist").exists());
    }
    let result = run(&root, &[]);
    assert!(result.status.success(), "{result:?}");
    assert!(result.stderr.is_empty());
    assert_eq!(
        fs::read(root.join("out/中文.txt")).unwrap(),
        "中文 中文\r\nLF\n最后一行".as_bytes()
    );
    assert_eq!(
        fs::read(root.join("out/raw.bin")).unwrap(),
        [0, 255, 13, 10, 0, 10]
    );
    assert_eq!(fs::read(root.join("out/post-generate.sh")).unwrap(), shell);
    assert_eq!(fs::read(root.join("out/post-generate.cmd")).unwrap(), batch);
    assert_eq!(
        fs::read(files.join("{{name}}.txt.tmpl")).unwrap(),
        text.as_bytes()
    );
    assert!(!root.join("should-not-exist").exists());
    assert!(!root.join("out/should-not-exist").exists());
}

#[test]
fn preview_order_is_independent_of_creation_order_and_locale_environment() {
    let (_temp, root) = fixture();
    let files = root.join("template/files");
    let names = ["z.txt", "A.txt", "目录/中文.txt", "a/child.txt", "😀.txt"];
    let mut previous = None;
    for reverse in [false, true] {
        fs::remove_dir_all(&files).unwrap();
        fs::create_dir(&files).unwrap();
        let mut order = names.to_vec();
        if reverse {
            order.reverse();
        }
        for name in order {
            let path = files.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"data").unwrap();
        }
        let result = Command::new(env!("CARGO_BIN_EXE_saien"))
            .current_dir(&root)
            .env("LC_ALL", if reverse { "C.UTF-8" } else { "C" })
            .args(["generate", "template", "--output", "out", "--dry-run"])
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert!(!root.join("out").exists());
        let text = String::from_utf8(result.stdout.clone()).unwrap();
        let paths: Vec<_> = text
            .lines()
            .filter_map(|line| line.strip_prefix("FILE "))
            .map(|line| PathBuf::from(line.strip_suffix(" (4 bytes)").unwrap()))
            .collect();
        assert_eq!(
            paths,
            ["A.txt", "a/child.txt", "z.txt", "目录/中文.txt", "😀.txt"].map(PathBuf::from)
        );
        if let Some(previous) = &previous {
            assert_eq!(&result.stdout, previous);
        }
        previous = Some(result.stdout);
    }
}

#[test]
fn aliases_and_invalid_template_syntax_fail_before_any_write_for_all_policies() {
    let (_temp, root) = fixture();
    let files = root.join("template/files");
    fs::write(files.join("{{name}}.txt"), b"new").unwrap();
    fs::create_dir(root.join("out")).unwrap();
    fs::write(root.join("out/ORDER.txt"), b"original").unwrap();
    for policy in ["ask", "keep", "clean"] {
        for preview in [false, true] {
            let mut extra = vec!["--set", "name=order", "--on-error", policy];
            if preview {
                extra.push("--dry-run");
            }
            let result = run(&root, &extra);
            assert_eq!(result.status.code(), Some(2), "{result:?}");
            assert!(result.stdout.is_empty());
            assert_eq!(fs::read(root.join("out/ORDER.txt")).unwrap(), b"original");
            assert_eq!(fs::read_dir(root.join("out")).unwrap().count(), 1);
        }
    }
    for token in [
        "{{#if name}}",
        "{{#each name}}",
        "{{name + 1}}",
        "{{ name | upper }}",
    ] {
        fs::write(files.join("invalid.txt.tmpl"), token).unwrap();
        let result = run(&root, &["--set", "name=other"]);
        assert_eq!(result.status.code(), Some(2), "{token}: {result:?}");
        assert!(result.stdout.is_empty());
        assert_eq!(fs::read_dir(root.join("out")).unwrap().count(), 1);
    }
}

#[test]
fn distinct_unicode_names_are_preserved_and_filesystem_aliases_never_overwrite() {
    for second in ["É", "e\u{301}"] {
        let (_temp, root) = fixture();
        fs::create_dir(root.join("probe")).unwrap();
        fs::write(root.join("probe/é"), b"original").unwrap();
        let distinct = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(root.join("probe").join(second))
        {
            Ok(_) => true,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => false,
            Err(error) => panic!("filesystem capability probe failed: {error}"),
        };
        fs::write(root.join("template/files/{{name}}"), b"original").unwrap();
        assert!(run(&root, &["--set", "name=é"]).status.success());
        fs::write(root.join("template/files/{{name}}"), b"new").unwrap();
        let value = format!("name={second}");
        let result = run(&root, &["--set", &value]);
        assert_eq!(
            result.status.code(),
            Some(if distinct { 0 } else { 2 }),
            "{second}: {result:?}"
        );
        assert_eq!(fs::read(root.join("out/é")).unwrap(), b"original");
        if distinct {
            assert_eq!(fs::read(root.join("out").join(second)).unwrap(), b"new");
        }
        assert_eq!(
            fs::read_dir(root.join("out")).unwrap().count(),
            if distinct { 2 } else { 1 }
        );
    }
}

#[cfg(windows)]
#[test]
fn windows_reserved_names_and_unpaired_surrogates_fail_before_writes() {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    let (_temp, root) = fixture();
    fs::write(root.join("template/files/{{name}}"), b"data").unwrap();
    for name in [
        "CON",
        "NUL.txt",
        "COM1",
        "LPT9",
        "name.",
        "name ",
        "name:stream",
        "what?",
    ] {
        let value = format!("name={name}");
        let result = run(&root, &["--set", &value]);
        assert_eq!(result.status.code(), Some(2), "{name}: {result:?}");
        assert!(result.stdout.is_empty());
        assert!(!root.join("out").exists());
    }
    let invalid = root.join(OsString::from_wide(&[0xd800]));
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args(["generate", "template", "--output"])
        .arg(&invalid)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stderr).contains("UTF-8"));
    assert!(result.stdout.is_empty());
    assert!(!invalid.exists());
}

#[test]
fn explicit_spellings_and_empty_defaults_are_used_without_name_conversion() {
    for explicit in [false, true] {
        let (_temp, root) = fixture();
        fs::write(root.join("template/template.toml"), "schema_version=1\nname='spellings'\n[variables.snake_name]\ndescription='File name'\n[variables.PascalName2]\ndescription='Other spelling'\n[variables._message]\ndescription='Optional text'\ndefault=''\n").unwrap();
        fs::create_dir(root.join("template/files/{{snake_name}}")).unwrap();
        fs::write(
            root.join("template/files/{{snake_name}}/{{PascalName2}}.txt.tmpl"),
            b"[{{_message}}]",
        )
        .unwrap();
        let mut args = vec![
            "--set",
            "snake_name=order_item",
            "--set",
            "PascalName2=OrderWidget",
        ];
        if explicit {
            args.extend(["--set", "_message=a=b=c"]);
        }
        let result = run(&root, &args);
        assert!(result.status.success(), "{result:?}");
        assert_eq!(
            fs::read(root.join("out/order_item/OrderWidget.txt")).unwrap(),
            if explicit {
                &b"[a=b=c]"[..]
            } else {
                &b"[]"[..]
            }
        );
    }
}

#[cfg(unix)]
#[test]
fn source_directory_permissions_are_not_copied() {
    use std::os::unix::fs::PermissionsExt;
    let (_temp, root) = fixture();
    let source = root.join("template/files/private");
    fs::create_dir(&source).unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(source.join("a"), b"data").unwrap();
    fs::create_dir(root.join("reference-default")).unwrap();
    let result = run(&root, &[]);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(
        fs::metadata(root.join("out/private"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        fs::metadata(root.join("reference-default"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777
    );
}

#[cfg(target_os = "linux")]
#[test]
fn invalid_raw_source_names_fail_before_writing_output() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    let (_temp, root) = fixture();
    fs::write(
        root.join("template/files")
            .join(OsString::from_vec(vec![0xff])),
        b"data",
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args(["generate", "template", "--output", "invalid-output"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2), "{result:?}");
    assert!(result.stdout.is_empty());
    assert!(!root.join("invalid-output").exists());
}
