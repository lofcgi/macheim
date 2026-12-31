use serde::Serialize;

use crate::cli::skill::{self, Agent};
use crate::error::{AppError, AppResult};
use crate::services::gatekeeper;

#[derive(Serialize)]
pub struct AgentSetup {
    /// The command line tool inside this app.
    command: String,
    claude: bool,
    codex: bool,
}

/// Where the command line tool is and which AI agents know its instructions.
#[tauri::command]
pub async fn get_agent_setup() -> AppResult<AgentSetup> {
    let command = std::env::current_exe()?.with_file_name("macheim-cli");
    if !command.is_file() {
        return Err(AppError::Mod("This copy of Macheim has no command line tool.".into()));
    }
    // "Open Anyway" only covers the app itself. The tool next to it came in the same download.
    if gatekeeper::has_quarantine(&command) {
        if let Err(error) = gatekeeper::remove_quarantine(&command) {
            tracing::warn!("macOS may block macheim-cli: {error}");
        }
    }
    Ok(AgentSetup {
        command: command.display().to_string(),
        claude: skill::is_current(Agent::Claude),
        codex: skill::is_current(Agent::Codex),
    })
}

/// Save the instructions in the agent's folder for skills, in the user's home folder.
#[tauri::command]
pub async fn install_agent_skill(agent: Agent) -> AppResult<()> {
    skill::install(agent)
}
