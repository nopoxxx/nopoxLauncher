use crate::models::{InstalledProton, ProtonDownloadProgress, ProtonRelease};
use serde::Deserialize;
use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Emitter};

fn compat_tools_dir() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".local/share/Steam/compatibilitytools.d")
}

fn custom_runners_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("nopox-launcher/runners")
}

fn shallow_size(path: &Path) -> u64 {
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

pub fn list_installed_protons() -> Vec<InstalledProton> {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let dirs_to_scan: Vec<(PathBuf, &str, bool)> = vec![
        (compat_tools_dir(), "user", true),
        (home.join(".steam/root/compatibilitytools.d"), "user", true),
        (
            home.join(".var/app/com.valvesoftware.Steam/data/Steam/compatibilitytools.d"),
            "flatpak",
            true,
        ),
        (custom_runners_dir(), "custom", true),
        (PathBuf::from("/usr/share/steam/compatibilitytools.d"), "system", false),
        (
            PathBuf::from("/usr/local/share/steam/compatibilitytools.d"),
            "system",
            false,
        ),
        (home.join(".local/share/Steam/steamapps/common"), "steam", false),
    ];

    let mut out = Vec::new();
    let mut seen_canon: HashSet<PathBuf> = HashSet::new();

    for (root, source, removable) in dirs_to_scan {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let canon = path.canonicalize().unwrap_or_else(|_| path.clone());
            if !seen_canon.insert(canon) {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            let is_proton_or_wine = path.join("proton").is_file()
                || path.join("compatibilitytool.vdf").is_file()
                || path.join("files/bin/wine").is_file()
                || path.join("bin/wine").is_file()
                || lower.contains("proton")
                || lower.contains("wine-ge");
            if !is_proton_or_wine {
                continue;
            }
            out.push(InstalledProton {
                name: name.to_string(),
                path: path.to_string_lossy().to_string(),
                source: source.to_string(),
                removable,
                size_bytes: shallow_size(&path),
            });
        }
    }

    out.sort_by(|a, b| b.name.cmp(&a.name));
    out
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    name: Option<String>,
    published_at: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

fn is_supported_archive(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    (l.ends_with(".tar.gz") || l.ends_with(".tar.xz") || l.ends_with(".tar.zst"))
        && !l.contains("sha512")
        && !l.contains("debug")
}

fn pick_best_asset(flavor: &str, assets: Vec<GhAsset>) -> Option<GhAsset> {
    let archives: Vec<GhAsset> = assets
        .into_iter()
        .filter(|a| is_supported_archive(&a.name))
        .collect();
    if archives.is_empty() {
        return None;
    }

    if flavor == "proton-cachyos" {
        // Prefer x86_64 SLR build (standard for Steam/umu), avoid arm64 / v3-only mismatch unless fallback
        if let Some(a) = archives.iter().find(|a| {
            let l = a.name.to_ascii_lowercase();
            l.contains("slr") && l.contains("x86_64") && !l.contains("v3") && !l.contains("v4")
        }) {
            return Some(GhAsset {
                name: a.name.clone(),
                browser_download_url: a.browser_download_url.clone(),
                size: a.size,
            });
        }
        if let Some(a) = archives.iter().find(|a| {
            let l = a.name.to_ascii_lowercase();
            l.contains("slr") && !l.contains("arm64")
        }) {
            return Some(GhAsset {
                name: a.name.clone(),
                browser_download_url: a.browser_download_url.clone(),
                size: a.size,
            });
        }
    }

    archives.into_iter().next()
}

pub async fn fetch_proton_releases(flavor: &str) -> Result<Vec<ProtonRelease>, String> {
    let repo = match flavor {
        "ge-proton" => "GloriousEggroll/proton-ge-custom",
        "proton-cachyos" => "CachyOS/proton-cachyos",
        "proton-em" => "Etaash-mathamsetty/Proton",
        "wine-ge" => "GloriousEggroll/wine-ge-custom",
        other => return Err(format!("Неизвестный тип сборки Proton: {other}")),
    };

    let installed_names: Vec<String> = list_installed_protons()
        .into_iter()
        .map(|p| p.name.to_lowercase())
        .collect();

    let client = reqwest::Client::builder()
        .user_agent("nopoxLauncher/0.2")
        .build()
        .map_err(|e| e.to_string())?;

    let url = format!("https://api.github.com/repos/{repo}/releases?per_page=15");
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("GitHub API error: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API ({repo}) вернул статус {}", resp.status()));
    }

    let releases: Vec<GhRelease> = resp.json().await.map_err(|e| e.to_string())?;
    let mut out = Vec::new();

    for rel in releases {
        let Some(asset) = pick_best_asset(flavor, rel.assets) else {
            continue;
        };
        let asset_stem = asset
            .name
            .trim_end_matches(".tar.gz")
            .trim_end_matches(".tar.xz")
            .trim_end_matches(".tar.zst")
            .to_lowercase();
        let tag_lower = rel.tag_name.to_lowercase();
        let installed = installed_names
            .iter()
            .any(|n| n == &tag_lower || n == &asset_stem);

        out.push(ProtonRelease {
            tag_name: rel.tag_name.clone(),
            name: rel.name.unwrap_or_else(|| asset.name.clone()),
            published_at: rel.published_at.unwrap_or_default(),
            download_url: asset.browser_download_url,
            size_bytes: asset.size,
            installed,
        });
    }

    Ok(out)
}

pub async fn install_ge_proton(
    app: AppHandle,
    tag_name: String,
    download_url: String,
) -> Result<String, String> {
    let target_dir = compat_tools_dir();
    std::fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;

    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("nopox-launcher/downloads");
    std::fs::create_dir_all(&cache_dir).map_err(|e| e.to_string())?;

    let ext = if download_url.ends_with(".tar.xz") {
        "tar.xz"
    } else if download_url.ends_with(".tar.zst") {
        "tar.zst"
    } else {
        "tar.gz"
    };
    let archive_path = cache_dir.join(format!("{tag_name}.{ext}"));

    let client = reqwest::Client::builder()
        .user_agent("nopoxLauncher/0.2")
        .build()
        .map_err(|e| e.to_string())?;

    let mut resp = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status()));
    }

    let total_bytes = resp.content_length().unwrap_or(0);
    let mut file = std::fs::File::create(&archive_path).map_err(|e| e.to_string())?;
    let mut downloaded: u64 = 0;
    let mut last_emit: u64 = 0;

    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        downloaded += chunk.len() as u64;
        if downloaded - last_emit >= 1_048_576 || downloaded == total_bytes {
            last_emit = downloaded;
            let _ = app.emit(
                "proton:download-progress",
                ProtonDownloadProgress {
                    tag_name: tag_name.clone(),
                    stage: "downloading".to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    message: None,
                },
            );
        }
    }
    drop(file);

    let _ = app.emit(
        "proton:download-progress",
        ProtonDownloadProgress {
            tag_name: tag_name.clone(),
            stage: "extracting".to_string(),
            downloaded_bytes: total_bytes,
            total_bytes,
            message: None,
        },
    );

    // GNU tar `-xf` auto-detects gzip, xz, and zstd compression transparently
    let status = Command::new("tar")
        .arg("-xf")
        .arg(&archive_path)
        .arg("-C")
        .arg(&target_dir)
        .status()
        .map_err(|e| format!("tar extraction failed: {e}"))?;

    let _ = std::fs::remove_file(&archive_path);

    if !status.success() {
        let msg = "Ошибка распаковки архива Proton".to_string();
        let _ = app.emit(
            "proton:download-progress",
            ProtonDownloadProgress {
                tag_name: tag_name.clone(),
                stage: "error".to_string(),
                downloaded_bytes: 0,
                total_bytes,
                message: Some(msg.clone()),
            },
        );
        return Err(msg);
    }

    let _ = app.emit(
        "proton:download-progress",
        ProtonDownloadProgress {
            tag_name: tag_name.clone(),
            stage: "done".to_string(),
            downloaded_bytes: total_bytes,
            total_bytes,
            message: None,
        },
    );

    Ok(target_dir.join(&tag_name).to_string_lossy().to_string())
}

pub fn remove_installed_proton(path: &str) -> Result<(), String> {
    let target = PathBuf::from(path)
        .canonicalize()
        .map_err(|e| format!("Путь не найден: {e}"))?;

    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let allowed_roots: Vec<PathBuf> = [
        compat_tools_dir(),
        home.join(".steam/root/compatibilitytools.d"),
        home.join(".var/app/com.valvesoftware.Steam/data/Steam/compatibilitytools.d"),
        custom_runners_dir(),
    ]
    .into_iter()
    .filter_map(|p| p.canonicalize().ok())
    .collect();

    if !allowed_roots.iter().any(|r| target.starts_with(r) && target != *r) {
        return Err("Системные версии (из /usr/share) удаляются через pacman, а не из лаунчера".to_string());
    }

    std::fs::remove_dir_all(&target).map_err(|e| format!("Ошибка удаления: {e}"))?;
    Ok(())
}
