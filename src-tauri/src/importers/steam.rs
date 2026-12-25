use crate::db::Database;
use crate::models::{AppSettings, SyncSteamResult};
use crate::vdf::parse_vdf;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const IGNORED_STEAM_APP_IDS: &[&str] = &[
    "228980",  // Steamworks Common Redistributables
    "1070560", // Steam Linux Runtime 1.0 (scout)
    "1391110", // Steam Linux Runtime 2.0 (soldier)
    "1628350", // Steam Linux Runtime 3.0 (sniper)
    "1493710", // Proton Experimental
    "1887720", // Proton 7.0
    "2348590", // Proton 8.0
    "2805730", // Proton 9.0
    "3658110", // Proton 10.0
    "2180100", // Proton Hotfix
    "2230260", // Proton EasyAntiCheat Runtime
    "1161040", // Proton BattlEye Runtime
];

pub fn find_steam_roots(custom_path: &str) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if !custom_path.trim().is_empty() {
        let p = PathBuf::from(custom_path.trim());
        if p.exists() {
            roots.push(p);
        }
    }
    if let Some(home) = dirs::home_dir() {
        for rel in [
            ".local/share/Steam",
            ".steam/steam",
            ".steam/root",
            ".var/app/com.valvesoftware.Steam/data/Steam",
        ] {
            let p = home.join(rel);
            if p.exists() {
                if let Ok(canon) = p.canonicalize() {
                    if !roots.iter().any(|r| r.canonicalize().ok().as_ref() == Some(&canon)) {
                        roots.push(p);
                    }
                }
            }
        }
    }
    roots
}

fn find_library_paths(steam_root: &Path) -> Vec<PathBuf> {
    let mut libs = Vec::new();
    let default_apps = steam_root.join("steamapps");
    if default_apps.is_dir() {
        libs.push(default_apps.clone());
    }

    let vdf_path = default_apps.join("libraryfolders.vdf");
    if let Ok(content) = std::fs::read_to_string(&vdf_path) {
        let parsed = parse_vdf(&content);
        if let Some(folders) = parsed.get_ci("libraryfolders").and_then(|v| v.as_map()) {
            for (_, entry) in folders {
                let path_str = entry
                    .get_str_ci("path")
                    .or_else(|| entry.as_str());
                if let Some(p) = path_str {
                    let candidate = PathBuf::from(p).join("steamapps");
                    if candidate.is_dir() && !libs.contains(&candidate) {
                        libs.push(candidate);
                    }
                }
            }
        }
    }
    libs
}

fn resolve_steam_art(steam_root: &Path, app_id: &str) -> (String, String, String) {
    let cache = steam_root.join("appcache").join("librarycache");
    let nested = cache.join(app_id);

    let local_cover = [
        nested.join("library_600x900.jpg"),
        nested.join("library_capsule.jpg"),
        cache.join(format!("{app_id}_library_600x900.jpg")),
    ]
    .into_iter()
    .find(|p| p.is_file());

    let local_hero = [
        nested.join("library_hero.jpg"),
        cache.join(format!("{app_id}_library_hero.jpg")),
    ]
    .into_iter()
    .find(|p| p.is_file());

    let local_logo = [
        nested.join("logo.png"),
        cache.join(format!("{app_id}_logo.png")),
    ]
    .into_iter()
    .find(|p| p.is_file());

    let cover = local_cover
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| {
            format!(
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_600x900.jpg"
            )
        });
    let hero = local_hero
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| {
            format!(
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{app_id}/library_hero.jpg"
            )
        });
    let logo = local_logo
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| {
            format!(
                "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{app_id}/logo.png"
            )
        });

    (cover, hero, logo)
}

fn is_tool_or_runtime(app_id: &str, name: &str) -> bool {
    if IGNORED_STEAM_APP_IDS.contains(&app_id) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    lower.starts_with("proton ")
        || lower.starts_with("steam linux runtime")
        || lower.contains("steamworks common redistributables")
}

#[derive(Deserialize)]
struct OwnedGamesEnvelope {
    response: Option<OwnedGamesResponse>,
}

#[derive(Deserialize)]
struct OwnedGamesResponse {
    games: Option<Vec<OwnedSteamGame>>,
}

#[derive(Deserialize)]
struct OwnedSteamGame {
    appid: u64,
    name: Option<String>,
    playtime_forever: Option<i64>,
    rtime_last_played: Option<i64>,
}

pub async fn sync_steam_library(db: &Database, settings: &AppSettings) -> Result<SyncSteamResult, String> {
    let roots = find_steam_roots(&settings.steam_path);
    let mut imported = 0usize;
    let mut updated = 0usize;
    let mut seen_app_ids: HashSet<String> = HashSet::new();

    for root in &roots {
        for lib in find_library_paths(root) {
            let Ok(entries) = std::fs::read_dir(&lib) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                    continue;
                }
                let Ok(content) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let parsed = parse_vdf(&content);
                let Some(state) = parsed.get_ci("AppState") else {
                    continue;
                };
                let Some(app_id) = state.get_str_ci("appid") else {
                    continue;
                };
                let Some(name) = state.get_str_ci("name") else {
                    continue;
                };
                if is_tool_or_runtime(app_id, name) {
                    continue;
                }

                let installdir_rel = state.get_str_ci("installdir").unwrap_or("");
                let full_install_dir = if !installdir_rel.is_empty() {
                    Some(
                        lib.join("common")
                            .join(installdir_rel)
                            .to_string_lossy()
                            .to_string(),
                    )
                } else {
                    None
                };

                let size_on_disk = state
                    .get_str_ci("SizeOnDisk")
                    .and_then(|s| s.parse::<i64>().ok());
                let last_played = state
                    .get_str_ci("LastPlayed")
                    .and_then(|s| s.parse::<i64>().ok())
                    .filter(|&v| v > 0);

                let (cover, hero, logo) = resolve_steam_art(root, app_id);
                let created = db.upsert_steam_game(
                    app_id,
                    name,
                    full_install_dir.as_deref(),
                    size_on_disk,
                    Some(&cover),
                    Some(&hero),
                    Some(&logo),
                    true,
                    None,
                    last_played,
                )?;

                if created {
                    imported += 1;
                } else {
                    updated += 1;
                }
                seen_app_ids.insert(app_id.to_string());
            }
        }
    }

    // Optional: fetch full owned library (including uninstalled games + accurate playtime)
    if !settings.steam_api_key.trim().is_empty() && !settings.steam_id.trim().is_empty() {
        let url = format!(
            "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={}&steamid={}&include_appinfo=true&include_played_free_games=true",
            settings.steam_api_key.trim(),
            settings.steam_id.trim()
        );
        if let Ok(resp) = reqwest::get(&url).await {
            if let Ok(env) = resp.json::<OwnedGamesEnvelope>().await {
                if let Some(games) = env.response.and_then(|r| r.games) {
                    let default_root = roots.first().cloned().unwrap_or_default();
                    for g in games {
                        let app_id = g.appid.to_string();
                        let name = g.name.unwrap_or_else(|| format!("Steam App {app_id}"));
                        if is_tool_or_runtime(&app_id, &name) {
                            continue;
                        }
                        let is_installed = seen_app_ids.contains(&app_id);
                        let playtime_sec = g.playtime_forever.map(|m| m * 60);
                        let last_played = g.rtime_last_played.filter(|&v| v > 0);
                        let (cover, hero, logo) = resolve_steam_art(&default_root, &app_id);
                        let created = db.upsert_steam_game(
                            &app_id,
                            &name,
                            None,
                            None,
                            Some(&cover),
                            Some(&hero),
                            Some(&logo),
                            is_installed,
                            playtime_sec,
                            last_played,
                        )?;
                        if created {
                            imported += 1;
                        } else if !is_installed {
                            updated += 1;
                        }
                        seen_app_ids.insert(app_id);
                    }
                }
            }
        }
    }

    Ok(SyncSteamResult {
        imported,
        updated,
        total_steam_games: seen_app_ids.len(),
    })
}
