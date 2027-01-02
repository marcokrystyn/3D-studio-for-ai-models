//! First start: hardware, model, connection to an AI application.

use crate::commands::{App, text};
use serde::{Deserialize, Serialize};
use std::path::Path;
use studio::{clients, i2d};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub wizard_done: bool,
    /// `stable` or `beta`.
    pub channel: Option<String>,
}

pub fn load(home: &Path) -> Settings {
    std::fs::read(home.join("settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save(home: &Path, s: &Settings) -> Result<(), String> {
    std::fs::write(home.join("settings.json"), serde_json::to_vec_pretty(s).map_err(text)?).map_err(text)
}

#[derive(Serialize)]
pub struct Wizard {
    done: bool,
    hardware: i2d::gpu::Info,
    /// The picked model, `None` when only parametric models can run here.
    model: Option<i2d::models::Status>,
    clients: Vec<clients::Status>,
}

#[tauri::command(async)]
pub fn wizard_state(s: App) -> Wizard {
    let hardware = i2d::gpu::info(&s.models.manifest);
    let model = s
        .models
        .status()
        .into_iter()
        .find(|m| Some(&m.id) == hardware.selected_model.as_ref());
    Wizard {
        done: load(&s.home).wizard_done,
        hardware,
        model,
        clients: clients::status(),
    }
}

#[tauri::command(async)]
pub fn finish_wizard(s: App) -> Result<(), String> {
    save(
        &s.home,
        &Settings {
            wizard_done: true,
            ..load(&s.home)
        },
    )
}
