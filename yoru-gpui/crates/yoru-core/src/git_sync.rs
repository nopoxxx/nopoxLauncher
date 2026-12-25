use crate::backups;
use crate::db::Database;
use crate::models::{AppSettings, Collection, GitSyncStatus, LaunchPreset, PlaySession};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

// Keep individual files well under GitHub's 100 MB hard file limit
const MAX_GIT_SAVE_BYTES: u64 = 45 * 1024 * 1024;

pub fn sync_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nopox-launcher/sync")
}

fn local_saves_root() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nopox-launcher/save-backups")
}

#[derive(Serialize, Deserialize)]
struct SyncBundle {
    presets: Vec<LaunchPreset>,
    collections: Vec<Collection>,
    sessions: Vec<PlaySession>,
    unlocks: Vec<(String, String, i64, String)>,
}

fn run_git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git failed: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        Err(if !stderr.is_empty() { stderr } else { stdout })
    }
}

fn copy_entry(src: &Path, dst: &Path) {
    if src.is_dir() {
        let _ = Command::new("cp").arg("-a").arg(src).arg(dst).status();
    } else if src.is_file() {
        if let Some(parent) = dst.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::copy(src, dst);
    }
}

pub fn export_snapshot(db: &Database) -> Result<(), String> {
    let dir = sync_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    // 1. Export settings (keep secrets when git_sync_include_secrets is true for private repos)
    let mut settings: AppSettings = db.get_settings()?;
    let include_saves = settings.git_sync_include_saves;
    if !settings.git_sync_include_secrets {
        settings.steam_api_key.clear();
        settings.steamgriddb_api_key.clear();
    }
    std::fs::write(
        dir.join("settings.json"),
        serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    // 2. Export presets, collections, sessions & unlocks
    let bundle = SyncBundle {
        presets: db.list_presets()?,
        collections: db.list_collections()?,
        sessions: db.list_play_sessions(None)?,
        unlocks: db.list_all_unlocks()?,
    };
    std::fs::write(
        dir.join("state.json"),
        serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    // 3. Export games manifest
    let games = db.list_games()?;
    std::fs::write(
        dir.join("games_manifest.json"),
        serde_json::to_string_pretty(&games).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    // 4. Optional: sync latest save backup per game (<= 45 MB per backup to stay GitHub-safe)
    let sync_saves_dir = dir.join("saves");
    if include_saves {
        let _ = std::fs::create_dir_all(&sync_saves_dir);
        for g in &games {
            let bks = backups::list_save_backups(&g.id);
            let Some(latest) = bks.first() else {
                continue;
            };
            if latest.size_bytes == 0 || latest.size_bytes > MAX_GIT_SAVE_BYTES {
                continue;
            }
            let game_sync_dir = sync_saves_dir.join(&g.id);
            let dst = game_sync_dir.join(&latest.id);
            if !dst.exists() {
                // Keep only the latest backup per game inside Git to avoid repo bloat
                let _ = std::fs::remove_dir_all(&game_sync_dir);
                let _ = std::fs::create_dir_all(&game_sync_dir);
                copy_entry(Path::new(&latest.path), &dst);
            }
        }
    }

    Ok(())
}

fn import_snapshot(db: &Database) -> Result<(), String> {
    let dir = sync_dir();

    // 1. Restore API keys / settings from private repo if missing locally
    if let Ok(content) = std::fs::read_to_string(dir.join("settings.json")) {
        if let Ok(remote_settings) = serde_json::from_str::<AppSettings>(&content) {
            if let Ok(mut local) = db.get_settings() {
                let mut changed = false;
                if local.steam_api_key.is_empty() && !remote_settings.steam_api_key.is_empty() {
                    local.steam_api_key = remote_settings.steam_api_key;
                    changed = true;
                }
                if local.steam_id.is_empty() && !remote_settings.steam_id.is_empty() {
                    local.steam_id = remote_settings.steam_id;
                    changed = true;
                }
                if local.steamgriddb_api_key.is_empty()
                    && !remote_settings.steamgriddb_api_key.is_empty()
                {
                    local.steamgriddb_api_key = remote_settings.steamgriddb_api_key;
                    changed = true;
                }
                if changed {
                    let _ = db.save_settings(&local);
                }
            }
        }
    }

    // 2. Union-merge presets, collections, and achievements
    let state_path = dir.join("state.json");
    if let Ok(content) = std::fs::read_to_string(&state_path) {
        if let Ok(bundle) = serde_json::from_str::<SyncBundle>(&content) {
            for p in bundle.presets {
                let _ = db.save_preset(&crate::models::SavePresetInput {
                    id: Some(p.id),
                    name: p.name,
                    env_vars: p.env_vars,
                    dll_overrides: p.dll_overrides,
                    use_gamemode: p.use_gamemode,
                    proton_version: p.proton_version,
                });
            }
            for c in bundle.collections {
                let _ = db.create_collection(&c.name, c.icon.as_deref(), c.filter_json.as_deref());
            }
            for (gid, api_name, ts, source) in bundle.unlocks {
                let _ = db.record_achievement_unlock(&gid, &api_name, ts, &source, None);
            }
        }
    }

    // 3. Pull any remote save backups into local save-backups dir so they're 1-click restorable
    let sync_saves_dir = dir.join("saves");
    if sync_saves_dir.is_dir() {
        if let Ok(game_dirs) = std::fs::read_dir(&sync_saves_dir) {
            for gdir in game_dirs.flatten() {
                let gpath = gdir.path();
                if !gpath.is_dir() {
                    continue;
                }
                let Some(gid) = gpath.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let local_game_dir = local_saves_root().join(gid);
                let _ = std::fs::create_dir_all(&local_game_dir);
                if let Ok(entries) = std::fs::read_dir(&gpath) {
                    for entry in entries.flatten() {
                        let src = entry.path();
                        if let Some(name) = src.file_name() {
                            let dst = local_game_dir.join(name);
                            if !dst.exists() {
                                copy_entry(&src, &dst);
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

pub fn git_sync_status(configured_url: &str) -> GitSyncStatus {
    let dir = sync_dir();
    let initialized = dir.join(".git").is_dir();
    if !initialized {
        return GitSyncStatus {
            initialized: false,
            sync_dir: dir.to_string_lossy().to_string(),
            remote_url: configured_url.to_string(),
            last_commit: None,
            dirty: false,
        };
    }
    let remote_url = run_git(&dir, &["remote", "get-url", "origin"])
        .unwrap_or_else(|_| configured_url.to_string());
    let last_commit = run_git(&dir, &["log", "-1", "--format=%h • %ci • %s"]).ok();
    let dirty = run_git(&dir, &["status", "--porcelain"])
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    GitSyncStatus {
        initialized: true,
        sync_dir: dir.to_string_lossy().to_string(),
        remote_url,
        last_commit,
        dirty,
    }
}

pub fn git_sync_init(db: &Database, repo_url: &str) -> Result<GitSyncStatus, String> {
    let url = repo_url.trim();
    if url.is_empty() {
        return Err("Укажи URL приватного Git-репозитория (SSH или HTTPS)".to_string());
    }
    let dir = sync_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if !dir.join(".git").is_dir() {
        run_git(&dir, &["init", "-b", "main"])?;
    }
    if run_git(&dir, &["remote", "get-url", "origin"]).is_ok() {
        run_git(&dir, &["remote", "set-url", "origin", url])?;
    } else {
        run_git(&dir, &["remote", "add", "origin", url])?;
    }
    export_snapshot(db)?;
    Ok(git_sync_status(url))
}

pub fn git_sync_now(db: &Database, repo_url: &str) -> Result<GitSyncStatus, String> {
    let dir = sync_dir();
    if !dir.join(".git").is_dir() {
        git_sync_init(db, repo_url)?;
    }
    export_snapshot(db)?;

    let _ = run_git(&dir, &["pull", "--rebase", "--autostash", "origin", "main"]);
    let _ = import_snapshot(db);
    export_snapshot(db)?;

    run_git(&dir, &["add", "-A"])?;
    let status = run_git(&dir, &["status", "--porcelain"]).unwrap_or_default();
    if !status.is_empty() {
        let msg = format!(
            "nopoxLauncher sync {}",
            chrono::Utc::now().format("%Y-%m-%d %H:%M UTC")
        );
        run_git(&dir, &["commit", "-m", &msg])?;
    }
    run_git(&dir, &["push", "-u", "origin", "HEAD"])?;
    Ok(git_sync_status(repo_url))
}

/// Pulls latest commits from the private Git sync repository and imports any newer save backups
/// into `~/.local/share/nopox-launcher/save-backups/`, returning how many save archives were pulled.
pub fn git_sync_pull_saves(db: &Database, repo_url: &str) -> Result<usize, String> {
    let dir = sync_dir();
    if !dir.join(".git").is_dir() {
        git_sync_init(db, repo_url)?;
    }

    run_git(&dir, &["pull", "--rebase", "--autostash", "origin", "main"])
        .or_else(|_| run_git(&dir, &["pull", "--rebase", "--autostash"]))?;

    let mut pulled = 0usize;
    let sync_saves_dir = dir.join("saves");
    if sync_saves_dir.is_dir() {
        if let Ok(game_dirs) = std::fs::read_dir(&sync_saves_dir) {
            for gdir in game_dirs.flatten() {
                let gpath = gdir.path();
                if !gpath.is_dir() {
                    continue;
                }
                let Some(gid) = gpath.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                let local_game_dir = local_saves_root().join(gid);
                let _ = std::fs::create_dir_all(&local_game_dir);
                if let Ok(entries) = std::fs::read_dir(&gpath) {
                    for entry in entries.flatten() {
                        let src = entry.path();
                        if let Some(name) = src.file_name() {
                            let dst = local_game_dir.join(name);
                            if !dst.exists() {
                                copy_entry(&src, &dst);
                                pulled += 1;
                            }
                        }
                    }
                }
            }
        }
    }

    let _ = import_snapshot(db);
    Ok(pulled)
}

/// Non-blocking auto-push triggered after game exit when `git_sync_auto_push_saves` is enabled.
pub fn maybe_auto_push_saves_async(db: std::sync::Arc<Database>) {
    std::thread::spawn(move || {
        let Ok(settings) = db.get_settings() else {
            return;
        };
        if !settings.git_sync_auto_push_saves || settings.git_sync_repo_url.trim().is_empty() {
            return;
        }
        let _ = git_sync_now(&db, &settings.git_sync_repo_url);
    });
}
