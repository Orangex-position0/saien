use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn generate(template: &Path, output: &Path, variables: &[&str], preview: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_saien"));
    command
        .arg("generate")
        .arg(template)
        .arg("--output")
        .arg(output)
        .args(["--on-error", "keep"]);
    for value in variables {
        command.arg("--set").arg(value);
    }
    if preview {
        command.arg("--dry-run");
    }
    command.output().unwrap()
}

fn template(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples/templates")
        .join(name)
}

#[test]
fn shared_module_template_previews_and_generates_consistent_entries_and_initial_routes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let output = root.join("src/project");
    for (name, title, feature, feature_title) in [
        ("order", "业务模块", "overview", "概览"),
        ("订单", "订单管理", "列表", "订单列表"),
    ] {
        let module_value = format!("module_name={name}");
        let title_value = format!("module_title={title}");
        let feature_value = format!("feature_name={feature}");
        let feature_title_value = format!("feature_title={feature_title}");
        let variables = if name == "order" {
            vec![module_value.as_str()]
        } else {
            vec![
                module_value.as_str(),
                title_value.as_str(),
                feature_value.as_str(),
                feature_title_value.as_str(),
            ]
        };
        let before = generate(&template("ta-module"), &output, &variables, true);
        assert!(before.status.success(), "{before:?}");
        assert!(before.stderr.is_empty());
        assert!(!output.join(name).exists());
        let again = generate(&template("ta-module"), &output, &variables, true);
        assert_eq!(before.stdout, again.stdout);
        let result = generate(&template("ta-module"), &output, &variables, false);
        assert!(result.status.success(), "{result:?}");
        assert!(result.stderr.is_empty());
        let module = output.join(name);
        let html = fs::read_to_string(module.join(format!("{name}.html"))).unwrap();
        assert!(html.contains(&format!("<title>{title}</title>")), "{html}");
        assert!(
            html.contains(&format!("/src/project/{name}/{name}.js")),
            "{html}"
        );
        let js = fs::read_to_string(module.join(format!("{name}.js"))).unwrap();
        assert!(js.contains("'./router/index.js'"), "{js}");
        let router = fs::read_to_string(module.join("router/index.js")).unwrap();
        assert!(router.contains("'./routes.js'"), "{router}");
        assert!(router.contains("mode: 'hash'"), "{router}");
        let routes = fs::read_to_string(module.join("router/routes.js")).unwrap();
        assert!(
            routes.contains(&format!("'../modulePart/{feature}/routes.js'")),
            "{routes}"
        );
        let feature_routes =
            fs::read_to_string(module.join("modulePart").join(feature).join("routes.js")).unwrap();
        assert!(
            feature_routes.contains(&format!("import('./{feature}.vue')")),
            "{feature_routes}"
        );
        assert!(
            feature_routes.contains(&format!("name: '{name}_{feature}'")),
            "{feature_routes}"
        );
        let vue = fs::read_to_string(
            module
                .join("modulePart")
                .join(feature)
                .join(format!("{feature}.vue")),
        )
        .unwrap();
        assert!(vue.contains(&format!("<h1>{feature_title}</h1>")), "{vue}");
        assert!(vue.contains("{{ message }}"), "{vue}");
        assert!(!vue.contains("\\{{"), "{vue}");
        let snapshot = snapshot(&module);
        let repeat = generate(&template("ta-module"), &output, &variables, false);
        assert_eq!(repeat.status.code(), Some(2), "{repeat:?}");
        assert!(repeat.stdout.is_empty());
        assert_eq!(snapshot, self::snapshot(&module));
    }
}

fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn visit(root: &Path, path: &Path, files: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(path).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(root, &path, files);
            } else {
                files.push((
                    path.strip_prefix(root).unwrap().to_owned(),
                    fs::read(path).unwrap(),
                ));
            }
        }
    }
    let mut files = Vec::new();
    visit(root, root, &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

#[test]
fn colleague_can_copy_templates_and_add_a_feature_without_modifying_module_files() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let shared = root.join("同事的模板");
    for name in ["ta-module", "ta-feature"] {
        for (relative, bytes) in snapshot(&template(name)) {
            let destination = shared.join(name).join(relative);
            fs::create_dir_all(destination.parent().unwrap()).unwrap();
            fs::write(destination, bytes).unwrap();
        }
    }
    let output = root.join("项目/src/project");
    let result = generate(
        &shared.join("ta-module"),
        &output,
        &["module_name=order"],
        false,
    );
    assert!(result.status.success(), "{result:?}");
    let original = snapshot(&output.join("order"));
    assert_eq!(original.len(), 6);
    let values = [
        "module_name=order",
        "feature_name=查询",
        "feature_title=订单查询",
    ];
    let preview = generate(&shared.join("ta-feature"), &output, &values, true);
    assert!(preview.status.success(), "{preview:?}");
    assert!(!output.join("order/modulePart/查询").exists());
    assert_eq!(original, snapshot(&output.join("order")));
    let result = generate(&shared.join("ta-feature"), &output, &values, false);
    assert!(result.status.success(), "{result:?}");
    assert!(result.stderr.is_empty());
    for (relative, bytes) in &original {
        assert_eq!(
            fs::read(output.join("order").join(relative)).unwrap(),
            *bytes
        );
    }
    assert_eq!(snapshot(&output.join("order")).len(), 8);
    let routes = fs::read_to_string(output.join("order/modulePart/查询/routes.js")).unwrap();
    assert!(routes.contains("name: 'order_查询'"), "{routes}");
    assert!(routes.contains("path: '查询'"), "{routes}");
    assert!(routes.contains("title: '订单查询'"), "{routes}");
    assert!(routes.contains("import('./查询.vue')"), "{routes}");
    let vue = fs::read_to_string(output.join("order/modulePart/查询/查询.vue")).unwrap();
    assert!(vue.contains("<h1>订单查询</h1>"), "{vue}");
    let all_files = snapshot(&output);
    let conflict = generate(&shared.join("ta-feature"), &output, &values, false);
    assert_eq!(conflict.status.code(), Some(2));
    assert!(conflict.stdout.is_empty());
    assert_eq!(snapshot(&output), all_files);
}
