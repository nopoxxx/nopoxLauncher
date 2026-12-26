use serde_json::json;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

// Generic public Discord Rich Presence Application ID for Linux launcher display
const DEFAULT_DISCORD_APP_ID: &str = "1319991253425455144";

pub struct DiscordRpc {
    stream: Mutex<Option<UnixStream>>,
}

impl Default for DiscordRpc {
    fn default() -> Self {
        Self {
            stream: Mutex::new(None),
        }
    }
}

impl DiscordRpc {
    fn find_socket_paths() -> Vec<PathBuf> {
        let mut dirs_to_check = Vec::new();
        if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
            dirs_to_check.push(PathBuf::from(&xdg));
            dirs_to_check.push(PathBuf::from(&xdg).join("app/com.discordapp.Discord"));
        }
        dirs_to_check.push(PathBuf::from("/tmp"));

        let mut paths = Vec::new();
        for dir in dirs_to_check {
            for i in 0..10 {
                let p = dir.join(format!("discord-ipc-{i}"));
                if p.exists() {
                    paths.push(p);
                }
            }
        }
        paths
    }

    fn write_frame(stream: &mut UnixStream, opcode: u32, payload: &str) -> std::io::Result<()> {
        let bytes = payload.as_bytes();
        let mut buf = Vec::with_capacity(8 + bytes.len());
        buf.extend_from_slice(&opcode.to_le_bytes());
        buf.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        buf.extend_from_slice(bytes);
        stream.write_all(&buf)?;
        // Drain response best-effort with short timeout
        let mut header = [0u8; 8];
        if stream.read_exact(&mut header).is_ok() {
            let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
            if len > 0 && len < 65536 {
                let mut body = vec![0u8; len];
                let _ = stream.read_exact(&mut body);
            }
        }
        Ok(())
    }

    fn ensure_connected(guard: &mut Option<UnixStream>) -> bool {
        if guard.is_some() {
            return true;
        }
        for path in Self::find_socket_paths() {
            if let Ok(mut s) = UnixStream::connect(&path) {
                let _ = s.set_read_timeout(Some(Duration::from_millis(350)));
                let _ = s.set_write_timeout(Some(Duration::from_millis(350)));
                let handshake = json!({ "v": 1, "client_id": DEFAULT_DISCORD_APP_ID }).to_string();
                if Self::write_frame(&mut s, 0, &handshake).is_ok() {
                    *guard = Some(s);
                    return true;
                }
            }
        }
        false
    }

    pub fn set_playing(&self, game_title: &str, details: &str) {
        let Ok(mut guard) = self.stream.lock() else {
            return;
        };
        if !Self::ensure_connected(&mut guard) {
            return;
        }
        let pid = std::process::id();
        let now = chrono::Utc::now().timestamp();
        let nonce = uuid::Uuid::new_v4().to_string();
        let payload = json!({
            "cmd": "SET_ACTIVITY",
            "args": {
                "pid": pid,
                "activity": {
                    "details": game_title,
                    "state": details,
                    "timestamps": { "start": now }
                }
            },
            "nonce": nonce
        })
        .to_string();

        if let Some(ref mut s) = *guard {
            if Self::write_frame(s, 1, &payload).is_err() {
                *guard = None;
            }
        }
    }

    pub fn clear(&self) {
        let Ok(mut guard) = self.stream.lock() else {
            return;
        };
        if let Some(ref mut s) = *guard {
            let pid = std::process::id();
            let nonce = uuid::Uuid::new_v4().to_string();
            let payload = json!({
                "cmd": "SET_ACTIVITY",
                "args": { "pid": pid },
                "nonce": nonce
            })
            .to_string();
            if Self::write_frame(s, 1, &payload).is_err() {
                *guard = None;
            }
        }
    }
}
