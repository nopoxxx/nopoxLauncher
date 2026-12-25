use crate::db::Database;
use crate::models::{DiskLibraryInfo, GameStorageItem, OrphanedPrefix, StorageBreakdown};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(path)
}

fn df_stats(path: &Path) -> (u64, u64) {
    let probe = if path.exists() {
        path.to_path_buf()
    } else {
        path.ancestors()
            .find(|a| a.exists())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("/"))
    };
    let Ok(out) = Command::new("df")
        .args(["-B1", "--output=size,avail"])
        .arg(&probe)
        .output()
    else {
        return (0, 0);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    if let Some(line) = text.lines().nth(1) {
        let mut parts = line.split_whitespace();
        let total = parts
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let free = parts
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        return (total, free);
    }
    (0, 0)
}

pub fn list_library_disks(paths: &[String]) -> Vec<DiskLibraryInfo> {
    let mut out = Vec::new();
    for raw in paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let p = expand_tilde(trimmed);
        let (total_bytes, free_bytes) = df_stats(&p);
        out.push(DiskLibraryInfo {
            path: p.to_string_lossy().to_string(),
            exists: p.is_dir(),
            total_bytes,
            free_bytes,
        });
    }
    out
}

/// Moves a game launch target's installation folder to a different disk/library directory,
/// updates `install_dir` and `exe_path` in SQLite, and removes the old copy only after verifying copy success.
pub fn move_game_target_to_disk(
    db: &Database,
    game_id: &str,
    target_id: &str,
    dest_root: &str,
) -> Result<String, String> {
    let game = db
        .get_game(game_id)?
        .ok_or_else(|| "Игра не найдена".to_string())?;
    let target = game
        .targets
        .iter()
        .find(|t| t.id == target_id)
        .ok_or_else(|| "Цель запуска не найдена".to_string())?;

    if target.runner_type == "steam" {
        return Err("Steam-игры безопаснее переносить через Steam → Свойства → Установленные файлы".to_string());
    }

    let src_dir = target
        .install_dir
        .as_deref()
        .map(PathBuf::from)
        .ok_or_else(|| "У этой игры не указана папка установки".to_string())?;
    if !src_dir.is_dir() {
        return Err("Исходная папка игры не найдена на диске".to_string());
    }

    let folder_name = src_dir
        .file_name()
        .ok_or_else(|| "Некорректный путь папки игры".to_string())?;
    let dest_root_path = expand_tilde(dest_root.trim());
    std::fs::create_dir_all(&dest_root_path)
        .map_err(|e| format!("Не удалось создать целевую папку: {e}"))?;

    let dst_dir = dest_root_path.join(folder_name);
    if dst_dir == src_dir {
        return Err("Игра уже находится в этой папке".to_string());
    }
    if dst_dir.exists() {
        return Err(format!(
            "Целевая папка уже существует: {}",
            dst_dir.to_string_lossy()
        ));
    }

    // Copy preserving attributes/symlinks
    let status = Command::new("cp")
        .arg("-a")
        .arg(&src_dir)
        .arg(&dst_dir)
        .status()
        .map_err(|e| format!("Ошибка копирования: {e}"))?;
    if !status.success() || !dst_dir.is_dir() {
        let _ = std::fs::remove_dir_all(&dst_dir);
        return Err("Не удалось скопировать файлы игры на другой диск".to_string());
    }

    // Compute updated exe_path relative to install_dir
    let new_exe = target.exe_path.as_deref().map(|exe| {
        let ep = Path::new(exe);
        if let Ok(rel) = ep.strip_prefix(&src_dir) {
            dst_dir.join(rel).to_string_lossy().to_string()
        } else {
            exe.to_string()
        }
    });

    let dst_str = dst_dir.to_string_lossy().to_string();
    db.update_target_paths(target_id, &dst_str, new_exe.as_deref())?;

    // Remove old copy after DB is safely updated
    let _ = std::fs::remove_dir_all(&src_dir);
    Ok(dst_str)
}

fn dir_size_bytes(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    let mut total: u64 = 0;
    for entry in walkdir::WalkDir::new(path).into_iter().flatten() {
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

/// Computes full storage breakdown (games, prefixes, shaders, save backups) and detects
/// orphaned Wine prefixes inside `~/.local/share/nopox-launcher/prefixes/` not linked to any game.
pub fn analyze_storage(db: &Database) -> Result<StorageBreakdown, String> {
    let games = db.list_games()?;
    let data_dir = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nopox-launcher");
    let prefixes_root = data_dir.join("prefixes");
    let backups_root = data_dir.join("backups");
    let shaders_root = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nopox-launcher")
        .join("shaders");

    let mut active_prefixes: HashSet<PathBuf> = HashSet::new();
    let mut games_bytes: u64 = 0;
    let mut prefixes_bytes: u64 = 0;
    let mut counted_prefixes: HashSet<PathBuf> = HashSet::new();
    let mut per_game: Vec<GameStorageItem> = Vec::new();

    for g in &games {
        let mut g_size: u64 = 0;
        let mut p_size: u64 = 0;
        for t in &g.targets {
            if let Some(sz) = t.disk_size_bytes.filter(|&v| v > 0) {
                g_size = g_size.max(sz as u64);
            }
            if let Some(ref pfx) = t.wine_prefix {
                let p = expand_tilde(pfx.trim());
                let canon = p.canonicalize().unwrap_or(p.clone());
                active_prefixes.insert(canon.clone());
                if p.is_dir() && counted_prefixes.insert(canon) {
                    let sz = dir_size_bytes(&p);
                    p_size = p_size.saturating_add(sz);
                    prefixes_bytes = prefixes_bytes.saturating_add(sz);
                }
            }
        }
        let sh_dir = shaders_root.join(&g.id);
        let sh_size = dir_size_bytes(&sh_dir);

        games_bytes = games_bytes.saturating_add(g_size);
        if g_size > 0 || p_size > 0 || sh_size > 0 {
            per_game.push(GameStorageItem {
                game_id: g.id.clone(),
                title: g.title.clone(),
                game_bytes: g_size,
                prefix_bytes: p_size,
                shader_bytes: sh_size,
            });
        }
    }

    // Detect orphaned prefixes in managed prefixes directory
    let mut orphaned_prefixes: Vec<OrphanedPrefix> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&prefixes_root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
            if !active_prefixes.contains(&canon) {
                let sz = dir_size_bytes(&path);
                if counted_prefixes.insert(canon) {
                    prefixes_bytes = prefixes_bytes.saturating_add(sz);
                }
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "unknown".to_string());
                orphaned_prefixes.push(OrphanedPrefix {
                    name,
                    path: path.to_string_lossy().to_string(),
                    size_bytes: sz,
                });
            }
        }
    }
    orphaned_prefixes.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));

    let shaders_bytes = dir_size_bytes(&shaders_root);
    let backups_bytes = dir_size_bytes(&backups_root);

    per_game.sort_by(|a, b| {
        let ta = a.game_bytes + a.prefix_bytes + a.shader_bytes;
        let tb = b.game_bytes + b.prefix_bytes + b.shader_bytes;
        tb.cmp(&ta)
    });
    per_game.truncate(15);

    let total_bytes = games_bytes
        .saturating_add(prefixes_bytes)
        .saturating_add(shaders_bytes)
        .saturating_add(backups_bytes);

    Ok(StorageBreakdown {
        games_bytes,
        prefixes_bytes,
        shaders_bytes,
        backups_bytes,
        total_bytes,
        orphaned_prefixes,
        top_games: per_game,
    })
}

/// Safely removes an orphaned prefix ONLY inside `~/.local/share/nopox-launcher/prefixes/`.
pub fn delete_orphaned_prefix(path: &str) -> Result<u64, String> {
    let prefixes_root = dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nopox-launcher")
        .join("prefixes");
    let root_canon = prefixes_root
        .canonicalize()
        .map_err(|_| "Папка префиксов не найдена".to_string())?;
    let target = PathBuf::from(path)
        .canonicalize()
        .map_err(|_| "Указанный префикс не найден".to_string())?;

    if !target.starts_with(&root_canon) || target == root_canon {
        return Err("Запрещено удалять папки вне каталога префиксов лаунчера".to_string());
    }
    let freed = dir_size_bytes(&target);
    std::fs::remove_dir_all(&target).map_err(|e| format!("Не удалось удалить префикс: {e}"))?;
    Ok(freed)
}
