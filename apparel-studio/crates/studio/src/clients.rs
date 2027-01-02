//! Registers the MCP server in the AI applications on this computer.

use crate::{Error, Result};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const NAME: &str = "apparel-studio";

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Client {
    ClaudeCode,
    ClaudeDesktop,
    Chatgpt,
}

pub const CLIENTS: [Client; 3] = [Client::ClaudeCode, Client::ClaudeDesktop, Client::Chatgpt];

impl std::str::FromStr for Client {
    type Err = Error;
    fn from_str(s: &str) -> Result<Client> {
        match s {
            "claude-code" => Ok(Client::ClaudeCode),
            "claude-desktop" => Ok(Client::ClaudeDesktop),
            "chatgpt" => Ok(Client::Chatgpt),
            _ => Err(Error::Input(format!(
                "unknown client `{s}`, use claude-code, claude-desktop or chatgpt"
            ))),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub client: Client,
    pub config: Option<PathBuf>,
    pub installed: bool,
    pub registered: bool,
}

fn config(c: Client) -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    match c {
        Client::ClaudeCode => Some(home.join(".claude.json")),
        Client::ClaudeDesktop if cfg!(windows) => {
            Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Claude/claude_desktop_config.json"))
        }
        Client::ClaudeDesktop if cfg!(target_os = "macos") => {
            Some(home.join("Library/Application Support/Claude/claude_desktop_config.json"))
        }
        Client::ClaudeDesktop => Some(home.join(".config/Claude/claude_desktop_config.json")),
        Client::Chatgpt => None,
    }
}

pub fn status() -> Vec<Status> {
    CLIENTS
        .into_iter()
        .map(|client| {
            let config = config(client);
            let json = config.as_ref().and_then(|p| read(p).ok().flatten());
            let installed = match client {
                Client::ClaudeDesktop => config.as_ref().and_then(|p| p.parent()).is_some_and(Path::is_dir),
                _ => json.is_some(),
            };
            Status {
                client,
                registered: json.is_some_and(|j| j["mcpServers"][NAME].is_object()),
                installed,
                config,
            }
        })
        .collect()
}

/// Registers `exe mcp` and says in one sentence what happened.
pub fn register(c: Client, exe: &Path) -> Result<String> {
    match c {
        Client::ClaudeCode => {
            // Claude Code rewrites its file while it runs, so it has to do this itself.
            let out = Command::new(if cfg!(windows) { "claude.exe" } else { "claude" })
                .args(["mcp", "add", "--scope", "user", NAME, "--"])
                .arg(exe)
                .arg("mcp")
                .output();
            match out {
                Ok(o) if o.status.success() => Ok("Claude Code is connected. It applies to new conversations.".into()),
                Ok(o) => Err(Error::Input(format!(
                    "claude mcp add: {}",
                    String::from_utf8_lossy(&o.stderr).trim()
                ))),
                Err(_) => Err(Error::Input(format!(
                    "the `claude` command was not found. Install Claude Code, then run: claude mcp add --scope user {NAME} -- \"{}\" mcp",
                    exe.display()
                ))),
            }
        }
        Client::ClaudeDesktop => {
            let path = config(c).ok_or_else(|| Error::Input("the settings folder was not found".into()))?;
            if !path.parent().is_some_and(Path::is_dir) {
                return Err(Error::Input("Claude Desktop is not installed for this user".into()));
            }
            write(&path, exe)?;
            Ok(format!("Claude Desktop is connected through {}. Restart it.", path.display()))
        }
        Client::Chatgpt => Err(Error::Input(format!(
            "ChatGPT has no settings file this application could edit. If your version supports local MCP servers, add one by hand: command \"{}\", argument mcp",
            exe.display()
        ))),
    }
}

fn read(path: &Path) -> Result<Option<Value>> {
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
        Ok(t) if t.trim().is_empty() => Ok(Some(json!({}))),
        Ok(t) => serde_json::from_str(t.trim_start_matches('\u{feff}'))
            .map(Some)
            .map_err(|e| Error::Input(format!("{} is not valid JSON ({e}), it was left as it is", path.display()))),
    }
}

/// Adds the server and leaves every other setting alone. The old file stays as `.bak`.
fn write(path: &Path, exe: &Path) -> Result<()> {
    let old = read(path)?;
    let mut json = old.clone().unwrap_or_else(|| json!({}));
    let bad = || Error::Input(format!("{} has an unexpected structure, it was left as it is", path.display()));
    let servers = json
        .as_object_mut()
        .ok_or_else(bad)?
        .entry("mcpServers")
        .or_insert_with(|| json!({}));
    servers
        .as_object_mut()
        .ok_or_else(bad)?
        .insert(NAME.into(), json!({ "command": exe, "args": ["mcp"] }));
    if old.is_some() {
        std::fs::copy(path, path.with_extension("json.bak"))?;
    }
    let temp = path.with_extension("json.tmp");
    std::fs::write(&temp, serde_json::to_string_pretty(&json).map_err(|_| bad())?)?;
    Ok(std::fs::rename(temp, path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_other_settings_and_a_backup() {
        let d = std::env::temp_dir().join(format!("apparel-clients-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("claude_desktop_config.json");
        write(&p, Path::new("/opt/a")).unwrap();
        assert!(!p.with_extension("json.bak").exists());
        let old = r#"{"zoom":1,"mcpServers":{"other":{"command":"x"}},"a":2}"#;
        std::fs::write(&p, old).unwrap();
        write(&p, Path::new("/opt/a")).unwrap();
        let j = read(&p).unwrap().unwrap();
        assert_eq!(
            (&j["zoom"], &j["a"], &j["mcpServers"]["other"]["command"]),
            (&json!(1), &json!(2), &json!("x"))
        );
        assert_eq!(j["mcpServers"][NAME], json!({ "command": "/opt/a", "args": ["mcp"] }));
        assert_eq!(j.as_object().unwrap().keys().collect::<Vec<_>>(), ["zoom", "mcpServers", "a"]);
        assert_eq!(std::fs::read_to_string(p.with_extension("json.bak")).unwrap(), old);
        std::fs::write(&p, "{ broken").unwrap();
        assert!(write(&p, Path::new("/opt/a")).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{ broken");
        std::fs::remove_dir_all(d).unwrap();
    }
}
