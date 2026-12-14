use std::io::Write;

use clap::Args;
use schemars::JsonSchema;
use serde::Serialize;

use crate::context::{SkogaiContext, ValueSource};
use crate::error::{ExitStatus, SkogaiError};
use crate::output::Output;

#[derive(Debug, Args)]
pub struct EnvArgs {}

#[derive(Debug, Serialize, JsonSchema)]
pub struct EnvEntry {
    pub key: String,
    pub value: Option<String>,
    pub source: ValueSource,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exists: Option<bool>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct EnvReport {
    pub cwd: String,
    pub git_root: Option<String>,
    pub entries: Vec<EnvEntry>,
}

#[must_use]
pub fn build_report(ctx: &SkogaiContext, output: &Output) -> EnvReport {
    let commands_joined = std::env::join_paths(ctx.commands_dirs.iter().map(|d| &d.path))
        .ok()
        .map(|os| os.to_string_lossy().into_owned());

    let json_source = if ctx.json_env.is_some() {
        ValueSource::Env
    } else if output.json {
        ValueSource::Flag
    } else {
        ValueSource::Default
    };

    let no_color_source = if ctx.no_color_env.is_some() {
        ValueSource::Env
    } else {
        ValueSource::Default
    };

    let agent_source = if ctx.agent.is_some() {
        ValueSource::Env
    } else {
        ValueSource::Default
    };

    let entries = vec![
        EnvEntry {
            key: "SKOGAI_AGENT".to_string(),
            value: ctx.agent.clone(),
            source: agent_source,
            exists: None,
        },
        EnvEntry {
            key: "repo".to_string(),
            value: ctx.repo_name(),
            source: ValueSource::Default,
            exists: None,
        },
        EnvEntry {
            key: "SKOGAI".to_string(),
            value: ctx.hub_dir.as_ref().map(|p| p.path.display().to_string()),
            source: ctx
                .hub_dir
                .as_ref()
                .map_or(ValueSource::Default, |p| p.source),
            exists: Some(ctx.hub_dir.as_ref().is_some_and(|p| p.exists)),
        },
        EnvEntry {
            key: "SKOGAI_LOCAL_DIR".to_string(),
            value: Some(ctx.local_dir.path.display().to_string()),
            source: ctx.local_dir.source,
            exists: Some(ctx.local_dir.exists),
        },
        EnvEntry {
            key: "SKOGAI_CONFIG_DIR".to_string(),
            value: Some(ctx.config_dir.path.display().to_string()),
            source: ctx.config_dir.source,
            exists: Some(ctx.config_dir.exists),
        },
        EnvEntry {
            key: "SKOGAI_STATE_DIR".to_string(),
            value: Some(ctx.state_dir.path.display().to_string()),
            source: ctx.state_dir.source,
            exists: Some(ctx.state_dir.exists),
        },
        EnvEntry {
            key: "SKOGAI_SYSTEM_DIR".to_string(),
            value: Some(ctx.system_dir.path.display().to_string()),
            source: ctx.system_dir.source,
            exists: Some(ctx.system_dir.exists),
        },
        EnvEntry {
            key: "SKOGAI_COMMANDS".to_string(),
            value: commands_joined,
            source: ctx.commands_source,
            exists: Some(ctx.commands_dirs.iter().any(|d| d.exists)),
        },
        EnvEntry {
            key: "SKOGAI_LOG".to_string(),
            value: Some(ctx.log_file.path.display().to_string()),
            source: ctx.log_file.source,
            exists: Some(ctx.log_file.exists),
        },
        EnvEntry {
            key: "SKOGAI_JSON".to_string(),
            value: Some(output.json.to_string()),
            source: json_source,
            exists: None,
        },
        EnvEntry {
            key: "NO_COLOR".to_string(),
            value: ctx.no_color_env.clone(),
            source: no_color_source,
            exists: None,
        },
    ];

    EnvReport {
        cwd: ctx.cwd.display().to_string(),
        git_root: ctx.git_root.as_ref().map(|p| p.display().to_string()),
        entries,
    }
}

pub fn run(
    _args: &EnvArgs,
    ctx: &SkogaiContext,
    output: &Output,
) -> Result<ExitStatus, SkogaiError> {
    let report = build_report(ctx, output);

    if output.json {
        output.print_json(&report)?;
        return Ok(ExitStatus::Ok);
    }

    let mut stdout = std::io::stdout().lock();
    let key_width = report
        .entries
        .iter()
        .map(|e| e.key.len())
        .max()
        .unwrap_or(0);

    for entry in &report.entries {
        let val = entry.value.as_deref().unwrap_or("-");
        let state = match entry.exists {
            Some(true) => "present",
            Some(false) => "missing",
            None => "-",
        };
        writeln!(
            stdout,
            "{:<width$}  {:<7}  {:<7}  {}",
            entry.key,
            entry.source.as_str(),
            state,
            val,
            width = key_width,
        )
        .map_err(|e| SkogaiError::Io {
            path: None,
            source: e,
        })?;
    }

    Ok(ExitStatus::Ok)
}
