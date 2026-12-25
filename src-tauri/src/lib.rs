mod achievements;
mod audio_viz;
mod backups;
mod commands;
mod db;
mod discord_rpc;
mod disks;
mod downloads;
mod git_sync;
mod importers;
mod mangohud;
mod metadata;
mod models;
mod prefix_tools;
mod proton_manager;
mod runners;
mod theme_sync;
mod tray;
mod vdf;

use audio_viz::AudioVizManager;
use commands::AppState;
use db::Database;
use discord_rpc::DiscordRpc;
use downloads::DownloadManager;
use runners::RunningTracker;
use std::sync::Arc;
use tauri::Manager;

#[cfg(target_os = "linux")]
unsafe fn set_webkit_feature(settings: &webkit2gtk::Settings, identifier: &str, enabled: bool) {
    use std::ffi::{c_char, c_int, c_void, CString};
    use webkit2gtk::glib::translate::ToGlibPtr;

    extern "C" {
        fn webkit_settings_get_all_features() -> *mut c_void;
        fn webkit_feature_list_find(list: *mut c_void, identifier: *const c_char) -> *mut c_void;
        fn webkit_feature_list_unref(list: *mut c_void);
        fn webkit_settings_set_feature_enabled(
            settings: *mut webkit2gtk::ffi::WebKitSettings,
            feature: *mut c_void,
            enabled: c_int,
        );
    }

    let Ok(c_id) = CString::new(identifier) else {
        return;
    };
    let list = webkit_settings_get_all_features();
    if list.is_null() {
        return;
    }
    let feature = webkit_feature_list_find(list, c_id.as_ptr());
    if !feature.is_null() {
        webkit_settings_set_feature_enabled(
            settings.to_glib_none().0,
            feature,
            if enabled { 1 } else { 0 },
        );
    }
    webkit_feature_list_unref(list);
}

#[cfg(target_os = "linux")]
fn single_instance_socket_path() -> std::path::PathBuf {
    let base = std::env::var("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir());
    base.join("nopox-launcher.sock")
}

#[cfg(target_os = "linux")]
fn acquire_single_instance() -> Option<std::os::unix::net::UnixListener> {
    use std::io::Write;
    use std::os::unix::net::{UnixListener, UnixStream};

    let sock_path = single_instance_socket_path();
    if let Ok(mut stream) = UnixStream::connect(&sock_path) {
        let _ = stream.write_all(b"SHOW\n");
        let _ = stream.flush();
        return None;
    }

    let _ = std::fs::remove_file(&sock_path);
    UnixListener::bind(&sock_path).ok()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    let instance_listener = {
        let Some(listener) = acquire_single_instance() else {
            return;
        };
        Some(listener)
    };

    let db = Arc::new(Database::open().expect("Failed to initialize SQLite database"));
    let tracker = Arc::new(RunningTracker::default());
    let discord = Arc::new(DiscordRpc::default());
    let downloads = Arc::new(DownloadManager::default());
    let audio_viz = Arc::new(AudioVizManager::default());
    let settings = db.get_settings().unwrap_or_default();

    let db_setup = db.clone();
    let tracker_setup = tracker.clone();
    let discord_setup = discord.clone();
    let downloads_setup = downloads.clone();
    let audio_viz_setup = audio_viz.clone();
    let audio_wave_on_start = settings.audio_wave_enabled;
    let inir_path = settings.inir_colors_path.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .manage(AppState {
            db,
            tracker,
            discord,
            downloads,
            audio_viz,
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            #[cfg(target_os = "linux")]
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.with_webview(|wv| {
                    use webkit2gtk::{HardwareAccelerationPolicy, SettingsExt, WebViewExt};
                    if let Some(settings) = wv.inner().settings() {
                        settings.set_hardware_acceleration_policy(
                            HardwareAccelerationPolicy::Always,
                        );
                        settings.set_enable_smooth_scrolling(true);
                        // Unlock full native monitor refresh rate (120/144/165/240Hz+)
                        // and ensure WebKitGTK's native C++ threaded smooth scrolling runs on GPU.
                        unsafe {
                            set_webkit_feature(
                                &settings,
                                "PreferPageRenderingUpdatesNear60FPS",
                                false,
                            );
                            set_webkit_feature(&settings, "ThreadedScrolling", true);
                            set_webkit_feature(&settings, "AsyncFrameScrolling", true);
                            set_webkit_feature(&settings, "AsyncOverflowScrolling", true);
                            set_webkit_feature(&settings, "ScrollAnimator", true);
                            set_webkit_feature(&settings, "MomentumScrollingAnimator", true);
                        }
                    }
                });
            }
            theme_sync::spawn_inir_watcher(handle.clone(), Some(inir_path));
            if audio_wave_on_start {
                audio_viz_setup.set_enabled(handle.clone(), true);
            }
            #[cfg(target_os = "linux")]
            if let Some(listener) = instance_listener {
                let focus_handle = handle.clone();
                std::thread::spawn(move || {
                    for conn in listener.incoming().flatten() {
                        drop(conn);
                        tray::show_main_window(&focus_handle);
                    }
                });
            }
            runners::spawn_external_game_watcher(
                handle.clone(),
                db_setup.clone(),
                tracker_setup.clone(),
                discord_setup.clone(),
                downloads_setup.clone(),
            );
            let _ = tray::setup_tray(&handle, db_setup, tracker_setup, discord_setup, downloads_setup);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_inir_palette,
            commands::get_settings,
            commands::save_settings,
            commands::list_games,
            commands::sync_steam,
            commands::add_local_game,
            commands::launch_game,
            commands::panic_kill_game,
            commands::open_log_window,
            commands::open_launch_splash,
            commands::close_launch_splash,
            commands::get_game_logs,
            commands::clear_game_logs,
            commands::build_ai_debug_prompt,
            commands::update_launch_target,
            commands::list_presets,
            commands::save_preset,
            commands::delete_preset,
            commands::run_prefix_tool,
            commands::get_prefix_status,
            commands::create_prefix_snapshot,
            commands::restore_prefix_snapshot,
            commands::delete_prefix_snapshot,
            commands::list_shader_caches,
            commands::clear_shader_cache,
            commands::list_installed_protons,
            commands::fetch_proton_releases,
            commands::install_ge_proton,
            commands::remove_installed_proton,
            commands::get_mangohud_config,
            commands::save_mangohud_config,
            commands::set_default_target,
            commands::toggle_pin_game,
            commands::toggle_hide_game,
            commands::delete_game,
            commands::update_game_art,
            commands::update_hltb,
            commands::list_collections,
            commands::create_collection,
            commands::update_collection_filter,
            commands::delete_collection,
            commands::toggle_game_collection,
            commands::add_game_tag,
            commands::remove_game_tag,
            commands::list_play_sessions,
            commands::list_prism_instances,
            commands::launch_prism_instance,
            commands::open_prism_settings,
            commands::list_game_achievements,
            commands::sync_game_achievements,
            commands::set_achievement_manual,
            commands::test_achievement_notification,
            commands::list_save_backups,
            commands::backup_game_saves,
            commands::restore_save_backup,
            commands::delete_save_backup,
            commands::get_global_stats,
            commands::get_aria2_status,
            commands::add_download_uri,
            commands::pause_download,
            commands::resume_download,
            commands::remove_download,
            commands::set_download_speed_limits,
            commands::list_download_sources,
            commands::add_download_source,
            commands::refresh_download_sources,
            commands::delete_download_source,
            commands::search_download_sources,
            commands::parse_torrent_file,
            commands::add_torrent_file_selected,
            commands::prepare_magnet_files,
            commands::poll_torrent_files,
            commands::apply_torrent_file_selection,
            commands::scan_download_dir,
            commands::run_setup_installer,
            commands::cancel_setup_installer,
            commands::scan_installed_game_exes,
            commands::cleanup_installer_dir,
            commands::finalize_downloaded_game,
            commands::extract_download_archive,
            commands::scan_download_executables,
            commands::list_library_disks,
            commands::move_game_to_disk,
            commands::get_git_sync_status,
            commands::git_sync_init,
            commands::git_sync_now,
            commands::git_sync_pull_saves,
            commands::list_game_screenshots,
            commands::copy_image_to_clipboard,
            commands::check_pinned_game_patches,
            commands::mark_patch_seen,
            commands::check_app_update,
            commands::fetch_steam_news,
            commands::fetch_protondb,
            commands::search_steamgriddb,
            commands::fetch_game_metadata,
            commands::extract_cover_color,
            commands::fetch_anticheat_info,
            commands::diagnose_game_logs,
            commands::install_winetricks_verb,
            commands::export_game_config,
            commands::import_game_config,
            commands::analyze_storage,
            commands::delete_orphaned_prefix,
            commands::scan_external_launchers,
            commands::import_external_games,
            commands::auto_fetch_game_art,
            commands::auto_fetch_all_art,
            commands::list_running_games,
            commands::open_external,
            commands::set_audio_viz_enabled,
        ])
        .run(tauri::generate_context!())
        .expect("error while running nopoxLauncher");
}
