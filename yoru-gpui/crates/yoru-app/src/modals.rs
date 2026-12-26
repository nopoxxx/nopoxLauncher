use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use yoru_core::models::{
    AddLocalGameInput, Game, GameLaunchTarget, GamescopeConfig, UpdateTargetInput,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SmartFilter {
    #[serde(default)]
    pub runner: Option<String>, // "steam" | "umu" | "native" | "prism"
    #[serde(default)]
    pub playtime: Option<String>, // "unplayed" | "short" | "long"
    #[serde(default)]
    pub pinned_only: bool,
    #[serde(default)]
    pub installed_only: bool,
}

impl SmartFilter {
    pub fn is_active(&self) -> bool {
        self.runner.is_some()
            || self.playtime.is_some()
            || self.pinned_only
            || self.installed_only
    }

    pub fn matches(&self, g: &Game) -> bool {
        if self.pinned_only && !g.is_pinned {
            return false;
        }
        if self.installed_only && !g.targets.iter().any(|t| t.is_installed) {
            return false;
        }
        if let Some(ref r) = self.runner {
            let has_r = match r.as_str() {
                "prism" => g.id == "prism-minecraft" || g.targets.iter().any(|t| t.runner_type == "prism"),
                other => g.targets.iter().any(|t| t.runner_type == other),
            };
            if !has_r {
                return false;
            }
        }
        if let Some(ref pt) = self.playtime {
            match pt.as_str() {
                "unplayed" if g.total_playtime_sec > 60 => return false,
                "short" if g.total_playtime_sec >= 5 * 3600 => return false,
                "long" if g.total_playtime_sec < 20 * 3600 => return false,
                _ => {}
            }
        }
        true
    }
}

#[derive(Debug, Clone)]
pub struct AddGameForm {
    pub title: String,
    pub exe_path: String,
    pub runner_type: String, // "umu" | "native" | "download"
    pub proton_version: Option<String>,
    pub wine_prefix: String,
    pub download_uri: String,
    pub use_gamemode: bool,
    pub focused_field: usize, // 0=title, 1=exe_path, 2=wine_prefix, 3=download_uri
}

impl Default for AddGameForm {
    fn default() -> Self {
        Self {
            title: String::new(),
            exe_path: String::new(),
            runner_type: "umu".to_string(),
            proton_version: None,
            wine_prefix: String::new(),
            download_uri: String::new(),
            use_gamemode: true,
            focused_field: 0,
        }
    }
}

impl AddGameForm {
    pub fn to_input(&self) -> AddLocalGameInput {
        let install_dir = std::path::Path::new(self.exe_path.trim())
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .filter(|s| !s.is_empty());
        let pfx = self.wine_prefix.trim();
        AddLocalGameInput {
            title: self.title.trim().to_string(),
            steam_app_id: None,
            runner_type: self.runner_type.clone(),
            exe_path: self.exe_path.trim().to_string(),
            install_dir,
            wine_prefix: if pfx.is_empty() {
                None
            } else {
                Some(pfx.to_string())
            },
            proton_version: self.proton_version.clone(),
            use_gamemode: self.use_gamemode,
            label: None,
            cover_path: None,
            hero_path: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GameConfigForm {
    pub game_title: String,
    pub target_id: String,
    pub runner_type: String,
    pub label: String,
    pub exe_path: String,
    pub wine_prefix: String,
    pub proton_version: Option<String>,
    pub env_vars_str: String,
    pub dll_overrides_str: String,
    pub use_gamemode: bool,
    pub use_wayland: bool,
    pub gamescope_enabled: bool,
    pub gamescope_w: u32,
    pub gamescope_h: u32,
    pub gamescope_fps: u32,
    pub gamescope_fsr: bool,
    pub gamescope_hdr: bool,
    pub custom_ach_path: Option<String>,
    pub focused_field: usize, // 0=label, 1=exe_path, 2=wine_prefix, 3=env_vars, 4=dll_overrides
}

impl GameConfigForm {
    pub fn from_target(game: &Game, t: &GameLaunchTarget) -> Self {
        let mut env_pairs: Vec<String> = t
            .env_vars
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        env_pairs.sort();
        let mut dll_pairs: Vec<String> = t
            .dll_overrides
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        dll_pairs.sort();
        Self {
            game_title: game.title.clone(),
            target_id: t.id.clone(),
            runner_type: t.runner_type.clone(),
            label: t.label.clone(),
            exe_path: t.exe_path.clone().unwrap_or_default(),
            wine_prefix: t.wine_prefix.clone().unwrap_or_default(),
            proton_version: t.proton_version.clone(),
            env_vars_str: env_pairs.join("; "),
            dll_overrides_str: dll_pairs.join("; "),
            use_gamemode: t.use_gamemode,
            use_wayland: t.use_wayland,
            gamescope_enabled: t.gamescope.enabled,
            gamescope_w: t.gamescope.out_width.unwrap_or(1920),
            gamescope_h: t.gamescope.out_height.unwrap_or(1080),
            gamescope_fps: t.gamescope.fps_limit.unwrap_or(0),
            gamescope_fsr: t.gamescope.fsr,
            gamescope_hdr: t.gamescope.hdr,
            custom_ach_path: t.custom_ach_path.clone(),
            focused_field: 3,
        }
    }

    pub fn to_input(&self) -> UpdateTargetInput {
        let env_vars = parse_kv_pairs(&self.env_vars_str);
        let dll_overrides = parse_kv_pairs(&self.dll_overrides_str);
        UpdateTargetInput {
            target_id: self.target_id.clone(),
            label: if self.label.trim().is_empty() {
                self.runner_type.clone()
            } else {
                self.label.trim().to_string()
            },
            exe_path: opt_trimmed(&self.exe_path),
            wine_prefix: opt_trimmed(&self.wine_prefix),
            proton_version: self.proton_version.clone(),
            env_vars,
            dll_overrides,
            use_gamemode: self.use_gamemode,
            use_wayland: self.use_wayland,
            gamescope: GamescopeConfig {
                enabled: self.gamescope_enabled,
                width: Some(self.gamescope_w),
                height: Some(self.gamescope_h),
                out_width: Some(self.gamescope_w),
                out_height: Some(self.gamescope_h),
                fps_limit: if self.gamescope_fps > 0 {
                    Some(self.gamescope_fps)
                } else {
                    None
                },
                hdr: self.gamescope_hdr,
                fsr: self.gamescope_fsr,
                ..Default::default()
            },
            custom_ach_path: self.custom_ach_path.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RouletteState {
    pub strip: Vec<Game>,
    pub winner_index: usize,
    pub started_at: std::time::Instant,
    pub duration_secs: f32,
}

#[derive(Debug, Clone)]
pub enum ActiveModal {
    AddGame(AddGameForm),
    GameConfig(GameConfigForm),
    CreateCollection {
        name: String,
        from_smart_filter: bool,
    },
    ConfirmDeleteCollection {
        id: String,
        name: String,
    },
    AddGamesToCollection {
        col_id: String,
        col_name: String,
        query: String,
    },
    Roulette(RouletteState),
    DebugLog(crate::debug_logs::DebugLogState),
}

fn opt_trimmed(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

fn parse_kv_pairs(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for part in raw.split([';', '\n']) {
        let p = part.trim();
        if let Some((k, v)) = p.split_once('=') {
            let kt = k.trim();
            if !kt.is_empty() {
                map.insert(kt.to_string(), v.trim().to_string());
            }
        }
    }
    map
}

pub fn pick_file_native(title: &str) -> Option<String> {
    if let Ok(out) = std::process::Command::new("zenity")
        .args(["--file-selection", "--title", title])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    if let Ok(out) = std::process::Command::new("kdialog")
        .args(["--getopenfilename", ".", "--title", title])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}
