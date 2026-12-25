use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub id: String,
    pub title: String,
    pub steam_app_id: Option<String>,
    pub cover_path: Option<String>,
    pub hero_path: Option<String>,
    pub logo_path: Option<String>,
    pub description: Option<String>,
    pub genres: Vec<String>,
    pub release_year: Option<i64>,
    pub hltb_main_min: Option<i64>,
    pub hltb_extra_min: Option<i64>,
    pub protondb_tier: Option<String>,
    pub is_pinned: bool,
    pub is_hidden: bool,
    pub total_playtime_sec: i64,
    pub last_played_at: Option<i64>,
    pub default_target_id: Option<String>,
    pub targets: Vec<GameLaunchTarget>,
    pub collections: Vec<String>,
    pub tags: Vec<String>,
    pub achievement_total: i64,
    pub achievement_unlocked: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GamescopeConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub out_width: Option<u32>,
    #[serde(default)]
    pub out_height: Option<u32>,
    #[serde(default)]
    pub fps_limit: Option<u32>,
    #[serde(default)]
    pub fsr: bool,
    #[serde(default)]
    pub hdr: bool,
    #[serde(default)]
    pub adaptive_sync: bool,
    #[serde(default = "default_true")]
    pub fullscreen: bool,
}

impl Default for GamescopeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            width: None,
            height: None,
            out_width: None,
            out_height: None,
            fps_limit: None,
            fsr: false,
            hdr: false,
            adaptive_sync: false,
            fullscreen: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLaunchTarget {
    pub id: String,
    pub game_id: String,
    pub label: String,
    pub runner_type: String, // "steam" | "umu" | "native"
    pub exe_path: Option<String>,
    pub install_dir: Option<String>,
    pub disk_size_bytes: Option<i64>,
    pub wine_prefix: Option<String>,
    pub proton_version: Option<String>,
    pub env_vars: HashMap<String, String>,
    pub dll_overrides: HashMap<String, String>,
    pub use_gamemode: bool,
    #[serde(default)]
    pub use_wayland: bool,
    #[serde(default)]
    pub gamescope: GamescopeConfig,
    pub is_installed: bool,
    pub custom_ach_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTargetInput {
    pub target_id: String,
    pub label: String,
    pub exe_path: Option<String>,
    pub wine_prefix: Option<String>,
    pub proton_version: Option<String>,
    pub env_vars: HashMap<String, String>,
    pub dll_overrides: HashMap<String, String>,
    pub use_gamemode: bool,
    #[serde(default)]
    pub use_wayland: bool,
    #[serde(default)]
    pub gamescope: GamescopeConfig,
    pub custom_ach_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPreset {
    pub id: String,
    pub name: String,
    pub env_vars: HashMap<String, String>,
    pub dll_overrides: HashMap<String, String>,
    pub use_gamemode: bool,
    pub proton_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePresetInput {
    pub id: Option<String>,
    pub name: String,
    pub env_vars: HashMap<String, String>,
    pub dll_overrides: HashMap<String, String>,
    pub use_gamemode: bool,
    pub proton_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaySession {
    pub id: String,
    pub game_id: String,
    pub target_id: Option<String>,
    pub started_at: i64,
    pub ended_at: i64,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub filter_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrismInstance {
    pub id: String,
    pub name: String,
    pub path: String,
    pub icon_path: Option<String>,
    pub icon_key: Option<String>,
    pub mc_version: Option<String>,
    pub loader_name: Option<String>,
    pub loader_version: Option<String>,
    pub mod_count: usize,
    pub total_time_played_sec: i64,
    pub last_launch_time: Option<i64>,
    pub disk_size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InirPalette {
    pub source: String, // "inir" | "default"
    pub source_path: Option<String>,
    pub primary: String,
    pub on_primary: String,
    pub primary_container: String,
    pub secondary: String,
    pub tertiary: String,
    pub surface: String,
    pub surface_dim: String,
    pub surface_container_low: String,
    pub surface_container: String,
    pub surface_container_high: String,
    pub surface_container_highest: String,
    pub on_surface: String,
    pub on_surface_variant: String,
    pub outline: String,
    pub outline_variant: String,
    pub error: String,
}

impl Default for InirPalette {
    fn default() -> Self {
        Self {
            source: "default".to_string(),
            source_path: None,
            primary: "#b497ff".to_string(),
            on_primary: "#1a112e".to_string(),
            primary_container: "#3c2b6b".to_string(),
            secondary: "#8ab4f8".to_string(),
            tertiary: "#f28b82".to_string(),
            surface: "#0d0e14".to_string(),
            surface_dim: "#090a0f".to_string(),
            surface_container_low: "#12141d".to_string(),
            surface_container: "#181b26".to_string(),
            surface_container_high: "#202433".to_string(),
            surface_container_highest: "#2a2f42".to_string(),
            on_surface: "#eceef7".to_string(),
            on_surface_variant: "#9ea5bd".to_string(),
            outline: "#49506a".to_string(),
            outline_variant: "#2b3044".to_string(),
            error: "#ff6b7a".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub language: String, // "ru" | "en"
    pub ui_sounds_enabled: bool,
    pub ui_sounds_volume: f32,
    pub glass_opacity: f32,
    pub inir_colors_path: String,
    pub steam_api_key: String,
    pub steam_id: String,
    pub steam_path: String,
    pub steamgriddb_api_key: String,
    pub prism_binary_path: String,
    pub prism_data_dir: String,
    pub default_use_gamemode: bool,
    #[serde(default = "default_true")]
    pub discord_rpc_enabled: bool,
    #[serde(default = "default_true")]
    pub ach_notifications_enabled: bool,
    #[serde(default = "default_true")]
    pub ach_auto_screenshot: bool,
    #[serde(default)]
    pub ach_sound_normal: String,
    #[serde(default)]
    pub ach_sound_rare: String,
    #[serde(default)]
    pub ach_sound_platinum: String,
    #[serde(default = "default_true")]
    pub auto_backup_saves: bool,
    #[serde(default = "default_backup_keep")]
    pub save_backup_keep_count: usize,
    #[serde(default = "default_true")]
    pub auto_pause_downloads_in_game: bool,
    #[serde(default)]
    pub download_max_down_kbps: u64,
    #[serde(default)]
    pub download_max_up_kbps: u64,
    #[serde(default = "default_download_dir")]
    pub default_download_dir: String,
    #[serde(default = "default_install_dir")]
    pub default_install_dir: String,
    #[serde(default)]
    pub library_disks: Vec<String>,
    #[serde(default)]
    pub git_sync_repo_url: String,
    #[serde(default = "default_true")]
    pub git_sync_include_secrets: bool,
    #[serde(default = "default_true")]
    pub git_sync_include_saves: bool,
    #[serde(default)]
    pub git_sync_auto_push_saves: bool,
    #[serde(default = "default_animation_preset")]
    pub animation_preset: String, // "snappy" | "ps4" | "ultra"
    #[serde(default)]
    pub show_fps_overlay: bool,
    #[serde(default = "default_true")]
    pub dynamic_ambient_enabled: bool,
    #[serde(default = "default_sound_pack")]
    pub sound_pack: String, // "ps4" | "ps5" | "switch" | "silent"
    #[serde(default)]
    pub ambient_music_enabled: bool,
    #[serde(default = "default_ambient_volume")]
    pub ambient_music_volume: f32,
    #[serde(default)]
    pub audio_wave_enabled: bool,
    #[serde(default = "default_seasonal_effect")]
    pub seasonal_effect: String, // "off" | "auto" | "snow" | "sakura" | "leaves" | "fireflies"
    #[serde(default = "default_true")]
    pub dvd_screensaver_enabled: bool,
    #[serde(default = "default_dvd_idle_minutes")]
    pub dvd_idle_minutes: u32,
    #[serde(default = "default_surface_style")]
    pub surface_style: String, // "transparent" | "glass" | "matte"
}

fn default_surface_style() -> String {
    "transparent".to_string()
}

fn default_true() -> bool {
    true
}

fn default_seasonal_effect() -> String {
    "auto".to_string()
}

fn default_dvd_idle_minutes() -> u32 {
    5
}

fn default_animation_preset() -> String {
    "ps4".to_string()
}

fn default_sound_pack() -> String {
    "ps4".to_string()
}

fn default_ambient_volume() -> f32 {
    0.25
}

fn default_backup_keep() -> usize {
    5
}

fn default_download_dir() -> String {
    let data = dirs::data_local_dir().unwrap_or_else(|| {
        dirs::home_dir()
            .unwrap_or_default()
            .join(".local/share")
    });
    data.join("nopox-launcher")
        .join("downloads")
        .to_string_lossy()
        .to_string()
}

fn default_install_dir() -> String {
    let home = dirs::home_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    format!("{home}/Games")
}

impl Default for AppSettings {
    fn default() -> Self {
        let home = dirs::home_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        Self {
            language: "ru".to_string(),
            ui_sounds_enabled: true,
            ui_sounds_volume: 0.45,
            glass_opacity: 0.82,
            inir_colors_path: format!("{home}/.local/state/quickshell/user/generated/colors.json"),
            steam_api_key: String::new(),
            steam_id: String::new(),
            steam_path: String::new(),
            steamgriddb_api_key: String::new(),
            prism_binary_path: String::new(),
            prism_data_dir: String::new(),
            default_use_gamemode: true,
            discord_rpc_enabled: true,
            ach_notifications_enabled: true,
            ach_auto_screenshot: true,
            ach_sound_normal: String::new(),
            ach_sound_rare: String::new(),
            ach_sound_platinum: String::new(),
            auto_backup_saves: true,
            save_backup_keep_count: 5,
            auto_pause_downloads_in_game: true,
            download_max_down_kbps: 0,
            download_max_up_kbps: 0,
            default_download_dir: default_download_dir(),
            default_install_dir: default_install_dir(),
            library_disks: vec![format!("{home}/Games")],
            git_sync_repo_url: String::new(),
            git_sync_include_secrets: true,
            git_sync_include_saves: true,
            git_sync_auto_push_saves: false,
            animation_preset: "ps4".to_string(),
            show_fps_overlay: false,
            dynamic_ambient_enabled: true,
            sound_pack: "ps4".to_string(),
            ambient_music_enabled: false,
            ambient_music_volume: 0.25,
            audio_wave_enabled: false,
            seasonal_effect: "auto".to_string(),
            dvd_screensaver_enabled: true,
            dvd_idle_minutes: 5,
            surface_style: "transparent".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameMetadataResult {
    pub description: Option<String>,
    pub genres: Vec<String>,
    pub release_year: Option<i64>,
    pub steam_app_id: Option<String>,
    pub hltb_main_min: Option<i64>,
    pub hltb_extra_min: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkArtProgress {
    pub current: usize,
    pub total: usize,
    pub title: String,
    pub updated: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkArtResult {
    pub scanned: usize,
    pub updated: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AntiCheatInfo {
    pub status: String, // "Supported" | "Running" | "Planned" | "Broken" | "Denied"
    pub anticheats: Vec<String>,
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashDiagnosisItem {
    pub id: String,
    pub severity: String, // "error" | "warn" | "tip"
    pub title: String,
    pub detail: String,
    pub action_kind: Option<String>, // "winetricks" | "clear_shaders"
    pub action_arg: Option<String>,
    pub action_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameConfigExport {
    pub schema_version: u32,
    pub game_title: String,
    pub runner_type: String,
    pub proton_version: Option<String>,
    pub use_gamemode: bool,
    pub use_wayland: bool,
    pub gamescope: GamescopeConfig,
    pub env_vars: HashMap<String, String>,
    pub dll_overrides: HashMap<String, String>,
    pub custom_ach_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrphanedPrefix {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStorageItem {
    pub game_id: String,
    pub title: String,
    pub game_bytes: u64,
    pub prefix_bytes: u64,
    pub shader_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageBreakdown {
    pub games_bytes: u64,
    pub prefixes_bytes: u64,
    pub shaders_bytes: u64,
    pub backups_bytes: u64,
    pub total_bytes: u64,
    pub orphaned_prefixes: Vec<OrphanedPrefix>,
    pub top_games: Vec<GameStorageItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalLauncherGame {
    pub source: String, // "lutris" | "heroic"
    pub title: String,
    pub runner_type: String, // "umu" | "native"
    pub exe_path: String,
    pub install_dir: Option<String>,
    pub wine_prefix: Option<String>,
    pub already_in_library: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamNewsItem {
    pub gid: String,
    pub title: String,
    pub url: String,
    pub author: String,
    pub contents: String,
    pub date: i64,
    pub feed_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtonDbSummary {
    pub tier: String,
    pub best_reported_tier: Option<String>,
    pub confidence: Option<String>,
    pub score: Option<f64>,
    pub total: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamGridAsset {
    pub id: i64,
    pub url: String,
    pub thumb: String,
    pub width: i32,
    pub height: i32,
    pub mime: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddLocalGameInput {
    pub title: String,
    pub steam_app_id: Option<String>,
    pub runner_type: String, // "umu" | "native"
    pub exe_path: String,
    pub install_dir: Option<String>,
    pub wine_prefix: Option<String>,
    pub proton_version: Option<String>,
    pub use_gamemode: bool,
    pub label: Option<String>,
    pub cover_path: Option<String>,
    pub hero_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStateEvent {
    pub game_id: String,
    pub target_id: Option<String>,
    pub state: String, // "starting" | "running" | "crashed" | "stopped"
    pub pid: Option<u32>,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLogLine {
    pub game_id: String,
    pub stream: String, // "stdout" | "stderr" | "system"
    pub level: String,  // "info" | "warn" | "error"
    pub line: String,
    pub ts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncSteamResult {
    pub imported: usize,
    pub updated: usize,
    pub total_steam_games: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledProton {
    pub name: String,
    pub path: String,
    pub source: String, // "compatibilitytools" | "steam" | "custom"
    pub removable: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtonRelease {
    pub tag_name: String,
    pub name: String,
    pub published_at: String,
    pub download_url: String,
    pub size_bytes: u64,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtonDownloadProgress {
    pub tag_name: String,
    pub stage: String, // "downloading" | "extracting" | "done" | "error"
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefixSnapshot {
    pub id: String,
    pub label: String,
    pub created_at: i64,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrefixStatus {
    pub exists: bool,
    pub is_btrfs: bool,
    pub fs_type: String,
    pub snapshots: Vec<PrefixSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShaderCacheEntry {
    pub game_id: String,
    pub game_title: String,
    pub dxvk_bytes: u64,
    pub vkd3d_bytes: u64,
    pub steam_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MangoHudConfig {
    pub fps: bool,
    pub frametime: bool,
    pub frame_timing: bool,
    pub cpu_stats: bool,
    pub cpu_temp: bool,
    pub gpu_stats: bool,
    pub gpu_temp: bool,
    pub vram: bool,
    pub ram: bool,
    pub gamemode: bool,
    pub vulkan_driver: bool,
    pub wine: bool,
    pub horizontal: bool,
    pub fps_limit: u32,
    pub position: String, // "top-left" | "top-right" | "bottom-left" | "bottom-right"
    pub font_size: u32,
    pub background_alpha: f32,
    pub round_corners: u32,
}

impl Default for MangoHudConfig {
    fn default() -> Self {
        Self {
            fps: true,
            frametime: true,
            frame_timing: true,
            cpu_stats: true,
            cpu_temp: true,
            gpu_stats: true,
            gpu_temp: true,
            vram: true,
            ram: true,
            gamemode: true,
            vulkan_driver: false,
            wine: true,
            horizontal: false,
            fps_limit: 0,
            position: "top-left".to_string(),
            font_size: 20,
            background_alpha: 0.45,
            round_corners: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AchievementItem {
    pub game_id: String,
    pub api_name: String,
    pub display_name: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub icon_gray_url: Option<String>,
    pub global_percent: Option<f64>,
    pub hidden: bool,
    pub unlocked: bool,
    pub unlocked_at: Option<i64>,
    pub source: Option<String>, // "steam_api" | "local_file" | "manual"
    pub screenshot_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AchievementUnlockedEvent {
    pub game_id: String,
    pub game_title: String,
    pub api_name: String,
    pub display_name: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub global_percent: Option<f64>,
    pub is_rare: bool,
    pub is_platinum: bool,
    pub screenshot_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveBackupEntry {
    pub id: String,
    pub game_id: String,
    pub created_at: i64,
    pub method: String, // "ludusavi" | "prefix_tar"
    pub size_bytes: u64,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentAchievementFeedItem {
    pub game_id: String,
    pub game_title: String,
    pub api_name: String,
    pub display_name: String,
    pub icon_url: Option<String>,
    pub global_percent: Option<f64>,
    pub unlocked_at: i64,
    pub screenshot_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalStats {
    pub total_playtime_sec: i64,
    pub total_games: usize,
    pub total_sessions: usize,
    pub total_achievements_unlocked: i64,
    pub total_achievements_possible: i64,
    pub platinum_games: usize,
    pub recent_achievements: Vec<RecentAchievementFeedItem>,
    pub sessions: Vec<PlaySession>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSource {
    pub id: String,
    pub name: String,
    pub url: String,
    pub item_count: usize,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HydraDownloadEntry {
    pub source_id: String,
    pub source_name: String,
    pub title: String,
    pub uris: Vec<String>,
    pub file_size: Option<String>,
    #[serde(default)]
    pub size_bytes: u64,
    pub upload_date: Option<String>,
    #[serde(default)]
    pub upload_ts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSearchResult {
    pub items: Vec<HydraDownloadEntry>,
    pub total_matches: usize,
    pub elapsed_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentFileItem {
    pub index: usize,
    pub path: String,
    pub size_bytes: u64,
    pub completed_bytes: u64,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentFilesResult {
    pub ready: bool,
    pub source_kind: String, // "torrent" | "gid"
    pub title: String,
    pub gid: Option<String>,
    pub torrent_path: Option<String>,
    pub total_bytes: u64,
    pub files: Vec<TorrentFileItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadScanResult {
    pub installers: Vec<String>,
    pub executables: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FinalizedGameInstall {
    pub install_dir: String,
    pub exe_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledExeCandidate {
    pub path: String,
    pub display_name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallerStateEvent {
    pub session_id: String,
    pub state: String, // "running" | "finished" | "failed"
    pub pid: Option<u32>,
    pub exit_code: Option<i32>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTask {
    pub gid: String,
    pub name: String,
    pub status: String, // "active" | "waiting" | "paused" | "complete" | "error" | "removed"
    pub total_length: u64,
    pub completed_length: u64,
    pub download_speed: u64,
    pub upload_speed: u64,
    pub dir: String,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Aria2Status {
    pub installed: bool,
    pub running: bool,
    pub auto_paused_for_game: bool,
    pub downloads: Vec<DownloadTask>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskLibraryInfo {
    pub path: String,
    pub exists: bool,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitSyncStatus {
    pub initialized: bool,
    pub sync_dir: String,
    pub remote_url: String,
    pub last_commit: Option<String>,
    pub dirty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotItem {
    pub path: String,
    pub source: String, // "steam" | "achievement" | "minecraft"
    pub created_at: i64,
    pub caption: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinnedPatchInfo {
    pub game_id: String,
    pub title: String,
    pub news_gid: String,
    pub news_title: String,
    pub news_date: i64,
    pub news_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub changelog: String,
    pub published_at: String,
}
