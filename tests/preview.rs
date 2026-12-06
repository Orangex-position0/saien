use std::{fs, process::Command};

#[test]
fn previews_a_literal_template_without_creating_output_or_parents() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let template = root.join("template");
    fs::create_dir_all(template.join("files")).unwrap();
    fs::write(
        template.join("template.toml"),
        "schema_version = 1\nname = \"example\"\n",
    )
    .unwrap();
    fs::write(template.join("files/hello.txt"), "hello").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args([
            "generate",
            "template",
            "--output",
            "new/project",
            "--dry-run",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("not written"), "{stdout}");
    assert!(stdout.contains("hello.txt"), "{stdout}");
    assert!(output.stderr.is_empty());
    assert!(!root.join("new").exists());
}

#[test]
fn rejects_a_late_existing_file_without_partial_output() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("template/files")).unwrap();
    fs::write(
        root.join("template/template.toml"),
        "schema_version = 1\nname = \"example\"\n",
    )
    .unwrap();
    fs::write(root.join("template/files/a.txt"), "new").unwrap();
    fs::write(root.join("template/files/z.txt"), "replace").unwrap();
    fs::create_dir(root.join("out")).unwrap();
    fs::write(root.join("out/z.txt"), "original").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args(["generate", "template", "--output", "out", "--dry-run"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("z.txt"));
    assert!(!root.join("out/a.txt").exists());
    assert_eq!(fs::read(root.join("out/z.txt")).unwrap(), b"original");
}

#[test]
fn previews_sorted_new_entries_without_counting_reused_directories() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let template = root.join("template");
    for dir in ["files/z/child", "files/a", "files/目录", "files/dir.tmpl"] {
        fs::create_dir_all(template.join(dir)).unwrap();
    }
    fs::write(
        template.join("template.toml"),
        "schema_version=1\nname='example'\ndescription='literal'\n[variables]\n",
    )
    .unwrap();
    for file in ["😀.txt", "私.txt", "a/plain.txt.tmpl"] {
        fs::write(template.join("files").join(file), "text\r\n").unwrap();
    }
    fs::create_dir_all(root.join("out/a")).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_saien"))
        .current_dir(&root)
        .args([
            "generate",
            "template",
            "--output",
            "out",
            "--dry-run",
            "--on-error",
            "clean",
        ])
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("4 directories, 3 files"), "{text}");
    let dirs: Vec<_> = text.lines().filter(|s| s.starts_with("DIR ")).collect();
    assert!(dirs[0].ends_with("dir.tmpl"), "{dirs:?}");
    assert!(dirs[1].ends_with('z'), "{dirs:?}");
    assert!(dirs[2].ends_with("目录"), "{dirs:?}");
    assert!(dirs[3].ends_with("child"), "{dirs:?}");
    assert!(text.find("plain.txt").unwrap() < text.find("私.txt").unwrap());
    assert!(text.find("私.txt").unwrap() < text.find("😀.txt").unwrap());
    assert!(!text.contains("plain.txt.tmpl"));
    assert_eq!(fs::read_dir(root.join("out")).unwrap().count(), 1);
    assert!(result.stderr.is_empty());
}
