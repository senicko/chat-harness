#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod menu;

fn main() {
    tauri::Builder::default()
        .menu(menu::build)
        .on_menu_event(menu::handle)
        .invoke_handler(tauri::generate_handler![menu::set_new_chat_enabled])
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .run(tauri::generate_context!())
        .expect("failed to run the app");
}
