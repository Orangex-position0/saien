use crate::error::Error;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TemplateDefinition {
    schema_version: u32,
    name: String,
    #[serde(rename = "description")]
    _description: Option<String>,
    #[serde(default)]
    variables: BTreeMap<String, VariableDefinition>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VariableDefinition {
    description: String,
    default: Option<String>,
}

pub(crate) struct Variables {
    values: BTreeMap<String, String>,
}

pub(crate) fn load(path: &Path, inputs: &[String]) -> Result<Variables, Error> {
    let bytes = fs::read(path).map_err(|e| Error::io("read descriptor", path, e))?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| Error::validation(path, "descriptor must be UTF-8"))?;
    let definition: TemplateDefinition = toml::from_str(text)
        .map_err(|e| Error::validation(path, format!("invalid descriptor: {e}")))?;
    if definition.schema_version != 1 {
        return Err(Error::validation(
            path,
            "unsupported schema_version; expected 1",
        ));
    }
    if definition.name.trim().is_empty() {
        return Err(Error::validation(path, "name must not be blank"));
    }
    for (name, variable) in &definition.variables {
        if !valid_name(name) {
            return Err(Error::validation(
                path,
                format!("invalid variable name {name:?}"),
            ));
        }
        if variable.description.trim().is_empty() {
            return Err(Error::validation(
                path,
                format!("description for variable {name:?} must not be blank"),
            ));
        }
    }
    let mut values = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for input in inputs {
        let (name, value) = input
            .split_once('=')
            .ok_or_else(|| Error::validation(path, "variable assignment must use key=value"))?;
        if !seen.insert(name) {
            return Err(Error::validation(
                path,
                format!("duplicate variable {name:?}"),
            ));
        }
        if !definition.variables.contains_key(name) {
            return Err(Error::validation(
                path,
                format!("unknown input variable {name:?}"),
            ));
        }
        values.insert(name.to_owned(), value.to_owned());
    }
    for (name, variable) in definition.variables {
        if let std::collections::btree_map::Entry::Vacant(entry) = values.entry(name) {
            let value = variable.default.ok_or_else(|| {
                Error::validation(path, format!("missing required variable {:?}", entry.key()))
            })?;
            entry.insert(value);
        }
    }
    Ok(Variables { values })
}

fn valid_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    matches!(bytes.next(), Some(b'A'..=b'Z' | b'a'..=b'z' | b'_'))
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl Variables {
    pub(crate) fn render_name(&self, source: &str, path: &Path) -> Result<String, Error> {
        self.render(source, path, true)
    }

    pub(crate) fn render_text(&self, bytes: &[u8], path: &Path) -> Result<Vec<u8>, Error> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| Error::validation(path, "text template must be UTF-8"))?;
        Ok(self.render(text, path, false)?.into_bytes())
    }

    fn render(&self, source: &str, path: &Path, name_mode: bool) -> Result<String, Error> {
        let mut output = String::with_capacity(source.len());
        let mut offset = 0;
        while offset < source.len() {
            let rest = &source[offset..];
            if !name_mode && rest.starts_with(r"\{{") {
                output.push_str("{{");
                offset += 3;
                continue;
            }
            if let Some(inner) = rest.strip_prefix("{{") {
                let end = inner
                    .find("}}")
                    .ok_or_else(|| render_error(path, source, offset, "unclosed placeholder"))?;
                let name = inner[..end].trim();
                if !valid_name(name) {
                    return Err(render_error(
                        path,
                        source,
                        offset,
                        "invalid placeholder; expected an ASCII variable name",
                    ));
                }
                let value = self.values.get(name).ok_or_else(|| {
                    render_error(
                        path,
                        source,
                        offset,
                        &format!("unknown placeholder {name:?}"),
                    )
                })?;
                if name_mode && value.contains(['/', '\\']) {
                    return Err(render_error(
                        path,
                        source,
                        offset,
                        "path variable must not contain directory separators",
                    ));
                }
                output.push_str(value);
                offset += 2 + end + 2;
            } else {
                let character = rest.chars().next().expect("offset precedes end of source");
                output.push(character);
                offset += character.len_utf8();
            }
        }
        Ok(output)
    }
}

fn render_error(path: &Path, source: &str, offset: usize, message: &str) -> Error {
    let prefix = &source[..offset];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
    let column = prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    Error::validation(path, format!("line {line}, column {column}: {message}"))
}

#[cfg(test)]
mod tests {
    use super::{Variables, load};
    use std::{fs, path::Path};

    fn variables(value: &str) -> Variables {
        let temp = tempfile::tempdir().unwrap();
        let descriptor = temp.path().join("template.toml");
        fs::write(
            &descriptor,
            "schema_version=1\nname='example'\n[variables.name]\ndescription='Name'\n",
        )
        .unwrap();
        load(&descriptor, &[format!("name={value}")]).unwrap()
    }

    #[test]
    fn preserves_escaped_opening_delimiters_without_resolving_the_literal() {
        let values = variables("order");
        let actual = values
            .render_text(br"\{{ missing }} {{ name }}", Path::new("sample.tmpl"))
            .unwrap();
        assert_eq!(actual, b"{{ missing }} order");
    }

    #[test]
    fn inserts_values_once_and_preserves_unicode_and_existing_line_endings() {
        for (value, expected) in [
            ("order", "中文 order\r\nend\n"),
            ("{{other}}", "中文 {{other}}\r\nend\n"),
            ("", "中文 \r\nend\n"),
            ("123", "中文 123\r\nend\n"),
            ("true", "中文 true\r\nend\n"),
        ] {
            let actual = variables(value)
                .render_text(
                    "中文 {{ name }}\r\nend\n".as_bytes(),
                    Path::new("sample.tmpl"),
                )
                .unwrap();
            assert_eq!(actual, expected.as_bytes());
        }
    }

    #[test]
    fn reports_invalid_placeholders_at_their_original_source_location() {
        for token in [
            "{{}}",
            "{{name",
            "{{first name}}",
            "{{name.other}}",
            "{{#if name}}",
            "{{name | upper}}",
            "{{unknown}}",
        ] {
            let text = format!("中文\r\n前缀 {token}");
            let error = variables("order")
                .render_text(text.as_bytes(), Path::new("sample.tmpl"))
                .unwrap_err()
                .to_string();
            assert!(error.contains("sample.tmpl"), "{error}");
            assert!(error.contains("line 2, column 4"), "{error}");
        }
    }

    #[test]
    fn restricts_path_values_without_restricting_the_same_text_values() {
        for value in ["a/b", r"a\b", "../other", "/absolute", r"C:\other"] {
            let values = variables(value);
            assert!(
                values
                    .render_name("prefix-{{ name }}", Path::new("{{name}}.txt"))
                    .is_err()
            );
            assert_eq!(
                values
                    .render_text(b"{{name}}", Path::new("sample.tmpl"))
                    .unwrap(),
                value.as_bytes()
            );
        }
    }

    #[test]
    fn names_do_not_gain_text_escape_semantics() {
        let values = variables("order");
        assert!(
            values
                .render_name(r"\{{missing}}", Path::new("name"))
                .is_err()
        );
        assert_eq!(
            values.render_name("{{name}}", Path::new("name")).unwrap(),
            "order"
        );
    }
}
