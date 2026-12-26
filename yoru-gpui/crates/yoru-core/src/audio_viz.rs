use crate::events::{EventBus, YoruEvent};
use std::f32::consts::PI;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const SAMPLE_RATE: f32 = 24_000.0;
const FRAME_SAMPLES: usize = 720; // 30ms (~33 Hz updates)
const BANDS: usize = 24;

#[derive(Default)]
pub struct AudioVizManager {
    running: Arc<AtomicBool>,
    child_pid: Arc<Mutex<Option<u32>>>,
}

impl AudioVizManager {
    pub fn set_enabled(&self, events: EventBus, enabled: bool) {
        if !enabled {
            self.stop();
            return;
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return; // already running
        }

        let running = self.running.clone();
        let child_pid = self.child_pid.clone();

        std::thread::spawn(move || {
            let freqs = band_frequencies();
            let mut smoothed = [0.0f32; BANDS];
            let mut agc_peak = 0.08f32;

            while running.load(Ordering::SeqCst) {
                let Some(target_serial) = find_active_music_node_serial() else {
                    // Decay smoothly to zero when no music player is active
                    let mut any_nonzero = false;
                    for s in &mut smoothed {
                        *s *= 0.65;
                        if *s < 0.004 {
                            *s = 0.0;
                        } else {
                            any_nonzero = true;
                        }
                    }
                    events.emit(YoruEvent::AudioSpectrum(smoothed.to_vec()));
                    std::thread::sleep(std::time::Duration::from_millis(if any_nonzero {
                        60
                    } else {
                        1000
                    }));
                    continue;
                };

                let Some(mut child) = spawn_pw_node_capture(target_serial) else {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    continue;
                };

                let pid = child.id();
                if let Ok(mut guard) = child_pid.lock() {
                    *guard = Some(pid);
                }

                // Companion watchdog: kills pw-cat if music pauses or switches to another player
                let session_alive = Arc::new(AtomicBool::new(true));
                let wd_alive = session_alive.clone();
                let wd_running = running.clone();
                std::thread::spawn(move || {
                    while wd_alive.load(Ordering::SeqCst) && wd_running.load(Ordering::SeqCst) {
                        std::thread::sleep(std::time::Duration::from_millis(1400));
                        if !wd_alive.load(Ordering::SeqCst) || !wd_running.load(Ordering::SeqCst) {
                            break;
                        }
                        let current = find_active_music_node_serial();
                        if current != Some(target_serial) {
                            let _ = Command::new("kill")
                                .args(["-TERM", &pid.to_string()])
                                .output();
                            break;
                        }
                    }
                });

                let Some(mut stdout) = child.stdout.take() else {
                    session_alive.store(false, Ordering::SeqCst);
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                };

                let mut raw = vec![0u8; FRAME_SAMPLES * 2];
                let mut samples = vec![0.0f32; FRAME_SAMPLES];
                let mut silent_frames = 0u32;

                while running.load(Ordering::SeqCst) {
                    if stdout.read_exact(&mut raw).is_err() {
                        break;
                    }

                    let mut energy_sum = 0.0f32;
                    for i in 0..FRAME_SAMPLES {
                        let s = i16::from_le_bytes([raw[i * 2], raw[i * 2 + 1]]) as f32 / 32768.0;
                        let w = 0.5
                            * (1.0 - (2.0 * PI * i as f32 / (FRAME_SAMPLES as f32 - 1.0)).cos());
                        samples[i] = s * w;
                        energy_sum += s * s;
                    }
                    let rms = (energy_sum / FRAME_SAMPLES as f32).sqrt();

                    let mut frame_peak = 0.0f32;
                    let mut raw_bands = [0.0f32; BANDS];
                    if rms > 0.0008 {
                        silent_frames = 0;
                        for (b, &freq) in freqs.iter().enumerate() {
                            let mag = goertzel_magnitude(&samples, freq);
                            let tilt = 1.0 + (b as f32 / BANDS as f32) * 1.35;
                            let val = (mag * tilt).sqrt();
                            raw_bands[b] = val;
                            if val > frame_peak {
                                frame_peak = val;
                            }
                        }
                    } else {
                        silent_frames = silent_frames.saturating_add(1);
                    }

                    agc_peak = (agc_peak * 0.985).max(frame_peak).max(0.06);

                    for b in 0..BANDS {
                        let norm = (raw_bands[b] / agc_peak).clamp(0.0, 1.0);
                        let alpha = if norm > smoothed[b] { 0.42 } else { 0.16 };
                        smoothed[b] = smoothed[b] + (norm - smoothed[b]) * alpha;
                        if smoothed[b] < 0.004 {
                            smoothed[b] = 0.0;
                        }
                    }

                    if silent_frames < 45 || silent_frames % 15 == 0 {
                        events.emit(YoruEvent::AudioSpectrum(smoothed.to_vec()));
                    }
                }

                session_alive.store(false, Ordering::SeqCst);
                let _ = child.kill();
                let _ = child.wait();
                if let Ok(mut guard) = child_pid.lock() {
                    *guard = None;
                }
            }
        });
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.child_pid.lock() {
            if let Some(pid) = guard.take() {
                let _ = Command::new("kill")
                    .args(["-TERM", &pid.to_string()])
                    .output();
            }
        }
    }
}

/// Captures raw s16le mono PCM directly from a specific PipeWire playback node (`object.serial`),
/// isolating ONLY the music player stream (ignoring Discord, games, system sounds, etc.).
fn spawn_pw_node_capture(target_serial: u64) -> Option<Child> {
    Command::new("pw-cat")
        .args([
            "--record",
            "--raw",
            "--format=s16",
            "--rate=24000",
            "--channels=1",
            "--latency=30ms",
            "--target",
            &target_serial.to_string(),
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// Checks MPRIS (`playerctl`) for active playing music browsers/players (e.g. Helium/Chromium
/// playing YouTube Music, Spotify Web, Yandex Music, SoundCloud, VK Music).
fn active_mpris_music_players() -> Vec<String> {
    let Ok(out) = Command::new("playerctl")
        .args([
            "-a",
            "metadata",
            "--format",
            "{{playerName}}\t{{status}}\t{{xesam:url}}\t{{xesam:title}}",
        ])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }

    let mut matched = Vec::new();
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let mut parts = line.splitn(4, '\t');
        let player = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        let status = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        let url = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        let title = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        if status != "playing" {
            continue;
        }
        if is_music_app_name(&player) || is_music_url_or_title(&url) || is_music_url_or_title(&title)
        {
            matched.push(player);
        }
    }
    matched
}

fn is_music_app_name(s: &str) -> bool {
    const MUSIC_APPS: &[&str] = &[
        "spotify",
        "spotify_player",
        "ncspot",
        "spotifyd",
        "ytm",
        "ytm-rs",
        "youtube music",
        "youtube-music",
        "pear-desktop",
        "yandex",
        "yandexmusic",
        "yandex-music",
        "yamusic",
        "apple music",
        "cider",
        "tidal",
        "deezer",
        "soundcloud",
        "vk music",
        "vk-music",
        "audacious",
        "strawberry",
        "clementine",
        "rhythmbox",
        "amberol",
        "elisa",
        "lollypop",
        "feishin",
        "harmonoid",
        "supersonic",
        "mpd",
        "cmus",
        "deadbeef",
        "plexamp",
        "nuclear",
        "spotube",
        "g4music",
        "gapless",
        "musikcube",
        "foobar",
        "aimp",
    ];
    MUSIC_APPS.iter().any(|kw| s.contains(kw))
}

fn is_music_url_or_title(s: &str) -> bool {
    const MUSIC_HINTS: &[&str] = &[
        "music.youtube.com",
        "youtube music",
        "open.spotify.com",
        "spotify",
        "music.yandex",
        "yandex music",
        "яндекс музыка",
        "яндекс.музыка",
        "soundcloud.com",
        "soundcloud",
        "music.apple.com",
        "listen.tidal.com",
        "deezer.com",
        "bandcamp.com",
        "vk.com/audios",
        "vk.com/music",
        "vk музыка",
    ];
    MUSIC_HINTS.iter().any(|kw| s.contains(kw))
}

/// Scans `pw-dump` for currently running `Stream/Output/Audio` nodes belonging to music apps
/// (Spotify, YouTube Music / ytm-rs, Yandex Music, SoundCloud, browser music tabs, etc.)
/// and returns the highest-priority node's `object.serial`.
fn find_active_music_node_serial() -> Option<u64> {
    let out = Command::new("pw-dump").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let items: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let arr = items.as_array()?;
    let mpris_players = active_mpris_music_players();

    let mut best: Option<(u8, u64)> = None; // (priority, serial)

    for obj in arr {
        if obj.get("type").and_then(|v| v.as_str()) != Some("PipeWire:Interface:Node") {
            continue;
        }
        let Some(info) = obj.get("info") else {
            continue;
        };
        let state = info.get("state").and_then(|v| v.as_str()).unwrap_or("");
        if state != "running" {
            continue;
        }
        let Some(props) = info.get("props") else {
            continue;
        };
        if props.get("media.class").and_then(|v| v.as_str()) != Some("Stream/Output/Audio") {
            continue;
        }

        let serial = props
            .get("object.serial")
            .and_then(|v| v.as_u64())
            .or_else(|| obj.get("id").and_then(|v| v.as_u64()))
            .unwrap_or(0);
        if serial == 0 {
            continue;
        }

        let app_name = props
            .get("application.name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let binary = props
            .get("application.process.binary")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let node_name = props
            .get("node.name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let media_name = props
            .get("media.name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let media_role = props
            .get("media.role")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        // Never capture nopoxLauncher's own UI sounds or voice chat
        if app_name.contains("nopox")
            || binary.contains("nopox")
            || app_name.contains("discord")
            || app_name.contains("vesktop")
            || app_name.contains("teamspeak")
            || app_name.contains("telegram")
            || media_role == "communication"
        {
            continue;
        }

        let mut priority = 0u8;
        if is_music_app_name(&app_name)
            || is_music_app_name(&binary)
            || is_music_app_name(&node_name)
        {
            priority = 3; // Dedicated music app (Spotify, ytm-rs, Yandex Music, etc.)
        } else if is_music_url_or_title(&media_name) {
            priority = 2; // Browser / webview tab clearly playing a music service
        } else if !mpris_players.is_empty() {
            // Browser stream matching an active MPRIS music player (e.g. chromium/helium/firefox)
            let is_browser = ["chromium", "chrome", "helium", "firefox", "brave", "vivaldi", "zen", "opera", "edge"]
                .iter()
                .any(|b| app_name.contains(b) || binary.contains(b) || node_name.contains(b));
            if is_browser
                && mpris_players.iter().any(|mp| {
                    app_name.contains(mp)
                        || binary.contains(mp)
                        || mp.contains("chromium")
                        || mp.contains("chrome")
                        || mp.contains("firefox")
                })
            {
                priority = 1;
            }
        }

        if priority > 0 && best.map(|(p, _)| priority > p).unwrap_or(true) {
            best = Some((priority, serial));
        }
    }

    best.map(|(_, s)| s)
}

fn band_frequencies() -> [f32; BANDS] {
    let mut freqs = [0.0f32; BANDS];
    let f_min: f32 = 55.0;
    let f_max: f32 = 8500.0;
    let ratio = (f_max / f_min).powf(1.0 / (BANDS as f32 - 1.0));
    for (i, slot) in freqs.iter_mut().enumerate() {
        *slot = f_min * ratio.powi(i as i32);
    }
    freqs
}

fn goertzel_magnitude(samples: &[f32], target_freq: f32) -> f32 {
    let n = samples.len() as f32;
    let k = (0.5 + (n * target_freq) / SAMPLE_RATE).floor();
    let omega = (2.0 * PI * k) / n;
    let coeff = 2.0 * omega.cos();
    let mut q0: f32;
    let mut q1 = 0.0f32;
    let mut q2 = 0.0f32;

    for &s in samples {
        q0 = coeff * q1 - q2 + s;
        q2 = q1;
        q1 = q0;
    }

    let power = (q1 * q1 + q2 * q2 - q1 * q2 * coeff).max(0.0);
    power.sqrt() / (n * 0.5)
}
