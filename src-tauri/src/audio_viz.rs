use std::f32::consts::PI;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};

const SAMPLE_RATE: f32 = 24_000.0;
const FRAME_SAMPLES: usize = 720; // 30ms (~33 Hz updates)
const BANDS: usize = 24;

#[derive(Default)]
pub struct AudioVizManager {
    running: Arc<AtomicBool>,
    child_pid: Arc<Mutex<Option<u32>>>,
}

impl AudioVizManager {
    pub fn set_enabled(&self, app: AppHandle, enabled: bool) {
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
                let Some(mut child) = spawn_monitor_capture() else {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                    continue;
                };
                if let Ok(mut guard) = child_pid.lock() {
                    *guard = Some(child.id());
                }

                let Some(mut stdout) = child.stdout.take() else {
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
                        // Hann window to reduce spectral leakage
                        let w = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FRAME_SAMPLES as f32 - 1.0)).cos());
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
                            // Gentle tilt so mids/highs stay visually balanced against bass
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

                    // Adaptive gain control
                    agc_peak = (agc_peak * 0.985).max(frame_peak).max(0.06);

                    for b in 0..BANDS {
                        let norm = (raw_bands[b] / agc_peak).clamp(0.0, 1.0);
                        let alpha = if norm > smoothed[b] { 0.42 } else { 0.16 };
                        smoothed[b] = smoothed[b] + (norm - smoothed[b]) * alpha;
                        if smoothed[b] < 0.004 {
                            smoothed[b] = 0.0;
                        }
                    }

                    // Emit while audio is active or decaying; throttle during long silence
                    if silent_frames < 45 || silent_frames % 15 == 0 {
                        let _ = app.emit("audio:spectrum", smoothed.to_vec());
                    }
                }

                let _ = child.kill();
                let _ = child.wait();
                if let Ok(mut guard) = child_pid.lock() {
                    *guard = None;
                }
                if running.load(Ordering::SeqCst) {
                    std::thread::sleep(std::time::Duration::from_millis(800));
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

fn spawn_monitor_capture() -> Option<Child> {
    // 1. Try PipeWire PulseAudio compat monitor directly
    if let Ok(child) = Command::new("parec")
        .args([
            "--format=s16le",
            "--rate=24000",
            "--channels=1",
            "--latency-msec=30",
            "--device=@DEFAULT_MONITOR@",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        return Some(child);
    }

    // 2. Fallback: query default sink name via pactl and append .monitor
    let sink = Command::new("pactl")
        .args(["get-default-sink"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())?;

    Command::new("parec")
        .args([
            "--format=s16le",
            "--rate=24000",
            "--channels=1",
            "--latency-msec=30",
            &format!("--device={sink}.monitor"),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()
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
