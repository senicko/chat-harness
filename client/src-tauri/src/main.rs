#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod menu;
mod sidecar;

use sidecar::Sidecar;
use tauri::Manager;
use tauri_plugin_window_state::StateFlags;

fn main() {
    tauri::Builder::default()
        .manage(Sidecar::default())
        .menu(menu::build)
        .on_menu_event(menu::handle)
        .invoke_handler(tauri::generate_handler![
            menu::set_new_chat_enabled,
            sidecar::chat_request
        ])
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    StateFlags::all()
                        - (StateFlags::SIZE | StateFlags::MAXIMIZED | StateFlags::FULLSCREEN),
                )
                .build(),
        )
        .build(tauri::generate_context!())
        .expect("failed to run the app")
        .run(|app, event| match event {
            tauri::RunEvent::Exit => {
                tauri::async_runtime::block_on(app.state::<Sidecar>().shutdown())
            }
            tauri::RunEvent::WindowEvent {
                label,
                event: tauri::WindowEvent::Destroyed,
                ..
            } => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    handle.state::<Sidecar>().close_window(label).await;
                });
            }
            _ => {}
        });
}
