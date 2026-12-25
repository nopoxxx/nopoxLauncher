use crate::db::Database;
use crate::models::{AddLocalGameInput, ExternalLauncherGame};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn normalize_title(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Scans installed third-party Linux game launchers (Lutris SQLite/YAML and Heroic JSON configs)
/// so the user can import existing games & prefixes cleanly without moving gigabytes of files.
pub fn scan_external_launchers(db: &Database) -> Result<Vec<ExternalLauncherGame>, String> {
    let existing = db.list_games().unwrap_or_default();
    let existing_titles: HashSet<String> =
        existing.iter().map(|g| normalize_title(&g.title)).collect();
    let existing_exes: HashSet<String> = existing
        .iter()
        .flat_map(|g| g.targets.iter())
        .filter_map(|t| t.exe_path.as_deref())
        .map(|p| p.trim().to_string())
        .collect();

    let mut found: Vec<ExternalLauncherGame> = Vec::new();
    let mut seen_keys: HashSet<String> = HashSet::new();

    if let Some(home) = dirs::home_dir() {
        scan_lutris(&home, &existing_titles, &existing_exes, &mut seen_keys, &mut found);
        scan_heroic(&home, &existing_titles, &existing_exes, &mut seen_keys, &mut found);
    }

    found.sort_by(|a, b| {
        a.already_in_library
            .cmp(&b.already_in_library)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    Ok(found)
}

fn scan_lutris(
    home: &Path,
    existing_titles: &HashSet<String>,
    existing_exes: &HashSet<String>,
    seen_keys: &mut HashSet<String>,
    out: &mut Vec<ExternalLauncherGame>,
) {
    let pga_db = home.join(".local/share/lutris/pga.db");
    if !pga_db.is_file() {
        return;
    }
    let Ok(conn) = Connection::open_with_flags(&pga_db, OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return;
    };
    let Ok(mut stmt) = conn.prepare(
        "SELECT name, runner, directory, configpath FROM games WHERE installed = 1",
    ) else {
        return;
    };

    let cfg_dir = home.join(".config/lutris/games");
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, Option<String>>(3)?,
        ))
    });

    if let Ok(iter) = rows {
        for r in iter.flatten() {
            let (Some(title), runner_opt, dir_opt, cfg_opt) = r else {
                continue;
            };
            let runner = runner_opt.unwrap_or_default().to_lowercase();
            if runner == "steam" {
                continue; // Steam is already synced natively
            }
            let mut exe_path: Option<String> = None;
            let mut wine_prefix: Option<String> = None;
            let mut working_dir: Option<String> = dir_opt.filter(|s| !s.trim().is_empty());

            if let Some(cfg_name) = cfg_opt.filter(|s| !s.trim().is_empty()) {
                let yml_path = cfg_dir.join(format!("{cfg_name}.yml"));
                if let Ok(text) = std::fs::read_to_string(&yml_path) {
                    for line in text.lines() {
                        let trimmed = line.trim();
                        if let Some(v) = trimmed.strip_prefix("exe:") {
                            let val = v.trim().trim_matches(|c| c == '\'' || c == '"');
                            if !val.is_empty() {
                                exe_path = Some(val.to_string());
                            }
                        } else if let Some(v) = trimmed.strip_prefix("prefix:") {
                            let val = v.trim().trim_matches(|c| c == '\'' || c == '"');
                            if !val.is_empty() {
                                wine_prefix = Some(val.to_string());
                            }
                        } else if let Some(v) = trimmed.strip_prefix("working_dir:") {
                            let val = v.trim().trim_matches(|c| c == '\'' || c == '"');
                            if !val.is_empty() && working_dir.is_none() {
                                working_dir = Some(val.to_string());
                            }
                        }
                    }
                }
            }

            let Some(exe) = exe_path.filter(|p| Path::new(p).exists()) else {
                continue;
            };
            let runner_type = if runner.contains("wine") || exe.to_lowercase().ends_with(".exe") {
                "umu".to_string()
            } else {
                "native".to_string()
            };

            let key = format!("lutris:{}", exe);
            if !seen_keys.insert(key) {
                continue;
            }
            let already = existing_titles.contains(&normalize_title(&title))
                || existing_exes.contains(&exe);

            out.push(ExternalLauncherGame {
                source: "lutris".to_string(),
                title,
                runner_type,
                exe_path: exe,
                install_dir: working_dir,
                wine_prefix,
                already_in_library: already,
            });
        }
    }
}

fn scan_heroic(
    home: &Path,
    existing_titles: &HashSet<String>,
    existing_exes: &HashSet<String>,
    seen_keys: &mut HashSet<String>,
    out: &mut Vec<ExternalLauncherGame>,
) {
    let heroic_roots = [
        home.join(".config/heroic"),
        home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
    ];

    for root in heroic_roots {
        if !root.is_dir() {
            continue;
        }
        let games_cfg_dir = root.join("GamesConfig");
        let read_prefix = |app_name: &str| -> Option<String> {
            let p = games_cfg_dir.join(format!("{app_name}.json"));
            let raw = std::fs::read_to_string(&p).ok()?;
            let val: Value = serde_json::from_str(&raw).ok()?;
            val.get(app_name)
                .and_then(|o| o.get("winePrefix"))
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
        };

        // 1. Sideloaded apps
        if let Ok(raw) = std::fs::read_to_string(root.join("sideload_apps/library.json")) {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                if let Some(arr) = val.get("games").and_then(|g| g.as_array()) {
                    for g in arr {
                        let Some(title) = g.get("title").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        let app_name = g.get("app_name").and_then(|v| v.as_str()).unwrap_or("");
                        let exe = g
                            .get("install")
                            .and_then(|i| i.get("executable"))
                            .and_then(|v| v.as_str())
                            .map(str::to_string);
                        let Some(exe) = exe.filter(|p| Path::new(p).exists()) else {
                            continue;
                        };
                        let key = format!("heroic:{exe}");
                        if !seen_keys.insert(key) {
                            continue;
                        }
                        let is_win = exe.to_lowercase().ends_with(".exe");
                        let already = existing_titles.contains(&normalize_title(title))
                            || existing_exes.contains(&exe);
                        out.push(ExternalLauncherGame {
                            source: "heroic".to_string(),
                            title: title.to_string(),
                            runner_type: if is_win { "umu" } else { "native" }.to_string(),
                            exe_path: exe.clone(),
                            install_dir: Path::new(&exe)
                                .parent()
                                .map(|p| p.to_string_lossy().to_string()),
                            wine_prefix: read_prefix(app_name),
                            already_in_library: already,
                        });
                    }
                }
            }
        }

        // 2. Legendary (Epic) installed games
        if let Ok(raw) =
            std::fs::read_to_string(root.join("legendaryConfig/legendary/installed.json"))
        {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                if let Some(obj) = val.as_object() {
                    for (app_name, entry) in obj {
                        let Some(title) = entry.get("title").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        let Some(install_path) =
                            entry.get("install_path").and_then(|v| v.as_str())
                        else {
                            continue;
                        };
                        let exe_rel = entry
                            .get("executable")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        if exe_rel.is_empty() {
                            continue;
                        }
                        let full_exe = PathBuf::from(install_path).join(exe_rel);
                        if !full_exe.is_file() {
                            continue;
                        }
                        let exe_str = full_exe.to_string_lossy().to_string();
                        let key = format!("heroic:{exe_str}");
                        if !seen_keys.insert(key) {
                            continue;
                        }
                        let already = existing_titles.contains(&normalize_title(title))
                            || existing_exes.contains(&exe_str);
                        out.push(ExternalLauncherGame {
                            source: "heroic".to_string(),
                            title: title.to_string(),
                            runner_type: if exe_str.to_lowercase().ends_with(".exe") {
                                "umu"
                            } else {
                                "native"
                            }
                            .to_string(),
                            exe_path: exe_str,
                            install_dir: Some(install_path.to_string()),
                            wine_prefix: read_prefix(app_name),
                            already_in_library: already,
                        });
                    }
                }
            }
        }
    }
}

pub fn import_external_games(
    db: &Database,
    items: &[ExternalLauncherGame],
) -> Result<usize, String> {
    let mut imported = 0usize;
    for item in items {
        let input = AddLocalGameInput {
            title: item.title.clone(),
            steam_app_id: None,
            runner_type: item.runner_type.clone(),
            exe_path: item.exe_path.clone(),
            install_dir: item.install_dir.clone(),
            wine_prefix: item.wine_prefix.clone(),
            proton_version: None,
            use_gamemode: true,
            label: Some(format!(
                "{} ({})",
                if item.runner_type == "umu" {
                    "Proton / Wine"
                } else {
                    "Native Linux"
                },
                item.source
            )),
            cover_path: None,
            hero_path: None,
        };
        db.add_local_game(&input)?;
        imported += 1;
    }
    Ok(imported)
}
