use crate::db::Database;
use crate::discord_rpc::DiscordRpc;
use crate::downloads::DownloadManager;
use crate::runners::{launch_game_target, RunningTracker};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

pub const TRAY_ID: &str = "nopox-main-tray";

pub fn setup_tray(
    app: &AppHandle,
    db: Arc<Database>,
    tracker: Arc<RunningTracker>,
    discord: Arc<DiscordRpc>,
    downloads: Arc<DownloadManager>,
) -> Result<(), String> {
    let menu = build_tray_menu(app, &db)?;
    let db_click = db.clone();
    let tracker_click = tracker.clone();
    let discord_click = discord.clone();
    let downloads_click = downloads.clone();

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("nopoxLauncher")
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            if id == "tray-open" {
                show_main_window(app);
            } else if id == "tray-quit" {
                app.exit(0);
            } else if let Some(game_id) = id.strip_prefix("tray-game:") {
                if let Ok(Some(game)) = db_click.get_game(game_id) {
                    let target = game
                        .default_target_id
                        .as_deref()
                        .and_then(|tid| game.targets.iter().find(|t| t.id == tid))
                        .or_else(|| game.targets.first());
                    if let Some(t) = target {
                        let _ = launch_game_target(
                            app.clone(),
                            db_click.clone(),
                            tracker_click.clone(),
                            discord_click.clone(),
                            downloads_click.clone(),
                            &game,
                            t,
                            false,
                        );
                    }
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }

    builder.build(app).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn refresh_tray_menu(app: &AppHandle, db: &Database) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Ok(menu) = build_tray_menu(app, db) {
            let _ = tray.set_menu(Some(menu));
        }
    }
}

fn build_tray_menu(app: &AppHandle, db: &Database) -> Result<Menu<tauri::Wry>, String> {
    let open_item =
        MenuItem::with_id(app, "tray-open", "Открыть nopoxLauncher", true, None::<&str>)
            .map_err(|e| e.to_string())?;
    let sep1 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
    let quit_item =
        MenuItem::with_id(app, "tray-quit", "Выход", true, None::<&str>).map_err(|e| e.to_string())?;

    let menu = Menu::new(app).map_err(|e| e.to_string())?;
    menu.append(&open_item).map_err(|e| e.to_string())?;
    menu.append(&sep1).map_err(|e| e.to_string())?;

    let recent = db.recent_games_for_tray(5).unwrap_or_default();
    if !recent.is_empty() {
        for (gid, title) in recent {
            let item = MenuItem::with_id(
                app,
                format!("tray-game:{gid}"),
                format!("▶ {title}"),
                true,
                None::<&str>,
            )
            .map_err(|e| e.to_string())?;
            menu.append(&item).map_err(|e| e.to_string())?;
        }
        let sep2 = PredefinedMenuItem::separator(app).map_err(|e| e.to_string())?;
        menu.append(&sep2).map_err(|e| e.to_string())?;
    }

    menu.append(&quit_item).map_err(|e| e.to_string())?;
    Ok(menu)
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }

    // On Wayland / niri, explicitly ask niri to focus our window (even if it lives on another workspace)
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(40));
        let Ok(out) = std::process::Command::new("niri")
            .args(["msg", "-j", "windows"])
            .output()
        else {
            return;
        };
        if !out.status.success() {
            return;
        }
        let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
            return;
        };
        let Some(arr) = val.as_array() else {
            return;
        };
        for w in arr {
            let app_id = w
                .get("app_id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let title = w
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if app_id.contains("nopox") || title == "nopoxlauncher" {
                if let Some(id) = w.get("id").and_then(|v| v.as_u64()) {
                    let _ = std::process::Command::new("niri")
                        .args(["msg", "action", "focus-window", "--id", &id.to_string()])
                        .status();
                    break;
                }
            }
        }
    });
}
