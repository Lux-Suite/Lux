use std::env;
use tauri::{Emitter, Manager};
mod utils;
mod features;

use tauri::utils::config::AppDirectoriesOverride;
use std::path::PathBuf;
use crate::utils::{filesystem};
use crate::features::{discord, terminal, git, lsp, extensions};

#[cfg(debug_assertions)]
fn dev_dir_override(context: &mut tauri::Context<tauri::Wry>) {
    dotenvy::dotenv().ok();

    let is_dev_mode = std::env::var("DEV_MODE")
        .map(|val| matches!(val.trim().to_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false);

    if is_dev_mode {
        if let Ok(dev_dir) = std::env::var("DEV_DATA_DIR") {
            let trimmed = dev_dir.trim();
            if !trimmed.is_empty() {
                let path = PathBuf::from(trimmed);
                let resolved = std::fs::canonicalize(&path).unwrap_or(path);
                context.config_mut().app.app_directories_override =
                    Some(AppDirectoriesOverride::Root(resolved));
            }
        }
    }
}

fn parse_file_arg(args: Vec<String>) -> Option<String> {
    if args.len() > 1 {
        let path = args[1].clone();
        if !path.starts_with("--") {
            return Some(path);
        }
    }
    None
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut context = tauri::generate_context!();

    #[cfg(debug_assertions)]
    dev_dir_override(&mut context);

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if let Some(file_path) = parse_file_arg(args) {
                // Emit raw path to Vue
                let _ = app.emit("context-menu-path", file_path);

                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                }
            }
        }))
        .manage(terminal::Terminals::default())
        .manage(lsp::Lsp::default())
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                window.state::<terminal::Terminals>().close_all();
                window.state::<lsp::Lsp>().shutdown();
            }
        })
        .setup(|app| {
            let extensions = extensions::load_extensions(
                app.handle(),
                app.state::<lsp::Lsp>().inner(),
            )?;
            app.manage(extensions);

            let args: Vec<String> = env::args().collect();
            if let Some(file_path) = parse_file_arg(args) {
                let app_handle = app.handle().clone();
                // Wait for Vue app to finish mounting before sending the string
                tauri::async_runtime::spawn(async move {
                    std::thread::sleep(std::time::Duration::from_millis(600));
                    let _ = app_handle.emit("context-menu-path", file_path);
                });
            }
            discord::rich_presence::init(app.handle());
            Ok(())
        })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            filesystem::read_directory,
            filesystem::read_file,
            filesystem::write_file,
            filesystem::create_file,
            filesystem::create_directory,
            filesystem::delete_filedir,
            filesystem::move_entry,
            filesystem::search_in_files,
            git::check_git_repo,
            git::init_git_repo,
            git::git_status,
            git::git_branches,
            git::switch_git_branch,
            git::commit,
            git::push_git,
            git::stage_file,
            git::stage_all,
            git::unstage_file,
            git::unstage_all,
            terminal::terminal_open,
            terminal::terminal_write,
            terminal::terminal_resize,
            terminal::terminal_close,
            extensions::extension_languages,
            lsp::lsp_channelsetup,
            lsp::lsp_set_workspace,
            lsp::lsp_document_change,
            lsp::lsp_document_close,
            lsp::lsp_hover,
            lsp::lsp_completion,
            lsp::lsp_resolve_completion
        ])
        .run(context)
        .expect("error while running tauri application");
}
