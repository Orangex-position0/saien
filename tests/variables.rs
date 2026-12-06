use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new(descriptor: &str) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::create_dir_all(root.join("template/files")).unwrap();
        fs::write(root.join("template/template.toml"), descriptor).unwrap();
        Self { _temp: temp, root }
    }

    fn file(&self, name: &str, content: &[u8]) {
        let path = self.root.join("template/files").join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn preview(&self, assignments: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_saien"));
        command.current_dir(&self.root).args([
            "generate",
            "template",
            "--output",
            "out",
            "--dry-run",
        ]);
        for assignment in assignments {
            command.arg("--set").arg(assignment);
        }
        let output_existed = self.root.join("out").exists();
        let result = command.output().unwrap();
        assert_eq!(self.root.join("out").exists(), output_existed);
        result
    }
}

const DESCRIPTOR: &str = "schema_version=1\nname='example'\n[variables.name]\ndescription='Module name'\ndefault='order'\n";

#[test]
fn previews_variable_names_and_text_using_defaults_or_explicit_values() {
    let fixture = Fixture::new(DESCRIPTOR);
    fixture.file("{{name}}/{{name}}.txt.tmpl", b"Hello {{ name }}\r\n");
    for (assignments, name, size) in [
        (vec![], "order", 13),
        (vec!["name=customer"], "customer", 16),
    ] {
        let result = fixture.preview(&assignments);
        assert!(result.status.success(), "{result:?}");
        assert!(result.stderr.is_empty());
        let text = String::from_utf8(result.stdout).unwrap();
        let path = PathBuf::from(name).join(format!("{name}.txt"));
        assert!(
            text.contains(&format!("FILE {} ({size} bytes)", path.display())),
            "{text}"
        );
        assert!(text.contains("not written"));
    }
}

#[test]
fn rejects_invalid_assignments_and_missing_values_before_preview() {
    let required = DESCRIPTOR.replace("default='order'\n", "");
    let fixture = Fixture::new(&required);
    fixture.file("{{name}}.txt.tmpl", b"{{name}}");
    for (inputs, message) in [
        (vec![], "missing required"),
        (vec!["other=value"], "unknown input"),
        (vec!["name=x", "name=x"], "duplicate"),
        (vec!["name=x", "name=y"], "duplicate"),
        (vec!["name"], "key=value"),
    ] {
        let result = fixture.preview(&inputs);
        assert_eq!(result.status.code(), Some(2), "{result:?}");
        assert!(result.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(message),
            "{result:?}"
        );
    }
}

#[test]
fn validates_variable_declarations_and_string_defaults() {
    for declaration in [
        "[variables.name]\ndefault='x'",
        "[variables.name]\ndescription='  '\ndefault='x'",
        "[variables.name]\ndescription='Name'\ndefault=123",
        "[variables.name]\ndescription='Name'\ndefault=true",
        "[variables.name]\ndescription='Name'\ndefault=2026-12-06",
        "[variables.name]\ndescription=1\ndefault='x'",
        "[variables.name]\ndescription='Name'\nunknown='x'\ndefault='x'",
        "[variables.'1name']\ndescription='Name'\ndefault='x'",
        "[variables.'first-name']\ndescription='Name'\ndefault='x'",
        "[variables.'中文']\ndescription='Name'\ndefault='x'",
    ] {
        let fixture = Fixture::new(&format!("schema_version=1\nname='example'\n{declaration}"));
        let result = fixture.preview(&[]);
        assert_eq!(result.status.code(), Some(2), "{declaration}: {result:?}");
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
    }
}

#[test]
fn preserves_equals_and_explicit_empty_values_in_text() {
    let fixture = Fixture::new(DESCRIPTOR);
    fixture.file("text.txt.tmpl", b"[{{name}}]");
    for (assignment, size) in [
        ("name=a=b=c", 7),
        ("name=", 2),
        ("name=123", 5),
        ("name=true", 6),
    ] {
        let result = fixture.preview(&[assignment]);
        assert!(result.status.success(), "{result:?}");
        assert!(
            String::from_utf8_lossy(&result.stdout).contains(&format!("text.txt ({size} bytes)"))
        );
    }
}

#[test]
fn rejects_path_injection_and_invalid_final_names() {
    let fixture = Fixture::new(DESCRIPTOR);
    fixture.file("{{name}}/file.txt", b"plain");
    for assignment in [
        "name=a/b",
        "name=a\\b",
        "name=../outside",
        "name=.",
        "name=..",
        "name=",
    ] {
        let result = fixture.preview(&[assignment]);
        assert_eq!(result.status.code(), Some(2), "{assignment}: {result:?}");
        assert!(result.stdout.is_empty());
        assert!(!fixture.root.join("outside").exists());
    }
}

#[test]
fn catches_collisions_after_variable_substitution_and_marker_removal() {
    for kind in [
        "file",
        "case",
        "directory",
        "existing",
        "empty-after-marker",
    ] {
        let fixture = Fixture::new(DESCRIPTOR);
        fixture.file("{{name}}.tmpl", b"rendered");
        let assignment = match kind {
            "file" => {
                fixture.file("order", b"literal");
                "name=order"
            }
            "case" => {
                fixture.file("ORDER", b"literal");
                "name=order"
            }
            "directory" => {
                fixture.file("order/child", b"literal");
                "name=order"
            }
            "existing" => {
                fs::create_dir(fixture.root.join("out")).unwrap();
                fs::write(fixture.root.join("out/order"), "original").unwrap();
                "name=order"
            }
            "empty-after-marker" => "name=",
            _ => unreachable!(),
        };
        let result = fixture.preview(&[assignment]);
        assert_eq!(result.status.code(), Some(2), "{kind}: {result:?}");
        assert!(result.stdout.is_empty());
        if kind == "existing" {
            assert_eq!(
                fs::read(fixture.root.join("out/order")).unwrap(),
                b"original"
            );
            assert_eq!(fs::read_dir(fixture.root.join("out")).unwrap().count(), 1);
        }
    }
}

#[test]
fn reports_original_text_source_and_unicode_position_without_partial_output() {
    let fixture = Fixture::new(DESCRIPTOR);
    fixture.file("a.txt.tmpl", b"{{name}}");
    fixture.file("z.txt.tmpl", "中文\r\n前缀 {{missing}}".as_bytes());
    let result = fixture.preview(&[]);
    assert_eq!(result.status.code(), Some(2));
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert!(stderr.contains("z.txt.tmpl"), "{stderr}");
    assert!(stderr.contains("line 2, column 4"), "{stderr}");
    assert!(result.stdout.is_empty());
}

#[test]
fn ordinary_resource_contents_are_not_rendered() {
    let fixture = Fixture::new(DESCRIPTOR);
    fixture.file("{{name}}.bin", b"{{name}}\xff");
    let result = fixture.preview(&[]);
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("order.bin (9 bytes)"));
}

#[test]
fn determines_text_markers_from_source_files_not_variable_values() {
    let fixture = Fixture::new(DESCRIPTOR);
    fixture.file("{{name}}", b"\xff{{name}}");
    let result = fixture.preview(&["name=asset.tmpl"]);
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("asset.tmpl (9 bytes)"));
}
