use std::path::PathBuf;
use std::process::ExitCode;

use thiserror::Error;

/// Canonical exit statuses for `skogai`.
///
/// - `0`: success, or a pure check that produced a structured verdict
/// - `1`: runtime or tool error
/// - `2`: usage error, bad arguments, invalid name, or unknown command
/// - `3`: policy, contract, or strict check rejection
/// - `4`: filesystem IO or atomic apply failure
/// - `External(u8)`: exact status propagated from an external `skogai-*` command
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitStatus {
    Ok,
    Runtime,
    Usage,
    Rejected,
    Io,
    External(u8),
}

impl ExitStatus {
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Ok => 0,
            Self::Runtime => 1,
            Self::Usage => 2,
            Self::Rejected => 3,
            Self::Io => 4,
            Self::External(code) => code,
        }
    }
}

impl From<ExitStatus> for ExitCode {
    fn from(status: ExitStatus) -> Self {
        Self::from(status.code())
    }
}

#[derive(Debug, Error)]
pub enum SkogaiError {
    #[error("{0}")]
    Usage(String),

    #[error("{0}")]
    Rejected(String),

    #[error("{0}")]
    Runtime(String),

    #[error("{}", format_io_error(.path.as_deref(), .source))]
    Io {
        path: Option<PathBuf>,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to render usage spec: {0}")]
    UsageSpec(#[from] usage::error::UsageErr),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("external command exited with status {0}")]
    ExternalExit(u8),
}

fn format_io_error(path: Option<&std::path::Path>, source: &std::io::Error) -> String {
    match path {
        Some(p) => format!("{}: {source}", p.display()),
        None => source.to_string(),
    }
}

impl SkogaiError {
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: Some(path.into()),
            source,
        }
    }

    #[must_use]
    pub const fn exit_status(&self) -> ExitStatus {
        match self {
            Self::Usage(_) => ExitStatus::Usage,
            Self::Rejected(_) => ExitStatus::Rejected,
            Self::Runtime(_) | Self::UsageSpec(_) | Self::Json(_) => ExitStatus::Runtime,
            Self::Io { .. } => ExitStatus::Io,
            Self::ExternalExit(code) => ExitStatus::External(*code),
        }
    }

    /// Whether the top-level runner should emit the error message on stderr.
    #[must_use]
    pub const fn should_print(&self) -> bool {
        !matches!(self, Self::ExternalExit(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_status_codes_match_contract() {
        assert_eq!(ExitStatus::Ok.code(), 0);
        assert_eq!(ExitStatus::Runtime.code(), 1);
        assert_eq!(ExitStatus::Usage.code(), 2);
        assert_eq!(ExitStatus::Rejected.code(), 3);
        assert_eq!(ExitStatus::Io.code(), 4);
        assert_eq!(ExitStatus::External(42).code(), 42);
    }

    #[test]
    fn error_variants_map_to_expected_exit_statuses() {
        assert_eq!(
            SkogaiError::Usage("bad".into()).exit_status(),
            ExitStatus::Usage
        );
        assert_eq!(
            SkogaiError::Rejected("nope".into()).exit_status(),
            ExitStatus::Rejected
        );
        assert_eq!(
            SkogaiError::Runtime("boom".into()).exit_status(),
            ExitStatus::Runtime
        );
        let io_err = SkogaiError::io("/tmp/x", std::io::Error::other("disk"));
        assert_eq!(io_err.exit_status(), ExitStatus::Io);
        assert!(io_err.to_string().contains("/tmp/x"));
        let ext = SkogaiError::ExternalExit(7);
        assert_eq!(ext.exit_status(), ExitStatus::External(7));
        assert!(!ext.should_print());
    }
}
