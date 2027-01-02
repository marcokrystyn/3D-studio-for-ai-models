//! Signed updates. The interface asks for them when it suits it, nothing here
//! runs or blocks at start, and a failed check is never an obstacle to work.

use crate::commands::{App, text};
use crate::wizard::{Settings, load, save};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Public key of the release signature, set while building the release.
const KEY: Option<&str> = option_env!("APPAREL_STUDIO_UPDATER_KEY");
const RELEASES: &str = "https://github.com/marcokrystyn/3D-studio-for-ai-models/releases";

#[derive(Serialize)]
pub struct Available {
    version: String,
    notes: Option<String>,
}

#[tauri::command(async)]
pub fn set_update_channel(s: App, channel: String) -> Result<(), String> {
    if !["stable", "beta"].contains(&channel.as_str()) {
        return Err("the channel is stable or beta".into());
    }
    save(
        &s.home,
        &Settings {
            channel: Some(channel),
            ..load(&s.home)
        },
    )
}

async fn find(app: &AppHandle, channel: Option<String>) -> Result<Option<Update>, String> {
    let key = KEY.filter(|k| !k.is_empty()).ok_or("this build has no update key")?;
    let url = match channel.as_deref() {
        Some("beta") => format!("{RELEASES}/download/beta/latest.json"),
        _ => format!("{RELEASES}/latest/download/latest.json"),
    };
    let updater = app
        .updater_builder()
        .pubkey(key)
        .endpoints(vec![url.parse().map_err(text)?])
        .map_err(text)?
        .build()
        .map_err(text)?;
    updater.check().await.map_err(text)
}

#[tauri::command]
pub async fn check_update(app: AppHandle, s: App<'_>) -> Result<Option<Available>, String> {
    let update = find(&app, load(&s.home).channel).await?;
    Ok(update.map(|u| Available {
        version: u.version.clone(),
        notes: u.body.clone(),
    }))
}

/// Downloads, verifies the signature and installs. Sends `update-progress`.
#[tauri::command]
pub async fn install_update(app: AppHandle, s: App<'_>) -> Result<(), String> {
    let update = find(&app, load(&s.home).channel).await?.ok_or("there is no newer version")?;
    let mut done = 0;
    update
        .download_and_install(
            |n, total| {
                done += n;
                let _ = app.emit("update-progress", (done, total));
            },
            || {},
        )
        .await
        .map_err(text)?;
    app.restart()
}
