use crate::db::Database;
use crate::models::{Aria2Status, DownloadSource, DownloadTask, HydraDownloadEntry};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub struct DownloadManager {
    rpc_port: u16,
    rpc_secret: String,
    child: Mutex<Option<Child>>,
    auto_paused: AtomicBool,
    cached_items: Mutex<HashMap<String, Vec<HydraDownloadEntry>>>,
}

impl Default for DownloadManager {
    fn default() -> Self {
        Self {
            rpc_port: 16800,
            rpc_secret: uuid::Uuid::new_v4().to_string().replace('-', ""),
            child: Mutex::new(None),
            auto_paused: AtomicBool::new(false),
            cached_items: Mutex::new(HashMap::new()),
        }
    }
}

impl Drop for DownloadManager {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.child.lock() {
            if let Some(ref mut c) = *guard {
                let _ = c.kill();
            }
        }
    }
}

impl DownloadManager {
    pub fn is_aria2_installed() -> bool {
        Command::new("which")
            .arg("aria2c")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    pub fn ensure_started(&self, max_down_kbps: u64, max_up_kbps: u64) -> Result<bool, String> {
        if !Self::is_aria2_installed() {
            return Ok(false);
        }
        let Ok(mut guard) = self.child.lock() else {
            return Err("Lock poisoned".to_string());
        };
        if let Some(ref mut c) = *guard {
            if c.try_wait().ok().flatten().is_none() {
                return Ok(true);
            }
        }

        let mut cmd = Command::new("aria2c");
        cmd.args([
            "--enable-rpc=true",
            "--rpc-listen-all=false",
            &format!("--rpc-listen-port={}", self.rpc_port),
            &format!("--rpc-secret={}", self.rpc_secret),
            "--enable-dht=true",
            "--seed-time=0",
            "--continue=true",
            "--max-connection-per-server=8",
            "--split=8",
            "--file-allocation=none",
            "--bt-enable-lpd=true",
            "--quiet=true",
        ]);
        if max_down_kbps > 0 {
            cmd.arg(format!("--max-overall-download-limit={max_down_kbps}K"));
        }
        if max_up_kbps > 0 {
            cmd.arg(format!("--max-overall-upload-limit={max_up_kbps}K"));
        }
        cmd.stdout(Stdio::null()).stderr(Stdio::null());

        let child = cmd
            .spawn()
            .map_err(|e| format!("Не удалось запустить aria2c: {e}"))?;
        *guard = Some(child);
        // Brief pause so RPC socket binds cleanly
        std::thread::sleep(std::time::Duration::from_millis(220));
        Ok(true)
    }

    async fn rpc_call(&self, method: &str, mut params: Vec<Value>) -> Result<Value, String> {
        let mut full_params = Vec::with_capacity(params.len() + 1);
        full_params.push(json!(format!("token:{}", self.rpc_secret)));
        full_params.append(&mut params);

        let body = json!({
            "jsonrpc": "2.0",
            "id": "nopox",
            "method": method,
            "params": full_params
        });

        let url = format!("http://127.0.0.1:{}/jsonrpc", self.rpc_port);
        let client = reqwest::Client::new();
        let resp = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("aria2 RPC error: {e}"))?;
        let val: Value = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(err) = val.get("error") {
            return Err(format!("aria2 error: {err}"));
        }
        Ok(val.get("result").cloned().unwrap_or(Value::Null))
    }

    fn parse_task(item: &Value) -> Option<DownloadTask> {
        let gid = item.get("gid")?.as_str()?.to_string();
        let status = item.get("status")?.as_str()?.to_string();
        let dir = item
            .get("dir")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let total_length = item
            .get("totalLength")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let completed_length = item
            .get("completedLength")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let download_speed = item
            .get("downloadSpeed")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let upload_speed = item
            .get("uploadSpeed")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        let error_message = item
            .get("errorMessage")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let bt_name = item
            .get("bittorrent")
            .and_then(|b| b.get("info"))
            .and_then(|i| i.get("name"))
            .and_then(|n| n.as_str())
            .map(str::to_string);

        let file_name = item
            .get("files")
            .and_then(|f| f.as_array())
            .and_then(|arr| arr.first())
            .and_then(|f| f.get("path"))
            .and_then(|p| p.as_str())
            .filter(|s| !s.is_empty())
            .and_then(|p| Path::new(p).file_name().and_then(|n| n.to_str()))
            .map(str::to_string);

        let name = bt_name
            .or(file_name)
            .unwrap_or_else(|| format!("Download {gid}"));

        Some(DownloadTask {
            gid,
            name,
            status,
            total_length,
            completed_length,
            download_speed,
            upload_speed,
            dir,
            error_message,
        })
    }

    pub async fn get_status(&self, max_down_kbps: u64, max_up_kbps: u64) -> Aria2Status {
        let installed = Self::is_aria2_installed();
        if !installed {
            return Aria2Status {
                installed: false,
                running: false,
                auto_paused_for_game: false,
                downloads: Vec::new(),
            };
        }
        let Ok(true) = self.ensure_started(max_down_kbps, max_up_kbps) else {
            return Aria2Status {
                installed: true,
                running: false,
                auto_paused_for_game: false,
                downloads: Vec::new(),
            };
        };

        let mut downloads = Vec::new();
        for (method, params) in [
            ("aria2.tellActive", vec![]),
            ("aria2.tellWaiting", vec![json!(0), json!(50)]),
            ("aria2.tellStopped", vec![json!(0), json!(50)]),
        ] {
            if let Ok(val) = self.rpc_call(method, params).await {
                if let Some(arr) = val.as_array() {
                    for item in arr {
                        if let Some(task) = Self::parse_task(item) {
                            downloads.push(task);
                        }
                    }
                }
            }
        }

        Aria2Status {
            installed: true,
            running: true,
            auto_paused_for_game: self.auto_paused.load(Ordering::Relaxed),
            downloads,
        }
    }

    pub async fn add_uri(
        &self,
        uri: &str,
        dest_dir: &str,
        max_down_kbps: u64,
        max_up_kbps: u64,
    ) -> Result<String, String> {
        if !self.ensure_started(max_down_kbps, max_up_kbps)? {
            return Err("aria2c не установлен (установи: sudo pacman -S aria2)".to_string());
        }
        std::fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
        let res = self
            .rpc_call(
                "aria2.addUri",
                vec![json!([uri.trim()]), json!({ "dir": dest_dir })],
            )
            .await?;
        Ok(res.as_str().unwrap_or("").to_string())
    }

    pub async fn pause(&self, gid: &str) -> Result<(), String> {
        let _ = self.rpc_call("aria2.forcePause", vec![json!(gid)]).await?;
        Ok(())
    }

    pub async fn resume(&self, gid: &str) -> Result<(), String> {
        let _ = self.rpc_call("aria2.unpause", vec![json!(gid)]).await?;
        Ok(())
    }

    pub async fn remove(&self, gid: &str) -> Result<(), String> {
        if self.rpc_call("aria2.forceRemove", vec![json!(gid)]).await.is_err() {
            let _ = self.rpc_call("aria2.removeDownloadResult", vec![json!(gid)]).await;
        }
        Ok(())
    }

    pub async fn set_speed_limits(&self, max_down_kbps: u64, max_up_kbps: u64) -> Result<(), String> {
        if !Self::is_aria2_installed() {
            return Ok(());
        }
        if !self.ensure_started(max_down_kbps, max_up_kbps)? {
            return Ok(());
        }
        let down = if max_down_kbps == 0 {
            "0".to_string()
        } else {
            format!("{max_down_kbps}K")
        };
        let up = if max_up_kbps == 0 {
            "0".to_string()
        } else {
            format!("{max_up_kbps}K")
        };
        let _ = self
            .rpc_call(
                "aria2.changeGlobalOption",
                vec![json!({
                    "max-overall-download-limit": down,
                    "max-overall-upload-limit": up
                })],
            )
            .await?;
        Ok(())
    }

    /// Auto-pause all active downloads when a game launches (blocking helper safe for runner threads).
    pub fn pause_all_for_game_blocking(&self) {
        let is_running = self
            .child
            .lock()
            .ok()
            .and_then(|mut g| g.as_mut().map(|c| c.try_wait().ok().flatten().is_none()))
            .unwrap_or(false);
        if !is_running {
            return;
        }
        self.auto_paused.store(true, Ordering::Relaxed);
        let port = self.rpc_port;
        let secret = self.rpc_secret.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            if let Ok(rt) = rt {
                rt.block_on(async move {
                    let body = json!({
                        "jsonrpc": "2.0",
                        "id": "nopox-autopause",
                        "method": "aria2.pauseAll",
                        "params": [format!("token:{secret}")]
                    });
                    let _ = reqwest::Client::new()
                        .post(format!("http://127.0.0.1:{port}/jsonrpc"))
                        .json(&body)
                        .send()
                        .await;
                });
            }
        });
    }

    pub fn resume_all_after_game_blocking(&self) {
        if !self.auto_paused.swap(false, Ordering::Relaxed) {
            return;
        }
        let port = self.rpc_port;
        let secret = self.rpc_secret.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            if let Ok(rt) = rt {
                rt.block_on(async move {
                    let body = json!({
                        "jsonrpc": "2.0",
                        "id": "nopox-autoresume",
                        "method": "aria2.unpauseAll",
                        "params": [format!("token:{secret}")]
                    });
                    let _ = reqwest::Client::new()
                        .post(format!("http://127.0.0.1:{port}/jsonrpc"))
                        .json(&body)
                        .send()
                        .await;
                });
            }
        });
    }

    /// Fetches and caches a user-supplied Hydra-compatible JSON source URL.
    pub async fn fetch_hydra_source(&self, db: &Database, url: &str) -> Result<DownloadSource, String> {
        let client = reqwest::Client::builder()
            .user_agent("nopoxLauncher/0.4")
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client
            .get(url.trim())
            .send()
            .await
            .map_err(|e| format!("Не удалось загрузить источник: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Источник вернул HTTP {}", resp.status()));
        }
        let parsed: RawHydraSource = resp
            .json()
            .await
            .map_err(|e| format!("Некорректный Hydra JSON: {e}"))?;

        let source_name = parsed
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| url.trim().to_string());
        let src = db.upsert_download_source(&source_name, url.trim(), parsed.downloads.len())?;

        let entries: Vec<HydraDownloadEntry> = parsed
            .downloads
            .into_iter()
            .map(|d| HydraDownloadEntry {
                source_id: src.id.clone(),
                source_name: src.name.clone(),
                title: d.title,
                uris: d.uris,
                file_size: d.file_size,
                upload_date: d.upload_date,
            })
            .collect();

        if let Ok(mut map) = self.cached_items.lock() {
            map.insert(src.id.clone(), entries);
        }
        Ok(src)
    }

    pub async fn refresh_all_sources(&self, db: &Database) -> Result<Vec<DownloadSource>, String> {
        let sources = db.list_download_sources()?;
        for s in &sources {
            let _ = self.fetch_hydra_source(db, &s.url).await;
        }
        db.list_download_sources()
    }

    pub fn remove_source_cache(&self, source_id: &str) {
        if let Ok(mut map) = self.cached_items.lock() {
            map.remove(source_id);
        }
    }

    pub fn search_sources(&self, query: &str) -> Vec<HydraDownloadEntry> {
        let q = query.trim().to_lowercase();
        let Ok(map) = self.cached_items.lock() else {
            return Vec::new();
        };
        let mut results = Vec::new();
        for items in map.values() {
            for item in items {
                if q.is_empty() || item.title.to_lowercase().contains(&q) {
                    results.push(item.clone());
                    if results.len() >= 80 {
                        return results;
                    }
                }
            }
        }
        results
    }
}

#[derive(Deserialize)]
struct RawHydraSource {
    name: Option<String>,
    #[serde(default)]
    downloads: Vec<RawHydraItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawHydraItem {
    title: String,
    #[serde(default)]
    uris: Vec<String>,
    file_size: Option<String>,
    upload_date: Option<String>,
}

/// Extracts supported archives (.zip, .7z, .rar, .tar.*) inside a completed download folder.
pub fn extract_archives_in_dir(dir: &str) -> Result<usize, String> {
    let root = Path::new(dir);
    if !root.is_dir() {
        return Err("Папка загрузки не найдена".to_string());
    }
    let mut extracted = 0usize;

    for entry in walkdir::WalkDir::new(root).max_depth(2).into_iter().flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let target_dir = p.parent().unwrap_or(root);

        let ok = if name.ends_with(".zip") || name.ends_with(".7z") {
            Command::new("7z")
                .args(["x", "-y", &format!("-o{}", target_dir.to_string_lossy())])
                .arg(p)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else if name.ends_with(".rar") && !name.contains(".part") || name.ends_with(".part1.rar") {
            Command::new("unrar")
                .args(["x", "-o+"])
                .arg(p)
                .arg(target_dir)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else if name.ends_with(".tar.gz") || name.ends_with(".tar.xz") || name.ends_with(".tar.zst") {
            Command::new("tar")
                .arg("-xf")
                .arg(p)
                .arg("-C")
                .arg(target_dir)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else {
            continue;
        };

        if ok {
            extracted += 1;
        }
    }

    if extracted == 0 {
        return Err("Архивов (.zip/.7z/.rar/.tar.*) для распаковки не найдено".to_string());
    }
    Ok(extracted)
}

/// Scans a directory for candidate game executables (.exe or Linux scripts/binaries)
/// to pre-fill the "Add downloaded game to library" wizard.
pub fn scan_executables_in_dir(dir: &str) -> Vec<String> {
    let ignored = [
        "unins",
        "vcredist",
        "dxsetup",
        "crashhandler",
        "crashreport",
        "unitycrashhandler",
        "ue4prereq",
        "directx",
        "dotnet",
        "redist",
        "setup",
    ];
    let mut found: Vec<(u64, PathBuf)> = Vec::new();
    for entry in walkdir::WalkDir::new(dir).max_depth(4).into_iter().flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".exe") && !lower.ends_with(".sh") && !lower.ends_with(".x86_64") {
            continue;
        }
        if ignored.iter().any(|bad| lower.contains(bad)) {
            continue;
        }
        let size = p.metadata().map(|m| m.len()).unwrap_or(0);
        found.push((size, p.to_path_buf()));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found
        .into_iter()
        .take(15)
        .map(|(_, p)| p.to_string_lossy().to_string())
        .collect()
}
