use crate::db::Database;
use crate::models::{
    Aria2Status, DownloadScanResult, DownloadSource, DownloadTask, FinalizedGameInstall,
    HydraDownloadEntry, InstalledExeCandidate, InstallerStateEvent, TorrentFileItem,
    TorrentFilesResult,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

fn pick_free_local_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("Не удалось подобрать свободный порт для aria2c: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("Не удалось получить порт aria2c: {e}"))?
        .port();
    drop(listener);
    Ok(port)
}

pub struct DownloadManager {
    rpc_port: AtomicU16,
    rpc_secret: String,
    child: Mutex<Option<Child>>,
    auto_paused: AtomicBool,
    active_installers: Arc<Mutex<HashMap<String, (u32, String)>>>,
}

impl Default for DownloadManager {
    fn default() -> Self {
        Self {
            rpc_port: AtomicU16::new(0),
            rpc_secret: uuid::Uuid::new_v4().to_string().replace('-', ""),
            child: Mutex::new(None),
            auto_paused: AtomicBool::new(false),
            active_installers: Arc::new(Mutex::new(HashMap::new())),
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
            if c.try_wait().ok().flatten().is_none() && self.rpc_port.load(Ordering::Relaxed) > 0 {
                return Ok(true);
            }
        }

        let port = pick_free_local_port()?;
        let self_pid = std::process::id();

        let mut cmd = Command::new("aria2c");
        cmd.args([
            "--enable-rpc=true",
            "--rpc-listen-all=false",
            &format!("--rpc-listen-port={port}"),
            &format!("--rpc-secret={}", self.rpc_secret),
            &format!("--stop-with-process={self_pid}"),
            "--enable-dht=true",
            "--enable-peer-exchange=true",
            "--bt-enable-lpd=true",
            "--bt-remove-unselected-file=true",
            "--allow-overwrite=true",
            "--seed-time=0",
            "--continue=true",
            "--max-connection-per-server=8",
            "--split=8",
            "--file-allocation=none",
            "--quiet=true",
        ]);
        if max_down_kbps > 0 {
            cmd.arg(format!("--max-overall-download-limit={max_down_kbps}K"));
        }
        if max_up_kbps > 0 {
            cmd.arg(format!("--max-overall-upload-limit={max_up_kbps}K"));
        }
        cmd.stdout(Stdio::null()).stderr(Stdio::null());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Не удалось запустить aria2c: {e}"))?;

        // Wait briefly until our private aria2c actually accepts RPC connections
        let mut ready = false;
        for _ in 0..30 {
            if let Ok(Some(status)) = child.try_wait() {
                return Err(format!("aria2c завершился сразу после запуска ({status})"));
            }
            if TcpStream::connect(("127.0.0.1", port)).is_ok() {
                ready = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }

        self.rpc_port.store(port, Ordering::Relaxed);
        *guard = Some(child);
        if !ready {
            std::thread::sleep(std::time::Duration::from_millis(120));
        }
        Ok(true)
    }

    async fn rpc_call(&self, method: &str, mut params: Vec<Value>) -> Result<Value, String> {
        let port = self.rpc_port.load(Ordering::Relaxed);
        if port == 0 {
            return Err("aria2c RPC ещё не запущен".to_string());
        }
        let mut full_params = Vec::with_capacity(params.len() + 1);
        full_params.push(json!(format!("token:{}", self.rpc_secret)));
        full_params.append(&mut params);

        let body = json!({
            "jsonrpc": "2.0",
            "id": "nopox",
            "method": method,
            "params": full_params
        });

        let url = format!("http://127.0.0.1:{port}/jsonrpc");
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

        let raw_first_path = item
            .get("files")
            .and_then(|f| f.as_array())
            .and_then(|arr| arr.first())
            .and_then(|f| f.get("path"))
            .and_then(|p| p.as_str())
            .unwrap_or("");

        let is_metadata = raw_first_path.starts_with("[METADATA]")
            || item
                .get("followedBy")
                .and_then(|v| v.as_array())
                .map(|a| !a.is_empty())
                .unwrap_or(false);

        // Hide completed/stopped internal magnet metadata pseudo-tasks
        if is_metadata && (status == "complete" || status == "removed") {
            return None;
        }

        let file_name = if raw_first_path.is_empty() {
            None
        } else if let Some(stripped) = raw_first_path.strip_prefix("[METADATA]") {
            Some(format!("Metadata: {}", stripped.trim()))
        } else {
            Path::new(raw_first_path)
                .file_name()
                .and_then(|n| n.to_str())
                .map(str::to_string)
        };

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

    /// Adds a local `.torrent` file with optional 1-based `select-file` indices.
    pub async fn add_torrent_file_selected(
        &self,
        torrent_path: &str,
        dest_dir: &str,
        selected_indices: &[usize],
        max_down_kbps: u64,
        max_up_kbps: u64,
    ) -> Result<String, String> {
        if !self.ensure_started(max_down_kbps, max_up_kbps)? {
            return Err("aria2c не установлен (установи: sudo pacman -S aria2)".to_string());
        }
        std::fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
        let raw = std::fs::read(torrent_path)
            .map_err(|e| format!("Не удалось прочитать .torrent файл: {e}"))?;
        let b64 = encode_base64(&raw);
        let mut opts = serde_json::Map::new();
        opts.insert("dir".to_string(), json!(dest_dir));
        if !selected_indices.is_empty() {
            let sel = selected_indices
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",");
            opts.insert("select-file".to_string(), json!(sel));
        }
        let res = self
            .rpc_call(
                "aria2.addTorrent",
                vec![json!(b64), json!([]), Value::Object(opts)],
            )
            .await?;
        Ok(res.as_str().unwrap_or("").to_string())
    }

    /// Adds a magnet URI with `pause-metadata=true` so aria2 fetches the torrent file list
    /// and automatically pauses before transferring game data.
    pub async fn prepare_magnet_files(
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
                vec![
                    json!([uri.trim()]),
                    json!({
                        "dir": dest_dir,
                        "pause-metadata": "true"
                    }),
                ],
            )
            .await?;
        Ok(res.as_str().unwrap_or("").to_string())
    }

    /// Polls aria2 for a GID's torrent file tree (following `followedBy` for magnet metadata).
    pub async fn poll_torrent_files(&self, gid: &str) -> Result<TorrentFilesResult, String> {
        let mut current_gid = gid.to_string();
        let mut status = self
            .rpc_call("aria2.tellStatus", vec![json!(&current_gid)])
            .await?;

        if let Some(next_gid) = status
            .get("followedBy")
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.first())
            .and_then(|v| v.as_str())
        {
            current_gid = next_gid.to_string();
            status = self
                .rpc_call("aria2.tellStatus", vec![json!(&current_gid)])
                .await?;
        }

        if status.get("status").and_then(|v| v.as_str()) == Some("error") {
            let msg = status
                .get("errorMessage")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("Не удалось получить метаданные торрента");
            return Err(msg.to_string());
        }

        let bt_name = status
            .get("bittorrent")
            .and_then(|b| b.get("info"))
            .and_then(|i| i.get("name"))
            .and_then(|n| n.as_str())
            .map(str::to_string);

        let dir = status
            .get("dir")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let dir_prefix = if dir.is_empty() {
            String::new()
        } else if dir.ends_with('/') {
            dir.to_string()
        } else {
            format!("{dir}/")
        };

        let mut files = Vec::new();
        let mut total_bytes = 0u64;
        if let Some(arr) = status.get("files").and_then(|f| f.as_array()) {
            for item in arr {
                let raw_path = item.get("path").and_then(|v| v.as_str()).unwrap_or("");
                if raw_path.starts_with("[METADATA]") {
                    continue;
                }
                let index = item
                    .get("index")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(files.len() + 1);
                let size_bytes = item
                    .get("length")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                let completed_bytes = item
                    .get("completedLength")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0);
                let selected = item
                    .get("selected")
                    .and_then(|v| v.as_str())
                    .map(|s| s == "true")
                    .unwrap_or(true);
                let rel_path = if !dir_prefix.is_empty() && raw_path.starts_with(&dir_prefix) {
                    raw_path[dir_prefix.len()..].to_string()
                } else {
                    raw_path.to_string()
                };
                if rel_path.is_empty() {
                    continue;
                }
                total_bytes = total_bytes.saturating_add(size_bytes);
                files.push(TorrentFileItem {
                    index,
                    path: rel_path,
                    size_bytes,
                    completed_bytes,
                    selected,
                });
            }
        }

        let ready = !files.is_empty() && (bt_name.is_some() || total_bytes > 0);
        let title = bt_name
            .or_else(|| files.first().map(|f| f.path.clone()))
            .unwrap_or_else(|| format!("Torrent {current_gid}"));

        Ok(TorrentFilesResult {
            ready,
            source_kind: "gid".to_string(),
            title,
            gid: Some(current_gid),
            torrent_path: None,
            total_bytes,
            files,
        })
    }

    pub async fn apply_torrent_file_selection(
        &self,
        gid: &str,
        selected_indices: &[usize],
        resume: bool,
    ) -> Result<(), String> {
        if selected_indices.is_empty() {
            return Err("Выбери хотя бы один файл для скачивания".to_string());
        }
        let sel = selected_indices
            .iter()
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let _ = self
            .rpc_call(
                "aria2.changeOption",
                vec![json!(gid), json!({ "select-file": sel })],
            )
            .await?;
        if resume {
            let _ = self.rpc_call("aria2.unpause", vec![json!(gid)]).await;
        }
        Ok(())
    }

    /// Launches a Windows game installer (`setup.exe`) inside a fresh isolated Wine prefix.
    pub fn run_setup_installer(
        &self,
        app: AppHandle,
        installer_exe: &str,
        game_title: &str,
        wine_prefix: &str,
        proton_version: Option<&str>,
        install_dest_dir: Option<&str>,
    ) -> Result<String, String> {
        let exe_path = Path::new(installer_exe);
        if !exe_path.is_file() {
            return Err("Файл установщика не найден".to_string());
        }

        std::fs::create_dir_all(wine_prefix)
            .map_err(|e| format!("Не удалось создать префикс: {e}"))?;

        // If user picked a dedicated library disk folder, create a convenient symlink
        // inside drive_c/Games/<slug> so default C:\Games\<slug> installs directly onto that disk.
        if let Some(dest) = install_dest_dir.map(str::trim).filter(|s| !s.is_empty()) {
            let _ = std::fs::create_dir_all(dest);
            let games_dir = Path::new(wine_prefix).join("drive_c").join("Games");
            let _ = std::fs::create_dir_all(&games_dir);
            let slug: String = game_title
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            let link_name = if slug.trim_matches('_').is_empty() {
                "InstalledGame".to_string()
            } else {
                slug.trim_matches('_').to_string()
            };
            let link_path = games_dir.join(link_name);
            if !link_path.exists() {
                #[cfg(unix)]
                let _ = std::os::unix::fs::symlink(dest, &link_path);
            }
        }

        let session_id = uuid::Uuid::new_v4().to_string();
        let mut cmd = if Command::new("which")
            .arg("umu-run")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            let mut c = Command::new("umu-run");
            c.arg(exe_path);
            c
        } else {
            let mut c = Command::new("wine");
            c.arg(exe_path);
            c
        };

        cmd.env("WINEPREFIX", wine_prefix);
        cmd.env("GAMEID", "umu-default");
        if let Some(proton) = proton_version.map(str::trim).filter(|s| !s.is_empty()) {
            cmd.env("PROTONPATH", proton);
        }
        if let Some(parent) = exe_path.parent() {
            cmd.current_dir(parent);
        }
        cmd.stdout(Stdio::null()).stderr(Stdio::null());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Не удалось запустить установщик: {e}"))?;
        let pid = child.id();

        if let Ok(mut map) = self.active_installers.lock() {
            map.insert(session_id.clone(), (pid, wine_prefix.to_string()));
        }

        let _ = app.emit(
            "installer:state",
            InstallerStateEvent {
                session_id: session_id.clone(),
                state: "running".to_string(),
                pid: Some(pid),
                exit_code: None,
                message: None,
            },
        );

        let sid = session_id.clone();
        let installers_arc = self.active_installers.clone();
        std::thread::spawn(move || {
            let status = child.wait();
            if let Ok(mut map) = installers_arc.lock() {
                map.remove(&sid);
            }
            match status {
                Ok(st) => {
                    let code = st.code();
                    let _ = app.emit(
                        "installer:state",
                        InstallerStateEvent {
                            session_id: sid,
                            state: if st.success() {
                                "finished".to_string()
                            } else {
                                "failed".to_string()
                            },
                            pid: Some(pid),
                            exit_code: code,
                            message: None,
                        },
                    );
                }
                Err(e) => {
                    let _ = app.emit(
                        "installer:state",
                        InstallerStateEvent {
                            session_id: sid,
                            state: "failed".to_string(),
                            pid: Some(pid),
                            exit_code: None,
                            message: Some(e.to_string()),
                        },
                    );
                }
            }
        });

        Ok(session_id)
    }

    pub fn cancel_setup_installer(&self, session_id: &str) -> Result<(), String> {
        let entry = self
            .active_installers
            .lock()
            .ok()
            .and_then(|mut m| m.remove(session_id));
        if let Some((pid, prefix)) = entry {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
            let _ = Command::new("wineserver")
                .arg("-k")
                .env("WINEPREFIX", prefix)
                .status();
        }
        Ok(())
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
        let port = self.rpc_port.load(Ordering::Relaxed);
        if port == 0 {
            return;
        }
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
        let port = self.rpc_port.load(Ordering::Relaxed);
        if port == 0 {
            return;
        }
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

    /// Fetches and indexes a user-supplied JSON download source URL into SQLite FTS5.
    pub async fn fetch_hydra_source(&self, db: &Database, url: &str) -> Result<DownloadSource, String> {
        let client = reqwest::Client::builder()
            .user_agent("nopoxLauncher/0.2.3")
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
            .map_err(|e| format!("Некорректный JSON-каталог: {e}"))?;

        let source_name = parsed
            .name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| url.trim().to_string());
        let src = db.upsert_download_source(&source_name, url.trim(), parsed.downloads.len())?;

        let entries: Vec<HydraDownloadEntry> = parsed
            .downloads
            .into_iter()
            .map(|d| {
                let size_bytes = d
                    .file_size
                    .as_deref()
                    .map(parse_human_size_bytes)
                    .unwrap_or(0);
                let upload_ts = d
                    .upload_date
                    .as_deref()
                    .map(parse_upload_date_ts)
                    .unwrap_or(0);
                HydraDownloadEntry {
                    source_id: src.id.clone(),
                    source_name: src.name.clone(),
                    title: d.title,
                    uris: d.uris,
                    file_size: d.file_size,
                    size_bytes,
                    upload_date: d.upload_date,
                    upload_ts,
                }
            })
            .collect();

        db.replace_download_source_items(&src.id, &entries)?;
        Ok(src)
    }

    pub async fn refresh_all_sources(&self, db: &Database) -> Result<Vec<DownloadSource>, String> {
        let sources = db.list_download_sources()?;
        for s in &sources {
            let _ = self.fetch_hydra_source(db, &s.url).await;
        }
        db.list_download_sources()
    }
}

pub fn parse_human_size_bytes(raw: &str) -> u64 {
    let clean = raw.trim().replace(',', ".");
    let mut num_str = String::new();
    let mut unit_str = String::new();
    let mut seen_digit = false;
    for ch in clean.chars() {
        if ch.is_ascii_digit() || (ch == '.' && seen_digit) {
            seen_digit = true;
            num_str.push(ch);
        } else if seen_digit && !ch.is_whitespace() {
            unit_str.push(ch.to_ascii_lowercase());
        }
    }
    let val = num_str.parse::<f64>().unwrap_or(0.0);
    if val <= 0.0 {
        return 0;
    }
    let mult: f64 = if unit_str.starts_with("tb") || unit_str.starts_with("tib") || unit_str == "t" {
        1024.0 * 1024.0 * 1024.0 * 1024.0
    } else if unit_str.starts_with("gb") || unit_str.starts_with("gib") || unit_str == "g" {
        1024.0 * 1024.0 * 1024.0
    } else if unit_str.starts_with("mb") || unit_str.starts_with("mib") || unit_str == "m" {
        1024.0 * 1024.0
    } else if unit_str.starts_with("kb") || unit_str.starts_with("kib") || unit_str == "k" {
        1024.0
    } else {
        1.0
    };
    (val * mult) as u64
}

pub fn parse_upload_date_ts(raw: &str) -> i64 {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return 0;
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
        return dt.timestamp();
    }
    if let Ok(nd) = chrono::NaiveDate::parse_from_str(&trimmed[..trimmed.len().min(10)], "%Y-%m-%d")
    {
        return nd
            .and_hms_opt(0, 0, 0)
            .map(|dt| dt.and_utc().timestamp())
            .unwrap_or(0);
    }
    if let Ok(ts) = trimmed.parse::<i64>() {
        return ts;
    }
    0
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

// ── Minimal Pure-Rust Bencode Parser for Local `.torrent` File Previews ──────────────────────────

#[derive(Debug)]
enum BVal {
    Int(i64),
    Bytes(Vec<u8>),
    List(Vec<BVal>),
    Dict(Vec<(Vec<u8>, BVal)>),
}

impl BVal {
    fn dict_get(&self, key: &[u8]) -> Option<&BVal> {
        let BVal::Dict(entries) = self else {
            return None;
        };
        entries.iter().find(|(k, _)| k.as_slice() == key).map(|(_, v)| v)
    }

    fn as_str_lossy(&self) -> Option<String> {
        let BVal::Bytes(b) = self else {
            return None;
        };
        Some(String::from_utf8_lossy(b).to_string())
    }

    fn as_u64(&self) -> Option<u64> {
        let BVal::Int(n) = self else {
            return None;
        };
        (*n >= 0).then_some(*n as u64)
    }
}

fn parse_bencode(data: &[u8], pos: &mut usize) -> Result<BVal, String> {
    if *pos >= data.len() {
        return Err("Неожиданный конец .torrent файла".to_string());
    }
    match data[*pos] {
        b'i' => {
            *pos += 1;
            let end = data[*pos..]
                .iter()
                .position(|&b| b == b'e')
                .ok_or_else(|| "Некорректное целое в bencode".to_string())?;
            let s = std::str::from_utf8(&data[*pos..*pos + end])
                .map_err(|_| "Некорректная строка числа".to_string())?;
            let n = s
                .parse::<i64>()
                .map_err(|_| "Не удалось разобрать число в bencode".to_string())?;
            *pos += end + 1;
            Ok(BVal::Int(n))
        }
        b'l' => {
            *pos += 1;
            let mut list = Vec::new();
            while *pos < data.len() && data[*pos] != b'e' {
                list.push(parse_bencode(data, pos)?);
            }
            if *pos >= data.len() {
                return Err("Незакрытый список в bencode".to_string());
            }
            *pos += 1;
            Ok(BVal::List(list))
        }
        b'd' => {
            *pos += 1;
            let mut entries = Vec::new();
            while *pos < data.len() && data[*pos] != b'e' {
                let BVal::Bytes(key) = parse_bencode(data, pos)? else {
                    return Err("Ключ словаря в bencode не является строкой".to_string());
                };
                let val = parse_bencode(data, pos)?;
                entries.push((key, val));
            }
            if *pos >= data.len() {
                return Err("Незакрытый словарь в bencode".to_string());
            }
            *pos += 1;
            Ok(BVal::Dict(entries))
        }
        b'0'..=b'9' => {
            let colon = data[*pos..]
                .iter()
                .position(|&b| b == b':')
                .ok_or_else(|| "Ожидался ':' в строке bencode".to_string())?;
            let len_str = std::str::from_utf8(&data[*pos..*pos + colon])
                .map_err(|_| "Некорректная длина строки".to_string())?;
            let len = len_str
                .parse::<usize>()
                .map_err(|_| "Некорректное число длины строки".to_string())?;
            *pos += colon + 1;
            if *pos + len > data.len() {
                return Err("Длина строки выходит за пределы .torrent".to_string());
            }
            let bytes = data[*pos..*pos + len].to_vec();
            *pos += len;
            Ok(BVal::Bytes(bytes))
        }
        other => Err(format!("Неизвестный байт bencode: {other}")),
    }
}

pub fn parse_torrent_file(path: &str) -> Result<TorrentFilesResult, String> {
    let raw = std::fs::read(path).map_err(|e| format!("Не удалось открыть .torrent: {e}"))?;
    let mut pos = 0;
    let root = parse_bencode(&raw, &mut pos)?;
    let info = root
        .dict_get(b"info")
        .ok_or_else(|| "В .torrent файле отсутствует секция info".to_string())?;

    let title = info
        .dict_get(b"name.utf-8")
        .or_else(|| info.dict_get(b"name"))
        .and_then(BVal::as_str_lossy)
        .unwrap_or_else(|| {
            Path::new(path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Torrent")
                .to_string()
        });

    let mut files = Vec::new();
    let mut total_bytes = 0u64;

    if let Some(BVal::List(entries)) = info.dict_get(b"files") {
        for (idx, item) in entries.iter().enumerate() {
            let size_bytes = item.dict_get(b"length").and_then(BVal::as_u64).unwrap_or(0);
            let parts = item
                .dict_get(b"path.utf-8")
                .or_else(|| item.dict_get(b"path"))
                .and_then(|v| {
                    if let BVal::List(l) = v {
                        Some(
                            l.iter()
                                .filter_map(BVal::as_str_lossy)
                                .collect::<Vec<_>>()
                                .join("/"),
                        )
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| format!("file_{}", idx + 1));

            // Skip BitTorrent v1 padding files
            if parts.contains(".pad/") || parts.starts_with(".pad") {
                continue;
            }
            total_bytes = total_bytes.saturating_add(size_bytes);
            files.push(TorrentFileItem {
                index: idx + 1,
                path: parts,
                size_bytes,
                completed_bytes: 0,
                selected: true,
            });
        }
    } else if let Some(len) = info.dict_get(b"length").and_then(BVal::as_u64) {
        total_bytes = len;
        files.push(TorrentFileItem {
            index: 1,
            path: title.clone(),
            size_bytes: len,
            completed_bytes: 0,
            selected: true,
        });
    }

    Ok(TorrentFilesResult {
        ready: true,
        source_kind: "torrent".to_string(),
        title,
        gid: None,
        torrent_path: Some(path.to_string()),
        total_bytes,
        files,
    })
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
/// Returns `Ok(0)` cleanly when no archives are present so auto-import pipelines can call it unconditionally.
pub fn extract_archives_in_dir(dir: &str) -> Result<usize, String> {
    let root = Path::new(dir);
    if !root.is_dir() {
        return Err("Папка загрузки не найдена".to_string());
    }
    let mut extracted = 0usize;

    for entry in walkdir::WalkDir::new(root).max_depth(3).into_iter().flatten() {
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

        let ok = if name.ends_with(".zip")
            || name.ends_with(".7z")
            || name.ends_with(".7z.001")
            || name.ends_with(".zip.001")
        {
            Command::new("7z")
                .args(["x", "-y", &format!("-o{}", target_dir.to_string_lossy())])
                .arg(p)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else if (name.ends_with(".rar") && !name.contains(".part"))
            || name.ends_with(".part1.rar")
            || name.ends_with(".part01.rar")
            || name.ends_with(".part001.rar")
        {
            Command::new("unrar")
                .args(["x", "-o+"])
                .arg(p)
                .arg(target_dir)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else if name.ends_with(".tar.gz")
            || name.ends_with(".tgz")
            || name.ends_with(".tar.xz")
            || name.ends_with(".tar.zst")
        {
            Command::new("tar")
                .arg("-xf")
                .arg(p)
                .arg("-C")
                .arg(target_dir)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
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

    Ok(extracted)
}

/// Computes a clean per-download subdirectory inside `base_dir` so different versions/torrents
/// with the same root folder name never collide on `.aria2` info-hash control files.
pub fn resolve_download_subdir(base_dir: &str, hint: Option<&str>, uri: &str) -> String {
    let base = PathBuf::from(base_dir.trim());
    let sanitize = |raw: &str| -> String {
        let s: String = raw
            .chars()
            .map(|c| {
                if c == '/' || c == '\\' || c == ':' || c == '*' || c == '?' || c == '"' || c == '<' || c == '>' || c == '|' {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        s.trim().trim_matches('.').chars().take(90).collect()
    };

    // Extract short btih hash from magnet URI if present so even identical titles with different hashes stay isolated
    let short_hash = uri
        .to_ascii_lowercase()
        .split("btih:")
        .nth(1)
        .and_then(|rest| rest.split('&').next())
        .map(|h| h.chars().take(8).collect::<String>())
        .filter(|h| h.len() >= 6);

    if let Some(title) = hint.map(str::trim).filter(|s| !s.is_empty()) {
        let clean = sanitize(title);
        if !clean.is_empty() {
            let folder = if let Some(ref h) = short_hash {
                format!("{clean} [{h}]")
            } else {
                clean
            };
            return base.join(folder).to_string_lossy().to_string();
        }
    }

    if let Some(ref h) = short_hash {
        return base.join(format!("torrent-{h}")).to_string_lossy().to_string();
    }

    base.to_string_lossy().to_string()
}

/// Scans a directory for both setup installers (`setup.exe` / `install.exe`) and regular executables.
pub fn scan_download_dir(dir: &str) -> DownloadScanResult {
    let mut installers: Vec<(u64, PathBuf)> = Vec::new();
    for entry in walkdir::WalkDir::new(dir).max_depth(4).into_iter().flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if (lower.ends_with(".exe") || lower.ends_with(".msi"))
            && (lower == "setup.exe"
                || lower == "install.exe"
                || lower.starts_with("setup")
                || lower.contains("installer"))
            && !lower.contains("dxsetup")
            && !lower.contains("vcredist")
            && !lower.contains("unins")
        {
            let size = p.metadata().map(|m| m.len()).unwrap_or(0);
            installers.push((size, p.to_path_buf()));
        }
    }
    installers.sort_by(|a, b| {
        let a_exact = a.1.file_name().and_then(|n| n.to_str()).map(|s| s.eq_ignore_ascii_case("setup.exe")).unwrap_or(false);
        let b_exact = b.1.file_name().and_then(|n| n.to_str()).map(|s| s.eq_ignore_ascii_case("setup.exe")).unwrap_or(false);
        b_exact.cmp(&a_exact).then_with(|| b.0.cmp(&a.0))
    });

    DownloadScanResult {
        installers: installers
            .into_iter()
            .take(10)
            .map(|(_, p)| p.to_string_lossy().to_string())
            .collect(),
        executables: scan_executables_in_dir(dir),
    }
}

/// Scans a freshly installed Wine prefix (`drive_c/Games`, `Program Files*`) and optional extra folder
/// to detect the final game `.exe`.
pub fn scan_installed_game_exes(
    wine_prefix: &str,
    extra_dir: Option<&str>,
) -> Vec<InstalledExeCandidate> {
    let ignored_names = [
        "unins",
        "vcredist",
        "dxsetup",
        "crashhandler",
        "crashreport",
        "unitycrashhandler",
        "ue4prereq",
        "ueprereq",
        "directx",
        "dotnet",
        "redist",
        "setup",
        "install",
        "vc_redist",
        "physx",
        "openal",
        "ndp",
        "easyanticheat_setup",
        "quicksfv",
        "verify",
    ];
    let ignored_dirs = [
        "common files",
        "internet explorer",
        "windows media player",
        "windows nt",
        "reference assemblies",
        "msbuild",
        "windows",
        "users",
    ];

    let mut roots: Vec<PathBuf> = Vec::new();
    let drive_c = Path::new(wine_prefix).join("drive_c");
    for sub in ["Games", "Program Files", "Program Files (x86)"] {
        let candidate = drive_c.join(sub);
        if candidate.is_dir() {
            roots.push(candidate);
        }
    }
    if let Some(extra) = extra_dir.map(str::trim).filter(|s| !s.is_empty()) {
        let ep = PathBuf::from(extra);
        if ep.is_dir() {
            roots.push(ep);
        }
    }

    let mut seen = std::collections::HashSet::new();
    let mut found: Vec<(u64, InstalledExeCandidate)> = Vec::new();

    for root in roots {
        for entry in walkdir::WalkDir::new(&root)
            .follow_links(true)
            .max_depth(5)
            .into_iter()
            .flatten()
        {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let lower_path = p.to_string_lossy().to_ascii_lowercase();
            if ignored_dirs
                .iter()
                .any(|d| lower_path.contains(&format!("/{d}/")))
            {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            if !lower.ends_with(".exe") {
                continue;
            }
            if ignored_names.iter().any(|bad| lower.contains(bad)) {
                continue;
            }
            let canonical = p
                .canonicalize()
                .unwrap_or_else(|_| p.to_path_buf())
                .to_string_lossy()
                .to_string();
            if !seen.insert(canonical.clone()) {
                continue;
            }
            let size_bytes = p.metadata().map(|m| m.len()).unwrap_or(0);
            let display_name = p
                .strip_prefix(&root)
                .map(|r| r.to_string_lossy().to_string())
                .unwrap_or_else(|_| name.to_string());
            found.push((
                size_bytes,
                InstalledExeCandidate {
                    path: canonical,
                    display_name,
                    size_bytes,
                },
            ));
        }
    }

    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().take(20).map(|(_, c)| c).collect()
}

fn copy_dir_filtered(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("Не удалось создать папку {}: {e}", dst.display()))?;
    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = entry.file_name();
        let lower = name.to_string_lossy().to_ascii_lowercase();
        // Skip aria2 control files and raw downloaded archives when moving clean game files
        if lower.ends_with(".aria2")
            || lower.ends_with(".zip")
            || lower.ends_with(".rar")
            || lower.ends_with(".7z")
            || lower.ends_with(".7z.001")
            || lower.ends_with(".zip.001")
            || lower.ends_with(".tar.gz")
            || lower.ends_with(".tar.xz")
            || lower.ends_with(".tar.zst")
        {
            continue;
        }
        let target = dst.join(&name);
        let ft = entry.file_type().map_err(|e| e.to_string())?;
        if ft.is_dir() {
            copy_dir_filtered(&path, &target)?;
        } else if ft.is_symlink() {
            #[cfg(unix)]
            if let Ok(link_target) = std::fs::read_link(&path) {
                let _ = std::os::unix::fs::symlink(link_target, &target);
            }
        } else {
            std::fs::copy(&path, &target)
                .map_err(|e| format!("Ошибка копирования {}: {e}", path.display()))?;
            #[cfg(unix)]
            if let Ok(meta) = std::fs::metadata(&path) {
                let _ = std::fs::set_permissions(&target, meta.permissions());
            }
        }
    }
    Ok(())
}

/// Moves an extracted portable game from the internal download staging directory into
/// `<dest_games_root>/<clean_title>`, skipping leftover `.aria2` / archive files, and cleans up
/// the temporary staging directory.
pub fn finalize_downloaded_game(
    staging_dir: &str,
    exe_path: &str,
    clean_title: &str,
    dest_games_root: &str,
    protected_roots: &[String],
) -> Result<FinalizedGameInstall, String> {
    let staging = Path::new(staging_dir);
    let exe = Path::new(exe_path);
    if !staging.is_dir() || !exe.is_file() {
        return Err("Исходная папка или .exe не найдены".to_string());
    }

    let safe_name: String = clean_title
        .chars()
        .map(|c| {
            if c == '/' || c == '\\' || c == ':' || c == '*' || c == '?' || c == '"' || c == '<' || c == '>' || c == '|' {
                '_'
            } else {
                c
            }
        })
        .collect();
    let folder_name = safe_name.trim().trim_matches('.');
    let folder_name = if folder_name.is_empty() { "Game" } else { folder_name };

    // Determine the real root folder of the game inside `staging`:
    // If staging contains a single game subdirectory holding the exe, copy that directory directly
    // so we don't nest `~/Games/Balatro/Balatro (2024)/Balatro.exe`.
    let mut source_root = staging.to_path_buf();
    if let Ok(rel) = exe.strip_prefix(staging) {
        let mut comps = rel.components();
        if let Some(first) = comps.next() {
            if comps.next().is_some() {
                let sub = staging.join(first.as_os_str());
                if sub.is_dir() {
                    source_root = sub;
                }
            }
        }
    }

    let dest_root = Path::new(dest_games_root.trim());
    std::fs::create_dir_all(dest_root)
        .map_err(|e| format!("Не удалось создать папку игр {}: {e}", dest_root.display()))?;

    let mut target_dir = dest_root.join(folder_name);
    if target_dir.exists() && target_dir != source_root {
        // Avoid clobbering an unrelated existing folder unless empty
        let is_empty = std::fs::read_dir(&target_dir)
            .map(|mut it| it.next().is_none())
            .unwrap_or(false);
        if !is_empty {
            let suffix = chrono::Utc::now().timestamp() % 10000;
            target_dir = dest_root.join(format!("{folder_name}-{suffix}"));
        }
    }

    let rel_exe = exe
        .strip_prefix(&source_root)
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|_| PathBuf::from(exe.file_name().unwrap_or_default()));

    // Check whether source_root has any leftover archives or .aria2 files; if none and same FS,
    // try instant rename first, else filtered copy.
    let has_junk = walkdir::WalkDir::new(&source_root)
        .max_depth(3)
        .into_iter()
        .flatten()
        .any(|e| {
            if !e.file_type().is_file() {
                return false;
            }
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            n.ends_with(".aria2")
                || n.ends_with(".zip")
                || n.ends_with(".rar")
                || n.ends_with(".7z")
                || n.ends_with(".tar.gz")
        });

    let moved_via_rename = !has_junk && std::fs::rename(&source_root, &target_dir).is_ok();
    if !moved_via_rename {
        copy_dir_filtered(&source_root, &target_dir)?;
    }

    let final_exe = target_dir.join(&rel_exe);
    if !final_exe.is_file() {
        return Err(format!(
            "После переноса не найден исполняемый файл {}",
            final_exe.display()
        ));
    }

    // Safely clean up the temporary staging folder (never deletes protected roots)
    let _ = cleanup_installer_dir(staging_dir, protected_roots);

    Ok(FinalizedGameInstall {
        install_dir: target_dir.to_string_lossy().to_string(),
        exe_path: final_exe.to_string_lossy().to_string(),
    })
}

/// Safely removes temporary installer files (refuses to delete root, `$HOME`, or top-level disk roots).
pub fn cleanup_installer_dir(path: &str, protected_roots: &[String]) -> Result<u64, String> {
    let target = Path::new(path);
    if !target.exists() {
        return Ok(0);
    }
    let canon = target
        .canonicalize()
        .map_err(|e| format!("Некорректный путь: {e}"))?;

    if canon == Path::new("/") || canon.components().count() <= 3 {
        return Err("Отказ: небезопасный путь для удаления".to_string());
    }
    if let Some(home) = dirs::home_dir().and_then(|h| h.canonicalize().ok()) {
        if canon == home {
            return Err("Отказ: нельзя удалить домашнюю директорию".to_string());
        }
    }
    for root in protected_roots {
        if let Ok(rc) = Path::new(root).canonicalize() {
            if canon == rc {
                return Err(
                    "Отказ: нельзя удалить корневую папку загрузок или библиотеки целиком (удалите конкретную подпапку установщика)"
                        .to_string(),
                );
            }
        }
    }

    let mut freed = 0u64;
    if canon.is_dir() {
        for entry in walkdir::WalkDir::new(&canon).into_iter().flatten() {
            if entry.file_type().is_file() {
                freed = freed.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
            }
        }
        std::fs::remove_dir_all(&canon)
            .map_err(|e| format!("Не удалось удалить папку установщика: {e}"))?;
    } else {
        freed = canon.metadata().map(|m| m.len()).unwrap_or(0);
        std::fs::remove_file(&canon)
            .map_err(|e| format!("Не удалось удалить файл установщика: {e}"))?;
    }

    Ok(freed)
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
