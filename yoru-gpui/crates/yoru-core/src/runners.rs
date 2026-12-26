use crate::backups;
use crate::db::Database;
use crate::discord_rpc::DiscordRpc;
use crate::events::{EventBus, YoruEvent};
use crate::models::{Game, GameLaunchTarget};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct RunningTracker {
    pub active_pids: Mutex<HashMap<String, u32>>,
    pub cancelled_until: Mutex<HashMap<String, std::time::Instant>>,
}

impl RunningTracker {
    pub fn list_running(&self) -> Vec<String> {
        self.active_pids
            .lock()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    }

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
}

pub fn shader_cache_dirs(game_id: &str) -> (PathBuf, PathBuf) {
    let base = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("yoru")
        .join("shaders")
        .join(game_id);
    (base.join("dxvk"), base.join("vkd3d"))
}

pub fn launch_game_target(
    events: EventBus,
    db: Arc<Database>,
    tracker: Arc<RunningTracker>,
    discord: Arc<DiscordRpc>,
    game: &Game,
    target: &GameLaunchTarget,
) -> Result<u32, String> {
    let settings = db.get_settings().unwrap_or_default();
    let game_id = game.id.clone();
    let game_title = game.title.clone();
    let target_id = target.id.clone();
    tracker.clear_cancelled(&game_id);
    db.mark_game_launched(&game_id)?;

    if settings.discord_rpc_enabled {
        let d_clone = discord.clone();
        let t_clone = game_title.clone();
        let detail = format!("Yoru ({})", target.runner_type);
        std::thread::spawn(move || d_clone.set_playing(&t_clone, &detail));
    }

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
            events.emit(YoruEvent::GameStateChanged {
                game_id: game_id.clone(),
                state: "running".to_string(),
            });

            let install_dir = target.install_dir.clone();
            let app_id_owned = app_id.to_string();
            let game_c = game.clone();
            let settings_c = settings.clone();
            std::thread::spawn(move || {
                let started = chrono::Utc::now().timestamp();
                track_steam_process_loop(
                    install_dir.as_deref(),
                    Some(&app_id_owned),
                    &tracker,
                    &game_id,
                );
                let ended = chrono::Utc::now().timestamp();
                if ended - started >= 3 {
                    let _ = db.record_play_session(&game_id, Some(&target_id), started, ended, Some(0));
                    if settings_c.auto_backup_saves {
                        let _ = backups::backup_game_saves(&game_c, settings_c.save_backup_keep_count);
                    }
                }
                if let Ok(mut map) = tracker.active_pids.lock() {
                    map.remove(&game_id);
                }
                discord.clear();
                events.emit(YoruEvent::GameStateChanged {
                    game_id,
                    state: "stopped".to_string(),
                });
            });
            Ok(pid)
        }
        "umu" | "native" => {
            let exe = target
                .exe_path
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Не указан путь к исполняемому файлу".to_string())?;

            let mut argv: Vec<String> = Vec::new();
            if target.use_gamemode && has_binary("gamemoderun") {
                argv.push("gamemoderun".to_string());
            }
            if target.gamescope.enabled && has_binary("gamescope") {
                argv.push("gamescope".to_string());
                if let Some(w) = target.gamescope.width.filter(|&v| v > 0) {
                    argv.extend(["-w".into(), w.to_string()]);
                }
                if let Some(h) = target.gamescope.height.filter(|&v| v > 0) {
                    argv.extend(["-h".into(), h.to_string()]);
                }
                if let Some(w) = target.gamescope.out_width.filter(|&v| v > 0) {
                    argv.extend(["-W".into(), w.to_string()]);
                }
                if let Some(h) = target.gamescope.out_height.filter(|&v| v > 0) {
                    argv.extend(["-H".into(), h.to_string()]);
                }
                if let Some(r) = target.gamescope.fps_limit.filter(|&v| v > 0) {
                    argv.extend(["-r".into(), r.to_string()]);
                }
                if target.gamescope.fullscreen {
                    argv.push("-f".into());
                }
                if target.gamescope.hdr {
                    argv.push("--hdr-enabled".into());
                }
                if target.gamescope.adaptive_sync {
                    argv.push("--adaptive-sync".into());
                }
                argv.push("--".into());
            }

            if target.runner_type == "umu" {
                argv.push(if has_binary("umu-run") { "umu-run" } else { "wine" }.to_string());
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
                if !target.dll_overrides.is_empty() {
                    let ov: Vec<String> = target
                        .dll_overrides
                        .iter()
                        .map(|(k, v)| format!("{k}={v}"))
                        .collect();
                    cmd.env("WINEDLLOVERRIDES", ov.join(";"));
                }
                let (dxvk, vkd3d) = shader_cache_dirs(&game_id);
                let _ = std::fs::create_dir_all(&dxvk);
                let _ = std::fs::create_dir_all(&vkd3d);
                cmd.env("DXVK_STATE_CACHE_PATH", &dxvk);
                cmd.env("VKD3D_SHADER_CACHE_PATH", &vkd3d);
            }
            for (k, v) in &target.env_vars {
                cmd.env(k, v);
            }
            cmd.stdout(Stdio::null()).stderr(Stdio::null());

            let mut child = cmd
                .spawn()
                .map_err(|e| format!("Ошибка запуска ({}): {e}", target.runner_type))?;
            let pid = child.id();
            if let Ok(mut map) = tracker.active_pids.lock() {
                map.insert(game_id.clone(), pid);
            }
            events.emit(YoruEvent::GameStateChanged {
                game_id: game_id.clone(),
                state: "running".to_string(),
            });

            let game_c = game.clone();
            let settings_c = settings.clone();
            std::thread::spawn(move || {
                let started = chrono::Utc::now().timestamp();
                let code = child.wait().ok().and_then(|s| s.code());
                let ended = chrono::Utc::now().timestamp();
                let duration = (ended - started).max(0);
                let crashed = duration < 15 && code.map(|c| c != 0).unwrap_or(false);
                if let Ok(mut map) = tracker.active_pids.lock() {
                    map.remove(&game_id);
                }
                discord.clear();
                let _ = db.record_play_session(&game_id, Some(&target_id), started, ended, code);
                if !crashed && duration >= 10 && settings_c.auto_backup_saves {
                    let _ = backups::backup_game_saves(&game_c, settings_c.save_backup_keep_count);
                }
                events.emit(YoruEvent::GameStateChanged {
                    game_id,
                    state: if crashed { "crashed" } else { "stopped" }.to_string(),
                });
            });
            Ok(pid)
        }
        "prism" => {
            let instances = crate::importers::prism::list_prism_instances(&settings);
            let first = instances
                .first()
                .ok_or_else(|| "Сборки PrismLauncher не найдены".to_string())?;
            crate::importers::prism::launch_prism_instance(&settings, &first.id)
        }
        other => Err(format!("Неизвестный раннер: {other}")),
    }
}

pub fn panic_kill_game(
    events: EventBus,
    db: &Database,
    tracker: Arc<RunningTracker>,
    game_id: &str,
) -> Result<usize, String> {
    use sysinfo::{ProcessesToUpdate, Signal, System};

    let game = db
        .get_game(game_id)?
        .ok_or_else(|| "Игра не найдена".to_string())?;
    tracker.mark_cancelled(game_id, 15);
    let root_pid = tracker
        .active_pids
        .lock()
        .ok()
        .and_then(|mut m| m.remove(game_id));

    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let mut killed = 0usize;

    let (pids, prefixes) = collect_game_pids(&sys, &game, root_pid);
    for pid in pids.into_iter().rev() {
        if let Some(p) = sys.process(pid) {
            if p.kill_with(Signal::Kill).unwrap_or(false) || p.kill() {
                killed += 1;
            }
        }
    }
    for target in &game.targets {
        if let Some(ref pfx) = target.wine_prefix {
            let _ = crate::prefix_tools::kill_wineserver(pfx, target.proton_version.as_deref());
        }
    }
    for pfx in &prefixes {
        let _ = crate::prefix_tools::kill_wineserver(pfx, None);
    }

    events.emit(YoruEvent::MascotMood("panic".to_string()));
    events.emit(YoruEvent::GameStateChanged {
        game_id: game_id.to_string(),
        state: "stopped".to_string(),
    });
    Ok(killed)
}

fn norm_path_lower(s: &str) -> String {
    s.replace('\\', "/").to_ascii_lowercase()
}

fn proc_is_protected(pid_u32: u32, pname: &str) -> bool {
    pid_u32 == std::process::id()
        || pname == "steam"
        || pname == "steamwebhelper"
        || pname.contains("yoru")
        || pname.contains("nopox")
        || pname == "systemd"
}

fn collect_game_pids(
    sys: &sysinfo::System,
    game: &Game,
    root_pid: Option<u32>,
) -> (Vec<sysinfo::Pid>, Vec<String>) {
    use sysinfo::Pid;
    let mut seeds = Vec::new();
    let mut prefixes = Vec::new();
    if let Some(rp) = root_pid {
        let p = Pid::from_u32(rp);
        if let Some(pr) = sys.process(p) {
            if !proc_is_protected(rp, &pr.name().to_string_lossy().to_ascii_lowercase()) {
                seeds.push(p);
            }
        }
    }

    let aid = game.steam_app_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let dirs: Vec<String> = game
        .targets
        .iter()
        .filter_map(|t| t.install_dir.as_deref())
        .filter(|s| s.len() >= 4)
        .map(norm_path_lower)
        .collect();

    for (pid, pr) in sys.processes() {
        let pu = pid.as_u32();
        let pname = pr.name().to_string_lossy().to_ascii_lowercase();
        if proc_is_protected(pu, &pname) {
            continue;
        }
        let mut hit = false;
        let cmd = pr
            .cmd()
            .iter()
            .map(|a| norm_path_lower(&a.to_string_lossy()))
            .collect::<Vec<_>>()
            .join(" ");
        let cwd = std::fs::read_link(format!("/proc/{pu}/cwd"))
            .ok()
            .map(|p| norm_path_lower(&p.to_string_lossy()))
            .unwrap_or_default();

        for d in &dirs {
            if cmd.contains(d) || cwd.starts_with(d) {
                hit = true;
                break;
            }
        }
        if let Some(a) = aid {
            if cmd.contains(&format!("appid={a}")) {
                hit = true;
            }
            if let Ok(env_b) = std::fs::read(format!("/proc/{pu}/environ")) {
                for chunk in env_b.split(|&b| b == 0) {
                    if let Ok(kv) = std::str::from_utf8(chunk) {
                        if let Some((k, v)) = kv.split_once('=') {
                            if (k == "SteamAppId" || k == "STEAM_COMPAT_APP_ID") && v.trim() == a {
                                hit = true;
                            }
                            if k == "WINEPREFIX" && norm_path_lower(v).contains(&format!("/compatdata/{a}")) {
                                hit = true;
                                if !prefixes.contains(&v.to_string()) {
                                    prefixes.push(v.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        if hit && !seeds.contains(pid) {
            seeds.push(*pid);
        }
    }

    let mut all = seeds;
    let mut i = 0;
    while i < all.len() {
        let parent = all[i];
        for (pid, pr) in sys.processes() {
            let pname = pr.name().to_string_lossy().to_ascii_lowercase();
            if pr.parent() == Some(parent) && !all.contains(pid) && !proc_is_protected(pid.as_u32(), &pname) {
                all.push(*pid);
            }
        }
        i += 1;
    }
    (all, prefixes)
}

fn track_steam_process_loop(
    install_dir: Option<&str>,
    app_id: Option<&str>,
    tracker: &RunningTracker,
    game_id: &str,
) {
    use sysinfo::{ProcessesToUpdate, System};
    let needle = install_dir.filter(|s| s.len() >= 4).map(norm_path_lower);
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

fn is_steam_game_running(sys: &sysinfo::System, needle: Option<&str>, app_id: Option<&str>) -> bool {
    for (pid, pr) in sys.processes() {
        let pu = pid.as_u32();
        let pname = pr.name().to_string_lossy().to_ascii_lowercase();
        if proc_is_protected(pu, &pname) {
            continue;
        }
        if let Some(n) = needle {
            if pr.cmd().iter().any(|a| norm_path_lower(&a.to_string_lossy()).contains(n)) {
                return true;
            }
            if let Ok(cwd) = std::fs::read_link(format!("/proc/{pu}/cwd")) {
                if norm_path_lower(&cwd.to_string_lossy()).starts_with(n) {
                    return true;
                }
            }
        }
        if let Some(aid) = app_id {
            if let Ok(bytes) = std::fs::read(format!("/proc/{pu}/environ")) {
                for chunk in bytes.split(|&b| b == 0) {
                    if let Ok(kv) = std::str::from_utf8(chunk) {
                        if let Some(v) = kv
                            .strip_prefix("SteamAppId=")
                            .or_else(|| kv.strip_prefix("STEAM_COMPAT_APP_ID="))
                        {
                            if v.trim() == aid {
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

fn has_binary(name: &str) -> bool {
    Command::new("which")
        .arg(name)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[derive(Debug, Clone)]
pub struct InstalledProton {
    pub name: String,
    pub path: String,
    pub source: String,
    pub size_bytes: u64,
    pub removable: bool,
}

fn shallow_dir_size(path: &std::path::Path) -> u64 {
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
    let data = dirs::data_local_dir().unwrap_or_else(|| home.join(".local/share"));
    let dirs_to_scan: Vec<(PathBuf, &str, bool)> = vec![
        (home.join(".local/share/Steam/compatibilitytools.d"), "user", true),
        (home.join(".steam/root/compatibilitytools.d"), "user", true),
        (
            home.join(".var/app/com.valvesoftware.Steam/data/Steam/compatibilitytools.d"),
            "flatpak",
            true,
        ),
        (data.join("yoru/runners"), "custom", true),
        (data.join("nopox-launcher/runners"), "custom", true),
        (PathBuf::from("/usr/share/steam/compatibilitytools.d"), "system", false),
        (PathBuf::from("/usr/local/share/steam/compatibilitytools.d"), "system", false),
        (home.join(".local/share/Steam/steamapps/common"), "steam", false),
    ];

    let mut out = Vec::new();
    let mut seen: std::collections::HashSet<PathBuf> = std::collections::HashSet::new();
    for (root, source, removable) in dirs_to_scan {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let is_proton = p.join("proton").exists()
                || p.join("compatibilitytool.vdf").exists()
                || lower.contains("proton");
            if !is_proton {
                continue;
            }
            let canon = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if !seen.insert(canon) {
                continue;
            }
            out.push(InstalledProton {
                name,
                path: p.to_string_lossy().to_string(),
                source: source.to_string(),
                size_bytes: shallow_dir_size(&p),
                removable,
            });
        }
    }
    out.sort_by(|a, b| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()));
    out
}

#[derive(Debug, Clone)]
pub struct ProtonRelease {
    pub tag_name: String,
    pub published_at: String,
    pub download_url: String,
    pub size_bytes: u64,
    pub installed: bool,
}

#[derive(serde::Deserialize)]
struct GhRelease {
    tag_name: String,
    published_at: Option<String>,
    assets: Vec<GhAsset>,
}

#[derive(serde::Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

fn is_supported_proton_archive(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    (l.ends_with(".tar.gz") || l.ends_with(".tar.xz") || l.ends_with(".tar.zst"))
        && !l.contains("sha512")
        && !l.contains("debug")
}

fn pick_best_proton_asset(flavor: &str, assets: Vec<GhAsset>) -> Option<GhAsset> {
    let archives: Vec<GhAsset> = assets
        .into_iter()
        .filter(|a| is_supported_proton_archive(&a.name))
        .collect();
    if archives.is_empty() {
        return None;
    }
    if flavor == "cachyos" {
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
        "ge" => "GloriousEggroll/proton-ge-custom",
        "cachyos" => "CachyOS/proton-cachyos",
        "em" => "Etaash-mathamsetty/Proton",
        "wine-ge" => "GloriousEggroll/wine-ge-custom",
        other => return Err(format!("Неизвестный тип сборки Proton: {other}")),
    };
    let installed_names: Vec<String> = list_installed_protons()
        .into_iter()
        .map(|p| p.name.to_lowercase())
        .collect();

    let client = reqwest::Client::builder()
        .user_agent("Yoru/1.0")
        .timeout(std::time::Duration::from_secs(15))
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
        let Some(asset) = pick_best_proton_asset(flavor, rel.assets) else {
            continue;
        };
        let stem = asset
            .name
            .trim_end_matches(".tar.gz")
            .trim_end_matches(".tar.xz")
            .trim_end_matches(".tar.zst")
            .to_lowercase();
        let tag_l = rel.tag_name.to_lowercase();
        let installed = installed_names.iter().any(|n| n == &tag_l || n == &stem);
        out.push(ProtonRelease {
            tag_name: rel.tag_name,
            published_at: rel.published_at.unwrap_or_default(),
            download_url: asset.browser_download_url,
            size_bytes: asset.size,
            installed,
        });
    }
    Ok(out)
}

pub async fn install_proton_release<F: Fn(u64, u64, &str)>(
    tag_name: &str,
    download_url: &str,
    on_progress: F,
) -> Result<String, String> {
    use std::io::Write;
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    let target_dir = home.join(".local/share/Steam/compatibilitytools.d");
    std::fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;

    let cache_dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("yoru/proton-downloads");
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
        .user_agent("Yoru/1.0")
        .build()
        .map_err(|e| e.to_string())?;
    let mut resp = client
        .get(download_url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = std::fs::File::create(&archive_path).map_err(|e| e.to_string())?;
    let mut downloaded = 0u64;
    let mut last_cb = 0u64;
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        downloaded += chunk.len() as u64;
        if downloaded - last_cb >= 1_048_576 || downloaded == total {
            last_cb = downloaded;
            on_progress(downloaded, total, "downloading");
        }
    }
    drop(file);

    on_progress(total, total, "extracting");
    let status = Command::new("tar")
        .arg("-xf")
        .arg(&archive_path)
        .arg("-C")
        .arg(&target_dir)
        .status()
        .map_err(|e| format!("Ошибка запуска tar: {e}"))?;
    let _ = std::fs::remove_file(&archive_path);
    if !status.success() {
        return Err("tar не смог распаковать архив Proton".to_string());
    }
    Ok(target_dir.to_string_lossy().to_string())
}
