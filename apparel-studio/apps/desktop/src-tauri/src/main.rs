//! Backend of the desktop application. The interface talks to it only through
//! the commands below (docs/ARCHITECTURE.md).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod updater;
mod wizard;

use std::sync::Arc;
use studio::Studio;

fn main() {
    let studio = match Studio::open(studio::default_home()) {
        Ok(s) => Arc::new(s),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    // The same file serves as the MCP server, so one installation is enough.
    if std::env::args().nth(1).as_deref() == Some("mcp") {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("the runtime starts");
        let result = rt.block_on(apparel_mcp::Server::new(studio).serve_stdio());
        rt.shutdown_background();
        std::process::exit(result.is_err() as i32);
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(studio)
        .invoke_handler(tauri::generate_handler![
            commands::save_picture,
            commands::generate_3d,
            commands::refine_3d,
            commands::validate_mesh,
            commands::export_mesh,
            commands::preview_mesh,
            commands::list_library,
            commands::get_gpu_info,
            commands::get_models_status,
            commands::download_model,
            commands::delete_model,
            commands::list_skills,
            commands::reload_skills,
            commands::get_token_stats,
            commands::get_license,
            commands::get_mcp_config,
            commands::register_mcp,
            wizard::wizard_state,
            wizard::finish_wizard,
            updater::set_update_channel,
            updater::check_update,
            updater::install_update,
        ])
        .run(tauri::generate_context!())
        .expect("the window opens");
}
