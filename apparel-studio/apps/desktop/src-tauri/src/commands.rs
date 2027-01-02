//! Commands for the interface. All of them run outside the main thread.

use serde::Serialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use studio::engine::export::Format;
use studio::engine::validate::{Limits, ValidationReport};
use studio::{ExportOptions, GenerateOptions, Studio, Summary, clients, i2d, library, license, skills, usage};
use tauri::{AppHandle, Emitter, State};

pub type App<'a> = State<'a, Arc<Studio>>;

pub fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Clone, Serialize)]
struct Download {
    model: String,
    file: String,
    done: u64,
    total: u64,
}

/// Sends `generate-progress` with the name of each stage.
#[tauri::command(async)]
pub fn generate_3d(
    app: AppHandle,
    s: App,
    image_path: Option<PathBuf>,
    preset: String,
    options: Option<GenerateOptions>,
) -> Result<Summary, String> {
    s.generate(image_path.as_deref(), &preset, &options.unwrap_or_default(), &mut |stage| {
        drop(app.emit("generate-progress", stage))
    })
    .map_err(text)
}

#[tauri::command(async)]
pub fn refine_3d(s: App, mesh_id: String, instruction: String) -> Result<Summary, String> {
    s.refine(&mesh_id, &instruction).map_err(text)
}

#[tauri::command(async)]
pub fn validate_mesh(s: App, mesh_id: String, limits: Option<Limits>) -> Result<ValidationReport, String> {
    s.validate(&mesh_id, limits).map_err(text)
}

#[tauri::command(async)]
pub fn export_mesh(s: App, mesh_id: String, format: Format, options: Option<ExportOptions>) -> Result<PathBuf, String> {
    s.export(&mesh_id, format, &options.unwrap_or_default()).map_err(text)
}

#[tauri::command(async)]
pub fn list_library(s: App) -> Vec<library::Entry> {
    s.library.list()
}

#[tauri::command(async)]
pub fn get_gpu_info(s: App) -> i2d::gpu::Info {
    i2d::gpu::info(&s.models.manifest)
}

#[tauri::command(async)]
pub fn get_models_status(s: App) -> Vec<i2d::models::Status> {
    s.models.status()
}

/// Sends `download-progress`. Calling it again continues an interrupted download.
#[tauri::command(async)]
pub fn download_model(app: AppHandle, s: App, id: String) -> Result<(), String> {
    let model = s.models.manifest.find(&id).map_err(text)?;
    s.models
        .download(model, &mut |file, done, total| {
            drop(app.emit(
                "download-progress",
                Download {
                    model: id.clone(),
                    file: file.into(),
                    done,
                    total,
                },
            ))
        })
        .map_err(text)
}

#[tauri::command(async)]
pub fn delete_model(s: App, id: String) -> Result<(), String> {
    s.models.remove(s.models.manifest.find(&id).map_err(text)?).map_err(text)
}

#[derive(Serialize)]
pub struct Packs {
    packs: Vec<skills::Manifest>,
    errors: Vec<String>,
}

#[tauri::command(async)]
pub fn list_skills(s: App) -> Packs {
    let all = s.skills();
    Packs {
        packs: all.packs.into_values().map(|p| p.manifest).collect(),
        errors: all.errors,
    }
}

/// Packs are read again on every use, so this only returns the current state.
#[tauri::command(async)]
pub fn reload_skills(s: App) -> Packs {
    list_skills(s)
}

#[tauri::command(async)]
pub fn get_token_stats(s: App) -> usage::Stats {
    usage::Log(s.home.join("logs/usage.jsonl")).stats()
}

#[tauri::command(async)]
pub fn get_license(s: App) -> license::Status {
    s.license()
}

#[tauri::command(async)]
pub fn get_mcp_config() -> Result<Value, String> {
    let exe = std::env::current_exe().map_err(text)?;
    let server = json!({ "command": exe, "args": ["mcp"] });
    Ok(json!({ "clients": clients::status(), "config": { "mcpServers": { clients::NAME: server } } }))
}

#[tauri::command(async)]
pub fn register_mcp(client: String) -> Result<String, String> {
    clients::register(client.parse().map_err(text)?, &std::env::current_exe().map_err(text)?).map_err(text)
}
