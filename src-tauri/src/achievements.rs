use crate::db::Database;
use crate::models::{AchievementItem, AchievementUnlockedEvent, AppSettings, Game, GameLaunchTarget};
use notify::{Event, EventKind, RecursiveMode, Watcher};
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

#[derive(Deserialize)]
struct SchemaEnvelope {
    game: Option<SchemaGame>,
}

#[derive(Deserialize)]
struct SchemaGame {
    #[serde(rename = "availableGameStats")]
    available_game_stats: Option<SchemaStats>,
}

#[derive(Deserialize)]
struct SchemaStats {
    achievements: Option<Vec<SchemaAch>>,
}

#[derive(Deserialize)]
struct SchemaAch {
    name: String,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    description: Option<String>,
    icon: Option<String>,
    icongray: Option<String>,
    hidden: Option<i64>,
}

#[derive(Deserialize)]
struct GlobalPctEnvelope {
    achievementpercentages: Option<GlobalPctInner>,
}

#[derive(Deserialize)]
struct GlobalPctInner {
    achievements: Option<Vec<GlobalPctItem>>,
}

#[derive(Deserialize)]
struct GlobalPctItem {
    name: String,
    percent: f64,
}

#[derive(Deserialize)]
struct PlayerAchEnvelope {
    playerstats: Option<PlayerAchStats>,
}

#[derive(Deserialize)]
struct PlayerAchStats {
    achievements: Option<Vec<PlayerAchItem>>,
}

#[derive(Deserialize)]
struct PlayerAchItem {
    apiname: String,
    achieved: i64,
    unlocktime: Option<i64>,
}

/// Syncs achievement schema, global rarity percentages, Steam unlocks (if API key set),
/// AND local emulator achievement files inside the game's Wine prefixes.
pub async fn sync_game_achievements(
    app: &AppHandle,
    db: &Database,
    settings: &AppSettings,
    game: &Game,
    notify_new: bool,
) -> Result<Vec<AchievementItem>, String> {
    if let Some(ref app_id) = game.steam_app_id {
        let mut rarity_map: HashMap<String, f64> = HashMap::new();

        // 1. Global achievement percentages (works even without Steam API key!)
        let pct_url = format!(
            "https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v2/?gameid={app_id}"
        );
        if let Ok(resp) = reqwest::get(&pct_url).await {
            if let Ok(env) = resp.json::<GlobalPctEnvelope>().await {
                if let Some(list) = env.achievementpercentages.and_then(|a| a.achievements) {
                    for item in list {
                        rarity_map.insert(item.name, item.percent);
                    }
                }
            }
        }

        // 2. Full schema (names, descriptions, icons, hidden) if Steam API key is set
        if !settings.steam_api_key.trim().is_empty() {
            let lang = if settings.language == "ru" { "russian" } else { "english" };
            let schema_url = format!(
                "https://api.steampowered.com/ISteamUserStats/GetSchemaForGame/v2/?key={}&appid={app_id}&l={lang}",
                settings.steam_api_key.trim()
            );
            if let Ok(resp) = reqwest::get(&schema_url).await {
                if let Ok(env) = resp.json::<SchemaEnvelope>().await {
                    if let Some(achs) = env
                        .game
                        .and_then(|g| g.available_game_stats)
                        .and_then(|s| s.achievements)
                    {
                        for a in achs {
                            let pct = rarity_map.get(&a.name).copied();
                            let _ = db.upsert_achievement_schema(
                                &game.id,
                                &a.name,
                                a.display_name.as_deref().unwrap_or(&a.name),
                                a.description.as_deref().unwrap_or(""),
                                a.icon.as_deref(),
                                a.icongray.as_deref(),
                                pct,
                                a.hidden.unwrap_or(0) != 0,
                            );
                        }
                    }
                }
            }

            // 3. Player Steam unlocks if SteamID64 is set
            if !settings.steam_id.trim().is_empty() {
                let player_url = format!(
                    "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements/v1/?key={}&steamid={}&appid={app_id}",
                    settings.steam_api_key.trim(),
                    settings.steam_id.trim()
                );
                if let Ok(resp) = reqwest::get(&player_url).await {
                    if let Ok(env) = resp.json::<PlayerAchEnvelope>().await {
                        if let Some(achs) = env.playerstats.and_then(|p| p.achievements) {
                            for a in achs {
                                if a.achieved == 1 {
                                    let ts = a
                                        .unlocktime
                                        .filter(|&t| t > 0)
                                        .unwrap_or_else(|| chrono::Utc::now().timestamp());
                                    let is_new = db.record_achievement_unlock(
                                        &game.id,
                                        &a.apiname,
                                        ts,
                                        "steam_api",
                                        None,
                                    )?;
                                    if is_new && notify_new {
                                        handle_new_unlock_effects(
                                            app, db, settings, game, &a.apiname,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Apply updated rarities to any existing schema rows
        for (name, pct) in rarity_map {
            let _ = db.update_achievement_rarity(&game.id, &name, pct);
        }
    }

    // 4. Scan local achievement files in Wine prefixes / custom paths
    for target in &game.targets {
        scan_local_target_achievements(app, db, settings, game, target, notify_new);
    }

    db.list_game_achievements(&game.id)
}

/// Discovers candidate local achievement files inside a game's Wine prefix & custom path.
pub fn discover_local_ach_files(game: &Game, target: &GameLaunchTarget) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Some(ref custom) = target.custom_ach_path {
        let p = PathBuf::from(custom);
        if p.is_file() {
            files.push(p);
        } else if p.is_dir() {
            collect_ach_files_in_dir(&p, &mut files, 3);
        }
    }

    if let Some(ref prefix) = target.wine_prefix {
        let pfx = PathBuf::from(prefix);
        let app_id = game.steam_app_id.as_deref();
        let bases = [
            pfx.join("pfx/drive_c/users/steamuser/AppData/Roaming"),
            pfx.join("drive_c/users/steamuser/AppData/Roaming"),
            pfx.join("pfx/drive_c/users/Public/Documents"),
            pfx.join("drive_c/users/Public/Documents"),
        ];
        let subdirs = [
            "Goldberg SteamEmu Saves",
            "GSE Saves",
            "Steam/CODEX",
            "Steam/RUNE",
            "OnlineFix",
            "EMPRESS",
            "SmartSteamEmu",
        ];

        for base in &bases {
            for sub in &subdirs {
                let root = base.join(sub);
                if !root.is_dir() {
                    continue;
                }
                if let Some(id) = app_id {
                    let specific = root.join(id);
                    if specific.is_dir() {
                        collect_ach_files_in_dir(&specific, &mut files, 2);
                    }
                } else {
                    collect_ach_files_in_dir(&root, &mut files, 3);
                }
            }
        }
    }

    if let Some(ref dir) = target.install_dir {
        let p = PathBuf::from(dir).join("steam_settings");
        if p.is_dir() {
            collect_ach_files_in_dir(&p, &mut files, 2);
        }
    }

    files.sort();
    files.dedup();
    files
}

fn collect_ach_files_in_dir(dir: &Path, out: &mut Vec<PathBuf>, max_depth: usize) {
    for entry in walkdir::WalkDir::new(dir)
        .max_depth(max_depth)
        .into_iter()
        .flatten()
    {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if lower == "achievements.json"
            || lower == "achievements.ini"
            || lower == "stats.json"
            || lower == "achiev.ini"
        {
            out.push(p.to_path_buf());
        }
    }
}

/// Parses JSON (Goldberg / GSE object & array) or INI (CODEX / RUNE / OnlineFix) achievement files.
/// Returns Vec<(api_name, unlocked_timestamp)>.
pub fn parse_achievement_file(path: &Path) -> Vec<(String, i64)> {
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let now = chrono::Utc::now().timestamp();
    let mut out = Vec::new();

    if ext == "json" {
        if let Ok(val) = serde_json::from_str::<Value>(&content) {
            if let Some(obj) = val.as_object() {
                for (key, entry) in obj {
                    let earned = entry
                        .get("earned")
                        .and_then(|v| v.as_bool())
                        .or_else(|| entry.get("achieved").and_then(|v| v.as_i64()).map(|n| n == 1))
                        .or_else(|| entry.get("achieved").and_then(|v| v.as_bool()))
                        .unwrap_or(false);
                    if earned {
                        let ts = entry
                            .get("earned_time")
                            .or_else(|| entry.get("unlock_time"))
                            .or_else(|| entry.get("UnlockTime"))
                            .and_then(|v| v.as_i64())
                            .filter(|&t| t > 0)
                            .unwrap_or(now);
                        out.push((key.clone(), ts));
                    }
                }
            } else if let Some(arr) = val.as_array() {
                for entry in arr {
                    let name = entry
                        .get("name")
                        .or_else(|| entry.get("apiname"))
                        .and_then(|v| v.as_str());
                    let earned = entry
                        .get("earned")
                        .and_then(|v| v.as_bool())
                        .or_else(|| entry.get("achieved").and_then(|v| v.as_i64()).map(|n| n == 1))
                        .unwrap_or(false);
                    if let (Some(n), true) = (name, earned) {
                        let ts = entry
                            .get("earned_time")
                            .or_else(|| entry.get("unlock_time"))
                            .and_then(|v| v.as_i64())
                            .filter(|&t| t > 0)
                            .unwrap_or(now);
                        out.push((n.to_string(), ts));
                    }
                }
            }
        }
    } else {
        // INI format: [ACH_NAME] \n Achieved=1 \n UnlockTime=1700000000
        let mut current_section: Option<String> = None;
        let mut achieved = false;
        let mut unlock_time = now;

        let flush = |sec: &mut Option<String>, ach: &mut bool, ts: &mut i64, out: &mut Vec<(String, i64)>| {
            if let Some(name) = sec.take() {
                if *ach && !name.eq_ignore_ascii_case("SteamAchievements") {
                    out.push((name, *ts));
                }
            }
            *ach = false;
            *ts = now;
        };

        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                flush(&mut current_section, &mut achieved, &mut unlock_time, &mut out);
                current_section = Some(line[1..line.len() - 1].trim().to_string());
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let kl = k.trim().to_ascii_lowercase();
                let vl = v.trim();
                if kl == "achieved" || kl == "earned" || kl == "state" {
                    achieved = vl == "1" || vl.eq_ignore_ascii_case("true");
                } else if kl == "unlocktime" || kl == "curprogress_time" || kl == "earned_time" {
                    if let Ok(t) = vl.parse::<i64>() {
                        if t > 0 {
                            unlock_time = t;
                        }
                    }
                }
            }
        }
        flush(&mut current_section, &mut achieved, &mut unlock_time, &mut out);
    }

    out
}

pub fn scan_local_target_achievements(
    app: &AppHandle,
    db: &Database,
    settings: &AppSettings,
    game: &Game,
    target: &GameLaunchTarget,
    notify_new: bool,
) {
    let files = discover_local_ach_files(game, target);
    for f in files {
        for (api_name, ts) in parse_achievement_file(&f) {
            if let Ok(is_new) =
                db.record_achievement_unlock(&game.id, &api_name, ts, "local_file", None)
            {
                if is_new && notify_new {
                    handle_new_unlock_effects(app, db, settings, game, &api_name);
                }
            }
        }
    }
}

/// Captures a silent Wayland screenshot via `grim` (or `niri`), sends a native D-Bus notification,
/// and emits `achievement:unlocked` to trigger custom SFX in the UI.
pub fn handle_new_unlock_effects(
    app: &AppHandle,
    db: &Database,
    settings: &AppSettings,
    game: &Game,
    api_name: &str,
) {
    // 1. Optional auto-screenshot via grim
    let mut shot_path: Option<String> = None;
    if settings.ach_auto_screenshot {
        let dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("nopox-launcher/achievement-shots")
            .join(&game.id);
        if std::fs::create_dir_all(&dir).is_ok() {
            let safe_name: String = api_name
                .chars()
                .map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' })
                .collect();
            let dst = dir.join(format!("{safe_name}.png"));
            if Command::new("grim").arg(&dst).status().map(|s| s.success()).unwrap_or(false) {
                let p_str = dst.to_string_lossy().to_string();
                let _ = db.record_achievement_unlock(
                    &game.id,
                    api_name,
                    chrono::Utc::now().timestamp(),
                    "local_file",
                    Some(&p_str),
                );
                shot_path = Some(p_str);
            }
        }
    }

    let list = db.list_game_achievements(&game.id).unwrap_or_default();
    let item = list.iter().find(|a| a.api_name == api_name);
    let display_name = item
        .map(|a| a.display_name.clone())
        .unwrap_or_else(|| api_name.to_string());
    let description = item.map(|a| a.description.clone()).unwrap_or_default();
    let icon_url = item.and_then(|a| a.icon_url.clone());
    let global_percent = item.and_then(|a| a.global_percent);
    let is_rare = global_percent.map(|p| p < 10.0).unwrap_or(false);
    let total = list.len();
    let unlocked = list.iter().filter(|a| a.unlocked).count();
    let is_platinum = total > 0 && unlocked >= total;

    // 2. Native Linux D-Bus Notification via notify-send (renders cleanly in iNiR / niri)
    if settings.ach_notifications_enabled {
        let title = if is_platinum {
            format!("🏆 100% ПЛАТИНА — {}!", game.title)
        } else if is_rare {
            format!("✨ Редкое достижение — {}", game.title)
        } else {
            format!("🏅 {} — Достижение", game.title)
        };
        let body = if description.is_empty() {
            display_name.clone()
        } else {
            format!("{display_name}\n{description}")
        };
        let _ = Command::new("notify-send")
            .args([
                "-a",
                "nopoxLauncher",
                "-u",
                if is_platinum || is_rare { "critical" } else { "normal" },
                &title,
                &body,
            ])
            .spawn();
    }

    // 3. Emit to frontend for custom SFX + instant UI update
    let _ = app.emit(
        "achievement:unlocked",
        AchievementUnlockedEvent {
            game_id: game.id.clone(),
            game_title: game.title.clone(),
            api_name: api_name.to_string(),
            display_name,
            description,
            icon_url,
            global_percent,
            is_rare,
            is_platinum,
            screenshot_path: shot_path,
        },
    );
}

/// Spawns a live inotify watcher over the game's Wine prefix while the game is running.
/// Automatically exits once `stop_flag` is set to true.
pub fn spawn_live_ach_watcher(
    app: AppHandle,
    db: Arc<Database>,
    settings: AppSettings,
    game: Game,
    target: GameLaunchTarget,
    stop_flag: Arc<AtomicBool>,
) {
    let mut watch_dirs: Vec<PathBuf> = Vec::new();
    if let Some(ref custom) = target.custom_ach_path {
        let p = PathBuf::from(custom);
        if p.is_dir() {
            watch_dirs.push(p);
        } else if let Some(parent) = p.parent() {
            if parent.is_dir() {
                watch_dirs.push(parent.to_path_buf());
            }
        }
    }
    if let Some(ref prefix) = target.wine_prefix {
        let pfx = PathBuf::from(prefix);
        for rel in [
            "pfx/drive_c/users/steamuser/AppData/Roaming",
            "drive_c/users/steamuser/AppData/Roaming",
            "pfx/drive_c/users/Public/Documents",
            "drive_c/users/Public/Documents",
        ] {
            let d = pfx.join(rel);
            if d.is_dir() {
                watch_dirs.push(d);
            }
        }
    }
    if watch_dirs.is_empty() {
        return;
    }

    std::thread::spawn(move || {
        let app_c = app.clone();
        let db_c = db.clone();
        let settings_c = settings.clone();
        let game_c = game.clone();
        let target_c = target.clone();

        let watcher_res = notify::recommended_watcher(move |res: Result<Event, notify::Error>| {
            let Ok(event) = res else {
                return;
            };
            if !matches!(event.kind, EventKind::Modify(_) | EventKind::Create(_)) {
                return;
            }
            let relevant = event.paths.iter().any(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| {
                        let l = n.to_ascii_lowercase();
                        l.contains("achiev") || l == "stats.json"
                    })
                    .unwrap_or(false)
            });
            if relevant {
                scan_local_target_achievements(
                    &app_c,
                    &db_c,
                    &settings_c,
                    &game_c,
                    &target_c,
                    true,
                );
            }
        });

        if let Ok(mut watcher) = watcher_res {
            for d in &watch_dirs {
                let _ = watcher.watch(d, RecursiveMode::Recursive);
            }
            while !stop_flag.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        }
    });
}
