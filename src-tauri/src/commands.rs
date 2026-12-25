use crate::achievements;
use crate::audio_viz::AudioVizManager;
use crate::backups;
use crate::db::Database;
use crate::discord_rpc::DiscordRpc;
use crate::disks;
use crate::downloads::{self, DownloadManager};
use crate::git_sync;
use crate::importers::{prism, steam};
use crate::mangohud;
use crate::metadata;
use crate::models::{
    AchievementItem, AchievementUnlockedEvent, AddLocalGameInput, AppSettings, Aria2Status,
    Collection, DiskLibraryInfo, DownloadSource, Game, GameLogLine, GitSyncStatus, GlobalStats,
    InirPalette, InstalledProton, LaunchPreset, MangoHudConfig, PlaySession,
    PrefixSnapshot, PrefixStatus, PrismInstance, ProtonDbSummary, ProtonRelease, SaveBackupEntry,
    SavePresetInput, ShaderCacheEntry, SteamGridAsset, SteamNewsItem, SyncSteamResult,
    UpdateTargetInput,
};
use crate::prefix_tools;
use crate::proton_manager;
use crate::runners::{self, launch_game_target, RunningTracker};
use crate::theme_sync;
use crate::tray;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

pub struct AppState {
    pub db: Arc<Database>,
    pub tracker: Arc<RunningTracker>,
    pub discord: Arc<DiscordRpc>,
    pub downloads: Arc<DownloadManager>,
    pub audio_viz: Arc<AudioVizManager>,
}

#[tauri::command]
pub fn set_audio_viz_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) {
    state.audio_viz.set_enabled(app, enabled);
}

#[tauri::command]
pub fn get_inir_palette(state: State<'_, AppState>) -> Result<InirPalette, String> {
    let settings = state.db.get_settings()?;
    Ok(theme_sync::load_inir_palette(Some(&settings.inir_colors_path)))
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.get_settings()
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<InirPalette, String> {
    state.db.save_settings(&settings)?;
    Ok(theme_sync::load_inir_palette(Some(&settings.inir_colors_path)))
}

#[tauri::command]
pub fn list_games(state: State<'_, AppState>) -> Result<Vec<Game>, String> {
    state.db.list_games()
}

#[tauri::command]
pub async fn sync_steam(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SyncSteamResult, String> {
    let settings = state.db.get_settings()?;
    let res = steam::sync_steam_library(&state.db, &settings).await?;
    tray::refresh_tray_menu(&app, &state.db);
    Ok(res)
}

#[tauri::command]
pub fn add_local_game(
    app: AppHandle,
    state: State<'_, AppState>,
    input: AddLocalGameInput,
) -> Result<String, String> {
    let id = state.db.add_local_game(&input)?;
    tray::refresh_tray_menu(&app, &state.db);
    Ok(id)
}

#[tauri::command]
pub fn launch_game(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
    target_id: Option<String>,
    debug_mode: Option<bool>,
) -> Result<u32, String> {
    let game = state
        .db
        .get_game(&game_id)?
        .ok_or_else(|| "Игра не найдена".to_string())?;
    let target = target_id
        .as_deref()
        .and_then(|tid| game.targets.iter().find(|t| t.id == tid))
        .or_else(|| {
            game.default_target_id
                .as_deref()
                .and_then(|tid| game.targets.iter().find(|t| t.id == tid))
        })
        .or_else(|| game.targets.first())
        .ok_or_else(|| "У игры нет настроенного способа запуска".to_string())?;

    let pid = launch_game_target(
        app.clone(),
        state.db.clone(),
        state.tracker.clone(),
        state.discord.clone(),
        state.downloads.clone(),
        &game,
        target,
        debug_mode.unwrap_or(false),
    )?;
    tray::refresh_tray_menu(&app, &state.db);
    Ok(pid)
}

#[tauri::command]
pub async fn panic_kill_game(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
) -> Result<usize, String> {
    let db = state.db.clone();
    let tracker = state.tracker.clone();
    tauri::async_runtime::spawn_blocking(move || {
        runners::panic_kill_game(&app, &db, tracker, &game_id)
    })
    .await
    .map_err(|e| format!("Panic Kill failed: {e}"))?
}

#[tauri::command]
pub fn open_log_window(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
) -> Result<(), String> {
    let title = state
        .db
        .get_game(&game_id)?
        .map(|g| g.title)
        .unwrap_or_else(|| game_id.clone());
    runners::open_log_window(&app, &game_id, &title)
}

#[tauri::command]
pub fn open_launch_splash(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
    target_id: Option<String>,
    subtitle: Option<String>,
) -> Result<(), String> {
    let title = state
        .db
        .get_game(&game_id)?
        .map(|g| g.title)
        .unwrap_or_else(|| game_id.clone());
    runners::open_launch_splash_window(
        &app,
        &game_id,
        &title,
        target_id.as_deref(),
        subtitle.as_deref(),
    )
}

#[tauri::command]
pub fn close_launch_splash(app: AppHandle) {
    runners::close_launch_splash_window(&app);
}

#[tauri::command]
pub fn get_game_logs(state: State<'_, AppState>, game_id: String) -> Vec<GameLogLine> {
    state.tracker.get_logs(&game_id)
}

#[tauri::command]
pub fn clear_game_logs(state: State<'_, AppState>, game_id: String) {
    state.tracker.clear_logs(&game_id);
}

#[tauri::command]
pub fn build_ai_debug_prompt(
    state: State<'_, AppState>,
    game_id: String,
    lang: String,
) -> String {
    runners::build_ai_debug_prompt(&state.tracker, &game_id, &lang)
}

#[tauri::command]
pub fn update_launch_target(
    state: State<'_, AppState>,
    input: UpdateTargetInput,
) -> Result<(), String> {
    state.db.update_launch_target(&input)
}

#[tauri::command]
pub fn list_presets(state: State<'_, AppState>) -> Result<Vec<LaunchPreset>, String> {
    state.db.list_presets()
}

#[tauri::command]
pub fn save_preset(
    state: State<'_, AppState>,
    input: SavePresetInput,
) -> Result<LaunchPreset, String> {
    state.db.save_preset(&input)
}

#[tauri::command]
pub fn delete_preset(state: State<'_, AppState>, preset_id: String) -> Result<(), String> {
    state.db.delete_preset(&preset_id)
}

#[tauri::command]
pub fn run_prefix_tool(
    state: State<'_, AppState>,
    game_id: String,
    target_id: String,
    tool: String,
) -> Result<(), String> {
    let game = state
        .db
        .get_game(&game_id)?
        .ok_or_else(|| "Игра не найдена".to_string())?;
    let target = game
        .targets
        .iter()
        .find(|t| t.id == target_id)
        .or_else(|| game.targets.first())
        .ok_or_else(|| "Цель запуска не найдена".to_string())?;
    prefix_tools::run_prefix_tool(target, &tool)
}

#[tauri::command]
pub fn get_prefix_status(game_id: String, prefix_path: String) -> PrefixStatus {
    prefix_tools::get_prefix_status(&game_id, &prefix_path)
}

#[tauri::command]
pub fn create_prefix_snapshot(
    game_id: String,
    prefix_path: String,
    label: String,
) -> Result<PrefixSnapshot, String> {
    prefix_tools::create_prefix_snapshot(&game_id, &prefix_path, &label)
}

#[tauri::command]
pub fn restore_prefix_snapshot(
    game_id: String,
    prefix_path: String,
    snapshot_id: String,
) -> Result<(), String> {
    prefix_tools::restore_prefix_snapshot(&game_id, &prefix_path, &snapshot_id)
}

#[tauri::command]
pub fn delete_prefix_snapshot(game_id: String, snapshot_id: String) -> Result<(), String> {
    prefix_tools::delete_prefix_snapshot(&game_id, &snapshot_id)
}

#[tauri::command]
pub fn list_shader_caches(state: State<'_, AppState>) -> Result<Vec<ShaderCacheEntry>, String> {
    let settings = state.db.get_settings()?;
    prefix_tools::list_shader_caches(&state.db, &settings)
}

#[tauri::command]
pub fn clear_shader_cache(state: State<'_, AppState>, game_id: String) -> Result<u64, String> {
    let settings = state.db.get_settings()?;
    prefix_tools::clear_shader_cache(&state.db, &settings, &game_id)
}

#[tauri::command]
pub fn list_installed_protons() -> Vec<InstalledProton> {
    proton_manager::list_installed_protons()
}

#[tauri::command]
pub async fn fetch_proton_releases(flavor: String) -> Result<Vec<ProtonRelease>, String> {
    proton_manager::fetch_proton_releases(&flavor).await
}

#[tauri::command]
pub async fn install_ge_proton(
    app: AppHandle,
    tag_name: String,
    download_url: String,
) -> Result<String, String> {
    proton_manager::install_ge_proton(app, tag_name, download_url).await
}

#[tauri::command]
pub fn remove_installed_proton(path: String) -> Result<(), String> {
    proton_manager::remove_installed_proton(&path)
}

#[tauri::command]
pub fn get_mangohud_config() -> MangoHudConfig {
    mangohud::load_mangohud_config()
}

#[tauri::command]
pub fn save_mangohud_config(config: MangoHudConfig) -> Result<String, String> {
    mangohud::save_mangohud_config(&config)
}

#[tauri::command]
pub fn set_default_target(
    state: State<'_, AppState>,
    game_id: String,
    target_id: String,
) -> Result<(), String> {
    state.db.set_default_target(&game_id, &target_id)
}

#[tauri::command]
pub fn toggle_pin_game(state: State<'_, AppState>, game_id: String) -> Result<bool, String> {
    state.db.toggle_pin(&game_id)
}

#[tauri::command]
pub fn toggle_hide_game(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
) -> Result<bool, String> {
    let res = state.db.toggle_hide(&game_id)?;
    tray::refresh_tray_menu(&app, &state.db);
    Ok(res)
}

#[tauri::command]
pub fn delete_game(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
) -> Result<(), String> {
    state.db.delete_game(&game_id)?;
    tray::refresh_tray_menu(&app, &state.db);
    Ok(())
}

#[tauri::command]
pub fn update_game_art(
    state: State<'_, AppState>,
    game_id: String,
    cover_path: Option<String>,
    hero_path: Option<String>,
    logo_path: Option<String>,
) -> Result<(), String> {
    state
        .db
        .update_game_art(&game_id, cover_path, hero_path, logo_path)
}

#[tauri::command]
pub fn update_hltb(
    state: State<'_, AppState>,
    game_id: String,
    main_min: Option<i64>,
    extra_min: Option<i64>,
) -> Result<(), String> {
    state
        .db
        .update_game_metadata(&game_id, None, main_min, extra_min)
}

#[tauri::command]
pub fn list_collections(state: State<'_, AppState>) -> Result<Vec<Collection>, String> {
    state.db.list_collections()
}

#[tauri::command]
pub fn create_collection(
    state: State<'_, AppState>,
    name: String,
    icon: Option<String>,
    filter_json: Option<String>,
) -> Result<Collection, String> {
    state
        .db
        .create_collection(&name, icon.as_deref(), filter_json.as_deref())
}

#[tauri::command]
pub fn update_collection_filter(
    state: State<'_, AppState>,
    collection_id: String,
    filter_json: Option<String>,
) -> Result<(), String> {
    state
        .db
        .update_collection_filter(&collection_id, filter_json.as_deref())
}

#[tauri::command]
pub fn delete_collection(
    state: State<'_, AppState>,
    collection_id: String,
) -> Result<(), String> {
    state.db.delete_collection(&collection_id)
}

#[tauri::command]
pub fn toggle_game_collection(
    state: State<'_, AppState>,
    game_id: String,
    collection_id: String,
) -> Result<bool, String> {
    state.db.toggle_game_collection(&game_id, &collection_id)
}

#[tauri::command]
pub fn add_game_tag(
    state: State<'_, AppState>,
    game_id: String,
    tag: String,
) -> Result<(), String> {
    state.db.add_game_tag(&game_id, &tag)
}

#[tauri::command]
pub fn remove_game_tag(
    state: State<'_, AppState>,
    game_id: String,
    tag: String,
) -> Result<(), String> {
    state.db.remove_game_tag(&game_id, &tag)
}

#[tauri::command]
pub fn list_play_sessions(
    state: State<'_, AppState>,
    game_id: Option<String>,
) -> Result<Vec<PlaySession>, String> {
    state.db.list_play_sessions(game_id.as_deref())
}

#[tauri::command]
pub fn list_prism_instances(state: State<'_, AppState>) -> Result<Vec<PrismInstance>, String> {
    let settings = state.db.get_settings()?;
    let instances = prism::list_prism_instances(&settings);
    let total_playtime: i64 = instances.iter().map(|i| i.total_time_played_sec).sum();
    let last_played = instances.iter().filter_map(|i| i.last_launch_time).max();
    let total_disk: i64 = instances.iter().map(|i| i.disk_size_bytes as i64).sum();
    let data_dir = prism::find_prism_data_dirs(&settings.prism_data_dir)
        .into_iter()
        .next()
        .map(|p| p.to_string_lossy().to_string());
    let _ = state.db.upsert_prism_minecraft_game(
        total_playtime,
        last_played,
        total_disk,
        data_dir.as_deref(),
    );
    Ok(instances)
}

#[tauri::command]
pub fn launch_prism_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<u32, String> {
    let settings = state.db.get_settings()?;
    let pid = prism::launch_prism_instance(&settings, &instance_id)?;
    let _ = state.db.mark_game_launched("prism-minecraft");
    if settings.discord_rpc_enabled {
        let d = state.discord.clone();
        let detail = format!("PrismLauncher • {instance_id}");
        std::thread::spawn(move || d.set_playing("Minecraft", &detail));
    }
    tray::refresh_tray_menu(&app, &state.db);
    Ok(pid)
}

#[tauri::command]
pub fn list_game_achievements(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<Vec<AchievementItem>, String> {
    state.db.list_game_achievements(&game_id)
}

#[tauri::command]
pub async fn sync_game_achievements(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
) -> Result<Vec<AchievementItem>, String> {
    let settings = state.db.get_settings()?;
    let game = state
        .db
        .get_game(&game_id)?
        .ok_or_else(|| "Игра не найдена".to_string())?;
    achievements::sync_game_achievements(&app, &state.db, &settings, &game, false).await
}

#[tauri::command]
pub fn set_achievement_manual(
    app: AppHandle,
    state: State<'_, AppState>,
    game_id: String,
    api_name: String,
    unlocked: bool,
) -> Result<(), String> {
    state.db.set_achievement_manual(&game_id, &api_name, unlocked)?;
    if unlocked {
        let settings = state.db.get_settings()?;
        if let Ok(Some(game)) = state.db.get_game(&game_id) {
            let list = state.db.list_game_achievements(&game_id).unwrap_or_default();
            let item = list.iter().find(|a| a.api_name == api_name);
            let total = list.len();
            let count = list.iter().filter(|a| a.unlocked).count();
            let is_platinum = total > 0 && count >= total;
            let is_rare = item.and_then(|a| a.global_percent).map(|p| p < 10.0).unwrap_or(false);
            if settings.ach_notifications_enabled {
                let title = if is_platinum {
                    format!("🏆 100% ПЛАТИНА — {}!", game.title)
                } else {
                    format!("🏅 {} — Достижение", game.title)
                };
                let _ = std::process::Command::new("notify-send")
                    .args([
                        "-a",
                        "nopoxLauncher",
                        &title,
                        item.map(|a| a.display_name.as_str()).unwrap_or(&api_name),
                    ])
                    .spawn();
            }
            let _ = app.emit(
                "achievement:unlocked",
                AchievementUnlockedEvent {
                    game_id: game.id,
                    game_title: game.title,
                    api_name: api_name.clone(),
                    display_name: item
                        .map(|a| a.display_name.clone())
                        .unwrap_or(api_name),
                    description: item.map(|a| a.description.clone()).unwrap_or_default(),
                    icon_url: item.and_then(|a| a.icon_url.clone()),
                    global_percent: item.and_then(|a| a.global_percent),
                    is_rare,
                    is_platinum,
                    screenshot_path: None,
                },
            );
        }
    }
    Ok(())
}

#[tauri::command]
pub fn test_achievement_notification(app: AppHandle, kind: String) -> Result<(), String> {
    let is_platinum = kind == "platinum";
    let is_rare = kind == "rare";
    let title = if is_platinum {
        "🏆 100% ПЛАТИНА — nopoxLauncher!"
    } else if is_rare {
        "✨ Редкое достижение — nopoxLauncher"
    } else {
        "🏅 Тестовое достижение — nopoxLauncher"
    };
    let _ = std::process::Command::new("notify-send")
        .args(["-a", "nopoxLauncher", title, "Проверка уведомления и звука"])
        .spawn();
    let _ = app.emit(
        "achievement:unlocked",
        AchievementUnlockedEvent {
            game_id: "test".to_string(),
            game_title: "nopoxLauncher".to_string(),
            api_name: "TEST_ACH".to_string(),
            display_name: title.to_string(),
            description: "Test notification".to_string(),
            icon_url: None,
            global_percent: Some(if is_rare { 2.4 } else { 42.0 }),
            is_rare,
            is_platinum,
            screenshot_path: None,
        },
    );
    Ok(())
}

#[tauri::command]
pub fn list_save_backups(game_id: String) -> Vec<SaveBackupEntry> {
    backups::list_save_backups(&game_id)
}

#[tauri::command]
pub fn backup_game_saves(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<SaveBackupEntry, String> {
    let settings = state.db.get_settings()?;
    let game = state
        .db
        .get_game(&game_id)?
        .ok_or_else(|| "Игра не найдена".to_string())?;
    backups::backup_game_saves(&game, settings.save_backup_keep_count)
}

#[tauri::command]
pub fn restore_save_backup(
    state: State<'_, AppState>,
    game_id: String,
    backup_id: String,
) -> Result<(), String> {
    let game = state
        .db
        .get_game(&game_id)?
        .ok_or_else(|| "Игра не найдена".to_string())?;
    backups::restore_save_backup(&game, &backup_id)
}

#[tauri::command]
pub fn delete_save_backup(game_id: String, backup_id: String) -> Result<(), String> {
    backups::delete_save_backup(&game_id, &backup_id)
}

#[tauri::command]
pub fn get_global_stats(state: State<'_, AppState>) -> Result<GlobalStats, String> {
    state.db.get_global_stats()
}

#[tauri::command]
pub async fn get_aria2_status(state: State<'_, AppState>) -> Result<Aria2Status, String> {
    let settings = state.db.get_settings()?;
    Ok(state
        .downloads
        .get_status(
            settings.download_max_down_kbps,
            settings.download_max_up_kbps,
        )
        .await)
}

#[tauri::command]
pub async fn add_download_uri(
    state: State<'_, AppState>,
    uri: String,
    dest_dir: Option<String>,
    subdir_name: Option<String>,
) -> Result<String, String> {
    let settings = state.db.get_settings()?;
    let base_dir = dest_dir
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(settings.default_download_dir);
    let target_dir = downloads::resolve_download_subdir(&base_dir, subdir_name.as_deref(), &uri);
    state
        .downloads
        .add_uri(
            &uri,
            &target_dir,
            settings.download_max_down_kbps,
            settings.download_max_up_kbps,
        )
        .await
}

#[tauri::command]
pub async fn pause_download(state: State<'_, AppState>, gid: String) -> Result<(), String> {
    state.downloads.pause(&gid).await
}

#[tauri::command]
pub async fn resume_download(state: State<'_, AppState>, gid: String) -> Result<(), String> {
    state.downloads.resume(&gid).await
}

#[tauri::command]
pub async fn remove_download(state: State<'_, AppState>, gid: String) -> Result<(), String> {
    state.downloads.remove(&gid).await
}

#[tauri::command]
pub async fn set_download_speed_limits(
    state: State<'_, AppState>,
    max_down_kbps: u64,
    max_up_kbps: u64,
) -> Result<(), String> {
    let mut settings = state.db.get_settings()?;
    settings.download_max_down_kbps = max_down_kbps;
    settings.download_max_up_kbps = max_up_kbps;
    state.db.save_settings(&settings)?;
    state
        .downloads
        .set_speed_limits(max_down_kbps, max_up_kbps)
        .await
}

#[tauri::command]
pub fn list_download_sources(state: State<'_, AppState>) -> Result<Vec<DownloadSource>, String> {
    state.db.list_download_sources()
}

#[tauri::command]
pub async fn add_download_source(
    state: State<'_, AppState>,
    url: String,
) -> Result<DownloadSource, String> {
    state.downloads.fetch_hydra_source(&state.db, &url).await
}

#[tauri::command]
pub async fn refresh_download_sources(
    state: State<'_, AppState>,
) -> Result<Vec<DownloadSource>, String> {
    state.downloads.refresh_all_sources(&state.db).await
}

#[tauri::command]
pub fn delete_download_source(
    state: State<'_, AppState>,
    source_id: String,
) -> Result<(), String> {
    state.db.delete_download_source(&source_id)
}

#[tauri::command]
pub fn search_download_sources(
    state: State<'_, AppState>,
    query: String,
    sort_by: Option<String>,
    source_id: Option<String>,
) -> Result<crate::models::SourceSearchResult, String> {
    state.db.search_download_source_items(
        &query,
        sort_by.as_deref().unwrap_or("relevance"),
        source_id.as_deref(),
        120,
    )
}

#[tauri::command]
pub fn parse_torrent_file(path: String) -> Result<crate::models::TorrentFilesResult, String> {
    downloads::parse_torrent_file(&path)
}

#[tauri::command]
pub async fn add_torrent_file_selected(
    state: State<'_, AppState>,
    torrent_path: String,
    dest_dir: Option<String>,
    selected_indices: Vec<usize>,
) -> Result<String, String> {
    let settings = state.db.get_settings()?;
    let target_dir = dest_dir
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(settings.default_download_dir);
    state
        .downloads
        .add_torrent_file_selected(
            &torrent_path,
            &target_dir,
            &selected_indices,
            settings.download_max_down_kbps,
            settings.download_max_up_kbps,
        )
        .await
}

#[tauri::command]
pub async fn prepare_magnet_files(
    state: State<'_, AppState>,
    uri: String,
    dest_dir: Option<String>,
    subdir_name: Option<String>,
) -> Result<String, String> {
    let settings = state.db.get_settings()?;
    let base_dir = dest_dir
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(settings.default_download_dir);
    let target_dir = downloads::resolve_download_subdir(&base_dir, subdir_name.as_deref(), &uri);
    state
        .downloads
        .prepare_magnet_files(
            &uri,
            &target_dir,
            settings.download_max_down_kbps,
            settings.download_max_up_kbps,
        )
        .await
}

#[tauri::command]
pub async fn poll_torrent_files(
    state: State<'_, AppState>,
    gid: String,
) -> Result<crate::models::TorrentFilesResult, String> {
    state.downloads.poll_torrent_files(&gid).await
}

#[tauri::command]
pub async fn apply_torrent_file_selection(
    state: State<'_, AppState>,
    gid: String,
    selected_indices: Vec<usize>,
    resume: bool,
) -> Result<(), String> {
    state
        .downloads
        .apply_torrent_file_selection(&gid, &selected_indices, resume)
        .await
}

#[tauri::command]
pub fn scan_download_dir(dir: String) -> crate::models::DownloadScanResult {
    downloads::scan_download_dir(&dir)
}

#[tauri::command]
pub fn run_setup_installer(
    app: AppHandle,
    state: State<'_, AppState>,
    installer_exe: String,
    game_title: String,
    wine_prefix: String,
    proton_version: Option<String>,
    install_dest_dir: Option<String>,
) -> Result<String, String> {
    state.downloads.run_setup_installer(
        app,
        &installer_exe,
        &game_title,
        &wine_prefix,
        proton_version.as_deref(),
        install_dest_dir.as_deref(),
    )
}

#[tauri::command]
pub fn cancel_setup_installer(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), String> {
    state.downloads.cancel_setup_installer(&session_id)
}

#[tauri::command]
pub fn scan_installed_game_exes(
    wine_prefix: String,
    extra_dir: Option<String>,
) -> Vec<crate::models::InstalledExeCandidate> {
    downloads::scan_installed_game_exes(&wine_prefix, extra_dir.as_deref())
}

#[tauri::command]
pub fn cleanup_installer_dir(
    state: State<'_, AppState>,
    path: String,
) -> Result<u64, String> {
    let settings = state.db.get_settings()?;
    let mut protected = settings.library_disks;
    protected.push(settings.default_download_dir);
    protected.push(settings.default_install_dir);
    downloads::cleanup_installer_dir(&path, &protected)
}

#[tauri::command]
pub fn finalize_downloaded_game(
    state: State<'_, AppState>,
    staging_dir: String,
    exe_path: String,
    clean_title: String,
    dest_games_root: Option<String>,
) -> Result<crate::models::FinalizedGameInstall, String> {
    let settings = state.db.get_settings()?;
    let dest = dest_games_root
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| settings.default_install_dir.clone());
    let mut protected = settings.library_disks;
    protected.push(settings.default_download_dir);
    protected.push(settings.default_install_dir);
    downloads::finalize_downloaded_game(&staging_dir, &exe_path, &clean_title, &dest, &protected)
}

#[tauri::command]
pub fn extract_download_archive(dir: String) -> Result<usize, String> {
    downloads::extract_archives_in_dir(&dir)
}

#[tauri::command]
pub fn scan_download_executables(dir: String) -> Vec<String> {
    downloads::scan_executables_in_dir(&dir)
}

#[tauri::command]
pub fn list_library_disks(state: State<'_, AppState>) -> Result<Vec<DiskLibraryInfo>, String> {
    let settings = state.db.get_settings()?;
    Ok(disks::list_library_disks(&settings.library_disks))
}

#[tauri::command]
pub fn move_game_to_disk(
    state: State<'_, AppState>,
    game_id: String,
    target_id: String,
    dest_root: String,
) -> Result<String, String> {
    disks::move_game_target_to_disk(&state.db, &game_id, &target_id, &dest_root)
}

#[tauri::command]
pub fn get_git_sync_status(state: State<'_, AppState>) -> Result<GitSyncStatus, String> {
    let settings = state.db.get_settings()?;
    Ok(git_sync::git_sync_status(&settings.git_sync_repo_url))
}

#[tauri::command]
pub fn git_sync_init(
    state: State<'_, AppState>,
    repo_url: String,
) -> Result<GitSyncStatus, String> {
    let mut settings = state.db.get_settings()?;
    settings.git_sync_repo_url = repo_url.trim().to_string();
    state.db.save_settings(&settings)?;
    git_sync::git_sync_init(&state.db, &settings.git_sync_repo_url)
}

#[tauri::command]
pub fn git_sync_now(state: State<'_, AppState>) -> Result<GitSyncStatus, String> {
    let settings = state.db.get_settings()?;
    git_sync::git_sync_now(&state.db, &settings.git_sync_repo_url)
}

#[tauri::command]
pub fn git_sync_pull_saves(state: State<'_, AppState>) -> Result<usize, String> {
    let settings = state.db.get_settings()?;
    git_sync::git_sync_pull_saves(&state.db, &settings.git_sync_repo_url)
}

#[tauri::command]
pub fn list_game_screenshots(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<Vec<crate::models::ScreenshotItem>, String> {
    metadata::list_game_screenshots(&state.db, &game_id)
}

#[tauri::command]
pub fn copy_image_to_clipboard(path: String) -> Result<(), String> {
    metadata::copy_image_to_clipboard(&path)
}

#[tauri::command]
pub async fn check_pinned_game_patches(
    state: State<'_, AppState>,
) -> Result<Vec<crate::models::PinnedPatchInfo>, String> {
    metadata::check_pinned_game_patches(&state.db).await
}

#[tauri::command]
pub fn mark_patch_seen(
    state: State<'_, AppState>,
    game_id: String,
    news_gid: String,
) -> Result<(), String> {
    state.db.mark_patch_seen(&game_id, &news_gid)
}

#[tauri::command]
pub async fn check_app_update() -> Result<crate::models::AppUpdateInfo, String> {
    metadata::check_app_update().await
}

#[tauri::command]
pub fn open_prism_settings(
    state: State<'_, AppState>,
    instance_id: String,
) -> Result<(), String> {
    let settings = state.db.get_settings()?;
    prism::show_prism_instance_settings(&settings, &instance_id)
}

#[tauri::command]
pub async fn fetch_steam_news(app_id: String) -> Result<Vec<SteamNewsItem>, String> {
    metadata::fetch_steam_news(&app_id, 6).await
}

#[tauri::command]
pub async fn fetch_protondb(
    state: State<'_, AppState>,
    game_id: String,
    app_id: String,
) -> Result<ProtonDbSummary, String> {
    let summary = metadata::fetch_protondb_summary(&app_id).await?;
    let _ = state
        .db
        .update_game_metadata(&game_id, Some(&summary.tier), None, None);
    Ok(summary)
}

#[tauri::command]
pub async fn search_steamgriddb(
    state: State<'_, AppState>,
    query: String,
    steam_app_id: Option<String>,
    kind: String,
) -> Result<Vec<SteamGridAsset>, String> {
    let settings = state.db.get_settings()?;
    metadata::search_steamgriddb_assets(
        &settings.steamgriddb_api_key,
        &query,
        steam_app_id.as_deref(),
        &kind,
    )
    .await
}

#[tauri::command]
pub async fn fetch_game_metadata(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<crate::models::GameMetadataResult, String> {
    let settings = state.db.get_settings()?;
    let games = state.db.list_games()?;
    let game = games
        .into_iter()
        .find(|g| g.id == game_id)
        .ok_or_else(|| "Игра не найдена".to_string())?;

    let meta = metadata::fetch_rich_game_metadata(
        &game.title,
        game.steam_app_id.as_deref(),
        &settings.language,
    )
    .await?;

    state.db.update_game_rich_metadata(
        &game.id,
        meta.description.as_deref(),
        Some(&meta.genres),
        meta.release_year,
        meta.steam_app_id.as_deref(),
        meta.hltb_main_min,
        meta.hltb_extra_min,
    )?;

    Ok(meta)
}

#[tauri::command]
pub async fn extract_cover_color(source: String) -> Result<String, String> {
    metadata::extract_cover_color(&source).await
}

#[tauri::command]
pub async fn fetch_anticheat_info(
    title: String,
    steam_app_id: Option<String>,
) -> Result<Option<crate::models::AntiCheatInfo>, String> {
    metadata::fetch_anticheat_info(&title, steam_app_id.as_deref()).await
}

#[tauri::command]
pub fn diagnose_game_logs(
    state: State<'_, AppState>,
    game_id: String,
    lang: String,
) -> Vec<crate::models::CrashDiagnosisItem> {
    let logs = state.tracker.get_logs(&game_id);
    runners::diagnose_game_logs(&logs, &lang)
}

#[tauri::command]
pub fn install_winetricks_verb(
    state: State<'_, AppState>,
    game_id: String,
    verb: String,
) -> Result<(), String> {
    let game = state
        .db
        .get_game(&game_id)?
        .ok_or_else(|| "Игра не найдена".to_string())?;
    let prefix = game
        .targets
        .iter()
        .find_map(|t| t.wine_prefix.clone())
        .ok_or_else(|| "У этой игры нет Wine-префикса".to_string())?;
    runners::install_winetricks_verb(&prefix, &verb)
}

#[tauri::command]
pub fn export_game_config(
    file_path: String,
    config: crate::models::GameConfigExport,
) -> Result<(), String> {
    let json = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    std::fs::write(&file_path, json).map_err(|e| format!("Не удалось сохранить файл: {e}"))
}

#[tauri::command]
pub fn import_game_config(file_path: String) -> Result<crate::models::GameConfigExport, String> {
    let raw =
        std::fs::read_to_string(&file_path).map_err(|e| format!("Не удалось прочитать файл: {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("Некорректный формат .nopox.json: {e}"))
}

#[tauri::command]
pub fn analyze_storage(
    state: State<'_, AppState>,
) -> Result<crate::models::StorageBreakdown, String> {
    disks::analyze_storage(&state.db)
}

#[tauri::command]
pub fn delete_orphaned_prefix(path: String) -> Result<u64, String> {
    disks::delete_orphaned_prefix(&path)
}

#[tauri::command]
pub fn scan_external_launchers(
    state: State<'_, AppState>,
) -> Result<Vec<crate::models::ExternalLauncherGame>, String> {
    crate::importers::external::scan_external_launchers(&state.db)
}

#[tauri::command]
pub fn import_external_games(
    state: State<'_, AppState>,
    items: Vec<crate::models::ExternalLauncherGame>,
) -> Result<usize, String> {
    crate::importers::external::import_external_games(&state.db, &items)
}

#[tauri::command]
pub async fn auto_fetch_game_art(
    state: State<'_, AppState>,
    game_id: String,
) -> Result<bool, String> {
    metadata::auto_fetch_game_art(&state.db, &game_id).await
}

#[tauri::command]
pub async fn auto_fetch_all_art(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<crate::models::BulkArtResult, String> {
    metadata::auto_fetch_all_art(app, &state.db).await
}

#[tauri::command]
pub fn list_running_games(state: State<'_, AppState>) -> Vec<String> {
    state
        .tracker
        .active_pids
        .lock()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default()
}

fn enriched_path_env() -> String {
    let cur = std::env::var("PATH").unwrap_or_default();
    let mut parts: Vec<String> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        let local_bin = home.join(".local/bin").to_string_lossy().to_string();
        if !cur.split(':').any(|p| p == local_bin) {
            parts.push(local_bin);
        }
    }
    if !cur.is_empty() {
        parts.push(cur);
    } else {
        parts.push("/usr/local/bin:/usr/bin:/bin".to_string());
    }
    parts.join(":")
}

fn spawn_detached(bin: &str, args: &[&str], path_env: &str) -> Result<(), String> {
    std::process::Command::new(bin)
        .args(args)
        .env("PATH", path_env)
        .env_remove("XDG_ACTIVATION_TOKEN")
        .env_remove("DESKTOP_STARTUP_ID")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("{bin}: {e}"))
}

fn binary_in_path(bin: &str, path_env: &str) -> bool {
    for dir in path_env.split(':') {
        if dir.is_empty() {
            continue;
        }
        let candidate = std::path::Path::new(dir).join(bin);
        if candidate.is_file() {
            return true;
        }
    }
    false
}

#[tauri::command]
pub fn open_external(target: String) -> Result<(), String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Ok(());
    }

    let path_env = enriched_path_env();
    let expanded = if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            home.join(rest).to_string_lossy().to_string()
        } else {
            trimmed.to_string()
        }
    } else {
        trimmed.to_string()
    };

    let is_url = expanded.starts_with("http://")
        || expanded.starts_with("https://")
        || expanded.starts_with("steam://")
        || expanded.starts_with("magnet:");

    if !is_url {
        let mut path = std::path::PathBuf::from(&expanded);
        if !path.exists() {
            // Walk up to nearest existing parent (e.g. if download errored before creating subdir)
            while let Some(parent) = path.parent() {
                if parent.exists() {
                    path = parent.to_path_buf();
                    break;
                }
                path = parent.to_path_buf();
            }
        }
        let dir = if path.is_file() {
            path.parent().unwrap_or(&path).to_path_buf()
        } else {
            path
        };
        let dir_str = dir.to_string_lossy().to_string();

        let default_mime = std::process::Command::new("xdg-mime")
            .args(["query", "default", "inode/directory"])
            .env("PATH", &path_env)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_ascii_lowercase())
            .unwrap_or_default();

        // Direct fast-path for iNiR Files if configured as default
        if default_mime.contains("inir-files") && binary_in_path("inir-files", &path_env) {
            return spawn_detached("inir-files", &[&dir_str], &path_env);
        }

        let editor_hijack = default_mime.is_empty()
            || ["code", "codium", "cursor", "zed", "kate", "vim", "nvim", "sublime"]
                .iter()
                .any(|ed| default_mime.contains(ed));

        if !editor_hijack && binary_in_path("gio", &path_env) {
            let status = std::process::Command::new("gio")
                .args(["open", &dir_str])
                .env("PATH", &path_env)
                .env_remove("XDG_ACTIVATION_TOKEN")
                .env_remove("DESKTOP_STARTUP_ID")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
            if status.map(|s| s.success()).unwrap_or(false) {
                return Ok(());
            }
        }

        for fm in [
            "inir-files",
            "nautilus",
            "dolphin",
            "thunar",
            "nemo",
            "pcmanfm-qt",
            "pcmanfm",
            "cosmic-files",
            "caja",
        ] {
            if binary_in_path(fm, &path_env) {
                return spawn_detached(fm, &[&dir_str], &path_env);
            }
        }

        return spawn_detached("xdg-open", &[&dir_str], &path_env);
    }

    // URL opening: prefer `gio open` (honors user's default browser desktop entry cleanly on Wayland/niri)
    if binary_in_path("gio", &path_env) {
        let status = std::process::Command::new("gio")
            .args(["open", &expanded])
            .env("PATH", &path_env)
            .env_remove("XDG_ACTIVATION_TOKEN")
            .env_remove("DESKTOP_STARTUP_ID")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        if status.map(|s| s.success()).unwrap_or(false) {
            return Ok(());
        }
    }

    // Fallback: try common browsers directly if xdg-open fails on minimal Wayland sessions
    for browser in [
        "helium-browser",
        "zen-browser",
        "firefox",
        "librewolf",
        "chromium",
        "google-chrome-stable",
        "brave",
        "vivaldi-stable",
    ] {
        if binary_in_path(browser, &path_env) {
            return spawn_detached(browser, &[&expanded], &path_env);
        }
    }

    spawn_detached("xdg-open", &[&expanded], &path_env)
}
