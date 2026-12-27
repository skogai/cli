use std::io::{IsTerminal, Write};

use clap::builder::FalseyValueParser;
use clap::{ArgAction, Args, ValueEnum};
use serde::Serialize;

use crate::error::SkogaiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorChoice {
    Auto,
    Always,
    Never,
}

impl ColorChoice {
    #[must_use]
    pub const fn resolve(self, is_tty: bool, no_color_set: bool) -> bool {
        match self {
            Self::Always => true,
            Self::Never => false,
            Self::Auto => is_tty && !no_color_set,
        }
    }
}

#[derive(Debug, Clone, Args)]
pub struct GlobalOpts {
    /// Emit machine-readable JSON on stdout
    #[arg(long, global = true, env = "SKOGAI_JSON", value_parser = FalseyValueParser::new())]
    pub json: bool,

    /// Suppress non-essential diagnostics on stderr
    #[arg(short, long, global = true, env = "SKOGAI_QUIET", value_parser = FalseyValueParser::new())]
    pub quiet: bool,

    /// Increase diagnostic verbosity on stderr
    #[arg(short, long, global = true, env = "SKOGAI_VERBOSE", action = ArgAction::Count)]
    pub verbose: u8,

    /// Control colored output on human-readable views
    #[arg(long, global = true, env = "SKOGAI_COLOR", value_enum, default_value_t = ColorChoice::Auto)]
    pub color: ColorChoice,
}

#[derive(Debug, Clone)]
pub struct Output {
    pub json: bool,
    pub quiet: bool,
    pub verbose: u8,
    pub color: ColorChoice,
    no_color: bool,
}

impl Output {
    #[must_use]
    pub fn from_opts(opts: &GlobalOpts) -> Self {
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        Self {
            json: opts.json,
            quiet: opts.quiet,
            verbose: opts.verbose,
            color: opts.color,
            no_color,
        }
    }

    /// What an external command is told about the global flags: a value to set, or `None` to unset.
    ///
    /// A value the caller spelled another way (`SKOGAI_JSON=off`) is normalized, so a module only
    /// has to test whether the variable is set.
    #[must_use]
    pub fn external_env(&self) -> [(&'static str, Option<String>); 4] {
        let on = |flag: bool| flag.then(|| "1".to_string());
        [
            ("SKOGAI_JSON", on(self.json)),
            ("SKOGAI_QUIET", on(self.quiet)),
            (
                "SKOGAI_VERBOSE",
                (self.verbose > 0).then(|| self.verbose.to_string()),
            ),
            (
                "SKOGAI_COLOR",
                match self.color {
                    ColorChoice::Auto => None,
                    ColorChoice::Always => Some("always".to_string()),
                    ColorChoice::Never => Some("never".to_string()),
                },
            ),
        ]
    }

    #[must_use]
    pub fn use_color_stdout(&self) -> bool {
        self.color
            .resolve(std::io::stdout().is_terminal(), self.no_color)
    }

    #[must_use]
    pub fn use_color_stderr(&self) -> bool {
        self.color
            .resolve(std::io::stderr().is_terminal(), self.no_color)
    }

    pub fn print_json<T: Serialize>(&self, value: &T) -> Result<(), SkogaiError> {
        let mut stdout = std::io::stdout().lock();
        let text = serde_json::to_string_pretty(value)?;
        writeln!(stdout, "{text}").map_err(|e| SkogaiError::Io {
            path: None,
            source: e,
        })?;
        Ok(())
    }

    pub fn print_jsonl_line<T: Serialize>(&self, value: &T) -> Result<(), SkogaiError> {
        let mut stdout = std::io::stdout().lock();
        let text = serde_json::to_string(value)?;
        writeln!(stdout, "{text}").map_err(|e| SkogaiError::Io {
            path: None,
            source: e,
        })?;
        Ok(())
    }

    pub fn warn(&self, msg: &str) {
        if !self.quiet {
            let _ = writeln!(std::io::stderr().lock(), "{msg}");
        }
    }

    pub fn verbose_diag(&self, msg: &str) {
        if !self.quiet && self.verbose > 0 {
            let _ = writeln!(std::io::stderr().lock(), "{msg}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_choice_respects_tty_and_no_color() {
        assert!(ColorChoice::Always.resolve(false, true));
        assert!(!ColorChoice::Never.resolve(true, false));
        assert!(ColorChoice::Auto.resolve(true, false));
        assert!(!ColorChoice::Auto.resolve(false, false));
        assert!(!ColorChoice::Auto.resolve(true, true));
    }
}
