use crate::models::MangoHudConfig;
use std::path::PathBuf;

fn mangohud_conf_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("MangoHud/MangoHud.conf")
}

pub fn load_mangohud_config() -> MangoHudConfig {
    let path = mangohud_conf_path();
    let Ok(content) = std::fs::read_to_string(&path) else {
        return MangoHudConfig::default();
    };

    let mut cfg = MangoHudConfig {
        fps: false,
        frametime: false,
        frame_timing: false,
        cpu_stats: false,
        cpu_temp: false,
        gpu_stats: false,
        gpu_temp: false,
        vram: false,
        ram: false,
        gamemode: false,
        vulkan_driver: false,
        wine: false,
        horizontal: false,
        fps_limit: 0,
        position: "top-left".to_string(),
        font_size: 20,
        background_alpha: 0.45,
        round_corners: 10,
    };

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (k, v) = match line.split_once('=') {
            Some((k, v)) => (k.trim(), Some(v.trim())),
            None => (line, None),
        };
        let is_on = v.map(|val| val != "0" && val != "false").unwrap_or(true);
        match k {
            "fps" => cfg.fps = is_on,
            "frametime" => cfg.frametime = is_on,
            "frame_timing" => cfg.frame_timing = is_on,
            "cpu_stats" => cfg.cpu_stats = is_on,
            "cpu_temp" => cfg.cpu_temp = is_on,
            "gpu_stats" => cfg.gpu_stats = is_on,
            "gpu_temp" => cfg.gpu_temp = is_on,
            "vram" => cfg.vram = is_on,
            "ram" => cfg.ram = is_on,
            "gamemode" => cfg.gamemode = is_on,
            "vulkan_driver" => cfg.vulkan_driver = is_on,
            "wine" => cfg.wine = is_on,
            "horizontal" => cfg.horizontal = is_on,
            "fps_limit" => {
                if let Some(val) = v.and_then(|s| s.parse::<u32>().ok()) {
                    cfg.fps_limit = val;
                }
            }
            "position" => {
                if let Some(val) = v {
                    cfg.position = val.to_string();
                }
            }
            "font_size" => {
                if let Some(val) = v.and_then(|s| s.parse::<u32>().ok()) {
                    cfg.font_size = val;
                }
            }
            "background_alpha" => {
                if let Some(val) = v.and_then(|s| s.parse::<f32>().ok()) {
                    cfg.background_alpha = val;
                }
            }
            "round_corners" => {
                if let Some(val) = v.and_then(|s| s.parse::<u32>().ok()) {
                    cfg.round_corners = val;
                }
            }
            _ => {}
        }
    }

    cfg
}

const MANAGED_KEYS: &[&str] = &[
    "fps",
    "frametime",
    "frame_timing",
    "cpu_stats",
    "cpu_temp",
    "gpu_stats",
    "gpu_temp",
    "vram",
    "ram",
    "gamemode",
    "vulkan_driver",
    "wine",
    "horizontal",
    "fps_limit",
    "position",
    "font_size",
    "background_alpha",
    "round_corners",
];

pub fn save_mangohud_config(cfg: &MangoHudConfig) -> Result<String, String> {
    let path = mangohud_conf_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    // Preserve unmanaged user lines from existing config
    let mut extra_lines = Vec::new();
    if let Ok(existing) = std::fs::read_to_string(&path) {
        for raw in existing.lines() {
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with("# Managed by nopoxLauncher") {
                continue;
            }
            if trimmed.starts_with('#') {
                extra_lines.push(raw.to_string());
                continue;
            }
            let key = trimmed.split_once('=').map(|(k, _)| k.trim()).unwrap_or(trimmed);
            if !MANAGED_KEYS.contains(&key) {
                extra_lines.push(raw.to_string());
            }
        }
    }

    let mut out = String::from("# Managed by nopoxLauncher (Visual MangoHud Builder)\n");
    if cfg.fps {
        out.push_str("fps\n");
    }
    if cfg.frametime {
        out.push_str("frametime\n");
    }
    out.push_str(&format!("frame_timing={}\n", if cfg.frame_timing { 1 } else { 0 }));
    if cfg.cpu_stats {
        out.push_str("cpu_stats\n");
    }
    if cfg.cpu_temp {
        out.push_str("cpu_temp\n");
    }
    if cfg.gpu_stats {
        out.push_str("gpu_stats\n");
    }
    if cfg.gpu_temp {
        out.push_str("gpu_temp\n");
    }
    if cfg.vram {
        out.push_str("vram\n");
    }
    if cfg.ram {
        out.push_str("ram\n");
    }
    if cfg.gamemode {
        out.push_str("gamemode\n");
    }
    if cfg.vulkan_driver {
        out.push_str("vulkan_driver\n");
    }
    if cfg.wine {
        out.push_str("wine\n");
    }
    if cfg.horizontal {
        out.push_str("horizontal\n");
    }
    if cfg.fps_limit > 0 {
        out.push_str(&format!("fps_limit={}\n", cfg.fps_limit));
    }
    out.push_str(&format!("position={}\n", cfg.position));
    out.push_str(&format!("font_size={}\n", cfg.font_size));
    out.push_str(&format!("background_alpha={:.2}\n", cfg.background_alpha));
    out.push_str(&format!("round_corners={}\n", cfg.round_corners));

    if !extra_lines.is_empty() {
        out.push('\n');
        for l in extra_lines {
            out.push_str(&l);
            out.push('\n');
        }
    }

    std::fs::write(&path, &out).map_err(|e| format!("Не удалось записать MangoHud.conf: {e}"))?;
    Ok(path.to_string_lossy().to_string())
}
