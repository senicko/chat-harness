#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod corners;
mod documents;
mod fullscreen;
mod menu;
mod sidecar;

use sidecar::Sidecar;
use tauri::Manager;
use tauri_plugin_window_state::StateFlags;

fn main() {
    let app = tauri::Builder::default()
        .manage(Sidecar::default())
        .menu(menu::build)
        .on_menu_event(menu::handle)
        .invoke_handler(tauri::generate_handler![
            documents::read_document,
            documents::reveal_document,
            menu::set_new_chat_enabled,
            sidecar::chat_request
        ])
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    StateFlags::all()
                        - (StateFlags::SIZE | StateFlags::MAXIMIZED | StateFlags::FULLSCREEN),
                )
                .build(),
        )
        .setup(|app| {
            for window in app.webview_windows().into_values() {
                corners::apply(&window)?;
                fullscreen::apply(&window)?;
            }

            Ok(())
        })
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(error) => {
            eprintln!("Failed to start the app: {error}");
            std::process::exit(1);
        }
    };

    app.run(|app, event| match event {
        tauri::RunEvent::Exit => tauri::async_runtime::block_on(app.state::<Sidecar>().shutdown()),
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::Destroyed,
            ..
        } => app.state::<Sidecar>().close_window(app, &label),
        _ => {}
    });
}
