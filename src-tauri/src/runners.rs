use crate::achievements;
use crate::backups;
use crate::db::Database;
use crate::discord_rpc::DiscordRpc;
use crate::downloads::DownloadManager;
use crate::models::{
    CrashDiagnosisItem, Game, GameLaunchTarget, GameLogLine, GameStateEvent,
};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

const MAX_LOG_LINES_PER_GAME: usize = 3000;

#[derive(Debug, Clone)]
pub struct LastRunMeta {
    pub game_title: String,
    pub runner_type: String,
    pub proton_version: Option<String>,
    pub exe_path: Option<String>,
    pub wine_prefix: Option<String>,
    pub env_vars: HashMap<String, String>,
    pub dll_overrides: HashMap<String, String>,
    pub use_gamemode: bool,
    pub debug_mode: bool,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub exit_code: Option<i32>,
}

#[derive(Default)]
pub struct RunningTracker {
    pub active_pids: Mutex<HashMap<String, u32>>,
    pub logs: Mutex<HashMap<String, Vec<GameLogLine>>>,
    pub last_runs: Mutex<HashMap<String, LastRunMeta>>,
    pub cancelled_until: Mutex<HashMap<String, std::time::Instant>>,
}

impl RunningTracker {
    pub fn mark_cancelled(&self, game_id: &str, secs: u64) {
        if let Ok(mut map) = self.cancelled_until.lock() {
            map.insert(
                game_id.to_string(),
                std::time::Instant::now() + std::time::Duration::from_secs(secs),
            );
        }
    }

    pub fn clear_cancelled(&self, game_id: &str) {
        if let Ok(mut map) = self.cancelled_until.lock() {
            map.remove(game_id);
        }
    }

    pub fn is_cancelled(&self, game_id: &str) -> bool {
        if let Ok(mut map) = self.cancelled_until.lock() {
            if let Some(&deadline) = map.get(game_id) {
                if std::time::Instant::now() < deadline {
                    return true;
                }
                map.remove(game_id);
            }
        }
        false
    }

    pub fn clear_logs(&self, game_id: &str) {
        if let Ok(mut map) = self.logs.lock() {
            map.insert(game_id.to_string(), Vec::new());
        }
    }

    pub fn push_log(&self, app: &AppHandle, entry: GameLogLine) {
        if let Ok(mut map) = self.logs.lock() {
            let buf = map.entry(entry.game_id.clone()).or_default();
            buf.push(entry.clone());
            if buf.len() > MAX_LOG_LINES_PER_GAME {
                let overflow = buf.len() - MAX_LOG_LINES_PER_GAME;
                buf.drain(0..overflow);
            }
        }
        let _ = app.emit("game:log", entry);
    }

    pub fn get_logs(&self, game_id: &str) -> Vec<GameLogLine> {
        self.logs
            .lock()
            .ok()
            .and_then(|m| m.get(game_id).cloned())
            .unwrap_or_default()
    }
}

pub fn classify_log_level(line: &str, stream: &str) -> String {
    let lower = line.to_ascii_lowercase();
    if lower.contains("err:")
        || lower.contains("vk_error")
        || lower.contains("error:")
        || lower.contains("fatal")
        || lower.contains("segfault")
        || lower.contains("unhandled exception")
        || lower.contains("import_dll")
        || lower.contains("crash")
        || lower.contains("failed to initialize")
        || lower.contains("panic")
    {
        return "error".to_string();
    }
    if lower.contains("fixme:") || lower.contains("warn:") || lower.contains("warning:") {
        return "warn".to_string();
    }
    if stream == "stderr" && lower.contains("error") {
        return "error".to_string();
    }
    "info".to_string()
}

pub fn open_log_window(app: &AppHandle, game_id: &str, game_title: &str) -> Result<(), String> {
    let safe_id: String = game_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let label = format!("logs-{safe_id}");

    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.show();
        let _ = existing.unminimize();
        let _ = existing.set_focus();
        return Ok(());
    }

    let encoded_title = url_encode(game_title);
    let url = format!("index.html?window=logs&gameId={game_id}&title={encoded_title}");
    WebviewWindowBuilder::new(app, &label, WebviewUrl::App(url.into()))
        .title(format!("Logs — {game_title}"))
        .inner_size(980.0, 620.0)
        .min_inner_size(640.0, 420.0)
        .decorations(false)
        .transparent(true)
        .resizable(true)
        .build()
        .map_err(|e| format!("Не удалось открыть окно логов: {e}"))?;
    Ok(())
}

struct NiriWindowInfo {
    id: u64,
    app_id: String,
    title: String,
    is_floating: bool,
}

fn query_niri_windows() -> Option<Vec<NiriWindowInfo>> {
    let out = Command::new("niri")
        .args(["msg", "-j", "windows"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let arr = val.as_array()?;
    let mut res = Vec::with_capacity(arr.len());
    for w in arr {
        let id = w.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
        let app_id = w
            .get("app_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let title = w
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let is_floating = w
            .get("is_floating")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if id > 0 {
            res.push(NiriWindowInfo {
                id,
                app_id,
                title,
                is_floating,
            });
        }
    }
    Some(res)
}

fn query_niri_focused_output_size() -> Option<(u32, u32)> {
    let out = Command::new("niri")
        .args(["msg", "-j", "focused-output"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let logical = val.get("logical")?;
    let w = logical.get("width").and_then(|v| v.as_u64())? as u32;
    let h = logical.get("height").and_then(|v| v.as_u64())? as u32;
    if w > 0 && h > 0 {
        Some((w, h))
    } else {
        None
    }
}

fn float_and_size_niri_splash(splash_id: u64, is_floating: bool, w: u32, h: u32) {
    let id_str = splash_id.to_string();
    if !is_floating {
        let _ = Command::new("niri")
            .args(["msg", "action", "move-window-to-floating", "--id", &id_str])
            .output();
    }
    let _ = Command::new("niri")
        .args([
            "msg",
            "action",
            "set-window-width",
            "--id",
            &id_str,
            &w.to_string(),
        ])
        .output();
    let _ = Command::new("niri")
        .args([
            "msg",
            "action",
            "set-window-height",
            "--id",
            &id_str,
            &h.to_string(),
        ])
        .output();
    if let Some((out_w, out_h)) = query_niri_focused_output_size() {
        let cx = out_w.saturating_sub(w) / 2;
        let cy = out_h.saturating_sub(h) / 2;
        let _ = Command::new("niri")
            .args([
                "msg",
                "action",
                "move-floating-window",
                "--id",
                &id_str,
                "-x",
                &cx.to_string(),
                "-y",
                &cy.to_string(),
            ])
            .output();
    }
}

static LAUNCH_SPLASH_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
const LAUNCH_SPLASH_W: u32 = 420;
const LAUNCH_SPLASH_H: u32 = 216;

fn is_ignored_splash_trigger(app_id: &str, title: &str) -> bool {
    let a = app_id.to_ascii_lowercase();
    let t = title.to_ascii_lowercase();
    if a.contains("nopox") || t.starts_with("launching —") || t.starts_with("logs —") {
        return true;
    }
    // Ignore Steam's own client / updater / shader-processing dialogs (real games have `steam_app_<id>` or their own app_id)
    if a == "steam" || a == "steamwebhelper" {
        return true;
    }
    if a == "org.prismlauncher.prismlauncher" && t.contains("prism launcher") {
        return true;
    }
    false
}

pub fn close_launch_splash_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("launch-splash") {
        let _ = win.destroy();
    }
}

/// Opens a compact standalone floating frameless launch splash window (420x216, explicitly floated
/// & centered on niri) and automatically closes it the instant the actual game window appears.
pub fn open_launch_splash_window(
    app: &AppHandle,
    game_id: &str,
    game_title: &str,
    target_id: Option<&str>,
    subtitle: Option<&str>,
) -> Result<(), String> {
    let gen = LAUNCH_SPLASH_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    let mut baseline: std::collections::HashSet<u64> = query_niri_windows()
        .map(|list| list.into_iter().map(|w| w.id).collect())
        .unwrap_or_default();
    let has_niri = !baseline.is_empty()
        || Command::new("which")
            .arg("niri")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);

    // Replace any previous launch splash synchronously
    close_launch_splash_window(app);

    let mut url = format!(
        "index.html?window=launch&gameId={}&title={}",
        url_encode(game_id),
        url_encode(game_title)
    );
    if let Some(tid) = target_id.filter(|s| !s.trim().is_empty()) {
        url.push_str(&format!("&targetId={}", url_encode(tid)));
    }
    if let Some(sub) = subtitle.filter(|s| !s.trim().is_empty()) {
        url.push_str(&format!("&subtitle={}", url_encode(sub)));
    }

    let splash_title = format!("Launching — {game_title}");
    let splash_win = WebviewWindowBuilder::new(app, "launch-splash", WebviewUrl::App(url.into()))
        .title(splash_title)
        .inner_size(LAUNCH_SPLASH_W as f64, LAUNCH_SPLASH_H as f64)
        .min_inner_size(360.0, 188.0)
        .max_inner_size(460.0, 250.0)
        .decorations(false)
        .transparent(true)
        .resizable(true)
        .always_on_top(true)
        .center()
        .build()
        .map_err(|e| format!("Не удалось открыть окно запуска: {e}"))?;
    let _ = splash_win.set_size(tauri::LogicalSize::new(
        LAUNCH_SPLASH_W as f64,
        LAUNCH_SPLASH_H as f64,
    ));

    let app_w = app.clone();
    std::thread::spawn(move || {
        if !has_niri {
            std::thread::sleep(std::time::Duration::from_millis(3200));
            if LAUNCH_SPLASH_GEN.load(std::sync::atomic::Ordering::SeqCst) == gen {
                close_launch_splash_window(&app_w);
            }
            return;
        }

        // Immediately catch the newly mapped splash window in niri and force compact floating 420x216 centered
        let float_deadline = std::time::Instant::now() + std::time::Duration::from_millis(1400);
        let mut splash_niri_id: Option<u64> = None;
        while std::time::Instant::now() < float_deadline {
            if LAUNCH_SPLASH_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen {
                return;
            }
            if let Some(windows) = query_niri_windows() {
                if let Some(sw) = windows.iter().find(|w| {
                    !baseline.contains(&w.id)
                        && w.title.to_ascii_lowercase().starts_with("launching —")
                }) {
                    splash_niri_id = Some(sw.id);
                    baseline.insert(sw.id);
                    float_and_size_niri_splash(
                        sw.id,
                        sw.is_floating,
                        LAUNCH_SPLASH_W,
                        LAUNCH_SPLASH_H,
                    );
                    if let Some(win) = app_w.get_webview_window("launch-splash") {
                        let _ = win.set_size(tauri::LogicalSize::new(
                            LAUNCH_SPLASH_W as f64,
                            LAUNCH_SPLASH_H as f64,
                        ));
                    }
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        // Re-assert exact floating dimensions once after GTK's initial WebKit paint
        if let Some(sid) = splash_niri_id {
            std::thread::sleep(std::time::Duration::from_millis(80));
            if LAUNCH_SPLASH_GEN.load(std::sync::atomic::Ordering::SeqCst) == gen {
                float_and_size_niri_splash(sid, true, LAUNCH_SPLASH_W, LAUNCH_SPLASH_H);
            }
        }

        // Wait up to 90 seconds polling niri every 250ms for the real game window to appear
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(90) {
            if LAUNCH_SPLASH_GEN.load(std::sync::atomic::Ordering::SeqCst) != gen {
                break;
            }
            if app_w.get_webview_window("launch-splash").is_none() {
                break;
            }
            if let Some(windows) = query_niri_windows() {
                let game_window_appeared = windows.iter().any(|w| {
                    !baseline.contains(&w.id) && !is_ignored_splash_trigger(&w.app_id, &w.title)
                });
                if game_window_appeared {
                    // Brief grace so the first frame of the game window is mapped smoothly
                    std::thread::sleep(std::time::Duration::from_millis(120));
                    if LAUNCH_SPLASH_GEN.load(std::sync::atomic::Ordering::SeqCst) == gen {
                        close_launch_splash_window(&app_w);
                    }
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    });

    Ok(())
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

pub fn shader_cache_dirs(game_id: &str) -> (PathBuf, PathBuf) {
    let base = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nopox-launcher")
        .join("shaders")
        .join(game_id);
    (base.join("dxvk"), base.join("vkd3d"))
}

pub fn launch_game_target(
    app: AppHandle,
    db: Arc<Database>,
    tracker: Arc<RunningTracker>,
    discord: Arc<DiscordRpc>,
    downloads: Arc<DownloadManager>,
    game: &Game,
    target: &GameLaunchTarget,
    debug_mode: bool,
) -> Result<u32, String> {
    let settings = db.get_settings().unwrap_or_default();
    let game_id = game.id.clone();
    let game_title = game.title.clone();
    let target_id = target.id.clone();
    tracker.clear_cancelled(&game_id);
    db.mark_game_launched(&game_id)?;

    if settings.auto_pause_downloads_in_game {
        downloads.pause_all_for_game_blocking();
    }

    if settings.discord_rpc_enabled {
        let d_clone = discord.clone();
        let t_clone = game_title.clone();
        let detail = format!("nopoxLauncher ({})", target.runner_type);
        std::thread::spawn(move || d_clone.set_playing(&t_clone, &detail));
    }

    tracker.clear_logs(&game_id);
    let started_now = chrono::Utc::now().timestamp();
    if let Ok(mut map) = tracker.last_runs.lock() {
        map.insert(
            game_id.clone(),
            LastRunMeta {
                game_title: game_title.clone(),
                runner_type: target.runner_type.clone(),
                proton_version: target.proton_version.clone(),
                exe_path: target.exe_path.clone(),
                wine_prefix: target.wine_prefix.clone(),
                env_vars: target.env_vars.clone(),
                dll_overrides: target.dll_overrides.clone(),
                use_gamemode: target.use_gamemode,
                debug_mode,
                started_at: started_now,
                ended_at: None,
                exit_code: None,
            },
        );
    }

    if debug_mode {
        let _ = open_log_window(&app, &game_id, &game_title);
    }

    let sub = if debug_mode {
        Some("Debug (PROTON_LOG=1)")
    } else {
        None
    };
    let _ = open_launch_splash_window(&app, &game_id, &game_title, Some(&target_id), sub);

    tracker.push_log(
        &app,
        GameLogLine {
            game_id: game_id.clone(),
            stream: "system".to_string(),
            level: "info".to_string(),
            line: format!(
                "=== Launching '{}' via {} (debug={}, gamemode={}) ===",
                game_title, target.runner_type, debug_mode, target.use_gamemode
            ),
            ts: started_now,
        },
    );

    match target.runner_type.as_str() {
        "steam" => {
            let app_id = game
                .steam_app_id
                .as_deref()
                .ok_or_else(|| "Steam AppID отсутствует".to_string())?;
            let child = Command::new("steam")
                .args(["-applaunch", app_id])
                .spawn()
                .map_err(|e| format!("Не удалось запустить Steam: {e}"))?;
            let pid = child.id();
            if let Ok(mut map) = tracker.active_pids.lock() {
                map.insert(game_id.clone(), pid);
            }

            let _ = app.emit(
                "game:state",
                GameStateEvent {
                    game_id: game_id.clone(),
                    target_id: Some(target_id.clone()),
                    state: "running".to_string(),
                    pid: Some(pid),
                    exit_code: None,
                },
            );

            let install_dir = target.install_dir.clone();
            let app_id_owned = app_id.to_string();
            let app_c = app.clone();
            let db_c = db.clone();
            let tracker_c = tracker.clone();
            let discord_c = discord.clone();
            let downloads_c = downloads.clone();
            let game_c = game.clone();
            let settings_c = settings.clone();
            std::thread::spawn(move || {
                let started = chrono::Utc::now().timestamp();
                track_steam_process_loop(
                    install_dir.as_deref(),
                    Some(&app_id_owned),
                    &tracker_c,
                    &game_id,
                );
                let ended = chrono::Utc::now().timestamp();
                if ended - started >= 3 {
                    let _ = db_c.record_play_session(
                        &game_id,
                        Some(&target_id),
                        started,
                        ended,
                        Some(0),
                    );
                    if settings_c.auto_backup_saves {
                        let _ = backups::backup_game_saves(&game_c, settings_c.save_backup_keep_count);
                        if settings_c.git_sync_auto_push_saves {
                            crate::git_sync::maybe_auto_push_saves_async(db_c.clone());
                        }
                    }
                }
                if let Ok(mut map) = tracker_c.last_runs.lock() {
                    if let Some(m) = map.get_mut(&game_id) {
                        m.ended_at = Some(ended);
                        m.exit_code = Some(0);
                    }
                }
                let no_more_running = if let Ok(mut map) = tracker_c.active_pids.lock() {
                    map.remove(&game_id);
                    map.is_empty()
                } else {
                    true
                };
                if no_more_running {
                    discord_c.clear();
                    downloads_c.resume_all_after_game_blocking();
                }
                close_launch_splash_window(&app_c);
                let _ = app_c.emit(
                    "game:state",
                    GameStateEvent {
                        game_id,
                        target_id: Some(target_id),
                        state: "stopped".to_string(),
                        pid: None,
                        exit_code: Some(0),
                    },
                );
            });
            Ok(pid)
        }
        "umu" | "native" => {
            let exe = target
                .exe_path
                .as_deref()
                .ok_or_else(|| "Не указан путь к исполняемому файлу".to_string())?;

            let mut argv: Vec<String> = Vec::new();
            if target.gamescope.enabled && has_binary("gamescope") {
                argv.push("gamescope".to_string());
                if let Some(w) = target.gamescope.width.filter(|&v| v >= 320) {
                    argv.push("-w".to_string());
                    argv.push(w.to_string());
                }
                if let Some(h) = target.gamescope.height.filter(|&v| v >= 240) {
                    argv.push("-h".to_string());
                    argv.push(h.to_string());
                }
                if let Some(ow) = target.gamescope.out_width.filter(|&v| v >= 320) {
                    argv.push("-W".to_string());
                    argv.push(ow.to_string());
                }
                if let Some(oh) = target.gamescope.out_height.filter(|&v| v >= 240) {
                    argv.push("-H".to_string());
                    argv.push(oh.to_string());
                }
                if let Some(fps) = target.gamescope.fps_limit.filter(|&v| v >= 20) {
                    argv.push("-r".to_string());
                    argv.push(fps.to_string());
                }
                if target.gamescope.fsr {
                    argv.push("-F".to_string());
                    argv.push("fsr".to_string());
                }
                if target.gamescope.hdr {
                    argv.push("--hdr-enabled".to_string());
                }
                if target.gamescope.adaptive_sync {
                    argv.push("--adaptive-sync".to_string());
                }
                if target.gamescope.fullscreen {
                    argv.push("-f".to_string());
                }
                argv.push("--".to_string());
            }

            if target.use_gamemode && has_binary("gamemoderun") {
                argv.push("gamemoderun".to_string());
            }
            if target.runner_type == "umu" {
                argv.push("umu-run".to_string());
            }
            argv.push(exe.to_string());

            let mut cmd = Command::new(&argv[0]);
            if argv.len() > 1 {
                cmd.args(&argv[1..]);
            }

            if let Some(dir) = target
                .install_dir
                .as_deref()
                .or_else(|| Path::new(exe).parent().and_then(|p| p.to_str()))
            {
                cmd.current_dir(dir);
            }

            if target.runner_type == "umu" {
                if let Some(ref prefix) = target.wine_prefix {
                    let _ = std::fs::create_dir_all(prefix);
                    cmd.env("WINEPREFIX", prefix);
                }
                if let Some(ref proton) = target.proton_version {
                    if !proton.trim().is_empty() {
                        cmd.env("PROTONPATH", proton);
                    }
                }
                if target.use_wayland {
                    cmd.env("PROTON_ENABLE_WAYLAND", "1");
                }
                if let Some(ref app_id) = game.steam_app_id {
                    cmd.env("GAMEID", format!("umu-{app_id}"));
                }
                if !target.dll_overrides.is_empty() {
                    let overrides: Vec<String> = target
                        .dll_overrides
                        .iter()
                        .map(|(k, v)| format!("{k}={v}"))
                        .collect();
                    let ov_str = overrides.join(";");
                    tracker.push_log(
                        &app,
                        GameLogLine {
                            game_id: game_id.clone(),
                            stream: "system".to_string(),
                            level: "info".to_string(),
                            line: format!("WINEDLLOVERRIDES={ov_str}"),
                            ts: started_now,
                        },
                    );
                    cmd.env("WINEDLLOVERRIDES", ov_str);
                }

                // Per-game managed shader cache
                let (dxvk_dir, vkd3d_dir) = shader_cache_dirs(&game_id);
                let _ = std::fs::create_dir_all(&dxvk_dir);
                let _ = std::fs::create_dir_all(&vkd3d_dir);
                cmd.env("DXVK_STATE_CACHE_PATH", &dxvk_dir);
                cmd.env("VKD3D_SHADER_CACHE_PATH", &vkd3d_dir);

                if debug_mode {
                    let log_dir = dirs::cache_dir()
                        .unwrap_or_else(|| PathBuf::from("."))
                        .join("nopox-launcher")
                        .join("logs");
                    let _ = std::fs::create_dir_all(&log_dir);
                    cmd.env("PROTON_LOG", "1");
                    cmd.env("PROTON_LOG_DIR", &log_dir);
                    cmd.env("DXVK_LOG_LEVEL", "info");
                }
            }

            for (k, v) in &target.env_vars {
                cmd.env(k, v);
            }

            cmd.stdout(Stdio::piped()).stderr(Stdio::piped());

            let mut child = cmd
                .spawn()
                .map_err(|e| format!("Ошибка запуска ({}): {e}", target.runner_type))?;
            let pid = child.id();
            if let Ok(mut map) = tracker.active_pids.lock() {
                map.insert(game_id.clone(), pid);
            }

            // Stream stdout
            if let Some(stdout) = child.stdout.take() {
                let app_s = app.clone();
                let tracker_s = tracker.clone();
                let gid_s = game_id.clone();
                std::thread::spawn(move || {
                    let reader = BufReader::new(stdout);
                    for line in reader.lines().map_while(Result::ok) {
                        let level = classify_log_level(&line, "stdout");
                        tracker_s.push_log(
                            &app_s,
                            GameLogLine {
                                game_id: gid_s.clone(),
                                stream: "stdout".to_string(),
                                level,
                                line,
                                ts: chrono::Utc::now().timestamp(),
                            },
                        );
                    }
                });
            }

            // Stream stderr
            if let Some(stderr) = child.stderr.take() {
                let app_s = app.clone();
                let tracker_s = tracker.clone();
                let gid_s = game_id.clone();
                std::thread::spawn(move || {
                    let reader = BufReader::new(stderr);
                    for line in reader.lines().map_while(Result::ok) {
                        let level = classify_log_level(&line, "stderr");
                        tracker_s.push_log(
                            &app_s,
                            GameLogLine {
                                game_id: gid_s.clone(),
                                stream: "stderr".to_string(),
                                level,
                                line,
                                ts: chrono::Utc::now().timestamp(),
                            },
                        );
                    }
                });
            }

            let _ = app.emit(
                "game:state",
                GameStateEvent {
                    game_id: game_id.clone(),
                    target_id: Some(target_id.clone()),
                    state: "running".to_string(),
                    pid: Some(pid),
                    exit_code: None,
                },
            );

            let stop_watcher = Arc::new(AtomicBool::new(false));
            if target.runner_type == "umu" {
                achievements::spawn_live_ach_watcher(
                    app.clone(),
                    db.clone(),
                    settings.clone(),
                    game.clone(),
                    target.clone(),
                    stop_watcher.clone(),
                );
            }

            let app_c = app.clone();
            let db_c = db.clone();
            let tracker_c = tracker.clone();
            let discord_c = discord.clone();
            let downloads_c = downloads.clone();
            let game_c = game.clone();
            let settings_c = settings.clone();
            std::thread::spawn(move || {
                let started = chrono::Utc::now().timestamp();
                let exit_code = child.wait().ok().and_then(|s| s.code());
                let ended = chrono::Utc::now().timestamp();
                let duration = (ended - started).max(0);
                stop_watcher.store(true, Ordering::Relaxed);
                discord_c.clear();

                let no_more_running = if let Ok(mut map) = tracker_c.active_pids.lock() {
                    map.remove(&game_id);
                    map.is_empty()
                } else {
                    true
                };
                if no_more_running {
                    downloads_c.resume_all_after_game_blocking();
                }
                if let Ok(mut map) = tracker_c.last_runs.lock() {
                    if let Some(m) = map.get_mut(&game_id) {
                        m.ended_at = Some(ended);
                        m.exit_code = exit_code;
                    }
                }

                let quick_crash = duration < 15 && exit_code.map(|c| c != 0).unwrap_or(false);
                tracker_c.push_log(
                    &app_c,
                    GameLogLine {
                        game_id: game_id.clone(),
                        stream: "system".to_string(),
                        level: if quick_crash { "error" } else { "info" }.to_string(),
                        line: format!(
                            "=== Process exited after {}s (exit_code={:?}) ===",
                            duration, exit_code
                        ),
                        ts: ended,
                    },
                );

                let _ = db_c.record_play_session(
                    &game_id,
                    Some(&target_id),
                    started,
                    ended,
                    exit_code,
                );

                if !quick_crash && duration >= 10 && settings_c.auto_backup_saves {
                    let _ = backups::backup_game_saves(&game_c, settings_c.save_backup_keep_count);
                    if settings_c.git_sync_auto_push_saves {
                        crate::git_sync::maybe_auto_push_saves_async(db_c.clone());
                    }
                }

                if quick_crash {
                    close_launch_splash_window(&app_c);
                    let _ = open_log_window(&app_c, &game_id, &game_title);
                } else {
                    close_launch_splash_window(&app_c);
                }

                let _ = app_c.emit(
                    "game:state",
                    GameStateEvent {
                        game_id,
                        target_id: Some(target_id),
                        state: if quick_crash { "crashed" } else { "stopped" }.to_string(),
                        pid: None,
                        exit_code,
                    },
                );
            });

            Ok(pid)
        }
        "prism" => {
            let settings = db.get_settings()?;
            let instances = crate::importers::prism::list_prism_instances(&settings);
            let first = instances
                .first()
                .ok_or_else(|| "Сборки PrismLauncher не найдены — настрой путь в Настройках".to_string())?;
            let pid = crate::importers::prism::launch_prism_instance(&settings, &first.id)?;
            Ok(pid)
        }
        other => Err(format!("Неизвестный тип раннера: {other}")),
    }
}

fn norm_path_lower(s: &str) -> String {
    s.replace('\\', "/").to_ascii_lowercase()
}

fn proc_is_protected(pid_u32: u32, pname_lower: &str) -> bool {
    pid_u32 == std::process::id()
        || pname_lower == "steam"
        || pname_lower == "steamwebhelper"
        || pname_lower.contains("nopox")
        || pname_lower == "systemd"
        || pname_lower == "init"
}

fn read_proc_environ_kv(pid_u32: u32) -> Vec<(String, String)> {
    let Ok(bytes) = std::fs::read(format!("/proc/{pid_u32}/environ")) else {
        return Vec::new();
    };
    bytes
        .split(|&b| b == 0)
        .filter_map(|chunk| {
            let s = std::str::from_utf8(chunk).ok()?;
            let (k, v) = s.split_once('=')?;
            Some((k.to_string(), v.to_string()))
        })
        .collect()
}

fn collect_game_pids(
    sys: &sysinfo::System,
    game: &Game,
    tracked_root_pid: Option<u32>,
) -> (Vec<sysinfo::Pid>, Vec<String>) {
    use sysinfo::Pid;

    let mut seeds: Vec<Pid> = Vec::new();
    let mut discovered_prefixes: Vec<String> = Vec::new();

    if let Some(rpid) = tracked_root_pid {
        let p = Pid::from_u32(rpid);
        if let Some(proc) = sys.process(p) {
            let pname = proc.name().to_string_lossy().to_ascii_lowercase();
            if !proc_is_protected(rpid, &pname) {
                seeds.push(p);
            }
        }
    }

    let steam_app_id = game
        .steam_app_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let compat_needle = steam_app_id.map(|aid| format!("/compatdata/{aid}"));
    let umu_gameid = steam_app_id.map(|aid| format!("umu-{aid}"));
    let steam_reaper_needle = steam_app_id.map(|aid| format!("appid={aid}"));

    let dir_needles: Vec<String> = game
        .targets
        .iter()
        .filter_map(|t| t.install_dir.as_deref())
        .map(str::trim)
        .filter(|s| s.len() >= 4)
        .map(norm_path_lower)
        .collect();

    let exe_needles: Vec<(String, String)> = game
        .targets
        .iter()
        .filter_map(|t| t.exe_path.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|ep| {
            let fname = Path::new(ep)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if fname.len() < 4 {
                return None;
            }
            Some((norm_path_lower(ep), fname))
        })
        .collect();

    let prefix_needles: Vec<String> = game
        .targets
        .iter()
        .filter_map(|t| t.wine_prefix.as_deref())
        .map(str::trim)
        .filter(|s| s.len() >= 4)
        .map(norm_path_lower)
        .collect();

    for (pid, proc) in sys.processes() {
        let pid_u32 = pid.as_u32();
        let pname = proc.name().to_string_lossy().to_ascii_lowercase();
        if proc_is_protected(pid_u32, &pname) {
            continue;
        }

        let mut matched = false;
        let exe_norm = proc
            .exe()
            .map(|p| norm_path_lower(&p.to_string_lossy()))
            .unwrap_or_default();
        let cmd_norm = proc
            .cmd()
            .iter()
            .map(|a| norm_path_lower(&a.to_string_lossy()))
            .collect::<Vec<_>>()
            .join(" ");
        let cwd_norm = std::fs::read_link(format!("/proc/{pid_u32}/cwd"))
            .ok()
            .map(|p| norm_path_lower(&p.to_string_lossy()))
            .unwrap_or_default();

        // 1. Check install_dir / exe_path (handles both Linux '/' and Wine 'Z:\...' paths + /proc/cwd)
        for dn in &dir_needles {
            if exe_norm.contains(dn) || cmd_norm.contains(dn) || cwd_norm.starts_with(dn) {
                matched = true;
                break;
            }
        }
        if !matched {
            for (ep_norm, fname) in &exe_needles {
                if exe_norm == *ep_norm || cmd_norm.contains(ep_norm) || pname == *fname {
                    matched = true;
                    break;
                }
            }
        }

        // 2. Check Steam reaper cmdline (e.g. `reaper SteamLaunch AppId=1422450`)
        if !matched {
            if let Some(ref reaper_tag) = steam_reaper_needle {
                if cmd_norm.contains(reaper_tag) {
                    matched = true;
                }
            }
        }

        // 3. Check PrismLauncher / Minecraft Java process
        if !matched && game.id == "prism-minecraft" {
            if (pname == "java" || pname == "javaw")
                && (cmd_norm.contains("minecraft")
                    || cmd_norm.contains("prism")
                    || cmd_norm.contains("lwjgl")
                    || cwd_norm.contains("prism"))
            {
                matched = true;
            }
        }

        // 4. Check /proc/<pid>/environ for SteamAppId / STEAM_COMPAT_APP_ID / WINEPREFIX / GAMEID
        let env_kv = read_proc_environ_kv(pid_u32);
        if !env_kv.is_empty() {
            for (k, v) in &env_kv {
                if let Some(aid) = steam_app_id {
                    if (k == "SteamAppId" || k == "STEAM_COMPAT_APP_ID") && v.trim() == aid {
                        matched = true;
                    }
                    if let Some(ref umu_id) = umu_gameid {
                        if k == "GAMEID" && v.trim().eq_ignore_ascii_case(umu_id) {
                            matched = true;
                        }
                    }
                    if let Some(ref cn) = compat_needle {
                        let vn = norm_path_lower(v);
                        if (k == "WINEPREFIX" || k == "STEAM_COMPAT_DATA_PATH") && vn.contains(cn) {
                            matched = true;
                            if k == "WINEPREFIX" && !discovered_prefixes.contains(v) {
                                discovered_prefixes.push(v.clone());
                            }
                        }
                    }
                }
                if k == "WINEPREFIX" && !prefix_needles.is_empty() {
                    let vn = norm_path_lower(v);
                    if prefix_needles.iter().any(|pn| vn == *pn || vn.starts_with(pn)) {
                        matched = true;
                        if !discovered_prefixes.contains(v) {
                            discovered_prefixes.push(v.clone());
                        }
                    }
                }
            }
        }

        if matched && !seeds.contains(pid) {
            seeds.push(*pid);
        }
    }

    // Recursively expand all descendants (children, grandchildren, pressure-vessel/bwrap/wine trees)
    let mut all = seeds;
    let mut idx = 0;
    while idx < all.len() {
        let parent = all[idx];
        for (pid, proc) in sys.processes() {
            let pid_u32 = pid.as_u32();
            let pname = proc.name().to_string_lossy().to_ascii_lowercase();
            if proc.parent() == Some(parent)
                && !all.contains(pid)
                && !proc_is_protected(pid_u32, &pname)
            {
                all.push(*pid);
            }
        }
        idx += 1;
    }

    (all, discovered_prefixes)
}

/// Panic Kill: aggressively terminates the game process tree (Steam/Proton/umu/Native/Prism),
/// matching SteamAppId/STEAM_COMPAT_APP_ID, install_dir (including Wine Z:\ paths), /proc/cwd,
/// and invokes `wineserver -k` for all game Wine prefixes.
pub fn panic_kill_game(
    app: &AppHandle,
    db: &Database,
    tracker: Arc<RunningTracker>,
    game_id: &str,
) -> Result<usize, String> {
    use sysinfo::{ProcessesToUpdate, Signal, System};

    let game = db
        .get_game(game_id)?
        .ok_or_else(|| "Игра не найдена".to_string())?;

    // Guard for 15s against late-spawning Steam/Proton child processes after clicking Cancel during launch
    tracker.mark_cancelled(game_id, 15);

    let tracked_root_pid = tracker
        .active_pids
        .lock()
        .ok()
        .and_then(|mut m| m.remove(game_id));

    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let mut killed_pids: std::collections::HashSet<u32> = std::collections::HashSet::new();

    // Pass 1: kill all matched game processes + full descendant trees (children first)
    let (to_kill, mut prefixes_to_kill) = collect_game_pids(&sys, &game, tracked_root_pid);
    for pid in to_kill.into_iter().rev() {
        if let Some(proc) = sys.process(pid) {
            if proc.kill_with(Signal::Kill).unwrap_or(false) || proc.kill() {
                killed_pids.insert(pid.as_u32());
            }
        }
    }

    // Kill wineserver for configured + discovered prefixes (including Steam compatdata/<id>/pfx)
    for target in &game.targets {
        if let Some(ref prefix) = target.wine_prefix {
            let _ = crate::prefix_tools::kill_wineserver(prefix, target.proton_version.as_deref());
            prefixes_to_kill.retain(|p| p != prefix);
        }
    }
    for prefix in &prefixes_to_kill {
        let _ = crate::prefix_tools::kill_wineserver(prefix, None);
    }

    // Pass 2: brief pause & straggler sweep (catches processes mid-fork inside reaper/pressure-vessel/wine)
    std::thread::sleep(std::time::Duration::from_millis(140));
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let (stragglers, _) = collect_game_pids(&sys, &game, None);
    for pid in stragglers.into_iter().rev() {
        if let Some(proc) = sys.process(pid) {
            if proc.kill_with(Signal::Kill).unwrap_or(false) || proc.kill() {
                killed_pids.insert(pid.as_u32());
            }
        }
    }

    let killed = killed_pids.len();
    close_launch_splash_window(app);

    tracker.push_log(
        app,
        GameLogLine {
            game_id: game_id.to_string(),
            stream: "system".to_string(),
            level: "warn".to_string(),
            line: format!("=== PANIC KILL executed (killed {killed} processes + wineserver -k) ==="),
            ts: chrono::Utc::now().timestamp(),
        },
    );

    let _ = app.emit(
        "game:state",
        GameStateEvent {
            game_id: game_id.to_string(),
            target_id: None,
            state: "stopped".to_string(),
            pid: None,
            exit_code: Some(-9),
        },
    );

    // Background cancellation guard: intercepts Steam/Proton processes that spawn 1-15s after Cancel
    let app_g = app.clone();
    let tracker_g = tracker.clone();
    let game_g = game.clone();
    let gid_g = game_id.to_string();
    std::thread::spawn(move || {
        let mut gsys = System::new();
        while tracker_g.is_cancelled(&gid_g) {
            std::thread::sleep(std::time::Duration::from_millis(300));
            if !tracker_g.is_cancelled(&gid_g) {
                break;
            }
            gsys.refresh_processes(ProcessesToUpdate::All, true);
            let (late_pids, late_prefixes) = collect_game_pids(&gsys, &game_g, None);
            if !late_pids.is_empty() {
                for pid in late_pids.into_iter().rev() {
                    if let Some(proc) = gsys.process(pid) {
                        let _ = proc.kill_with(Signal::Kill).unwrap_or(false) || proc.kill();
                    }
                }
                for pfx in &late_prefixes {
                    let _ = crate::prefix_tools::kill_wineserver(pfx, None);
                }
                for target in &game_g.targets {
                    if let Some(ref prefix) = target.wine_prefix {
                        let _ = crate::prefix_tools::kill_wineserver(
                            prefix,
                            target.proton_version.as_deref(),
                        );
                    }
                }
                if let Ok(mut map) = tracker_g.active_pids.lock() {
                    map.remove(&gid_g);
                }
                close_launch_splash_window(&app_g);
                let _ = app_g.emit(
                    "game:state",
                    GameStateEvent {
                        game_id: gid_g.clone(),
                        target_id: None,
                        state: "stopped".to_string(),
                        pid: None,
                        exit_code: Some(-9),
                    },
                );
            }
        }
    });

    Ok(killed)
}

pub fn build_ai_debug_prompt(tracker: &RunningTracker, game_id: &str, lang: &str) -> String {
    let logs = tracker.get_logs(game_id);
    let meta = tracker
        .last_runs
        .lock()
        .ok()
        .and_then(|m| m.get(game_id).cloned());

    let os_pretty = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|c| {
            c.lines()
                .find(|l| l.starts_with("PRETTY_NAME="))
                .map(|l| l.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_string())
        })
        .unwrap_or_else(|| "Linux".to_string());

    let kernel = Command::new("uname")
        .arg("-r")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    let gpu = Command::new("lspci")
        .output()
        .ok()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter(|l| l.contains("VGA") || l.contains("3D controller"))
                .collect::<Vec<_>>()
                .join(" | ")
        })
        .unwrap_or_default();

    let errors: Vec<&str> = logs
        .iter()
        .filter(|l| l.level == "error")
        .map(|l| l.line.as_str())
        .rev()
        .take(35)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();

    let tail: Vec<String> = logs
        .iter()
        .rev()
        .take(140)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|l| format!("[{}] {}", l.stream, l.line))
        .collect();

    let header = if lang == "en" {
        "Help me diagnose why this game crashed or misbehaved on Linux (Wayland / niri). Give concrete fixes (winetricks verbs, WINEDLLOVERRIDES, env vars, or Proton version)."
    } else {
        "Помоги диагностировать, почему эта игра крашнулась или не запускается на Linux (Wayland / niri). Подскажи конкретные шаги исправления (winetricks, WINEDLLOVERRIDES, переменные окружения или версию Proton)."
    };

    let mut out = String::new();
    out.push_str(header);
    out.push_str("\n\n### System\n");
    out.push_str(&format!("- OS: {os_pretty}\n"));
    if !kernel.is_empty() {
        out.push_str(&format!("- Kernel: {kernel}\n"));
    }
    if !gpu.is_empty() {
        out.push_str(&format!("- GPU: {gpu}\n"));
    }
    if let Ok(de) = std::env::var("XDG_CURRENT_DESKTOP") {
        out.push_str(&format!("- Compositor/DE: {de}\n"));
    }

    if let Some(m) = meta {
        out.push_str("\n### Launch Config\n");
        out.push_str(&format!("- Game: {}\n", m.game_title));
        out.push_str(&format!("- Runner: {}\n", m.runner_type));
        if let Some(p) = m.proton_version {
            out.push_str(&format!("- Proton: {p}\n"));
        }
        if let Some(e) = m.exe_path {
            out.push_str(&format!("- Executable: `{e}`\n"));
        }
        if let Some(pfx) = m.wine_prefix {
            out.push_str(&format!("- WINEPREFIX: `{pfx}`\n"));
        }
        out.push_str(&format!("- GameMode: {}\n", m.use_gamemode));
        out.push_str(&format!("- Debug mode (PROTON_LOG): {}\n", m.debug_mode));
        if !m.dll_overrides.is_empty() {
            let ov: Vec<String> = m
                .dll_overrides
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            out.push_str(&format!("- WINEDLLOVERRIDES: `{}`\n", ov.join(";")));
        }
        if !m.env_vars.is_empty() {
            let envs: Vec<String> = m.env_vars.iter().map(|(k, v)| format!("{k}={v}")).collect();
            out.push_str(&format!("- Env vars: `{}`\n", envs.join(" ")));
        }
        if let Some(code) = m.exit_code {
            out.push_str(&format!("- Exit code: {code}\n"));
        }
        if let Some(end) = m.ended_at {
            out.push_str(&format!("- Run duration: {}s\n", (end - m.started_at).max(0)));
        }
    }

    if !errors.is_empty() {
        out.push_str("\n### Highlighted Errors\n```text\n");
        for e in errors {
            out.push_str(e);
            out.push('\n');
        }
        out.push_str("```\n");
    }

    out.push_str("\n### Last Log Output\n```text\n");
    for line in tail {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("```\n");
    out
}

/// Smart Crash Doctor: analyzes Wine/Proton/DXVK/Vulkan logs and produces actionable
/// diagnosis items with 1-click Winetricks or Shader Cache remediation actions.
pub fn diagnose_game_logs(logs: &[GameLogLine], lang: &str) -> Vec<CrashDiagnosisItem> {
    let ru = lang == "ru";
    let mut items: Vec<CrashDiagnosisItem> = Vec::new();
    let mut seen_ids: std::collections::HashSet<String> = std::collections::HashSet::new();

    let mut push_unique = |item: CrashDiagnosisItem| {
        if seen_ids.insert(item.id.clone()) {
            items.push(item);
        }
    };

    let mut missing_dlls: Vec<String> = Vec::new();
    let mut has_vk_error = false;
    let mut has_wayland_err = false;
    let mut has_dll_override_hint = false;
    let mut has_access_violation = false;

    for entry in logs {
        let low = entry.line.to_ascii_lowercase();

        // Detect missing DLL imports: `err:module:import_dll Library foo.dll (which is needed by ...)`
        if low.contains("import_dll") || (low.contains("err:module:") && low.contains(".dll")) {
            for tok in entry.line.split_whitespace() {
                let clean = tok
                    .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '.' && c != '-');
                if clean.to_ascii_lowercase().ends_with(".dll") {
                    let dll_low = clean.to_ascii_lowercase();
                    if !missing_dlls.contains(&dll_low) {
                        missing_dlls.push(dll_low);
                    }
                    break;
                }
            }
        }

        if low.contains("vk_error_device_lost")
            || low.contains("vkcreatedevice")
            || low.contains("no vulkan adapters")
            || low.contains("dxvk: no adapters")
            || low.contains("vkd3d_shader")
            || low.contains("failed to create d3d12")
        {
            has_vk_error = true;
        }

        if (low.contains("wayland") && (low.contains("err:") || low.contains("failed") || low.contains("cannot open display")))
            || low.contains("winewayland")
        {
            has_wayland_err = true;
        }

        if low.contains("onlinefix") || low.contains("steam_api64") || low.contains("steam_api.dll") {
            if low.contains("err:") || low.contains("fail") || low.contains("not found") || low.contains("could not") {
                has_dll_override_hint = true;
            }
        }

        if low.contains("unhandled exception")
            || low.contains("page fault")
            || low.contains("c0000005")
            || low.contains("access violation")
        {
            has_access_violation = true;
        }
    }

    // Map missing DLLs to exact Winetricks verbs
    for dll in &missing_dlls {
        let verb = if dll.starts_with("vcruntime")
            || dll.starts_with("msvcp")
            || dll.starts_with("concrt")
            || dll.starts_with("ucrtbase")
            || dll.starts_with("api-ms-win-crt")
        {
            Some(("vcrun2022", "Visual C++ 2015–2022 Runtime"))
        } else if dll.contains("d3dcompiler_47") {
            Some(("d3dcompiler_47", "Direct3D Shader Compiler 47"))
        } else if dll.contains("d3dcompiler_43") {
            Some(("d3dcompiler_43", "Direct3D Shader Compiler 43"))
        } else if dll.starts_with("d3dx9") {
            Some(("d3dx9", "DirectX 9 Extensions"))
        } else if dll.starts_with("d3dx11") {
            Some(("d3dx11_43", "DirectX 11 Extensions"))
        } else if dll.starts_with("xaudio") || dll.starts_with("xact") {
            Some(("xact", "XAudio / XACT Runtime"))
        } else if dll.starts_with("mfplat") || dll.starts_with("mfreadwrite") || dll == "mf.dll" {
            Some(("mf", "Media Foundation"))
        } else if dll.starts_with("mscoree") || dll.starts_with("clr") {
            Some(("dotnet48", ".NET Framework 4.8"))
        } else if dll.contains("physx") {
            Some(("physx", "NVIDIA PhysX Runtime"))
        } else {
            None
        };

        if let Some((v, desc)) = verb {
            push_unique(CrashDiagnosisItem {
                id: format!("dll-{v}"),
                severity: "error".to_string(),
                title: if ru {
                    format!("Не хватает DLL: {dll} ({desc})")
                } else {
                    format!("Missing DLL: {dll} ({desc})")
                },
                detail: if ru {
                    format!("Wine не смог загрузить {dll}. Установка пакета `{v}` через Winetricks в префикс игры обычно решает проблему.")
                } else {
                    format!("Wine failed to import {dll}. Installing `{v}` via Winetricks into the game prefix usually resolves this.")
                },
                action_kind: Some("winetricks".to_string()),
                action_arg: Some(v.to_string()),
                action_label: Some(if ru {
                    format!("Установить {v} (Winetricks)")
                } else {
                    format!("Install {v} (Winetricks)")
                }),
            });
        } else {
            push_unique(CrashDiagnosisItem {
                id: format!("dll-raw-{dll}"),
                severity: "warn".to_string(),
                title: if ru {
                    format!("Отсутствует библиотека: {dll}")
                } else {
                    format!("Missing library: {dll}")
                },
                detail: if ru {
                    format!("Проверь целостность файлов игры или добавь `{}` в WINEDLLOVERRIDES (n,b) в настройках запуска.", dll.trim_end_matches(".dll"))
                } else {
                    format!("Verify game files or add `{}` to WINEDLLOVERRIDES (n,b) in Launch Configuration.", dll.trim_end_matches(".dll"))
                },
                action_kind: None,
                action_arg: None,
                action_label: None,
            });
        }
    }

    if has_vk_error {
        push_unique(CrashDiagnosisItem {
            id: "vulkan-dxvk".to_string(),
            severity: "error".to_string(),
            title: (if ru {
                "Ошибка Vulkan / DXVK / VKD3D"
            } else {
                "Vulkan / DXVK / VKD3D Error"
            })
            .to_string(),
            detail: (if ru {
                "Повреждённый кэш шейдеров или несовместимость драйвера. Попробуй очистить кэш шейдеров этой игры или переключить версию Proton."
            } else {
                "Corrupted shader cache or Vulkan device loss. Try clearing this game's shader cache or switching Proton versions."
            })
            .to_string(),
            action_kind: Some("clear_shaders".to_string()),
            action_arg: None,
            action_label: Some(
                (if ru {
                    "Очистить кэш шейдеров"
                } else {
                    "Clear Shader Cache"
                })
                .to_string(),
            ),
        });
    }

    if has_dll_override_hint {
        push_unique(CrashDiagnosisItem {
            id: "dll-override-hint".to_string(),
            severity: "warn".to_string(),
            title: (if ru {
                "Возможна проблема с WINEDLLOVERRIDES"
            } else {
                "Possible WINEDLLOVERRIDES issue"
            })
            .to_string(),
            detail: (if ru {
                "В логе упоминается ошибка загрузки сторонней DLL (steam_api / OnlineFix). Открой «Настройки запуска» и проверь, что нужные библиотеки добавлены с режимом native,builtin (n,b)."
            } else {
                "Log shows an error loading a custom DLL (steam_api / OnlineFix). Open Launch Configuration and verify the DLL is listed with native,builtin (n,b)."
            })
            .to_string(),
            action_kind: None,
            action_arg: None,
            action_label: None,
        });
    }

    if has_wayland_err {
        push_unique(CrashDiagnosisItem {
            id: "wayland-fallback".to_string(),
            severity: "warn".to_string(),
            title: (if ru {
                "Ошибка нативного драйвера Wayland в Wine"
            } else {
                "Wine Native Wayland Driver Error"
            })
            .to_string(),
            detail: (if ru {
                "Выбранная версия Proton может не поддерживать PROTON_ENABLE_WAYLAND=1. Отключи эту галочку в настройках запуска или выбери Proton-CachyOS / GE-Proton 10+."
            } else {
                "The selected Proton build may not support PROTON_ENABLE_WAYLAND=1. Disable Wayland mode in Launch Configuration or switch to Proton-CachyOS / GE-Proton 10+."
            })
            .to_string(),
            action_kind: None,
            action_arg: None,
            action_label: None,
        });
    }

    drop(push_unique);

    if has_access_violation && items.is_empty() {
        items.push(CrashDiagnosisItem {
            id: "access-violation".to_string(),
            severity: "warn".to_string(),
            title: (if ru {
                "Критическое исключение (Access Violation / Page Fault)"
            } else {
                "Unhandled Exception (Access Violation / Page Fault)"
            })
            .to_string(),
            detail: (if ru {
                "Часто лечится сменой версии Proton (например, Proton-CachyOS или свежий GE-Proton) либо установкой vcrun2022 в префикс."
            } else {
                "Often resolved by switching Proton versions (e.g., Proton-CachyOS or latest GE-Proton) or installing vcrun2022."
            })
            .to_string(),
            action_kind: Some("winetricks".to_string()),
            action_arg: Some("vcrun2022".to_string()),
            action_label: Some(
                (if ru {
                    "Установить vcrun2022 (Winetricks)"
                } else {
                    "Install vcrun2022 (Winetricks)"
                })
                .to_string(),
            ),
        });
    }

    items
}

/// Runs `winetricks <verb>` inside the game's WINEPREFIX (opens kitty terminal if available so user sees progress).
pub fn install_winetricks_verb(prefix_path: &str, verb: &str) -> Result<(), String> {
    let clean_verb: String = verb
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if clean_verb.is_empty() {
        return Err("Некорректный пакет Winetricks".to_string());
    }
    let _ = std::fs::create_dir_all(prefix_path);

    if has_binary("kitty") {
        Command::new("kitty")
            .args([
                "--title",
                &format!("Winetricks: {clean_verb}"),
                "sh",
                "-c",
                &format!(
                    "WINEPREFIX=\"{}\" winetricks -q {}; echo ''; echo 'Готово! Нажми Enter чтобы закрыть...'; read -r _",
                    prefix_path.replace('"', "\\\""),
                    clean_verb
                ),
            ])
            .spawn()
            .map_err(|e| format!("Не удалось запустить kitty + winetricks: {e}"))?;
    } else if has_binary("winetricks") {
        Command::new("winetricks")
            .env("WINEPREFIX", prefix_path)
            .args(["-q", &clean_verb])
            .spawn()
            .map_err(|e| format!("Не удалось запустить winetricks: {e}"))?;
    } else {
        return Err("Утилита winetricks не найдена в PATH (установи пакет winetricks)".to_string());
    }
    Ok(())
}

/// Background monitor that detects games launched OUTSIDE nopoxLauncher (e.g. directly from Steam
/// or terminal) so Discord RPC, aria2c auto-pause, playtime session logging, and save backups still work.
pub fn spawn_external_game_watcher(
    app: AppHandle,
    db: Arc<Database>,
    tracker: Arc<RunningTracker>,
    discord: Arc<DiscordRpc>,
    downloads: Arc<DownloadManager>,
) {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

    std::thread::spawn(move || {
        let mut sys = System::new();
        // game_id -> (detected_pid, started_at, game_snapshot)
        let mut external_active: HashMap<String, (u32, i64, Game)> = HashMap::new();

        let ignored_exes = [
            "wineserver",
            "explorer.exe",
            "services.exe",
            "svchost.exe",
            "plugplay.exe",
            "rpcss.exe",
            "conhost.exe",
            "tabtip.exe",
            "start.exe",
            "rundll32.exe",
            "wineboot.exe",
            "steamwebhelper",
            "steam",
            "reaper",
            "pressure-vessel",
            "bwrap",
            "umu-run",
            "proton",
            "gamemoderun",
            "gamescope",
            "bash",
            "sh",
            "python",
            "python3",
        ];

        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));

            let Ok(games) = db.list_games() else {
                continue;
            };
            if games.is_empty() {
                continue;
            }

            sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing()
                    .with_cmd(UpdateKind::OnlyIfNotSet)
                    .with_exe(UpdateKind::OnlyIfNotSet),
            );

            // Build lookup maps for Steam AppIDs and local executable basenames
            let mut steam_map: HashMap<String, &Game> = HashMap::new();
            let mut exe_map: Vec<(String, String, &Game)> = Vec::new();
            for g in &games {
                if g.id == "prism-minecraft" {
                    continue;
                }
                if let Some(ref sid) = g.steam_app_id {
                    if !sid.trim().is_empty() {
                        steam_map.insert(sid.trim().to_string(), g);
                    }
                }
                for t in &g.targets {
                    if t.runner_type == "steam" || !t.is_installed {
                        continue;
                    }
                    if let Some(ref ep) = t.exe_path {
                        if let Some(fname) = Path::new(ep).file_name().and_then(|n| n.to_str()) {
                            let lower = fname.to_ascii_lowercase();
                            if lower.len() >= 4 && !ignored_exes.contains(&lower.as_str()) {
                                exe_map.push((lower, ep.to_ascii_lowercase(), g));
                            }
                        }
                    }
                }
            }

            // Detect currently running games across /proc
            let mut seen_now: HashMap<String, (u32, Game)> = HashMap::new();

            for (pid_obj, proc_info) in sys.processes() {
                let pid = pid_obj.as_u32();
                let pname = proc_info.name().to_string_lossy().to_ascii_lowercase();
                if ignored_exes.iter().any(|bad| pname == *bad) {
                    continue;
                }

                let cmd_joined = proc_info
                    .cmd()
                    .iter()
                    .map(|s| s.to_string_lossy().to_ascii_lowercase())
                    .collect::<Vec<_>>()
                    .join(" ");

                // 1. Check local/Proton game exe match
                let mut matched_game: Option<&Game> = None;
                for (fname_low, full_low, g) in &exe_map {
                    if (!cmd_joined.is_empty() && (cmd_joined.contains(full_low) || cmd_joined.contains(fname_low)))
                        || pname == *fname_low
                    {
                        matched_game = Some(*g);
                        break;
                    }
                }

                // 2. Check SteamAppId / STEAM_COMPAT_APP_ID in /proc/<pid>/environ for Steam games
                if matched_game.is_none() && !steam_map.is_empty() {
                    if let Ok(env_bytes) = std::fs::read(format!("/proc/{pid}/environ")) {
                        for chunk in env_bytes.split(|&b| b == 0) {
                            if let Ok(kv) = std::str::from_utf8(chunk) {
                                let app_id_val = kv
                                    .strip_prefix("SteamAppId=")
                                    .or_else(|| kv.strip_prefix("STEAM_COMPAT_APP_ID="));
                                if let Some(aid) = app_id_val {
                                    if let Some(g) = steam_map.get(aid.trim()) {
                                        // Avoid matching Steam's own launch helper wrapper alone if real game exists
                                        if !pname.contains("steam") && !pname.contains("reaper") {
                                            matched_game = Some(*g);
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                if let Some(g) = matched_game {
                    seen_now.entry(g.id.clone()).or_insert((pid, g.clone()));
                }
            }

            let settings = db.get_settings().unwrap_or_default();

            // Start tracking newly detected external games (skip those launched by nopoxLauncher itself)
            for (gid, (pid, game)) in &seen_now {
                if external_active.contains_key(gid) || tracker.is_cancelled(gid) {
                    continue;
                }
                let already_managed = tracker
                    .active_pids
                    .lock()
                    .map(|m| m.contains_key(gid))
                    .unwrap_or(false);
                if already_managed {
                    continue;
                }

                let now = chrono::Utc::now().timestamp();
                external_active.insert(gid.clone(), (*pid, now, game.clone()));
                if let Ok(mut map) = tracker.active_pids.lock() {
                    map.insert(gid.clone(), *pid);
                }
                if settings.discord_rpc_enabled {
                    discord.set_playing(&game.title, "Playing on Linux");
                }
                if settings.auto_pause_downloads_in_game {
                    downloads.pause_all_for_game_blocking();
                }
                let _ = app.emit(
                    "game:state",
                    GameStateEvent {
                        game_id: gid.clone(),
                        target_id: game.default_target_id.clone(),
                        state: "running".to_string(),
                        pid: Some(*pid),
                        exit_code: None,
                    },
                );
            }

            // Finish tracking external games that exited
            let exited_ids: Vec<String> = external_active
                .keys()
                .filter(|gid| !seen_now.contains_key(*gid))
                .cloned()
                .collect();

            for gid in exited_ids {
                let Some((pid, started_at, game)) = external_active.remove(&gid) else {
                    continue;
                };
                let ended_at = chrono::Utc::now().timestamp();
                let duration = (ended_at - started_at).max(0);

                let no_more_running = if let Ok(mut map) = tracker.active_pids.lock() {
                    map.remove(&gid);
                    map.is_empty()
                } else {
                    true
                };
                if no_more_running {
                    discord.clear();
                    downloads.resume_all_after_game_blocking();
                }

                if duration >= 10 {
                    let _ = db.record_play_session(
                        &gid,
                        game.default_target_id.as_deref(),
                        started_at,
                        ended_at,
                        Some(0),
                    );
                    if settings.auto_backup_saves {
                        let _ = backups::backup_game_saves(&game, settings.save_backup_keep_count);
                        if settings.git_sync_auto_push_saves {
                            crate::git_sync::maybe_auto_push_saves_async(db.clone());
                        }
                    }
                }

                let _ = app.emit(
                    "game:state",
                    GameStateEvent {
                        game_id: gid,
                        target_id: game.default_target_id.clone(),
                        state: "stopped".to_string(),
                        pid: Some(pid),
                        exit_code: Some(0),
                    },
                );
            }
        }
    });
}

fn has_binary(name: &str) -> bool {
    Command::new("which")
        .arg(name)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn track_steam_process_loop(
    install_dir: Option<&str>,
    app_id: Option<&str>,
    tracker: &RunningTracker,
    game_id: &str,
) {
    use sysinfo::{ProcessesToUpdate, System};
    let needle = install_dir
        .map(str::trim)
        .filter(|s| s.len() >= 4)
        .map(norm_path_lower);
    let mut sys = System::new();
    let mut detected = false;

    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        if tracker.is_cancelled(game_id) {
            return;
        }
        sys.refresh_processes(ProcessesToUpdate::All, true);
        if is_steam_game_running(&sys, needle.as_deref(), app_id) {
            detected = true;
            break;
        }
    }
    if !detected {
        return;
    }
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3));
        if tracker.is_cancelled(game_id) {
            break;
        }
        sys.refresh_processes(ProcessesToUpdate::All, true);
        if !is_steam_game_running(&sys, needle.as_deref(), app_id) {
            break;
        }
    }
}

fn is_steam_game_running(
    sys: &sysinfo::System,
    needle_norm: Option<&str>,
    app_id: Option<&str>,
) -> bool {
    for (pid, proc) in sys.processes() {
        let pid_u32 = pid.as_u32();
        let pname = proc.name().to_string_lossy().to_ascii_lowercase();
        if proc_is_protected(pid_u32, &pname) {
            continue;
        }
        if let Some(needle) = needle_norm {
            if let Some(exe) = proc.exe() {
                if norm_path_lower(&exe.to_string_lossy()).contains(needle) {
                    return true;
                }
            }
            for arg in proc.cmd() {
                if norm_path_lower(&arg.to_string_lossy()).contains(needle) {
                    return true;
                }
            }
            if let Ok(cwd) = std::fs::read_link(format!("/proc/{pid_u32}/cwd")) {
                if norm_path_lower(&cwd.to_string_lossy()).starts_with(needle) {
                    return true;
                }
            }
        }
        if let Some(aid) = app_id {
            if let Ok(bytes) = std::fs::read(format!("/proc/{pid_u32}/environ")) {
                for chunk in bytes.split(|&b| b == 0) {
                    if let Ok(kv) = std::str::from_utf8(chunk) {
                        if let Some(val) = kv
                            .strip_prefix("SteamAppId=")
                            .or_else(|| kv.strip_prefix("STEAM_COMPAT_APP_ID="))
                        {
                            if val.trim() == aid {
                                return true;
                            }
                        }
                    }
                }
            }
        }
    }
    false
}
