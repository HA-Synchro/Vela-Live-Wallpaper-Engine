//! Tray icon: Open Vela, Pause or resume, Next wallpaper, Quit.
//! Closing the main window hides it to the tray; Quit stops the host first.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

use crate::core::AppCore;

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Vela", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Pause or resume", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Next wallpaper", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &toggle, &next, &separator, &quit])?;

    let mut builder = TrayIconBuilder::with_id("vela-tray")
        .tooltip("Vela")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main_window(app),
            "toggle" => {
                let core = app.state::<Arc<AppCore>>();
                let paused = core.master_paused.load(Ordering::SeqCst);
                let _ = core.set_paused(!paused);
            }
            "next" => {
                let core = app.state::<Arc<AppCore>>();
                core.advance_all_playlists();
            }
            "quit" => {
                let core = app.state::<Arc<AppCore>>();
                core.shutdown();
                app.exit(0);
            }
            _ => {}
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}
