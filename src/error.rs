use std::{
    fmt, io,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub(crate) enum Error {
    Validation {
        path: PathBuf,
        message: String,
    },
    Io {
        operation: &'static str,
        path: PathBuf,
        source: io::Error,
    },
}

impl Error {
    pub(crate) fn validation(path: &Path, message: impl Into<String>) -> Self {
        Self::Validation {
            path: path.to_owned(),
            message: message.into(),
        }
    }

    pub(crate) fn io(operation: &'static str, path: &Path, source: io::Error) -> Self {
        Self::Io {
            operation,
            path: path.to_owned(),
            source,
        }
    }

    pub(crate) fn exit_code(&self) -> u8 {
        match self {
            Self::Validation { .. } => 2,
            Self::Io { .. } => 1,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation { path, message } => write!(f, "{}: {message}", path.display()),
            Self::Io {
                operation,
                path,
                source,
            } => write!(f, "{operation} {}: {source}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Validation { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Error;
    use std::{io, path::Path};

    #[test]
    fn output_io_errors_retain_their_cause_and_runtime_exit_code() {
        let error = Error::io(
            "write output",
            Path::new("<stdout>"),
            io::Error::new(io::ErrorKind::InvalidInput, "output rejected"),
        );
        assert_eq!(error.exit_code(), 1);
        assert!(std::error::Error::source(&error).is_some());
    }
}
