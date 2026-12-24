use crate::db::Database;
use crate::models::DiskLibraryInfo;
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
