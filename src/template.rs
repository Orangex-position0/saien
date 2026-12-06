use crate::error::Error;
use serde::Deserialize;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TemplateDefinition {
    schema_version: u32,
    name: String,
    #[serde(rename = "description")]
    _description: Option<String>,
    #[serde(default)]
    variables: BTreeMap<String, toml::Value>,
}

pub(crate) fn load_literal(path: &Path) -> Result<(), Error> {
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
    if !definition.variables.is_empty() {
        return Err(Error::validation(
            path,
            "variables are not supported in this slice",
        ));
    }
    Ok(())
}

pub(crate) fn validate_literal_name(name: &str, path: &Path) -> Result<(), Error> {
    if name.contains("{{") {
        return Err(Error::validation(
            path,
            "variable placeholders in names are not supported in this slice",
        ));
    }
    Ok(())
}

pub(crate) fn validate_literal_text(bytes: &[u8], path: &Path) -> Result<(), Error> {
    let text = std::str::from_utf8(bytes)
        .map_err(|_| Error::validation(path, "text template must be UTF-8"))?;
    if text.contains("{{") {
        return Err(Error::validation(
            path,
            "variable placeholders are not supported in this slice",
        ));
    }
    Ok(())
}
