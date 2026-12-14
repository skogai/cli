//! Who a command acts as: the active agent and the repo it is in.

use super::{CheckItem, CheckStatus};
use crate::context::SkogaiContext;

pub(super) fn checks(ctx: &SkogaiContext) -> Vec<CheckItem> {
    let (status, detail) = match &ctx.agent {
        Some(agent) => (CheckStatus::Ok, agent.clone()),
        None => (
            CheckStatus::Warn,
            "SKOGAI_AGENT is not set; set it for this machine with: \
             mise set --global SKOGAI_AGENT=<name>"
                .to_string(),
        ),
    };
    let mut checks = vec![item("agent", status, detail)];
    if let Some(repo) = ctx.repo_name() {
        checks.push(item("repo", CheckStatus::Ok, repo));
    }
    checks
}

fn item(name: &str, status: CheckStatus, detail: String) -> CheckItem {
    CheckItem {
        name: name.to_string(),
        category: "identity",
        required: false,
        status,
        detail,
    }
}
