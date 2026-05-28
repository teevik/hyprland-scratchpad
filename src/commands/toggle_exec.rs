use clap::Args;
use hyprland::data::{Clients, Monitors, Workspaces};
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

    /// The amount of 100ms retries to wait for a spawned workspace to appear and settle
    #[arg(long, default_value_t = 30)]
    max_retries: u32,

    /// The amount of consecutive 100ms checks where the spawned workspace's windows must be unchanged
    #[arg(long, default_value_t = 5)]
    settle_retries: u32,
}

const POLL_INTERVAL: Duration = Duration::from_millis(100);

impl ToggleExecCommand {
    pub fn run(self) -> anyhow::Result<()> {
        let Self {
            name,
            exec,
            max_retries,
            settle_retries,
        } = self;

        let target_workspace_name = format!("special:{name}");

        let workspaces = Workspaces::get()?;
        let workspace_is_spawned = workspaces
            .iter()
            .any(|workspace| workspace.name == target_workspace_name);
        let spawned_workspace = !workspace_is_spawned;

        if spawned_workspace {
            dispatch_lua(format!(
                "hl.dsp.exec_cmd({}, {{ workspace = {} }})",
                lua_string(&exec),
                lua_string(&target_workspace_name)
            ))?;

            wait_for_workspace_to_settle(&target_workspace_name, max_retries, settle_retries)?;
        }

        let special_workspace_is_visible =
            spawned_workspace && special_workspace_is_visible(&target_workspace_name)?;

        if should_toggle_special(spawned_workspace, special_workspace_is_visible) {
            dispatch_lua(format!(
                "hl.dsp.workspace.toggle_special({})",
                lua_string(&name)
            ))?;
        }

        Ok(())
    }
}

fn should_toggle_special(spawned_workspace: bool, special_workspace_is_visible: bool) -> bool {
    !spawned_workspace || !special_workspace_is_visible
}

fn special_workspace_is_visible(target_workspace_name: &str) -> anyhow::Result<bool> {
    Ok(Monitors::get()?
        .iter()
        .any(|monitor| monitor.special_workspace.name == target_workspace_name))
}

fn wait_for_workspace_to_settle(
    target_workspace_name: &str,
    max_retries: u32,
    settle_retries: u32,
) -> anyhow::Result<()> {
    let required_stable_retries = settle_retries.max(1);
    let mut settler = WorkspaceSettler::default();

    for _ in 0..max_retries {
        thread::sleep(POLL_INTERVAL);

        let snapshot = workspace_client_snapshot(target_workspace_name)?;

        if settler.update(snapshot, required_stable_retries) {
            break;
        }
    }

    Ok(())
}

fn workspace_client_snapshot(target_workspace_name: &str) -> anyhow::Result<Vec<String>> {
    let mut clients = Clients::get()?
        .into_iter()
        .filter(|client| client.workspace.name == target_workspace_name)
        .map(|client| client.address.to_string())
        .collect::<Vec<_>>();

    clients.sort();

    Ok(clients)
}

#[derive(Default)]
struct WorkspaceSettler {
    last_snapshot: Vec<String>,
    stable_retries: u32,
}

impl WorkspaceSettler {
    fn update(&mut self, snapshot: Vec<String>, required_stable_retries: u32) -> bool {
        if snapshot.is_empty() {
            self.last_snapshot.clear();
            self.stable_retries = 0;
            return false;
        }

        if snapshot == self.last_snapshot {
            self.stable_retries += 1;
        } else {
            self.last_snapshot = snapshot;
            self.stable_retries = 1;
        }

        self.stable_retries >= required_stable_retries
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

#[cfg(test)]
mod tests {
    use super::{should_toggle_special, WorkspaceSettler};

    #[test]
    fn toggles_existing_workspace_even_when_visible() {
        assert!(should_toggle_special(false, true));
    }

    #[test]
    fn does_not_toggle_new_workspace_when_hyprland_already_showed_it() {
        assert!(!should_toggle_special(true, true));
    }

    #[test]
    fn toggles_new_workspace_when_spawn_did_not_show_it() {
        assert!(should_toggle_special(true, false));
    }

    #[test]
    fn waits_until_client_snapshot_is_stable() {
        let mut settler = WorkspaceSettler::default();

        assert!(!settler.update(vec!["launcher".to_string()], 3));
        assert!(!settler.update(vec!["launcher".to_string()], 3));
        assert!(settler.update(vec!["launcher".to_string()], 3));
    }

    #[test]
    fn transient_window_resets_stability() {
        let mut settler = WorkspaceSettler::default();

        assert!(!settler.update(vec!["launcher".to_string()], 3));
        assert!(!settler.update(vec!["real".to_string()], 3));
        assert!(!settler.update(vec!["real".to_string()], 3));
        assert!(settler.update(vec!["real".to_string()], 3));
    }

    #[test]
    fn empty_snapshot_never_settles() {
        let mut settler = WorkspaceSettler::default();

        assert!(!settler.update(vec!["window".to_string()], 2));
        assert!(!settler.update(Vec::new(), 2));
        assert!(!settler.update(Vec::new(), 2));
    }
}
