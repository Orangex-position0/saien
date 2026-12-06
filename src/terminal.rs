use crate::{error::Error, plan::GenerationPlan};
use std::{
    io::{self, Write},
    path::Path,
};

pub(crate) fn preview(plan: &GenerationPlan) -> Result<(), Error> {
    let mut text = format!(
        "Preview (not written)\nOutput: {}\n\n",
        plan.output.display()
    );
    for directory in &plan.directories {
        text.push_str(&format!("DIR  {}\n", directory.display()));
    }
    for file in &plan.files {
        text.push_str(&format!(
            "FILE {} ({} bytes)\n",
            file.relative.display(),
            file.bytes.len()
        ));
    }
    text.push_str(&format!(
        "\nPlanned new: {} directories, {} files\n",
        plan.directories.len(),
        plan.files.len()
    ));
    io::stdout()
        .lock()
        .write_all(text.as_bytes())
        .map_err(|e| Error::io("write output", Path::new("<stdout>"), e))
}
