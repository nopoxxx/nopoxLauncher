use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const SAMPLE_RATE: f32 = 44_100.0;
const CHUNK_SAMPLES: usize = 220; // 5ms low-latency real-time mix frames

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WaveType {
    Sine,
    Triangle,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SfxKind {
    Hover,
    Click,
    Back,
    Launch,
    Panic,
    RouletteWin,
}

struct ToneVoice {
    freq_start: f32,
    freq_end: f32,
    duration: f32,
    delay: f32,
    elapsed: f32,
    phase: f32,
    gain_peak: f32,
    wave: WaveType,
    lp_alpha: f32,
    lp_state: f32,
}

struct MixerState {
    voices: Vec<ToneVoice>,
    last_hover_at: Instant,
    // Ambient evolving chord synth (1:1 with nopoxLauncher audio.ts)
    ambient_enabled: bool,
    ambient_volume: f32,
    ambient_paused_for_game: bool,
    ambient_gain_cur: f32,
    ambient_chord_idx: usize,
    ambient_chord_t: f32,
    ambient_freqs: [f32; 4],
    ambient_phases: [f32; 4],
    ambient_lfo_phase: f32,
    ambient_lp_state: f32,
}

impl Default for MixerState {
    fn default() -> Self {
        Self {
            voices: Vec::with_capacity(32),
            last_hover_at: Instant::now() - Duration::from_secs(1),
            ambient_enabled: false,
            ambient_volume: 0.25,
            ambient_paused_for_game: false,
            ambient_gain_cur: 0.0,
            ambient_chord_idx: 0,
            ambient_chord_t: 0.0,
            ambient_freqs: [130.81, 196.0, 293.66, 329.63],
            ambient_phases: [0.0; 4],
            ambient_lfo_phase: 0.0,
            ambient_lp_state: 0.0,
        }
    }
}

static MIXER: OnceLock<Mutex<MixerState>> = OnceLock::new();
static THREAD_STARTED: OnceLock<()> = OnceLock::new();

fn ensure_audio_thread() {
    THREAD_STARTED.get_or_init(|| {
        let state = MIXER.get_or_init(|| Mutex::new(MixerState::default()));
        std::thread::spawn(move || {
            run_audio_loop(state);
        });
    });
}

fn run_audio_loop(state: &'static Mutex<MixerState>) {
    const CHORDS: [[f32; 4]; 4] = [
        [130.81, 196.0, 293.66, 329.63], // Cadd9
        [110.0, 164.81, 246.94, 261.63], // Am9
        [87.31, 130.81, 196.0, 220.0],   // Fmaj9
        [98.0, 146.83, 220.0, 246.94],   // G6/9
    ];

    let mut child = Command::new("pw-play")
        .args([
            "--raw",
            "--rate",
            "44100",
            "--channels",
            "1",
            "--format",
            "s16",
            "--latency=0.015",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .or_else(|_| {
            Command::new("paplay")
                .args([
                    "--raw",
                    "--rate=44100",
                    "--channels=1",
                    "--format=s16le",
                    "--latency-msec=15",
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        })
        .ok();

    let Some(mut child_proc) = child.take() else {
        return;
    };
    let Some(mut stdin) = child_proc.stdin.take() else {
        return;
    };

    let mut pcm_bytes = vec![0u8; CHUNK_SAMPLES * 2];
    let dt = 1.0 / SAMPLE_RATE;
    // Pace writes strictly in real time so the 64KB Linux kernel pipe NEVER queues ~750ms of silence!
    let chunk_dur = Duration::from_secs_f64(CHUNK_SAMPLES as f64 / SAMPLE_RATE as f64);
    let mut next_tick = Instant::now();

    loop {
        let now = Instant::now();
        if next_tick > now {
            std::thread::sleep(next_tick - now);
        } else if now.duration_since(next_tick) > Duration::from_millis(40) {
            next_tick = now;
        }
        next_tick += chunk_dur;
        if let Ok(mut st) = state.lock() {
            // Smoothly evolve ambient chord every 9.5s
            st.ambient_chord_t += CHUNK_SAMPLES as f32 * dt;
            if st.ambient_chord_t >= 9.5 {
                st.ambient_chord_t = 0.0;
                st.ambient_chord_idx = (st.ambient_chord_idx + 1) % CHORDS.len();
            }
            let tgt_chord = CHORDS[st.ambient_chord_idx];
            let amb_tgt_gain = if st.ambient_enabled && !st.ambient_paused_for_game {
                (st.ambient_volume * 0.16).clamp(0.0, 0.25)
            } else {
                0.0
            };

            let has_work = !st.voices.is_empty() || st.ambient_gain_cur > 0.0002 || amb_tgt_gain > 0.0002;
            if !has_work {
                pcm_bytes.fill(0);
            } else {
                for i in 0..CHUNK_SAMPLES {
                    let mut sample = 0.0_f32;

                    // 1. Mix active polyphonic UI SFX voices
                    for v in &mut st.voices {
                        v.elapsed += dt;
                        if v.elapsed < v.delay {
                            continue;
                        }
                        let t = v.elapsed - v.delay;
                        if t > v.duration {
                            continue;
                        }
                        let u = (t / v.duration).clamp(0.0, 1.0);
                        let freq = if (v.freq_end - v.freq_start).abs() > 0.1 {
                            v.freq_start * (v.freq_end / v.freq_start).powf(u)
                        } else {
                            v.freq_start
                        };
                        v.phase = (v.phase + freq * dt) % 1.0;
                        let raw = match v.wave {
                            WaveType::Sine => (v.phase * std::f32::consts::TAU).sin(),
                            WaveType::Triangle => {
                                let p = v.phase;
                                if p < 0.25 {
                                    p * 4.0
                                } else if p < 0.75 {
                                    2.0 - p * 4.0
                                } else {
                                    p * 4.0 - 4.0
                                }
                            }
                        };
                        // 1-pole lowpass filter
                        v.lp_state += (raw - v.lp_state) * v.lp_alpha;
                        // Smooth 8ms attack + exponential decay + smooth tail to zero
                        let env = if t < 0.008 {
                            t / 0.008
                        } else {
                            let rem = (1.0 - (t - 0.008) / (v.duration - 0.008).max(0.005)).clamp(0.0, 1.0);
                            rem * rem * rem
                        };
                        sample += v.lp_state * v.gain_peak * env;
                    }

                    // 2. Mix warm evolving ambient menu pad
                    let gain_rate = if amb_tgt_gain < st.ambient_gain_cur { 0.85 } else { 0.55 };
                    st.ambient_gain_cur += (amb_tgt_gain - st.ambient_gain_cur) * (dt * gain_rate);
                    if st.ambient_gain_cur > 0.0001 {
                        st.ambient_lfo_phase = (st.ambient_lfo_phase + 0.075 * dt) % 1.0;
                        let cutoff = 480.0 + (st.ambient_lfo_phase * std::f32::consts::TAU).sin() * 140.0;
                        let lp_a = (std::f32::consts::TAU * cutoff * dt / (std::f32::consts::TAU * cutoff * dt + 1.0))
                            .clamp(0.01, 0.99);
                        let mut pad = 0.0_f32;
                        for vi in 0..4 {
                            // Silky 4.5s glide to next chord
                            st.ambient_freqs[vi] += (tgt_chord[vi] - st.ambient_freqs[vi]) * (dt * 0.45);
                            let detune = 1.0 + (vi as f32 - 1.5) * 0.0025;
                            st.ambient_phases[vi] = (st.ambient_phases[vi] + st.ambient_freqs[vi] * detune * dt) % 1.0;
                            let w = (st.ambient_phases[vi] * std::f32::consts::TAU).sin();
                            let w_gain = if vi == 0 { 0.34 } else { 0.22 };
                            pad += w * w_gain;
                        }
                        st.ambient_lp_state += (pad - st.ambient_lp_state) * lp_a;
                        sample += st.ambient_lp_state * st.ambient_gain_cur;
                    }

                    // Soft clip & convert to s16le
                    let clamped = sample.tanh().clamp(-0.98, 0.98);
                    let s16 = (clamped * i16::MAX as f32) as i16;
                    let bytes = s16.to_le_bytes();
                    pcm_bytes[i * 2] = bytes[0];
                    pcm_bytes[i * 2 + 1] = bytes[1];
                }
                st.voices.retain(|v| v.elapsed < v.delay + v.duration + 0.01);
            }
        }

        if stdin.write_all(&pcm_bytes).is_err() || stdin.flush().is_err() {
            break;
        }
    }
    let _ = child_proc.kill();
}

fn push_tone(
    st: &mut MixerState,
    freq_start: f32,
    freq_end: f32,
    duration: f32,
    gain_peak: f32,
    wave: WaveType,
    delay: f32,
    cutoff_hz: f32,
    volume: f32,
) {
    let rc = 1.0 / (std::f32::consts::TAU * cutoff_hz.max(120.0));
    let dt = 1.0 / SAMPLE_RATE;
    let lp_alpha = (dt / (rc + dt)).clamp(0.02, 0.99);
    if st.voices.len() > 28 {
        st.voices.remove(0);
    }
    st.voices.push(ToneVoice {
        freq_start,
        freq_end,
        duration: duration.max(0.02),
        delay,
        elapsed: 0.0,
        phase: 0.0,
        gain_peak: (gain_peak * volume * 1.45).clamp(0.0, 0.85),
        wave,
        lp_alpha,
        lp_state: 0.0,
    });
}

/// Syncs live menu ambient synth state (auto-fades out smoothly during games).
pub fn sync_ambient(enabled: bool, volume: f32, game_running: bool) {
    if enabled {
        ensure_audio_thread();
    }
    if let Some(m) = MIXER.get() {
        if let Ok(mut st) = m.lock() {
            st.ambient_enabled = enabled;
            st.ambient_volume = volume.clamp(0.0, 1.0);
            st.ambient_paused_for_game = game_running;
        }
    }
}

/// Plays any UI sound with zero clipping & <10ms latency (1:1 port of nopoxLauncher audio.ts).
pub fn play_sfx(kind: SfxKind, pack: &str, volume: f32) {
    let vol = volume.clamp(0.0, 1.0);
    if vol <= 0.01 || pack == "silent" {
        return;
    }
    ensure_audio_thread();
    let Some(m) = MIXER.get() else {
        return;
    };
    let Ok(mut st) = m.lock() else {
        return;
    };

    let norm_pack = match pack {
        "soft" | "switch" => "soft",
        "arcade" | "ps5" => "arcade",
        _ => "glass",
    };

    match kind {
        SfxKind::Hover => {
            let now = Instant::now();
            if now.duration_since(st.last_hover_at) < Duration::from_millis(55) {
                return;
            }
            st.last_hover_at = now;
            match norm_pack {
                "arcade" => {
                    push_tone(&mut st, 1320.0, 1580.0, 0.045, 0.055, WaveType::Sine, 0.0, 4800.0, vol);
                    push_tone(&mut st, 2640.0, 2900.0, 0.038, 0.022, WaveType::Triangle, 0.004, 5200.0, vol);
                }
                "soft" => {
                    push_tone(&mut st, 420.0, 620.0, 0.038, 0.075, WaveType::Triangle, 0.0, 1800.0, vol);
                }
                _ => {
                    push_tone(&mut st, 880.0, 1120.0, 0.058, 0.065, WaveType::Sine, 0.0, 2600.0, vol);
                }
            }
        }
        SfxKind::Click => match norm_pack {
            "arcade" => {
                push_tone(&mut st, 740.0, 880.0, 0.095, 0.12, WaveType::Sine, 0.0, 4800.0, vol);
                push_tone(&mut st, 1480.0, 1760.0, 0.115, 0.055, WaveType::Sine, 0.015, 5600.0, vol);
            }
            "soft" => {
                push_tone(&mut st, 520.0, 780.0, 0.055, 0.13, WaveType::Triangle, 0.0, 2200.0, vol);
                push_tone(&mut st, 1040.0, 1320.0, 0.05, 0.075, WaveType::Sine, 0.025, 2800.0, vol);
            }
            _ => {
                push_tone(&mut st, 587.33, 659.25, 0.12, 0.14, WaveType::Sine, 0.0, 3000.0, vol);
                push_tone(&mut st, 1174.66, 1318.5, 0.14, 0.065, WaveType::Triangle, 0.012, 3200.0, vol);
            }
        },
        SfxKind::Back => match norm_pack {
            "arcade" => {
                push_tone(&mut st, 659.25, 493.88, 0.105, 0.10, WaveType::Sine, 0.0, 4200.0, vol);
            }
            "soft" => {
                push_tone(&mut st, 460.0, 290.0, 0.07, 0.11, WaveType::Triangle, 0.0, 1800.0, vol);
            }
            _ => {
                push_tone(&mut st, 523.25, 392.0, 0.13, 0.12, WaveType::Sine, 0.0, 2600.0, vol);
            }
        },
        SfxKind::Launch => match norm_pack {
            "arcade" => {
                push_tone(&mut st, 440.0, 440.0, 0.48, 0.11, WaveType::Sine, 0.0, 4800.0, vol);
                push_tone(&mut st, 659.25, 659.25, 0.52, 0.095, WaveType::Sine, 0.04, 5200.0, vol);
                push_tone(&mut st, 987.77, 987.77, 0.58, 0.075, WaveType::Triangle, 0.09, 5800.0, vol);
                push_tone(&mut st, 1318.51, 1318.51, 0.65, 0.055, WaveType::Sine, 0.14, 6400.0, vol);
            }
            "soft" => {
                push_tone(&mut st, 523.25, 523.25, 0.16, 0.13, WaveType::Triangle, 0.0, 2600.0, vol);
                push_tone(&mut st, 783.99, 783.99, 0.20, 0.13, WaveType::Triangle, 0.075, 2800.0, vol);
                push_tone(&mut st, 1046.5, 1046.5, 0.30, 0.12, WaveType::Sine, 0.14, 3400.0, vol);
            }
            _ => {
                push_tone(&mut st, 329.63, 329.63, 0.48, 0.12, WaveType::Sine, 0.0, 2400.0, vol);
                push_tone(&mut st, 493.88, 493.88, 0.52, 0.10, WaveType::Sine, 0.045, 2800.0, vol);
                push_tone(&mut st, 659.25, 659.25, 0.58, 0.085, WaveType::Triangle, 0.09, 3200.0, vol);
                push_tone(&mut st, 987.77, 987.77, 0.65, 0.055, WaveType::Sine, 0.14, 3600.0, vol);
            }
        },
        SfxKind::Panic => {
            push_tone(&mut st, 340.0, 170.0, 0.18, 0.15, WaveType::Triangle, 0.0, 1600.0, vol);
            push_tone(&mut st, 220.0, 110.0, 0.22, 0.12, WaveType::Sine, 0.05, 1200.0, vol);
        }
        SfxKind::RouletteWin => {
            push_tone(&mut st, 523.25, 523.25, 0.22, 0.12, WaveType::Sine, 0.0, 3600.0, vol);
            push_tone(&mut st, 659.25, 659.25, 0.26, 0.11, WaveType::Sine, 0.08, 4000.0, vol);
            push_tone(&mut st, 783.99, 783.99, 0.34, 0.11, WaveType::Triangle, 0.16, 4400.0, vol);
            push_tone(&mut st, 1046.5, 1046.5, 0.48, 0.10, WaveType::Sine, 0.24, 4800.0, vol);
        }
    }
}

/// Backward-compatible wrapper used by Settings UI.
pub fn play_ui_sound(pack: &str, volume: f32, is_confirm: bool) {
    play_sfx(
        if is_confirm {
            SfxKind::Click
        } else {
            SfxKind::Hover
        },
        pack,
        volume,
    );
}
