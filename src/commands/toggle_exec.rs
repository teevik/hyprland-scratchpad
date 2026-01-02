use clap::Args;
use hyprland::data::{Clients, Workspaces};
use hyprland::dispatch::{
    Dispatch, DispatchType, WindowIdentifier, WorkspaceIdentifierWithSpecial,
};
use hyprland::prelude::*;
use hyprland::shared::Address;
use std::collections::HashSet;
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
            // HACK: Workaround for exec rules not working reliably in Hyprland 0.53, https://github.com/hyprwm/Hyprland/discussions/12769
            // Instead of using [workspace X] rules, we spawn the window normally and move it to the special workspace by address.

            // Get existing window addresses before spawning
            let existing_addresses: HashSet<Address> =
                Clients::get()?.iter().map(|c| c.address.clone()).collect();

            // Spawn the window normally
            Dispatch::call(DispatchType::Exec(&exec))?;

            // Wait for the new window to appear and get its address
            let mut new_window_address: Option<Address> = None;
            for _ in 0..max_retries {
                thread::sleep(TIMEOUT);

                let clients = Clients::get()?;
                // Find the new window by comparing with existing addresses
                if let Some(new_client) = clients
                    .iter()
                    .find(|c| !existing_addresses.contains(&c.address))
                {
                    new_window_address = Some(new_client.address.clone());
                    break;
                }
            }

            // Move the specific new window to the special workspace
            if let Some(address) = new_window_address {
                Dispatch::call(DispatchType::MoveToWorkspaceSilent(
                    WorkspaceIdentifierWithSpecial::Special(Some(&name)),
                    Some(WindowIdentifier::Address(address)),
                ))?;
            }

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

        Dispatch::call(DispatchType::ToggleSpecialWorkspace(Some(name)))?;

        Ok(())
    }
}
