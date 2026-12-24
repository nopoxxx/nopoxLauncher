use crate::models::{AppSettings, PrismInstance};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn find_prism_data_dirs(custom_dir: &str) -> Vec<PathBuf> {
    let mut dirs_found = Vec::new();
    if !custom_dir.trim().is_empty() {
        let p = PathBuf::from(custom_dir.trim());
        if p.exists() {
            dirs_found.push(p);
        }
    }
    if let Some(home) = dirs::home_dir() {
        for rel in [
            ".local/share/PrismLauncher",
            ".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher",
        ] {
            let p = home.join(rel);
            if p.exists() && !dirs_found.contains(&p) {
                dirs_found.push(p);
            }
        }
    }
    dirs_found
}

fn parse_simple_ini(content: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

fn parse_mmc_pack(path: &Path) -> (Option<String>, Option<String>, Option<String>) {
    let Ok(content) = std::fs::read_to_string(path) else {
        return (None, None, None);
    };
    let Ok(json) = serde_json::from_str::<Value>(&content) else {
        return (None, None, None);
    };
    let mut mc_ver = None;
    let mut loader_name = None;
    let mut loader_ver = None;

    if let Some(comps) = json.get("components").and_then(|c| c.as_array()) {
        for comp in comps {
            let uid = comp.get("uid").and_then(|u| u.as_str()).unwrap_or("");
            let ver = comp.get("version").and_then(|v| v.as_str()).map(str::to_string);
            match uid {
                "net.minecraft" => mc_ver = ver,
                "net.fabricmc.fabric-loader" => {
                    loader_name = Some("Fabric".to_string());
                    loader_ver = ver;
                }
                "org.quiltmc.quilt-loader" => {
                    loader_name = Some("Quilt".to_string());
                    loader_ver = ver;
                }
                "net.neoforged" => {
                    loader_name = Some("NeoForge".to_string());
                    loader_ver = ver;
                }
                "net.minecraftforge" => {
                    loader_name = Some("Forge".to_string());
                    loader_ver = ver;
                }
                _ => {}
            }
        }
    }
    (mc_ver, loader_name, loader_ver)
}

fn count_mods(instance_dir: &Path) -> usize {
    for rel in ["minecraft/mods", ".minecraft/mods"] {
        let mods_dir = instance_dir.join(rel);
        if mods_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&mods_dir) {
                return entries
                    .flatten()
                    .filter(|e| {
                        e.path()
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .map(|ext| ext.eq_ignore_ascii_case("jar"))
                            .unwrap_or(false)
                    })
                    .count();
            }
        }
    }
    0
}

fn resolve_icon_path(prism_root: &Path, icon_key: Option<&str>) -> Option<String> {
    let key = icon_key?;
    let icons_dir = prism_root.join("icons");
    for ext in ["png", "svg", "jpg", "jpeg", "webp"] {
        let p = icons_dir.join(format!("{key}.{ext}"));
        if p.is_file() {
            return Some(p.to_string_lossy().to_string());
        }
    }
    let exact = icons_dir.join(key);
    if exact.is_file() {
        return Some(exact.to_string_lossy().to_string());
    }
    None
}

fn calc_dir_size_shallow(path: &Path) -> u64 {
    let mut total = 0u64;
    for entry in walkdir::WalkDir::new(path).max_depth(3).into_iter().flatten() {
        if let Ok(m) = entry.metadata() {
            if m.is_file() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

pub fn list_prism_instances(settings: &AppSettings) -> Vec<PrismInstance> {
    let mut instances = Vec::new();
    for data_dir in find_prism_data_dirs(&settings.prism_data_dir) {
        let inst_root = data_dir.join("instances");
        let Ok(entries) = std::fs::read_dir(&inst_root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let cfg_path = path.join("instance.cfg");
            if !cfg_path.is_file() {
                continue;
            }
            let Some(id) = path.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
                continue;
            };
            let cfg = std::fs::read_to_string(&cfg_path)
                .map(|c| parse_simple_ini(&c))
                .unwrap_or_default();

            let name = cfg.get("name").cloned().unwrap_or_else(|| id.clone());
            let icon_key = cfg.get("iconKey").cloned();
            let icon_path = resolve_icon_path(&data_dir, icon_key.as_deref());
            let total_time_played_sec = cfg
                .get("totalTimePlayed")
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            let last_launch_time = cfg
                .get("lastLaunchTime")
                .and_then(|s| s.parse::<i64>().ok())
                .map(|ms| if ms > 10_000_000_000 { ms / 1000 } else { ms });

            let (mc_version, loader_name, loader_version) =
                parse_mmc_pack(&path.join("mmc-pack.json"));
            let mod_count = count_mods(&path);
            let disk_size_bytes = calc_dir_size_shallow(&path);

            instances.push(PrismInstance {
                id,
                name,
                path: path.to_string_lossy().to_string(),
                icon_path,
                icon_key,
                mc_version,
                loader_name,
                loader_version,
                mod_count,
                total_time_played_sec,
                last_launch_time,
                disk_size_bytes,
            });
        }
    }

    instances.sort_by(|a, b| {
        b.last_launch_time
            .unwrap_or(0)
            .cmp(&a.last_launch_time.unwrap_or(0))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    instances
}

pub fn build_prism_command(settings: &AppSettings) -> Result<(String, Vec<String>), String> {
    if !settings.prism_binary_path.trim().is_empty() {
        return Ok((settings.prism_binary_path.trim().to_string(), Vec::new()));
    }
    // Check native binary in PATH
    if Command::new("which")
        .arg("prismlauncher")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Ok(("prismlauncher".to_string(), Vec::new()));
    }
    // Fallback to Flatpak
    if Command::new("flatpak")
        .args(["info", "org.prismlauncher.PrismLauncher"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        return Ok((
            "flatpak".to_string(),
            vec!["run".to_string(), "org.prismlauncher.PrismLauncher".to_string()],
        ));
    }
    Err("PrismLauncher не найден (проверь PATH, Flatpak или укажи путь к бинарнику/AppImage в Настройках)".to_string())
}

pub fn launch_prism_instance(settings: &AppSettings, instance_id: &str) -> Result<u32, String> {
    let (bin, mut args) = build_prism_command(settings)?;
    args.push("--launch".to_string());
    args.push(instance_id.to_string());
    let child = Command::new(&bin)
        .args(&args)
        .spawn()
        .map_err(|e| format!("Failed to launch PrismLauncher ({bin}): {e}"))?;
    Ok(child.id())
}

pub fn show_prism_instance_settings(settings: &AppSettings, instance_id: &str) -> Result<(), String> {
    let (bin, mut args) = build_prism_command(settings)?;
    args.push("--show".to_string());
    args.push(instance_id.to_string());
    Command::new(&bin)
        .args(&args)
        .spawn()
        .map_err(|e| format!("Failed to open PrismLauncher settings ({bin}): {e}"))?;
    Ok(())
}
