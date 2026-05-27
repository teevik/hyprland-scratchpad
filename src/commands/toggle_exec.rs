use clap::Args;
use hyprland::data::Workspaces;
use hyprland::dispatch_new::Dispatch;
use hyprland::prelude::*;
use std::thread;
use std::time::Duration;

/// Toggles an special workspace, and runs exec for the workspace if it isn't created
#[derive(Args)]
pub struct ToggleExecCommand {
    /// Name for the special workspace (without `special:`)
    #[arg(short, long)]
    name: String,

    /// The command to exec
    #[arg(short, long)]
    exec: String,

    /// The amount of retries for trying to toggle the special workspace, runs with a 100ms interval
    #[arg(long, default_value_t = 30)]
    max_retries: u32,
}

const TIMEOUT: Duration = Duration::from_millis(100);

impl ToggleExecCommand {
    pub fn run(self) -> anyhow::Result<()> {
        let Self {
            name,
            exec,
            max_retries,
        } = self;

        let target_workspace_name = format!("special:{name}");

        let workspaces = Workspaces::get()?;
        let workspace_is_spawned = workspaces
            .iter()
            .any(|workspace| workspace.name == target_workspace_name);

        if !workspace_is_spawned {
            dispatch_lua(format!(
                "hl.dsp.exec_cmd({}, {{ workspace = {} }})",
                lua_string(&exec),
                lua_string(&target_workspace_name)
            ))?;

            // Wait for the workspace to be created
            for _ in 0..max_retries {
                thread::sleep(TIMEOUT);

                let workspaces = Workspaces::get()?;
                let is_spawned = workspaces
                    .iter()
                    .any(|workspace| workspace.name == target_workspace_name);

                if is_spawned {
                    break;
                }
            }
        }

        dispatch_lua(format!(
            "hl.dsp.workspace.toggle_special({})",
            lua_string(&name)
        ))?;

        Ok(())
    }
}

fn dispatch_lua(dispatcher: String) -> anyhow::Result<()> {
    Dispatch::Unimplemented(dispatcher).apply()?;
    Ok(())
}

fn lua_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');

    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            _ => escaped.push(ch),
        }
    }

    escaped.push('"');
    escaped
}
