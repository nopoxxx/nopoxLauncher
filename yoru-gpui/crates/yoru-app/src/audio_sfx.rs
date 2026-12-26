use std::io::Write;
use std::process::{Command, Stdio};

/// Plays a short, pleasant synthesized UI sound on a background thread via PipeWire (`pw-play`)
/// or PulseAudio (`paplay`). Zero external audio crate dependencies.
pub fn play_ui_sound(pack: &str, volume: f32, is_confirm: bool) {
    let vol = volume.clamp(0.0, 1.0);
    if vol <= 0.01 || pack == "silent" {
        return;
    }
    let pack = pack.to_string();
    std::thread::spawn(move || {
        let wav = synthesize_wav(&pack, vol, is_confirm);
        // Prefer PipeWire native pw-play, fallback to paplay
        let launched = Command::new("pw-play")
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .or_else(|_| {
                Command::new("paplay")
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
            });
        if let Ok(mut child) = launched {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(&wav);
            }
            let _ = child.wait();
        }
    });
}

fn synthesize_wav(pack: &str, volume: f32, is_confirm: bool) -> Vec<u8> {
    let sample_rate: u32 = 44_100;
    let duration_s: f32 = if is_confirm { 0.16 } else { 0.09 };
    let num_samples = (sample_rate as f32 * duration_s) as usize;
    let mut pcm = Vec::with_capacity(num_samples * 2);

    let (f1, f2, decay) = match pack {
        "soft" | "switch" => {
            if is_confirm {
                (520.0_f32, 780.0_f32, 24.0_f32)
            } else {
                (440.0_f32, 560.0_f32, 34.0_f32)
            }
        }
        "arcade" | "ps5" => {
            if is_confirm {
                (660.0_f32, 990.0_f32, 18.0_f32)
            } else {
                (587.0_f32, 880.0_f32, 26.0_f32)
            }
        }
        // Default: "glass" (Тёплое стекло)
        _ => {
            if is_confirm {
                (587.33_f32, 880.0_f32, 16.0_f32)
            } else {
                (493.88_f32, 659.25_f32, 26.0_f32)
            }
        }
    };

    for i in 0..num_samples {
        let t = i as f32 / sample_rate as f32;
        let attack = (t / 0.006).min(1.0);
        let env = attack * (-t * decay).exp();
        let w1 = (2.0 * std::f32::consts::PI * f1 * t).sin();
        let w2 = (2.0 * std::f32::consts::PI * f2 * t).sin() * 0.45;
        let s = (w1 + w2) * 0.32 * volume * env;
        let sample = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        pcm.extend_from_slice(&sample.to_le_bytes());
    }

    let data_len = pcm.len() as u32;
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1_u16.to_le_bytes()); // Mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // ByteRate
    wav.extend_from_slice(&2_u16.to_le_bytes()); // BlockAlign
    wav.extend_from_slice(&16_u16.to_le_bytes()); // BitsPerSample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(&pcm);
    wav
}
