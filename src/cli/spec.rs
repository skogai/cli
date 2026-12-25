//! The usage spec: the clap definition plus what clap cannot express.
//!
//! Everything downstream reads this one value: `skogai usage`, the man page, completion,
//! `usage mcp`, the reference in `.skogai/docs/reference.md` and the command tables in the
//! README and the skill. Add metadata here, never in one of those.

use clap::CommandFactory;
use schemars::JsonSchema;
use usage::error::UsageErr;
use usage::spec::cmd::SpecExample;
use usage::spec::effect::SpecCommandEffect;
use usage::spec::env::SpecEnv;
use usage::spec::exit_code::SpecExitCode;
use usage::spec::output::{Framing, SpecOutput};
use usage::{Spec, SpecCommand, SpecComplete, SpecMount};

use crate::cli::Cli;
use crate::cli::commands::CommandsReport;
use crate::cli::doctor::DoctorReport;
use crate::cli::env::EnvReport;
use crate::cli::log::RunSummary;
use crate::cli::module::ModuleCheckReport;
use crate::extspec;

/// The oldest usage that must be able to read the released spec.
///
/// mise answers `skogai` completion with the usage-lib built into it, and an older one
/// refuses a whole spec over a single node it does not know. This is the version inside the
/// hub's `min_version` mise (2026.10.4). `tests/spec-floor` parses the spec with exactly it.
pub const MIN_USAGE_VERSION: &str = "6.12.1";

/// Environment variables skogai reads that are not the value of a flag.
const ENV_VARS: &[(&str, &str, &str)] = &[
    (
        "SKOGAI",
        "The SkogAI hub directory",
        "nearest ancestor with .skogai/config/mise.toml, else with .skogai/",
    ),
    (
        "SKOGAI_LOCAL_DIR",
        "Project-local SkogAI directory",
        "<git root>/.skogai",
    ),
    (
        "SKOGAI_CONFIG_DIR",
        "User configuration directory",
        "$XDG_CONFIG_HOME/skogai or ~/.config/skogai",
    ),
    (
        "SKOGAI_STATE_DIR",
        "State directory, home of run.jsonl",
        "$XDG_STATE_HOME/skogai or ~/.local/state/skogai",
    ),
    (
        "SKOGAI_SYSTEM_DIR",
        "Machine-wide SkogAI directory",
        "/etc/skogai",
    ),
    (
        "SKOGAI_COMMANDS",
        "Extra directories searched first for skogai-<name> commands, separated like PATH",
        "only the commands/ dirs of the directories above, then PATH",
    ),
    (
        "SKOGAI_AGENT",
        "The agent a command acts as",
        "no agent; `skogai doctor` warns",
    ),
    (
        "NO_COLOR",
        "Disable color when --color is auto",
        "color on a terminal",
    ),
];

/// The spec `skogai usage` prints and the release signs.
#[must_use]
pub fn build_usage_spec() -> Spec {
    let clap = Cli::command();
    let mut spec = Spec::from(&clap);
    spec.min_usage_version = Some(MIN_USAGE_VERSION.to_string());
    spec.author = Some("SkogAI".to_string());
    spec.repository = Some(env!("CARGO_PKG_REPOSITORY").to_string());
    spec.license = Some(env!("CARGO_PKG_LICENSE").to_string());
    // One file per top-level command: `log runs` lives in `log.rs`.
    spec.source_code_link_template = Some(
        concat!(
            env!("CARGO_PKG_REPOSITORY"),
            "/blob/master/src/cli/{{ path | split(pat=\"/\") | first }}.rs"
        )
        .to_string(),
    );
    if spec.cmd.help == spec.about {
        spec.cmd.help = None;
    }
    spec.exit_codes = vec![
        SpecExitCode::new(0, "Success, or pure check produced a verdict"),
        SpecExitCode::new(1, "Runtime or tool error"),
        SpecExitCode::new(2, "Usage error, bad arguments, or unknown command"),
        SpecExitCode::new(3, "Policy, contract, or strict check rejection"),
        SpecExitCode::new(4, "Filesystem IO or atomic apply failure"),
    ];
    spec.examples = vec![
        example(
            "skogai doctor",
            "Check this machine",
            "Paths, tools, the hub's mise setup, secrets and extensions",
        ),
        example(
            "skogai commands --json",
            "See what can run here",
            "Built-ins and extensions, with the effect of each",
        ),
        example(
            "skogai help log runs",
            "Read about one command",
            "Works for extensions too",
        ),
    ];

    bind_env(&mut spec.cmd, &clap);
    annotate_commands(&mut spec.cmd);

    // External `skogai-<name>` commands describe themselves; completion resolves them at TAB
    // time through this mount, so the signed release spec never needs to know them.
    let mut mount = SpecMount::new(extspec::MOUNT_RUN);
    mount.synopsis = Some(extspec::MOUNT_SYNOPSIS.to_string());
    spec.cmd.mounts.push(mount);

    spec
}

/// [`build_usage_spec`] plus the `env` nodes, for documents skogai renders itself.
///
/// `env` nodes need usage 7.5, so in the released spec they would break completion under an
/// older mise (see [`MIN_USAGE_VERSION`]). The man page and the reference are rendered here,
/// by this usage-lib, and can have them.
#[must_use]
pub fn build_docs_spec() -> Spec {
    let mut spec = build_usage_spec();
    spec.cmd.envs = ENV_VARS
        .iter()
        .map(|(name, help, unset)| SpecEnv::new(*name).help(*help).default_note(*unset))
        .collect();
    spec
}

/// [`build_usage_spec`] with the mount replaced by the commands in `externals_kdl`, for
/// consumers that do not run mounts, such as `usage mcp`. Mounts of the extensions' own are
/// run and replaced too.
pub fn build_inlined_spec(externals_kdl: String) -> Result<Spec, UsageErr> {
    let mut spec = build_usage_spec();
    let mut outputs = extspec::mount_outputs(&externals_kdl);
    outputs.insert(extspec::MOUNT_RUN.to_string(), externals_kdl);
    spec.resolve_mount_outputs(&outputs)?;
    Ok(spec)
}

/// Copy every `#[arg(env = …)]` onto the spec: the clap bridge leaves them out.
fn bind_env(cmd: &mut SpecCommand, clap: &clap::Command) {
    for arg in clap.get_arguments() {
        let (Some(env), Some(long)) = (arg.get_env(), arg.get_long()) else {
            continue;
        };
        if let Some(flag) = cmd
            .flags
            .iter_mut()
            .find(|f| f.long.iter().any(|l| l == long))
        {
            flag.env = Some(env.to_string_lossy().into_owned());
        }
    }
    for sub in clap.get_subcommands() {
        if let Some(spec_sub) = cmd.subcommands.get_mut(sub.get_name()) {
            bind_env(spec_sub, sub);
        }
    }
}

fn annotate_commands(root: &mut SpecCommand) {
    let usage = command(root, &["usage"]);
    usage.effect = Some(SpecCommandEffect::Read);
    usage.outputs = vec![kdl_output().default_output()];
    usage.examples = vec![
        example("skogai usage", "Print the released spec", ""),
        example(
            "skogai usage --all",
            "Describe extensions too",
            "For consumers that do not run mounts, such as `usage mcp`",
        ),
    ];

    let manpage = command(root, &["manpage"]);
    manpage.effect = Some(SpecCommandEffect::Read);
    manpage.outputs = vec![
        SpecOutput::new("troff")
            .media_type("text/troff")
            .help("The skogai(1) man page")
            .default_output(),
    ];

    let env = command(root, &["env"]);
    env.effect = Some(SpecCommandEffect::Read);
    env.outputs = vec![
        text_output("One line per setting: key, source, state, value"),
        json_output::<EnvReport>("The same report as one object"),
    ];
    env.examples = vec![example(
        "skogai env --json",
        "Read the resolved paths from a script",
        "",
    )];

    let doctor = command(root, &["doctor"]);
    doctor.effect = Some(SpecCommandEffect::Read);
    // Plain `doctor` only reads, so the flag that writes raises the effect.
    let fix = doctor.flags.iter_mut().find(|flag| flag.name == "fix");
    fix.expect("doctor has --fix").effect = Some(SpecCommandEffect::Write);
    doctor.outputs = vec![
        text_output("The verdict, then one line per check, then with --fix one line per fix"),
        json_output::<DoctorReport>("The verdict, every check and the discovered extensions"),
    ];
    doctor.exit_codes = vec![
        SpecExitCode::new(0, "The checks ran; read the verdict on stdout"),
        SpecExitCode::new(3, "A required check failed and --strict was given"),
        SpecExitCode::new(4, "A fix was tried and failed"),
    ];
    doctor.examples = vec![
        example(
            "skogai doctor --strict",
            "Gate a script on a healthy setup",
            "Exits 3 when a required check fails",
        ),
        example(
            "skogai doctor --fix --dry-run",
            "See what --fix would change",
            "Leave out --dry-run to make the repairs",
        ),
    ];

    let commands = command(root, &["commands"]);
    commands.effect = Some(SpecCommandEffect::Read);
    let mut mounted = kdl_output().help("One `cmd` node per active extension");
    mounted.select = Some("--usage".to_string());
    commands.outputs = vec![
        text_output("One line per command: name, kind, effect, description"),
        json_output::<CommandsReport>("Every command with its effect, path and shadowing"),
        mounted,
    ];
    commands.examples = vec![example(
        "skogai commands --json",
        "Find the commands that only read",
        "`effect` is the worst a command can do; no `effect` means unknown, so ask first",
    )];

    let log = command(root, &["log"]);
    log.effect = Some(SpecCommandEffect::Read);
    // Replaces the plain `path` completer the bridge derives from `PathBuf`. `--log` is global,
    // and completion looks only at the command being typed, so each one needs it.
    for path in [&["log"][..], &["log", "runs"], &["log", "show"]] {
        complete_type(command(root, path), "file", "file:jsonl");
    }

    let runs = command(root, &["log", "runs"]);
    runs.effect = Some(SpecCommandEffect::Read);
    runs.outputs = vec![
        SpecOutput::new("jsonl")
            .media_type("application/jsonl")
            .framing(Framing::Jsonl)
            .help("One run per line, oldest first")
            .schema(schema::<RunSummary>())
            .default_output(),
    ];
    runs.examples = vec![example(
        "skogai log runs --status failed --status interrupted --limit 5",
        "Show the last five runs that did not finish",
        "",
    )];
    // `--status` repeats and takes one value each time. The bridge reads `Vec` as a value list,
    // which would let `--status a b` swallow `b`.
    if let Some(value) = runs
        .flags
        .iter_mut()
        .find(|f| f.name == "status")
        .and_then(|f| f.arg.as_mut())
    {
        value.var = false;
    }
    complete_with(runs, "outcome", "outcomes");
    complete_with(runs, "module", "modules");
    // Nothing to offer, and without a completer TAB falls back to file names.
    complete_type(runs, "n", "none");

    let show = command(root, &["log", "show"]);
    show.effect = Some(SpecCommandEffect::Read);
    show.outputs = vec![
        SpecOutput::new("jsonl")
            .media_type("application/jsonl")
            .framing(Framing::Jsonl)
            .help("The run's events, exactly as they were logged")
            .default_output(),
    ];
    show.exit_codes = vec![SpecExitCode::new(
        2,
        "Usage error, unreadable log, or no single run matches",
    )];
    show.examples = vec![example(
        "skogai log show c0de0001",
        "Show one run by the start of its ID",
        "",
    )];
    complete_with(show, "run", "runs");

    // The worst of its subcommands.
    command(root, &["events"]).effect = Some(SpecCommandEffect::Write);

    let hook = command(root, &["events", "hook"]);
    hook.effect = Some(SpecCommandEffect::Write);
    hook.outputs = vec![text_output("Nothing: a hook's stdout can reach Claude")];
    complete_type(hook, "event", "none");

    let publish = command(root, &["events", "publish"]);
    publish.effect = Some(SpecCommandEffect::Write);
    publish.outputs = vec![
        SpecOutput::new("jsonl")
            .media_type("application/jsonl")
            .framing(Framing::Jsonl)
            .help("With --dry-run, the start and end rows; otherwise nothing")
            .default_output(),
    ];
    publish.exit_codes = vec![SpecExitCode::new(
        1,
        "No event log, no rows for the session, or it is already published",
    )];
    publish.examples = vec![
        example(
            "skogai events publish --dry-run",
            "See what the latest session would publish",
            "",
        ),
        example(
            "skogai events publish --goal 'Fix the spec' --outcome done",
            "Publish with your own summary",
            "",
        ),
    ];
    complete_type(publish, "id", "none");
    complete_type(publish, "text", "none");
    complete_with(publish, "outcome", "outcomes");

    let expand = command(root, &["events", "expand"]);
    expand.effect = Some(SpecCommandEffect::Read);
    expand.outputs = vec![
        SpecOutput::new("jsonl")
            .media_type("application/jsonl")
            .framing(Framing::Jsonl)
            .help("The session's rows, exactly as the hooks logged them")
            .default_output(),
    ];
    expand.exit_codes = vec![
        SpecExitCode::new(1, "The detailed log is gone"),
        SpecExitCode::new(2, "Usage error, no run log, or no single run matches"),
    ];
    expand.examples = vec![example(
        "skogai events expand 01KxmRv4",
        "Follow a published run back to its session",
        "",
    )];
    complete_with(expand, "run", "runs");

    let plugin = command(root, &["plugin"]);
    plugin.effect = Some(SpecCommandEffect::Read);

    let path = command(root, &["plugin", "path"]);
    path.effect = Some(SpecCommandEffect::Read);
    path.outputs = vec![text_output("The absolute path of the plugin directory")];
    path.exit_codes = vec![SpecExitCode::new(
        2,
        "Usage error, or no plugin with that name",
    )];
    path.examples = vec![example(
        "claude --plugin-dir \"$(skogai plugin path skogai-events)\"",
        "Try a plugin for one session",
        "",
    )];
    complete_with(path, "plugin", "plugins");

    // The worst of its subcommands.
    command(root, &["module"]).effect = Some(SpecCommandEffect::Write);

    let new = command(root, &["module", "new"]);
    new.effect = Some(SpecCommandEffect::Write);
    new.outputs = vec![text_output("The path of the new folder or script")];
    new.exit_codes = vec![
        SpecExitCode::new(1, "No module runner and template found, or argc is missing"),
        SpecExitCode::new(2, "Bad or reserved name, or it already exists"),
        SpecExitCode::new(4, "Could not write the module"),
    ];
    new.examples = vec![
        example("skogai module new backup", "Start a folder of verbs", ""),
        example(
            "skogai module new --argc notes",
            "Start a command with options and completion",
            "",
        ),
    ];
    complete_type(new, "name", "none");
    complete_type(new, "dir", "dir");

    let check = command(root, &["module", "check"]);
    check.effect = Some(SpecCommandEffect::Read);
    check.outputs = vec![
        text_output("One line per finding: module, error or warn, message"),
        json_output::<ModuleCheckReport>("The modules checked and every finding"),
    ];
    check.exit_codes = vec![
        SpecExitCode::new(0, "The checks ran; read the findings on stdout"),
        SpecExitCode::new(1, "argc is missing"),
        SpecExitCode::new(3, "There is an error and --strict was given"),
    ];
    check.examples = vec![example(
        "skogai module check --strict",
        "Gate a commit on healthy modules",
        "Also exits 3 when a usage sidecar is out of date",
    )];
    complete_with(check, "module", "argc-modules");

    let kdl = command(root, &["module", "kdl"]);
    kdl.effect = Some(SpecCommandEffect::Write);
    kdl.outputs = vec![
        kdl_output()
            .help("One `cmd` node per module; with --write, the path of each sidecar")
            .default_output(),
    ];
    kdl.exit_codes = vec![
        SpecExitCode::new(1, "argc is missing or cannot parse a module"),
        SpecExitCode::new(4, "Could not write a sidecar"),
    ];
    kdl.examples = vec![example(
        "skogai module kdl --write mail",
        "Update a sidecar after changing the script",
        "",
    )];
    complete_with(kdl, "module", "argc-modules");

    let update = command(root, &["update"]);
    update.effect = Some(SpecCommandEffect::Write);
    update.outputs = vec![text_output(
        "Output from each step; the step itself goes to stderr as `# <command>`",
    )];
    update.exit_codes = vec![
        SpecExitCode::new(1, "mise or git missing, or a step failed with 1"),
        SpecExitCode::new(4, "Could not launch a step"),
    ];
    update.examples = vec![
        example(
            "skogai update && skogai --version",
            "Update skogai, the hub and every module install",
            "The first failing step's exit code is passed through.",
        ),
        example(
            "skogai update --dry-run",
            "List the steps without running them",
            "",
        ),
    ];
    complete_type(update, "release", "none");

    let smallhours = command(root, &["smallhours"]);
    smallhours.effect = Some(SpecCommandEffect::Destructive);
    smallhours.outputs = vec![text_output("Output from the installed SmallHours CLI")];
    smallhours.exit_codes = vec![
        SpecExitCode::new(1, "SmallHours executable missing or a SmallHours error"),
        SpecExitCode::new(4, "Could not launch SmallHours"),
    ];
    smallhours.examples = vec![example(
        "skogai smallhours --help",
        "List SmallHours commands and options",
        "SmallHours exit codes are passed through.",
    )];
    complete_type(smallhours, "args", "none");

    let help = command(root, &["help"]);
    help.effect = Some(SpecCommandEffect::Read);
    help.examples = vec![example("skogai help doctor", "Read about one command", "")];
    complete_with(help, "command", "commands");

    command(root, &["__complete"]).effect = Some(SpecCommandEffect::Read);
}

/// The spec node of a built-in. A wrong path is a bug that every test hits.
fn command<'a>(root: &'a mut SpecCommand, path: &[&str]) -> &'a mut SpecCommand {
    path.iter().fold(root, |cmd, name| {
        cmd.subcommands
            .get_mut(*name)
            .unwrap_or_else(|| panic!("no built-in command `{}`", path.join(" ")))
    })
}

/// Complete `arg` with `skogai __complete <kind>`. The words typed so far go along, so a
/// `--log FILE` on the same line picks the log the candidates come from.
fn complete_with(cmd: &mut SpecCommand, arg: &str, kind: &str) {
    let run = format!("skogai __complete {kind} -- {{{{ words | shell_join }}}}");
    let complete = SpecComplete::new(arg).run(run).descriptions(true);
    cmd.complete.insert(arg.to_string(), complete);
}

/// Complete `arg` with candidates usage knows itself, such as `file:jsonl` or `none`.
fn complete_type(cmd: &mut SpecCommand, arg: &str, kind: &str) {
    let mut complete = SpecComplete::new(arg);
    complete.type_ = Some(kind.to_string());
    cmd.complete.insert(arg.to_string(), complete);
}

fn example(code: &str, header: &str, help: &str) -> SpecExample {
    let example = SpecExample::new(code).header(header).lang("sh");
    if help.is_empty() {
        example
    } else {
        example.help(help)
    }
}

fn text_output(help: &str) -> SpecOutput {
    SpecOutput::new("text").help(help).default_output()
}

fn json_output<T: JsonSchema>(help: &str) -> SpecOutput {
    let mut output = SpecOutput::new("json")
        .media_type("application/json")
        .framing(Framing::Json)
        .help(help)
        .schema(schema::<T>());
    output.select = Some("--json".to_string());
    output
}

fn kdl_output() -> SpecOutput {
    SpecOutput::new("kdl").help("A usage spec in KDL")
}

/// The JSON Schema of a report type, so the declared shape is the serialized one.
fn schema<T: JsonSchema>() -> String {
    serde_json::to_string_pretty(&schemars::schema_for!(T)).expect("a schema is plain JSON")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ext::RESERVED_COMMANDS;

    fn walk(cmd: &SpecCommand, visit: &mut dyn FnMut(&SpecCommand)) {
        for sub in cmd.subcommands.values() {
            visit(sub);
            walk(sub, visit);
        }
    }

    #[test]
    fn every_command_declares_an_effect_and_an_output() {
        let spec = build_usage_spec();
        walk(&spec.cmd, &mut |cmd| {
            assert!(cmd.effect.is_some(), "`{}` needs an effect", cmd.name);
            let prose = !cmd.subcommands.is_empty() || ["help", "__complete"].contains(&&*cmd.name);
            assert!(
                prose || !cmd.outputs.is_empty(),
                "`{}` needs an output",
                cmd.name
            );
        });
    }

    #[test]
    fn every_builtin_name_is_reserved() {
        for name in build_usage_spec().cmd.subcommands.keys() {
            assert!(
                !crate::ext::is_valid_command_name(name)
                    || RESERVED_COMMANDS.contains(&name.as_str()),
                "add `{name}` to RESERVED_COMMANDS"
            );
        }
    }

    /// Every `#[arg(env = …)]` reaches the spec, wherever it is declared.
    #[test]
    fn every_clap_env_is_bound() {
        fn check(clap: &clap::Command, cmd: &SpecCommand) -> usize {
            let mut seen = 0;
            for arg in clap.get_arguments() {
                if let Some(env) = arg.get_env() {
                    let env = env.to_str();
                    assert!(
                        cmd.flags.iter().any(|f| f.env.as_deref() == env),
                        "{env:?} is not on `{}`",
                        cmd.name
                    );
                    seen += 1;
                }
            }
            for sub in clap.get_subcommands() {
                seen += check(sub, &cmd.subcommands[sub.get_name()]);
            }
            seen
        }
        assert!(check(&Cli::command(), &build_usage_spec().cmd) >= 2);
    }

    #[test]
    fn env_nodes_stay_out_of_the_released_spec() {
        assert!(build_usage_spec().cmd.envs.is_empty());
        assert_eq!(build_docs_spec().cmd.envs.len(), ENV_VARS.len());
    }
}
