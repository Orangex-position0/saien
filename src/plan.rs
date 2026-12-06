use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Component, Path, PathBuf},
};

use crate::{error::Error, template};

pub(crate) struct PlannedFile {
    pub(crate) relative: PathBuf,
    pub(crate) bytes: Vec<u8>,
}

pub(crate) struct GenerationPlan {
    pub(crate) output: PathBuf,
    pub(crate) directories: Vec<PathBuf>,
    pub(crate) files: Vec<PlannedFile>,
}

pub(crate) fn build(
    template_path: &Path,
    output: &Path,
    inputs: &[String],
) -> Result<GenerationPlan, Error> {
    let template_path = resolve(template_path, false)?;
    let output = resolve(output, true)?;
    require_kind(&template_path, true)?;
    let template_location = filesystem_location(&template_path)?;
    let output_location = filesystem_location(&output)?;
    if template_location.starts_with(&output_location)
        || output_location.starts_with(&template_location)
    {
        return Err(Error::validation(
            &output,
            "template and output directories must not overlap",
        ));
    }
    let descriptor = template_path.join("template.toml");
    require_kind(&descriptor, false)?;
    let variables = template::load(&descriptor, inputs)?;
    let source = template_path.join("files");
    require_kind(&source, true)?;
    let mut plan = GenerationPlan {
        output,
        directories: Vec::new(),
        files: Vec::new(),
    };
    let mut destinations = BTreeMap::new();
    let mut directories = BTreeSet::new();
    collect_parents(&plan.output, &mut directories)?;
    walk(
        &source,
        Path::new(""),
        &mut plan,
        &mut destinations,
        &mut directories,
        &variables,
    )?;
    plan.directories = directories.into_iter().collect();
    plan.directories.sort_by(|a, b| {
        a.components()
            .count()
            .cmp(&b.components().count())
            .then_with(|| path_key(a).cmp(&path_key(b)))
    });
    plan.files
        .sort_by(|a, b| path_key(&a.relative).cmp(&path_key(&b.relative)));
    Ok(plan)
}

fn walk(
    source: &Path,
    relative: &Path,
    plan: &mut GenerationPlan,
    destinations: &mut BTreeMap<Vec<String>, PathBuf>,
    directories: &mut BTreeSet<PathBuf>,
    variables: &template::Variables,
) -> Result<(), Error> {
    for entry in fs::read_dir(source).map_err(|e| Error::io("read directory", source, e))? {
        let entry = entry.map_err(|e| Error::io("read entry", source, e))?;
        let path = entry.path();
        let kind = entry
            .file_type()
            .map_err(|e| Error::io("inspect entry", &path, e))?;
        let original = entry.file_name();
        let name = original
            .to_str()
            .ok_or_else(|| Error::validation(&path, "name must be UTF-8"))?;
        if kind.is_symlink() || (!kind.is_dir() && !kind.is_file()) {
            return Err(Error::validation(
                &path,
                "symlinks and special template entries are not supported",
            ));
        }
        let is_text = kind.is_file() && name.ends_with(".tmpl");
        let rendered = variables.render_name(name, &path)?;
        let name = if is_text {
            rendered
                .strip_suffix(".tmpl")
                .expect("literal suffix retained")
        } else {
            &rendered
        };
        validate_name(name, &path)?;
        let relative = relative.join(name);
        let target = plan.output.join(&relative);
        let key = path_key(&relative)
            .into_iter()
            .map(str::to_ascii_lowercase)
            .collect();
        if let Some(previous) = destinations.insert(key, path.clone()) {
            return Err(Error::validation(
                &target,
                format!("output conflict between {previous:?} and {path:?}"),
            ));
        }
        // 每层检查已有目标，文件系统的同名规则也不能绕过。
        let metadata = inspect(&target, true)?;
        if kind.is_dir() {
            if let Some(metadata) = metadata {
                if !metadata.is_dir() {
                    return Err(Error::validation(
                        &target,
                        "target directory conflicts with existing entry",
                    ));
                }
            } else {
                directories.insert(target);
            }
            walk(&path, &relative, plan, destinations, directories, variables)?;
        } else {
            if metadata.is_some() {
                return Err(Error::validation(&target, "target already exists"));
            }
            let bytes = fs::read(&path).map_err(|e| Error::io("read file", &path, e))?;
            let bytes = if is_text {
                variables.render_text(&bytes, &path)?
            } else {
                bytes
            };
            plan.files.push(PlannedFile { relative, bytes });
        }
    }
    Ok(())
}

fn path_key(path: &Path) -> Vec<&str> {
    path.components()
        .map(|c| c.as_os_str().to_str().expect("validated UTF-8 path"))
        .collect()
}

fn validate_name(name: &str, path: &Path) -> Result<(), Error> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return Err(Error::validation(path, "invalid output name"));
    }
    #[cfg(windows)]
    validate_windows_name(name, path)?;
    Ok(())
}

#[cfg(windows)]
fn validate_windows_name(name: &str, path: &Path) -> Result<(), Error> {
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && matches!(stem.as_bytes()[3], b'1'..=b'9'));
    if name.chars().any(|c| c < ' ' || "<>:\"|?*".contains(c))
        || name.ends_with([' ', '.'])
        || reserved
    {
        return Err(Error::validation(path, "invalid Windows output name"));
    }
    Ok(())
}

// 先拒绝符号链接，再用真实存在的祖先定位，识别文件系统的大小写及 Unicode 别名。
fn filesystem_location(path: &Path) -> Result<PathBuf, Error> {
    let mut ancestor = path;
    loop {
        if inspect(ancestor, false)?.is_some() {
            let actual = fs::canonicalize(ancestor)
                .map_err(|e| Error::io("resolve filesystem location", ancestor, e))?;
            let suffix = path
                .strip_prefix(ancestor)
                .expect("ancestor selected from this path");
            return Ok(actual.join(suffix));
        }
        ancestor = ancestor
            .parent()
            .ok_or_else(|| Error::validation(path, "missing filesystem root"))?;
    }
}

fn resolve(path: &Path, target: bool) -> Result<PathBuf, Error> {
    if path.to_str().is_none() {
        return Err(Error::validation(path, "path must be UTF-8"));
    }
    let absolute = std::path::absolute(path).map_err(|e| Error::io("resolve path", path, e))?;
    let mut resolved = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::Normal(name) => {
                if name.to_str().is_none() {
                    return Err(Error::validation(path, "path must be UTF-8"));
                }
                resolved.push(name);
                #[cfg(windows)]
                if target {
                    validate_windows_name(name.to_str().expect("checked UTF-8"), &resolved)?;
                }
                if let Some(metadata) = inspect(&resolved, target)?
                    && !metadata.is_dir()
                {
                    return Err(Error::validation(
                        &resolved,
                        "path component is not a directory",
                    ));
                }
            }
            Component::ParentDir => {
                resolved.pop();
            }
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir => resolved.push(component.as_os_str()),
        }
    }
    Ok(resolved)
}

fn inspect(path: &Path, check_alias: bool) -> Result<Option<fs::Metadata>, Error> {
    if check_alias && let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
        let name = name
            .to_str()
            .ok_or_else(|| Error::validation(path, "path must be UTF-8"))?;
        match fs::read_dir(parent) {
            Ok(entries) => {
                for entry in entries {
                    let entry = entry.map_err(|e| Error::io("read target entry", parent, e))?;
                    if let Some(actual) = entry.file_name().to_str()
                        && actual != name
                        && actual.eq_ignore_ascii_case(name)
                    {
                        return Err(Error::validation(
                            path,
                            format!("ASCII case conflict with {actual:?}"),
                        ));
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io("read target directory", parent, e)),
        }
    }
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(Error::validation(path, "symlinks are not supported"))
        }
        Ok(metadata) => Ok(Some(metadata)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::InvalidFilename | io::ErrorKind::InvalidInput
            ) =>
        {
            Err(Error::validation(path, format!("invalid path: {e}")))
        }
        Err(e) => Err(Error::io("inspect path", path, e)),
    }
}

pub(crate) fn recheck_target(path: &Path) -> Result<Option<fs::Metadata>, Error> {
    let parent = path
        .parent()
        .ok_or_else(|| Error::validation(path, "target has no parent"))?;
    let parent = resolve(parent, true)?;
    require_kind(&parent, true)?;
    inspect(path, true)
}

fn require_kind(path: &Path, directory: bool) -> Result<(), Error> {
    match inspect(path, false)? {
        Some(m) if (directory && m.is_dir()) || (!directory && m.is_file()) => Ok(()),
        Some(_) => Err(Error::validation(path, "invalid template entry type")),
        None => Err(Error::io(
            "read template",
            path,
            io::Error::from(io::ErrorKind::NotFound),
        )),
    }
}

fn collect_parents(path: &Path, directories: &mut BTreeSet<PathBuf>) -> Result<(), Error> {
    let mut current = path;
    loop {
        match inspect(current, true)? {
            Some(m) if m.is_dir() => return Ok(()),
            Some(_) => {
                return Err(Error::validation(
                    current,
                    "output directory conflicts with existing entry",
                ));
            }
            None => {
                directories.insert(current.to_owned());
            }
        }
        current = current
            .parent()
            .ok_or_else(|| Error::validation(current, "missing filesystem root"))?;
    }
}

#[cfg(test)]
mod tests {
    use super::build;
    use std::fs;

    #[test]
    fn plan_owns_exact_binary_and_text_bytes_without_changing_sources() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::create_dir_all(root.join("template/files")).unwrap();
        fs::write(
            root.join("template/template.toml"),
            "schema_version=1\nname='example'",
        )
        .unwrap();
        fs::write(root.join("template/files/raw.bin"), [0, 255, 13, 10]).unwrap();
        fs::write(root.join("template/files/text.txt.tmpl"), "中文\r\nline\n").unwrap();
        let plan = build(&root.join("template"), &root.join("out"), &[]).unwrap();
        assert_eq!(plan.files[0].relative.to_str(), Some("raw.bin"));
        assert_eq!(plan.files[0].bytes, [0, 255, 13, 10]);
        assert_eq!(plan.files[1].relative.to_str(), Some("text.txt"));
        assert_eq!(plan.files[1].bytes, "中文\r\nline\n".as_bytes());
        fs::write(
            root.join("template/files/text.txt.tmpl"),
            "changed after planning",
        )
        .unwrap();
        assert_eq!(plan.files[1].bytes, "中文\r\nline\n".as_bytes());
        assert!(!root.join("out").exists());
    }

    #[test]
    fn plan_stores_rendered_bytes_while_retaining_raw_resources() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        fs::create_dir_all(root.join("template/files/{{name}}.tmpl")).unwrap();
        fs::write(root.join("template/template.toml"), "schema_version=1\nname='example'\n[variables.name]\ndescription='Name'\ndefault='order'\n[variables.title]\ndescription='Title'\n").unwrap();
        fs::write(
            root.join("template/files/{{name}}.tmpl/{{name}}.txt.tmpl"),
            "{{title}}\r\n\\{{ vue }}\n",
        )
        .unwrap();
        fs::write(root.join("template/files/{{name}}.bin"), [0, 255, 13, 10]).unwrap();
        let plan = build(
            &root.join("template"),
            &root.join("out"),
            &["title=中文\r\n= {{missing}}".to_owned()],
        )
        .unwrap();
        let raw = plan
            .files
            .iter()
            .find(|f| f.relative == std::path::Path::new("order.bin"))
            .unwrap();
        assert_eq!(raw.bytes, [0, 255, 13, 10]);
        let text = plan
            .files
            .iter()
            .find(|f| f.relative == std::path::Path::new("order.tmpl").join("order.txt"))
            .unwrap();
        assert_eq!(
            text.bytes,
            "中文\r\n= {{missing}}\r\n{{ vue }}\n".as_bytes()
        );
        assert!(!root.join("out").exists());
    }
}
