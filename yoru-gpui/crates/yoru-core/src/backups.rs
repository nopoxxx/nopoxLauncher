use crate::models::{Game, SaveBackupEntry};
use std::path::{Path, PathBuf};
use std::process::Command;

fn backups_root(game_id: &str) -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nopox-launcher/save-backups")
        .join(game_id)
}

fn dir_or_file_size(path: &Path) -> u64 {
    if path.is_file() {
        return path.metadata().map(|m| m.len()).unwrap_or(0);
    }
    let mut total = 0u64;
    for entry in walkdir::WalkDir::new(path).into_iter().flatten() {
        if let Ok(m) = entry.metadata() {
            if m.is_file() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

fn has_ludusavi() -> bool {
    Command::new("which")
        .arg("ludusavi")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn list_save_backups(game_id: &str) -> Vec<SaveBackupEntry> {
    let root = backups_root(game_id);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let (ts, method) = if let Some((ts_str, rest)) = name.split_once('_') {
            let m = if rest.starts_with("ludusavi") {
                "ludusavi"
            } else {
                "prefix_tar"
            };
            (ts_str.parse::<i64>().unwrap_or(0), m.to_string())
        } else {
            (0, "prefix_tar".to_string())
        };
        out.push(SaveBackupEntry {
            id: name.to_string(),
            game_id: game_id.to_string(),
            created_at: ts,
            method,
            size_bytes: dir_or_file_size(&path),
            path: path.to_string_lossy().to_string(),
        });
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}

/// Performs a versioned save backup using Ludusavi CLI if available, otherwise archives the game's
/// Wine prefix user save directories (`AppData`, `Documents`, `Saved Games`) cleanly into `.tar.gz`.
pub fn backup_game_saves(game: &Game, keep_count: usize) -> Result<SaveBackupEntry, String> {
    let root = backups_root(&game.id);
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let ts = chrono::Utc::now().timestamp();

    let created = if has_ludusavi() {
        let id = format!("{ts}_ludusavi");
        let dst = root.join(&id);
        std::fs::create_dir_all(&dst).map_err(|e| e.to_string())?;
        let status = Command::new("ludusavi")
            .args(["backup", "--path"])
            .arg(&dst)
            .args(["--force", &game.title])
            .status()
            .map_err(|e| format!("Ludusavi failed: {e}"))?;
        if !status.success() {
            let _ = std::fs::remove_dir_all(&dst);
            return Err("Ludusavi не смог создать бэкап для этой игры".to_string());
        }
        SaveBackupEntry {
            id,
            game_id: game.id.clone(),
            created_at: ts,
            method: "ludusavi".to_string(),
            size_bytes: dir_or_file_size(&dst),
            path: dst.to_string_lossy().to_string(),
        }
    } else {
        // Fallback: tar.gz of Wine prefix steamuser saves (AppData / Documents / Saved Games)
        let prefix = game
            .targets
            .iter()
            .find_map(|t| t.wine_prefix.as_deref())
            .ok_or_else(|| {
                "Установи `ludusavi` (для Steam/нативных игр) или укажи Wine-префикс для авто-бэкапа сейвов".to_string()
            })?;

        let pfx = PathBuf::from(prefix);
        let user_root = [
            pfx.join("pfx/drive_c/users/steamuser"),
            pfx.join("drive_c/users/steamuser"),
        ]
        .into_iter()
        .find(|p| p.is_dir())
        .ok_or_else(|| "Папка пользователя в Wine-префиксе ещё не создана".to_string())?;

        let mut rel_targets = Vec::new();
        for sub in ["AppData", "Documents", "Saved Games"] {
            if user_root.join(sub).exists() {
                rel_targets.push(sub);
            }
        }
        if rel_targets.is_empty() {
            return Err("В префиксе не найдены папки сейвов (AppData/Documents/Saved Games)".to_string());
        }

        let id = format!("{ts}_prefix.tar.gz");
        let dst = root.join(&id);
        let mut cmd = Command::new("tar");
        cmd.arg("-czf").arg(&dst).arg("-C").arg(&user_root);
        for sub in rel_targets {
            cmd.arg(sub);
        }
        let status = cmd.status().map_err(|e| format!("tar backup failed: {e}"))?;
        if !status.success() {
            let _ = std::fs::remove_file(&dst);
            return Err("Не удалось заархивировать сейвы префикса".to_string());
        }
        SaveBackupEntry {
            id,
            game_id: game.id.clone(),
            created_at: ts,
            method: "prefix_tar".to_string(),
            size_bytes: dir_or_file_size(&dst),
            path: dst.to_string_lossy().to_string(),
        }
    };

    // Prune older versions beyond keep_count
    let keep = keep_count.max(1);
    let all = list_save_backups(&game.id);
    for old in all.into_iter().skip(keep) {
        let p = PathBuf::from(&old.path);
        if p.is_dir() {
            let _ = std::fs::remove_dir_all(&p);
        } else if p.is_file() {
            let _ = std::fs::remove_file(&p);
        }
    }

    Ok(created)
}

pub fn restore_save_backup(game: &Game, backup_id: &str) -> Result<(), String> {
    if backup_id.contains('/') || backup_id.contains("..") {
        return Err("Некорректный ID бэкапа".to_string());
    }
    let path = backups_root(&game.id).join(backup_id);
    if !path.exists() {
        return Err("Бэкап не найден".to_string());
    }
    if backup_id.contains("ludusavi") {
        let status = Command::new("ludusavi")
            .args(["restore", "--path"])
            .arg(&path)
            .args(["--force", &game.title])
            .status()
            .map_err(|e| format!("Ludusavi restore failed: {e}"))?;
        if !status.success() {
            return Err("Ludusavi не смог восстановить бэкап".to_string());
        }
        return Ok(());
    }

    let prefix = game
        .targets
        .iter()
        .find_map(|t| t.wine_prefix.as_deref())
        .ok_or_else(|| "Wine-префикс не найден".to_string())?;
    let pfx = PathBuf::from(prefix);
    let user_root = [
        pfx.join("pfx/drive_c/users/steamuser"),
        pfx.join("drive_c/users/steamuser"),
    ]
    .into_iter()
    .find(|p| p.is_dir())
    .unwrap_or_else(|| pfx.join("drive_c/users/steamuser"));
    let _ = std::fs::create_dir_all(&user_root);

    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&path)
        .arg("-C")
        .arg(&user_root)
        .status()
        .map_err(|e| format!("tar restore failed: {e}"))?;
    if !status.success() {
        return Err("Не удалось распаковать бэкап сейвов".to_string());
    }
    Ok(())
}

pub fn delete_save_backup(game_id: &str, backup_id: &str) -> Result<(), String> {
    if backup_id.contains('/') || backup_id.contains("..") {
        return Err("Некорректный ID бэкапа".to_string());
    }
    let path = backups_root(game_id).join(backup_id);
    if path.is_dir() {
        std::fs::remove_dir_all(&path).map_err(|e| e.to_string())?;
    } else if path.is_file() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}
