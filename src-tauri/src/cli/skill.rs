//! The instructions for AI agents that come with this version.
use std::path::PathBuf;

use clap::ValueEnum;
use serde_json::json;

use super::context::Context;
use super::output::{Failure, Reply};
use crate::error::AppResult;
use crate::services::compatibility::atomic_write;

const TEXT: &str = include_str!("../../../skills/macheim/SKILL.md");

#[derive(Clone, Copy, PartialEq, ValueEnum, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Agent {
    Claude,
    Codex,
    All,
}

fn places(agent: Agent) -> Vec<PathBuf> {
    let home = dirs::home_dir().unwrap_or_default();
    [(Agent::Claude, ".claude/skills"), (Agent::Codex, ".agents/skills")]
        .into_iter()
        .filter(|(a, _)| agent == Agent::All || agent == *a)
        .map(|(_, folder)| home.join(folder).join("macheim/SKILL.md"))
        .collect()
}

fn outdated(agent: Agent) -> Vec<PathBuf> {
    places(agent).into_iter().filter(|path| std::fs::read_to_string(path).ok().as_deref() != Some(TEXT)).collect()
}

pub fn is_current(agent: Agent) -> bool {
    outdated(agent).is_empty()
}

pub fn install(agent: Agent) -> AppResult<()> {
    outdated(agent).iter().try_for_each(|path| atomic_write(path, TEXT.as_bytes()))
}

pub(super) fn skill(context: &Context, wanted: Option<Agent>) -> Result<Reply, Failure> {
    let Some(agent) = wanted else {
        return Ok(Reply::new(json!({"skill": TEXT}), TEXT));
    };
    let places = outdated(agent);
    if places.is_empty() {
        return Ok(Reply::new(json!({"applied": false, "changes": []}), "The skill is installed and up to date."));
    }
    let changes: Vec<_> = places.iter().map(|path| json!({"action": if path.exists() { "replace_file" } else { "create_file" }, "file": path})).collect();
    if context.yes {
        install(agent)?;
    }
    let lines = places.iter().map(|path| format!("  {}", path.display())).collect::<Vec<_>>().join("\n");
    let head = if context.yes { "Saved the skill as" } else { "This would write" };
    let reply = Reply::new(json!({"applied": context.yes, "changes": changes}), format!("{head}\n{lines}"));
    Ok(if context.yes {
        reply.next("Start a new session of the agent and ask it, for example: find me a good inventory mod for Valheim and install it.")
    } else {
        reply.next(context.same_with_yes())
    })
}
