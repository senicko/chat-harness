use tauri::{
    AppHandle, Emitter, EventTarget, Manager, State, WebviewWindow, WebviewWindowBuilder, Wry,
    menu::{
        Menu, MenuBuilder, MenuEvent, MenuItem, MenuItemBuilder, SubmenuBuilder, WINDOW_SUBMENU_ID,
    },
};

const SETTINGS: &str = "open-settings";
const NEW_CHAT: &str = "new-chat";
const NEW_WINDOW: &str = "new-window";

/// The shared New Chat menu item.
pub struct NewChatItem(MenuItem<Wry>);

pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let new_chat = MenuItemBuilder::with_id(NEW_CHAT, "New Chat")
        .accelerator("CmdOrCtrl+N")
        .build(app)?;
    let new_window = MenuItemBuilder::with_id(NEW_WINDOW, "New Window")
        .accelerator("CmdOrCtrl+Shift+N")
        .build(app)?;

    let settings = MenuItemBuilder::with_id(SETTINGS, "Settings…")
        .accelerator("CmdOrCtrl+,")
        .build(app)?;

    let application = SubmenuBuilder::new(app, "Chat")
        .about(None)
        .separator()
        .item(&settings)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;
    let file = SubmenuBuilder::new(app, "File")
        .items(&[&new_chat, &new_window])
        .separator()
        .close_window()
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;
    let view = SubmenuBuilder::new(app, "View").fullscreen().build()?;
    let window = SubmenuBuilder::with_id(app, WINDOW_SUBMENU_ID, "Window")
        .minimize()
        .maximize()
        .separator()
        .bring_all_to_front()
        .build()?;

    app.manage(NewChatItem(new_chat));

    MenuBuilder::new(app)
        .items(&[&application, &file, &edit, &view, &window])
        .build()
}

/// Only the focused window controls the shared New Chat menu item.
#[tauri::command]
pub fn set_new_chat_enabled(
    window: WebviewWindow,
    item: State<'_, NewChatItem>,
    enabled: bool,
) -> Result<(), String> {
    if window.is_focused().map_err(|error| error.to_string())? {
        item.0
            .set_enabled(enabled)
            .map_err(|error| error.to_string())?;
    }

    Ok(())
}

pub fn handle(app: &AppHandle, event: MenuEvent) {
    let result = match event.id().as_ref() {
        NEW_WINDOW => open_window(app),
        NEW_CHAT => emit_focused(app, NEW_CHAT),
        SETTINGS => emit_focused(app, SETTINGS),
        _ => return,
    };

    if let Err(error) = result {
        eprintln!(
            "Failed to handle menu action {}: {error}",
            event.id().as_ref()
        );
    }
}

fn emit_focused(app: &AppHandle, event: &str) -> tauri::Result<()> {
    for window in app.webview_windows().into_values() {
        if window.is_focused()? {
            return app.emit_to(EventTarget::webview_window(window.label()), event, ());
        }
    }

    Ok(())
}

/// Reuses vacant window labels to restore their saved position.
fn open_window(app: &AppHandle) -> tauri::Result<()> {
    let mut config = app.config().app.windows[0].clone();
    let mut index = 1;

    while app.get_webview_window(&config.label).is_some() {
        config.label = format!("chat-{index}");
        index += 1;
    }

    let window = WebviewWindowBuilder::from_config(app, &config)?.build()?;

    crate::corners::apply(&window)?;

    Ok(())
}
