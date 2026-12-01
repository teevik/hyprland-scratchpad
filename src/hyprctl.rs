//! Minimal reads of Hyprland state over its IPC socket.
//!
//! Since Hyprland 0.57, `id` is only present on numbered workspaces, so special
//! workspaces (and monitors/clients that reference them) no longer carry it.
//! hyprland-rs requires `id`, so these structs only read the fields we use.

use anyhow::Context;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::env;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

#[derive(Deserialize)]
pub struct WorkspaceRef {
    pub name: String,
}

#[derive(Deserialize)]
pub struct Monitor {
    #[serde(rename = "specialWorkspace")]
    pub special_workspace: WorkspaceRef,
}

#[derive(Deserialize)]
pub struct Client {
    pub address: String,
    pub workspace: WorkspaceRef,
}

pub fn workspaces() -> anyhow::Result<Vec<WorkspaceRef>> {
    query("workspaces")
}

pub fn monitors() -> anyhow::Result<Vec<Monitor>> {
    query("monitors")
}

pub fn clients() -> anyhow::Result<Vec<Client>> {
    query("clients")
}

fn query<T: DeserializeOwned>(command: &str) -> anyhow::Result<T> {
    let mut stream = UnixStream::connect(socket_path()?).context("connecting to Hyprland socket")?;
    stream.write_all(format!("j/{command}").as_bytes())?;

    let mut response = String::new();
    stream.read_to_string(&mut response)?;

    serde_json::from_str(&response).with_context(|| format!("parsing `hyprctl -j {command}`"))
}

fn socket_path() -> anyhow::Result<PathBuf> {
    let runtime_dir = env::var("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set")?;
    let signature =
        env::var("HYPRLAND_INSTANCE_SIGNATURE").context("HYPRLAND_INSTANCE_SIGNATURE is not set")?;

    Ok(PathBuf::from(runtime_dir)
        .join("hypr")
        .join(signature)
        .join(".socket.sock"))
}
