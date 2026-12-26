mod assets;
mod audio_sfx;
mod debug_logs;
mod mascot;
mod modals;
mod settings_view;
mod splash;
mod theme;
mod tools_view;
mod tray;
mod ui;
mod vibe;

use assets::{EmbeddedSprites, YoruAssets};
use gpui::{
    div, img, linear_color_stop, linear_gradient, point, prelude::*, px, relative, rgb, rgba, size,
    svg, App, Bounds, Context, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    MouseDownEvent, Render, ScrollDelta, ScrollEvent, ScrollHandle, SharedString, Window,
    WindowBackgroundAppearance, WindowBounds, WindowOptions,
};
use mascot::{render_world_cat, CatFrameContext, CatRenderSnap, CatWorldState};
use modals::{ActiveModal, AddGameForm, GameConfigForm, RouletteState, SmartFilter};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::YoruTheme;
use yoru_core::art_cache;
use yoru_core::audio_viz::AudioVizManager;
use yoru_core::backups;
use yoru_core::db::Database;
use yoru_core::discord_rpc::DiscordRpc;
use yoru_core::disks;
use yoru_core::downloads::DownloadManager;
use yoru_core::events::{EventBus, YoruEvent};
use yoru_core::git_sync;
use yoru_core::importers::{prism, steam};
use yoru_core::mangohud;
use chrono::Datelike;
use yoru_core::models::{
    AchievementItem, AntiCheatInfo, AppSettings, Aria2Status, Collection, DiskLibraryInfo,
    DownloadSource, ExternalLauncherGame, Game, GitSyncStatus, GlobalStats, HydraDownloadEntry,
    InirPalette, MangoHudConfig, PlaySession, PrismInstance, SaveBackupEntry, ShaderCacheEntry,
    SteamNewsItem, StorageBreakdown,
};
use yoru_core::prefix_tools;
use yoru_core::runners::{
    launch_game_target, list_installed_protons, panic_kill_game, InstalledProton, ProtonRelease,
    RunningTracker,
};
use yoru_core::theme_sync;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavSection {
    Library,
    Stats,
    Downloads,
    Tools,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortMode {
    Recent,
    Title,
    Playtime,
    Size,
}

struct YoruApp {
    db: Arc<Database>,
    tracker: Arc<RunningTracker>,
    discord: Arc<DiscordRpc>,
    downloads: Arc<DownloadManager>,
    #[allow(dead_code)]
    audio_viz: Arc<AudioVizManager>,
    events: EventBus,
    sprites: EmbeddedSprites,
    focus_handle: FocusHandle,

    palette: InirPalette,
    theme: YoruTheme,
    settings: AppSettings,

    games: Vec<Game>,
    collections: Vec<Collection>,
    prism_instances: Vec<PrismInstance>,
    running_ids: HashSet<String>,

    section: NavSection,
    selected_collection_id: Option<String>,
    selected_game_id: Option<String>,
    search_query: String,
    search_focused: bool,
    installed_only: bool,
    show_hidden: bool,
    sort_mode: SortMode,
    card_width: f32,

    // 240Hz Physical Spring Smooth Scroll
    scroll_handle: ScrollHandle,
    scroll_target_y: f32,
    scroll_current_y: f32,

    // Continuous GPU Animation State (240Hz)
    started_at: Instant,
    last_frame_at: Instant,
    page_enter_t: f32,
    hovered_card_key: Option<String>,
    card_hover_t: HashMap<String, f32>,

    // 240Hz Dynamic Ambient Background (hardware bilinear dithered radial textures, 1:1 with app.css)
    ambient_cache: HashMap<String, (f32, f32, f32)>,
    ambient_base_img: Arc<gpui::RenderImage>,
    ambient_img_a: Option<Arc<gpui::RenderImage>>,
    ambient_img_b: Option<Arc<gpui::RenderImage>>,
    ambient_op_a: f32,
    ambient_op_b: f32,
    ambient_target_a: f32,
    ambient_target_b: f32,
    ambient_active_slot: bool,
    ambient_last_rgb: Option<(u8, u8, u8)>,
    ambient_pending: Option<(Option<Game>, Instant)>,

    // Card Right-Click Context Menu
    ctx_menu: Option<(String, f32, f32)>, // (game_id, x, y)

    // Batch 1 Modals, Filters & Sort Dropdown
    installed_protons: Vec<InstalledProton>,
    active_modal: Option<ActiveModal>,
    closing_modal: Option<(ActiveModal, Instant)>,
    modal_opened_at: Option<Instant>,
    show_smart_filters: bool,
    filters_anim_t: f32,
    show_sort_menu: bool,
    sort_anim_t: f32,
    gamescope_anim_t: f32,
    add_mode_anim_t: f32,
    add_proton_t: f32,
    add_dl_t: f32,
    subtab_anim_t: f32,
    mangohud_pos_anim_t: f32,
    wrapped_anim_t: f32,
    ctx_menu_anim_t: f32,
    sidebar_pill_y: f32,
    sidebar_pill_op: f32,
    tools_pill_x: f32,
    tools_pill_w: f32,
    dl_pill_x: f32,
    dl_pill_w: f32,
    active_settings_tab: &'static str,
    settings_pill_x: f32,
    settings_pill_w: f32,
    reveal_api_keys: bool,
    pill_anim: std::cell::RefCell<HashMap<String, (f32, f32)>>,
    smart_filter: SmartFilter,

    // Downloads Screen Data (aria2c + SQLite FTS5)
    aria2_status: Option<Aria2Status>,
    dl_sources: Vec<DownloadSource>,
    dl_query: String,
    dl_search_focused: bool,
    dl_results: Vec<HydraDownloadEntry>,
    dl_tab: &'static str,
    dl_source_filter: Option<String>,

    // Tools & Game Detail Data
    #[allow(dead_code)]
    disks_info: Vec<DiskLibraryInfo>,
    shader_caches: Vec<ShaderCacheEntry>,
    external_games: Vec<ExternalLauncherGame>,
    game_backups: Vec<SaveBackupEntry>,
    game_achievements: Vec<AchievementItem>,
    game_sessions: Vec<PlaySession>,
    game_news: Vec<SteamNewsItem>,
    news_loaded_at: Option<Instant>,
    game_anticheat: Option<AntiCheatInfo>,

    // Living 240Hz Mathematical Cat Mascot World State
    mascot_enabled: bool,
    mascot_bubbles: bool,
    cat: CatWorldState,
    pet_count: usize,

    audio_bands: Vec<f32>,
    audio_bands_target: Vec<f32>,
    status_toast: Option<(SharedString, Instant)>,
    dvd_screensaver: Option<vibe::DvdScreensaverState>,
    last_activity_at: Instant,

    // Stage 3: Tools & Settings Parity
    active_tool_tab: &'static str,
    proton_flavor: &'static str,
    proton_releases: Vec<ProtonRelease>,
    proton_loading: bool,
    proton_dl_progress: Arc<std::sync::Mutex<Option<(String, u64, u64, String)>>>,
    global_stats: Option<GlobalStats>,
    mangohud_cfg: MangoHudConfig,
    mangohud_pos_open: bool,
    wrapped_open: bool,
    storage_breakdown: Option<StorageBreakdown>,
    git_status: GitSyncStatus,
    settings_focus: Option<usize>,
    new_source_url: String,
}

impl Focusable for YoruApp {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl YoruApp {
    fn new(
        db: Arc<Database>,
        tracker: Arc<RunningTracker>,
        discord: Arc<DiscordRpc>,
        #[allow(dead_code)]
    audio_viz: Arc<AudioVizManager>,
        events: EventBus,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = db.get_settings().unwrap_or_default();
        let palette = theme_sync::load_inir_palette(Some(&settings.inir_colors_path));
        let theme = YoruTheme::from_inir(&palette, settings.glass_opacity);
        let ambient_base_img = bake_base_theme_ambient(&theme);
        let prism_instances = prism::list_prism_instances(&settings);
        let games = db.list_games().unwrap_or_default();
        let collections = db.list_collections().unwrap_or_default();
        let running_ids: HashSet<String> = tracker.list_running().into_iter().collect();

        art_cache::prefetch_missing_covers(
            games.clone(),
            settings.steamgriddb_api_key.clone(),
            events.clone(),
        );
        let disks_info = disks::list_library_disks(&settings.library_disks);
        let global_stats = db.get_global_stats().ok();
        let mangohud_cfg = mangohud::load_mangohud_config();
        let git_status = git_sync::git_sync_status(&settings.git_sync_repo_url);
        let shader_caches = prefix_tools::list_shader_caches(&db, &settings).unwrap_or_default();
        let dl_sources = db.list_download_sources().unwrap_or_default();
        let downloads = Arc::new(DownloadManager::default());

        if settings.audio_wave_enabled {
            audio_viz.set_enabled(events.clone(), true);
        }

        let mut rx = events.subscribe();
        cx.spawn(async move |this, cx| {
            while let Ok(ev) = rx.recv().await {
                let _ = this.update(cx, |app, cx| {
                    match ev {
                        YoruEvent::ThemeUpdated => {
                            app.palette =
                                theme_sync::load_inir_palette(Some(&app.settings.inir_colors_path));
                            app.theme =
                                YoruTheme::from_inir(&app.palette, app.settings.glass_opacity);
                            app.ambient_base_img = bake_base_theme_ambient(&app.theme);
                        }
                        YoruEvent::ArtReady => {}
                        YoruEvent::GameStateChanged { game_id, state } => {
                            if state == "running" {
                                app.running_ids.insert(game_id);
                                app.cat.trigger_celebrate("Удачной катки!");
                            } else {
                                app.running_ids.remove(&game_id);
                                if state == "crashed" {
                                    app.cat.trigger_panic();
                                    app.set_bubble("Ой! Вылет < 15с", 5);
                                }
                                app.refresh_data();
                            }
                        }
                        YoruEvent::AudioSpectrum(bands) => {
                            app.audio_bands_target = bands;
                        }
                        YoruEvent::MascotMood(m) => {
                            if m == "panic" {
                                app.cat.trigger_panic();
                                app.set_bubble("Ш-ш-ш! Убито!", 4);
                            }
                        }
                        YoruEvent::AchievementUnlocked { display_name, .. } => {
                            app.toast(format!("🏅 {display_name}"));
                        }
                    }
                    cx.notify();
                });
            }
        })
        .detach();

        let now = Instant::now();
        Self {
            db,
            tracker,
            discord,
            downloads,
            audio_viz,
            events,
            sprites: EmbeddedSprites::load(),
            focus_handle: cx.focus_handle(),
            palette,
            theme,
            settings,
            games,
            collections,
            prism_instances,
            running_ids,
            section: NavSection::Library,
            selected_collection_id: None,
            selected_game_id: None,
            search_query: String::new(),
            search_focused: false,
            installed_only: true,
            show_hidden: false,
            sort_mode: SortMode::Recent,
            card_width: 186.0,
            scroll_handle: ScrollHandle::new(),
            scroll_target_y: 0.0,
            scroll_current_y: 0.0,
            started_at: now,
            last_frame_at: now,
            page_enter_t: 0.0,
            hovered_card_key: None,
            card_hover_t: HashMap::new(),
            ambient_cache: HashMap::new(),
            ambient_base_img,
            ambient_img_a: None,
            ambient_img_b: None,
            ambient_op_a: 0.0,
            ambient_op_b: 0.0,
            ambient_target_a: 0.0,
            ambient_target_b: 0.0,
            ambient_active_slot: false,
            ambient_last_rgb: None,
            ambient_pending: None,
            ctx_menu: None,
            installed_protons: list_installed_protons(),
            active_modal: None,
            closing_modal: None,
            modal_opened_at: None,
            show_smart_filters: false,
            filters_anim_t: 0.0,
            show_sort_menu: false,
            sort_anim_t: 0.0,
            gamescope_anim_t: 0.0,
            add_mode_anim_t: 1.0,
            add_proton_t: 1.0,
            add_dl_t: 0.0,
            subtab_anim_t: 1.0,
            mangohud_pos_anim_t: 0.0,
            wrapped_anim_t: 0.0,
            ctx_menu_anim_t: 0.0,
            sidebar_pill_y: 0.0,
            sidebar_pill_op: 1.0,
            tools_pill_x: 0.0,
            tools_pill_w: 92.0,
            dl_pill_x: 0.0,
            dl_pill_w: 122.0,
            active_settings_tab: "general",
            settings_pill_x: 0.0,
            settings_pill_w: 90.0,
            reveal_api_keys: false,
            pill_anim: std::cell::RefCell::new(HashMap::new()),
            smart_filter: SmartFilter::default(),
            aria2_status: None,
            dl_sources,
            dl_query: String::new(),
            dl_search_focused: false,
            dl_results: Vec::new(),
            dl_tab: "queue",
            dl_source_filter: None,
            disks_info,
            shader_caches,
            external_games: Vec::new(),
            game_backups: Vec::new(),
            game_achievements: Vec::new(),
            game_sessions: Vec::new(),
            game_news: Vec::new(),
            news_loaded_at: None,
            game_anticheat: None,
            mascot_enabled: true,
            mascot_bubbles: true,
            cat: CatWorldState::default(),
            pet_count: 0,
            audio_bands: vec![0.0; 24],
            audio_bands_target: vec![0.0; 24],
            status_toast: None,
            dvd_screensaver: None,
            last_activity_at: now,
            active_tool_tab: "proton",
            proton_flavor: "ge",
            proton_releases: Vec::new(),
            proton_loading: false,
            proton_dl_progress: Arc::new(std::sync::Mutex::new(None)),
            global_stats,
            mangohud_cfg,
            mangohud_pos_open: false,
            wrapped_open: false,
            storage_breakdown: None,
            git_status,
            settings_focus: None,
            new_source_url: String::new(),
        }
    }

    pub(crate) fn sfx(&self, kind: audio_sfx::SfxKind) {
        if self.settings.ui_sounds_enabled {
            audio_sfx::play_sfx(kind, &self.settings.sound_pack, self.settings.ui_sounds_volume);
        }
    }

    fn set_bubble(&mut self, msg: impl Into<SharedString>, secs: u64) {
        self.cat.say(msg, secs as f32);
    }

    fn trigger_page_transition(&mut self) {
        self.page_enter_t = 0.0;
        self.scroll_target_y = 0.0;
        self.scroll_current_y = 0.0;
        self.scroll_handle.set_offset(point(px(0.0), px(0.0)));
    }

    /// Advances all 240Hz GPU animations (spring smooth scroll, page fade/slide, card hover lift, math cat)
    fn step_animations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let dt = (now - self.last_frame_at).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame_at = now;

        // 1. Page transition easing (0 -> 1 over ~280ms)
        if self.page_enter_t < 1.0 {
            self.page_enter_t = (self.page_enter_t + dt * 3.8).min(1.0);
        }

        // 2. Silky 240Hz spring smooth scroll
        let max_y = f32::from(self.scroll_handle.max_offset().y).max(0.0);
        self.scroll_target_y = self.scroll_target_y.clamp(0.0, max_y);
        let diff = self.scroll_target_y - self.scroll_current_y;
        if diff.abs() > 0.15 {
            let alpha = 1.0 - (-dt * 11.5).exp();
            self.scroll_current_y += diff * alpha;
            self.scroll_handle
                .set_offset(point(px(0.0), px(-self.scroll_current_y)));
        } else if diff.abs() > 0.001 {
            self.scroll_current_y = self.scroll_target_y;
            self.scroll_handle
                .set_offset(point(px(0.0), px(-self.scroll_current_y)));
        }

        // 3. Smooth card hover spring lift
        let hover_alpha = 1.0 - (-dt * 14.0).exp();
        if let Some(ref hk) = self.hovered_card_key {
            self.card_hover_t.entry(hk.clone()).or_insert(0.0);
        }
        let active_hk = self.hovered_card_key.clone();
        self.card_hover_t.retain(|k, v| {
            let target = if active_hk.as_deref() == Some(k.as_str()) {
                1.0
            } else {
                0.0
            };
            *v += (target - *v) * hover_alpha;
            target > 0.5 || *v > 0.01
        });

        // 4. 240Hz Dynamic Ambient dual-layer smooth crossfade (90ms debounce)
        if let Some((pending_game, due)) = self.ambient_pending.clone() {
            if now >= due {
                self.ambient_pending = None;
                self.apply_ambient_for_game(pending_game.as_ref());
            }
        }
        let amb_alpha = 1.0 - (-dt * 2.4).exp();
        self.ambient_op_a += (self.ambient_target_a - self.ambient_op_a) * amb_alpha;
        self.ambient_op_b += (self.ambient_target_b - self.ambient_op_b) * amb_alpha;

        // 5. Filters & Sort dropdown smooth animations
        let ui_alpha = 1.0 - (-dt * 12.0).exp();
        let f_target = if self.show_smart_filters { 1.0 } else { 0.0 };
        self.filters_anim_t += (f_target - self.filters_anim_t) * ui_alpha;
        if (self.filters_anim_t - f_target).abs() < 0.002 {
            self.filters_anim_t = f_target;
        }
        let s_target = if self.show_sort_menu { 1.0 } else { 0.0 };
        self.sort_anim_t += (s_target - self.sort_anim_t) * ui_alpha;
        if (self.sort_anim_t - s_target).abs() < 0.002 {
            self.sort_anim_t = s_target;
        }
        let gs_on = matches!(
            self.active_modal
                .as_ref()
                .or_else(|| self.closing_modal.as_ref().map(|(m, _)| m)),
            Some(ActiveModal::GameConfig(f)) if f.gamescope_enabled
        );
        let gs_target = if gs_on { 1.0 } else { 0.0 };
        self.gamescope_anim_t += (gs_target - self.gamescope_anim_t) * ui_alpha;
        if (self.gamescope_anim_t - gs_target).abs() < 0.002 {
            self.gamescope_anim_t = gs_target;
        }
        if let Some((_, closed_at)) = self.closing_modal {
            if now.duration_since(closed_at).as_secs_f32() >= 0.22 {
                self.closing_modal = None;
            }
        }

        // 5.5. Universal 240Hz UI smoothness (AddGame modal modes, sub-tabs, popovers, Wrapped, RMB menu)
        if self.add_mode_anim_t < 1.0 {
            self.add_mode_anim_t = (self.add_mode_anim_t + dt * 5.2).min(1.0);
        }
        if self.subtab_anim_t < 1.0 {
            self.subtab_anim_t = (self.subtab_anim_t + dt * 4.8).min(1.0);
        }
        let active_or_closing = self
            .active_modal
            .as_ref()
            .or_else(|| self.closing_modal.as_ref().map(|(m, _)| m));
        let add_pr_tgt = match active_or_closing {
            Some(ActiveModal::AddGame(f)) if f.runner_type == "umu" => 1.0,
            _ => 0.0,
        };
        self.add_proton_t += (add_pr_tgt - self.add_proton_t) * ui_alpha;
        if (self.add_proton_t - add_pr_tgt).abs() < 0.002 {
            self.add_proton_t = add_pr_tgt;
        }
        let add_dl_tgt = match active_or_closing {
            Some(ActiveModal::AddGame(f)) if f.runner_type == "download" => 1.0,
            _ => 0.0,
        };
        self.add_dl_t += (add_dl_tgt - self.add_dl_t) * ui_alpha;
        if (self.add_dl_t - add_dl_tgt).abs() < 0.002 {
            self.add_dl_t = add_dl_tgt;
        }
        let mh_pos_tgt = if self.mangohud_pos_open { 1.0 } else { 0.0 };
        self.mangohud_pos_anim_t += (mh_pos_tgt - self.mangohud_pos_anim_t) * ui_alpha;
        if (self.mangohud_pos_anim_t - mh_pos_tgt).abs() < 0.002 {
            self.mangohud_pos_anim_t = mh_pos_tgt;
        }
        let wr_tgt = if self.wrapped_open { 1.0 } else { 0.0 };
        self.wrapped_anim_t += (wr_tgt - self.wrapped_anim_t) * ui_alpha;
        if (self.wrapped_anim_t - wr_tgt).abs() < 0.002 {
            self.wrapped_anim_t = wr_tgt;
        }
        let ctx_tgt = if self.ctx_menu.is_some() { 1.0 } else { 0.0 };
        self.ctx_menu_anim_t += (ctx_tgt - self.ctx_menu_anim_t) * (1.0 - (-dt * 16.0).exp());
        if (self.ctx_menu_anim_t - ctx_tgt).abs() < 0.002 {
            self.ctx_menu_anim_t = ctx_tgt;
        }
        let pill_alpha = 1.0 - (-dt * 14.0).exp();
        if let Ok(mut map) = self.pill_anim.try_borrow_mut() {
            for (cur, tgt) in map.values_mut() {
                let d = *tgt - *cur;
                if d.abs() < 0.002 {
                    *cur = *tgt;
                } else {
                    *cur += d * pill_alpha;
                }
            }
        }
        // 240Hz physically sliding active indicators (Sidebar, Tools tabs, Downloads tabs)
        let slide_alpha = 1.0 - (-dt * 16.0).exp();
        let sb_tgt_y = match self.section {
            NavSection::Library => 0.0,
            NavSection::Stats => 42.0,
            NavSection::Downloads => 84.0,
            NavSection::Tools => 126.0,
            NavSection::Settings => 168.0,
        };
        let sb_tgt_op = if self.selected_collection_id.is_none() { 1.0 } else { 0.0 };
        self.sidebar_pill_y += (sb_tgt_y - self.sidebar_pill_y) * slide_alpha;
        if (self.sidebar_pill_y - sb_tgt_y).abs() < 0.1 {
            self.sidebar_pill_y = sb_tgt_y;
        }
        self.sidebar_pill_op += (sb_tgt_op - self.sidebar_pill_op) * slide_alpha;

        let (tt_x, tt_w) = match self.active_tool_tab {
            "mangohud" => (96.0, 116.0),
            "shaders" => (216.0, 112.0),
            "storage" => (332.0, 152.0),
            "import" => (488.0, 158.0),
            _ => (0.0, 92.0),
        };
        self.tools_pill_x += (tt_x - self.tools_pill_x) * slide_alpha;
        self.tools_pill_w += (tt_w - self.tools_pill_w) * slide_alpha;
        if (self.tools_pill_x - tt_x).abs() < 0.1 {
            self.tools_pill_x = tt_x;
        }
        if (self.tools_pill_w - tt_w).abs() < 0.1 {
            self.tools_pill_w = tt_w;
        }

        let (dl_x, dl_w) = if self.dl_tab == "catalog" {
            (126.0, 112.0)
        } else {
            (0.0, 122.0)
        };
        self.dl_pill_x += (dl_x - self.dl_pill_x) * slide_alpha;
        self.dl_pill_w += (dl_w - self.dl_pill_w) * slide_alpha;
        if (self.dl_pill_x - dl_x).abs() < 0.1 {
            self.dl_pill_x = dl_x;
        }
        if (self.dl_pill_w - dl_w).abs() < 0.1 {
            self.dl_pill_w = dl_w;
        }

        let (set_x, set_w) = settings_view::settings_tab_rect(self.active_settings_tab);
        self.settings_pill_x += (set_x - self.settings_pill_x) * slide_alpha;
        self.settings_pill_w += (set_w - self.settings_pill_w) * slide_alpha;
        if (self.settings_pill_x - set_x).abs() < 0.1 {
            self.settings_pill_x = set_x;
        }
        if (self.settings_pill_w - set_w).abs() < 0.1 {
            self.settings_pill_w = set_w;
        }

        // 6. Living 240Hz Mathematical Cat AI, Physics & Launcher Reactions
        if self.mascot_enabled {
            let vp = window.viewport_size();
            let mouse = window.mouse_position();
            let music_energy: f32 = if self.audio_bands.is_empty() {
                0.0
            } else {
                self.audio_bands.iter().take(6).sum::<f32>() / 6.0
            };
            let in_downloads_active = self.section == NavSection::Downloads
                && self
                    .aria2_status
                    .as_ref()
                    .map(|s| s.downloads.iter().any(|d| d.status == "active"))
                    .unwrap_or(false);
            let in_roulette = matches!(self.active_modal, Some(ActiveModal::Roulette(_)));
            let dvd_pos = self.dvd_screensaver.as_ref().map(|d| {
                (
                    d.x + 102.0,
                    d.y + 153.0,
                    d.corner_banner_secs > 1.8,
                )
            });
            let has_toast = self
                .status_toast
                .as_ref()
                .map(|(_, u)| now < *u)
                .unwrap_or(false);
            let has_particles =
                vibe::resolve_season(&self.settings.seasonal_effect) != vibe::SeasonKind::Off;
            let vp_w = f32::from(vp.width);
            let vp_h = f32::from(vp.height);
            let in_lib = self.section == NavSection::Library && self.selected_game_id.is_none();
            let card_perches = if in_lib {
                self.compute_visible_card_perches(vp_w, vp_h)
            } else {
                Vec::new()
            };
            let cat_ctx = CatFrameContext {
                dt,
                time_sec: self.started_at.elapsed().as_secs_f32(),
                vp_w,
                vp_h,
                mouse_x: f32::from(mouse.x),
                mouse_y: f32::from(mouse.y),
                music_energy,
                in_library: in_lib,
                in_downloads_active,
                in_roulette,
                dvd_pos,
                has_toast,
                has_particles,
                idle_secs: now.duration_since(self.last_activity_at).as_secs_f32(),
                accent: self.theme.primary,
                card_perches,
            };
            self.cat.step(cat_ctx);
            if let Some(pick_gid) = self.cat.pending_pick_open.take() {
                if let Some(g) = self.games.iter().find(|x| x.id == pick_gid).cloned() {
                    self.open_game(&g, cx);
                }
            }
        }

        // 6.5. 240Hz smooth PipeWire audio wave interpolation (matches AudioWave.svelte: 1 - exp(-dt * 14))
        if self.audio_bands.len() != self.audio_bands_target.len() {
            self.audio_bands.resize(self.audio_bands_target.len(), 0.0);
        }
        let audio_lerp = 1.0 - (-dt * 14.0).exp();
        for (cur, &tgt) in self
            .audio_bands
            .iter_mut()
            .zip(self.audio_bands_target.iter())
        {
            *cur += (tgt - *cur) * audio_lerp;
        }

        // 7. DVD Screensaver physics (240Hz) & idle trigger
        if let Some(ref mut dvd) = self.dvd_screensaver {
            let vp = window.viewport_size();
            dvd.step(dt, f32::from(vp.width), f32::from(vp.height));
        } else if self.settings.dvd_screensaver_enabled && self.running_ids.is_empty() {
            let idle_secs = (self.settings.dvd_idle_minutes.max(1) as u64) * 60;
            if now.duration_since(self.last_activity_at) >= Duration::from_secs(idle_secs) {
                self.dvd_screensaver = Some(vibe::DvdScreensaverState::from_games(&self.games));
            }
        }

        // Keep menu ambient synth synced (auto-fades out smoothly during games)
        audio_sfx::sync_ambient(
            self.settings.ambient_music_enabled,
            self.settings.ambient_music_volume,
            !self.running_ids.is_empty(),
        );

        // Schedule next vsync frame while animations/cat are live
        let view = cx.entity().downgrade();
        window.on_next_frame(move |_window, cx| {
            if let Some(entity) = view.upgrade() {
                entity.update(cx, |_, cx| cx.notify());
            }
        });
    }

    fn handle_library_wheel(
        &mut self,
        ev: &ScrollEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.last_activity_at = Instant::now();
        let delta_y = match ev.delta {
            ScrollDelta::Pixels(p) => -f32::from(p.y),
            ScrollDelta::Lines(l) => -l.y * 54.0,
        };
        let max_y = f32::from(self.scroll_handle.max_offset().y).max(0.0);
        self.scroll_target_y = (self.scroll_target_y + delta_y * 1.15).clamp(0.0, max_y);
        cx.stop_propagation();
        cx.notify();
    }

    fn update_ambient_for_game(&mut self, game: Option<&Game>) {
        self.ambient_pending = Some((game.cloned(), Instant::now() + Duration::from_millis(90)));
    }

    fn apply_ambient_for_game(&mut self, game: Option<&Game>) {
        if !self.settings.dynamic_ambient_enabled {
            self.ambient_target_a = 0.0;
            self.ambient_target_b = 0.0;
            self.ambient_last_rgb = None;
            return;
        }
        let Some(g) = game else {
            self.ambient_target_a = 0.0;
            self.ambient_target_b = 0.0;
            self.ambient_last_rgb = None;
            return;
        };
        let (r, gr, b) = if let Some(&(r, gr, b)) = self.ambient_cache.get(&g.id) {
            (r, gr, b)
        } else {
            let rgb_opt = art_cache::resolve_local_cover(g)
                .and_then(|p| art_cache::extract_dominant_rgb(&p));
            let val = if let Some((r8, g8, b8)) = rgb_opt {
                (r8 as f32 / 255.0, g8 as f32 / 255.0, b8 as f32 / 255.0)
            } else {
                let h: u32 = g.title.bytes().fold(0u32, |acc, x| {
                    acc.wrapping_mul(31).wrapping_add(x as u32)
                });
                let c: gpui::Rgba =
                    gpui::hsla(((h % 360) as f32) / 360.0, 0.65, 0.54, 1.0).into();
                (c.r, c.g, c.b)
            };
            self.ambient_cache.insert(g.id.clone(), val);
            val
        };

        let key = (
            (r * 255.0).round() as u8,
            (gr * 255.0).round() as u8,
            (b * 255.0).round() as u8,
        );
        if self.ambient_last_rgb == Some(key) {
            if self.ambient_active_slot {
                self.ambient_target_b = 1.0;
                self.ambient_target_a = 0.0;
            } else {
                self.ambient_target_a = 1.0;
                self.ambient_target_b = 0.0;
            }
            return;
        }
        self.ambient_last_rgb = Some(key);
        let tex = bake_dynamic_ambient(r, gr, b);
        self.ambient_active_slot = !self.ambient_active_slot;
        if self.ambient_active_slot {
            self.ambient_img_b = Some(tex);
            self.ambient_target_b = 1.0;
            self.ambient_target_a = 0.0;
        } else {
            self.ambient_img_a = Some(tex);
            self.ambient_target_a = 1.0;
            self.ambient_target_b = 0.0;
        }
    }

    fn refresh_data(&mut self) {
        self.prism_instances = prism::list_prism_instances(&self.settings);
        self.games = self.db.list_games().unwrap_or_default();
        self.collections = self.db.list_collections().unwrap_or_default();
        self.running_ids = self.tracker.list_running().into_iter().collect();
        self.global_stats = self.db.get_global_stats().ok();
    }

    fn toast(&mut self, msg: impl Into<SharedString>) {
        self.status_toast = Some((msg.into(), Instant::now() + Duration::from_secs(4)));
    }

    pub(crate) fn pill_t(&self, key: &str, active: bool) -> f32 {
        let tgt = if active { 1.0 } else { 0.0 };
        if let Ok(mut map) = self.pill_anim.try_borrow_mut() {
            let entry = map.entry(key.to_string()).or_insert((tgt, tgt));
            entry.1 = tgt;
            entry.0.clamp(0.0, 1.0)
        } else {
            tgt
        }
    }

    fn open_modal(&mut self, modal: ActiveModal) {
        match modal {
            ActiveModal::GameConfig(ref f) => {
                self.gamescope_anim_t = if f.gamescope_enabled { 1.0 } else { 0.0 };
            }
            ActiveModal::AddGame(ref f) => {
                self.add_mode_anim_t = 1.0;
                self.add_proton_t = if f.runner_type == "umu" { 1.0 } else { 0.0 };
                self.add_dl_t = if f.runner_type == "download" { 1.0 } else { 0.0 };
            }
            _ => {}
        }
        self.closing_modal = None;
        self.active_modal = Some(modal);
        self.modal_opened_at = Some(Instant::now());
        self.show_sort_menu = false;
        self.ctx_menu = None;
    }

    fn close_modal(&mut self) {
        if let Some(m) = self.active_modal.take() {
            self.sfx(audio_sfx::SfxKind::Back);
            self.closing_modal = Some((m, Instant::now()));
        }
    }

    fn handle_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        self.last_activity_at = Instant::now();
        let key = event.keystroke.key.as_str();
        if let Some(ref mut dvd) = self.dvd_screensaver {
            if key == "space" {
                dvd.pick_next_poster();
            } else {
                self.dvd_screensaver = None;
            }
            cx.notify();
            return;
        }
        // Modal keyboard handling takes priority
        if let Some(ref mut modal) = self.active_modal {
            if key == "escape" {
                self.close_modal();
                cx.notify();
                return;
            }
            let paste_str = if event.keystroke.modifiers.control && key.eq_ignore_ascii_case("v") {
                cx.read_from_clipboard().and_then(|c| c.text())
            } else {
                None
            };
            match modal {
                ActiveModal::AddGame(form) => {
                    if key == "tab" {
                        if form.runner_type == "download" {
                            form.focused_field = 3;
                        } else {
                            form.focused_field = (form.focused_field + 1) % 3;
                        }
                        cx.notify();
                        return;
                    }
                    let target_str = match form.focused_field {
                        0 => &mut form.title,
                        1 => &mut form.exe_path,
                        3 => &mut form.download_uri,
                        _ => &mut form.wine_prefix,
                    };
                    if let Some(p) = paste_str {
                        target_str.push_str(p.trim());
                        cx.notify();
                    } else if key == "backspace" {
                        target_str.pop();
                        cx.notify();
                    } else if let Some(ref ch) = event.keystroke.key_char {
                        if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                            target_str.push_str(ch);
                            cx.notify();
                        }
                    }
                }
                ActiveModal::GameConfig(form) => {
                    if key == "tab" {
                        form.focused_field = (form.focused_field + 1) % 5;
                        cx.notify();
                        return;
                    }
                    let target_str = match form.focused_field {
                        0 => &mut form.label,
                        1 => &mut form.exe_path,
                        2 => &mut form.wine_prefix,
                        3 => &mut form.env_vars_str,
                        _ => &mut form.dll_overrides_str,
                    };
                    if let Some(p) = paste_str {
                        target_str.push_str(p.trim());
                        cx.notify();
                    } else if key == "backspace" {
                        target_str.pop();
                        cx.notify();
                    } else if let Some(ref ch) = event.keystroke.key_char {
                        if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                            target_str.push_str(ch);
                            cx.notify();
                        }
                    }
                }
                ActiveModal::CreateCollection { name, .. } => {
                    if key == "enter" {
                        self.submit_create_collection(cx);
                        return;
                    }
                    if let Some(p) = paste_str {
                        name.push_str(p.trim());
                        cx.notify();
                    } else if key == "backspace" {
                        name.pop();
                        cx.notify();
                    } else if let Some(ref ch) = event.keystroke.key_char {
                        if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                            name.push_str(ch);
                            cx.notify();
                        }
                    }
                }
                ActiveModal::AddGamesToCollection { query, .. } => {
                    if let Some(p) = paste_str {
                        query.push_str(p.trim());
                        cx.notify();
                    } else if key == "backspace" {
                        query.pop();
                        cx.notify();
                    } else if let Some(ref ch) = event.keystroke.key_char {
                        if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                            query.push_str(ch);
                            cx.notify();
                        }
                    }
                }
                ActiveModal::Roulette(_) | ActiveModal::DebugLog(_) => {}
                ActiveModal::ConfirmDeleteCollection { id, name } => {
                    if key == "enter" {
                        let cid = id.clone();
                        let cname = name.clone();
                        self.close_modal();
                        let _ = self.db.delete_collection(&cid);
                        if self.selected_collection_id.as_deref() == Some(cid.as_str()) {
                            self.selected_collection_id = None;
                        }
                        self.refresh_data();
                        self.toast(format!("Коллекция «{cname}» удалена"));
                        cx.notify();
                    }
                }
            }
            return;
        }

        if key == "escape" {
            if self.show_smart_filters {
                self.show_smart_filters = false;
                cx.notify();
                return;
            }
            if self.dl_search_focused {
                self.dl_search_focused = false;
                cx.notify();
                return;
            }
            if self.search_focused || !self.search_query.is_empty() {
                self.search_query.clear();
                self.search_focused = false;
                cx.notify();
            } else if self.selected_game_id.is_some() {
                self.selected_game_id = None;
                self.trigger_page_transition();
                cx.notify();
            }
            return;
        }
        if self.section == NavSection::Settings {
            if let Some(sf) = self.settings_focus {
                if key == "escape" {
                    self.settings_focus = None;
                    cx.notify();
                    return;
                }
                let paste_str = if event.keystroke.modifiers.control && key.eq_ignore_ascii_case("v")
                {
                    cx.read_from_clipboard().and_then(|c| c.text())
                } else {
                    None
                };
                let target_str = match sf {
                    0 => &mut self.settings.steam_api_key,
                    1 => &mut self.settings.steam_id,
                    2 => &mut self.settings.steamgriddb_api_key,
                    3 => &mut self.settings.prism_data_dir,
                    4 => &mut self.settings.default_download_dir,
                    5 => &mut self.settings.default_install_dir,
                    6 => &mut self.settings.git_sync_repo_url,
                    8 => &mut self.settings.inir_colors_path,
                    9 => &mut self.settings.steam_path,
                    _ => &mut self.new_source_url,
                };
                if let Some(p) = paste_str {
                    target_str.push_str(p.trim());
                    cx.notify();
                } else if key == "backspace" {
                    target_str.pop();
                    cx.notify();
                } else if let Some(ref ch) = event.keystroke.key_char {
                    if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                        target_str.push_str(ch);
                        cx.notify();
                    }
                }
                return;
            }
        }
        if self.section == NavSection::Downloads && self.dl_search_focused {
            if key == "backspace" {
                self.dl_query.pop();
                self.run_fts5_search();
                cx.notify();
            } else if let Some(ref ch) = event.keystroke.key_char {
                if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                    self.dl_query.push_str(ch);
                    self.run_fts5_search();
                    cx.notify();
                }
            }
            return;
        }
        if !self.search_focused || self.section != NavSection::Library || self.selected_game_id.is_some() {
            return;
        }
        if key == "backspace" {
            self.search_query.pop();
            cx.notify();
        } else if let Some(ref ch) = event.keystroke.key_char {
            if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                self.search_query.push_str(ch);
                cx.notify();
            }
        }
    }

    fn submit_create_collection(&mut self, cx: &mut Context<Self>) {
        let Some(ActiveModal::CreateCollection {
            name,
            from_smart_filter,
        }) = self.active_modal.clone()
        else {
            return;
        };
        let trimmed = name.trim();
        if trimmed.is_empty() {
            self.toast("Введите название коллекции");
            cx.notify();
            return;
        }
        let filter_json = if from_smart_filter {
            serde_json::to_string(&self.smart_filter).ok()
        } else {
            None
        };
        match self
            .db
            .create_collection(trimmed, None, filter_json.as_deref())
        {
            Ok(col) => {
                self.close_modal();
                self.refresh_data();
                self.selected_collection_id = Some(col.id);
                self.section = NavSection::Library;
                self.toast(format!("Коллекция «{}» создана", col.name));
            }
            Err(e) => self.toast(e),
        }
        cx.notify();
    }

    fn submit_add_game(&mut self, cx: &mut Context<Self>) {
        let Some(ActiveModal::AddGame(form)) = self.active_modal.clone() else {
            return;
        };
        if form.runner_type == "download" {
            let uri = form.download_uri.trim().to_string();
            if uri.is_empty() {
                self.toast("Вставьте magnet-ссылку, URL или выберите .torrent файл");
                cx.notify();
                return;
            }
            let dl = self.downloads.clone();
            let dest = self.settings.default_download_dir.clone();
            let down = self.settings.download_max_down_kbps;
            let up = self.settings.download_max_up_kbps;
            let is_torrent = uri.to_lowercase().ends_with(".torrent") && std::path::Path::new(&uri).is_file();
            self.close_modal();
            self.selected_game_id = None;
            self.section = NavSection::Downloads;
            self.dl_tab = "queue";
            self.trigger_page_transition();
            self.toast("Загрузка добавлена в очередь");
            let bg = cx.background_executor().clone();
            cx.spawn(async move |view, cx| {
                let res = bg
                    .spawn(async move {
                        let rt = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .map_err(|e| e.to_string())?;
                        if is_torrent {
                            rt.block_on(dl.add_torrent_file_selected(&uri, &dest, &[], down, up))
                        } else {
                            rt.block_on(dl.add_uri(&uri, &dest, down, up))
                        }
                    })
                    .await;
                let _ = view.update(cx, |app, cx| {
                    if let Err(e) = res {
                        app.toast(format!("Не удалось начать загрузку: {e}"));
                    }
                    app.refresh_aria2(cx);
                    cx.notify();
                });
            })
            .detach();
            cx.notify();
            return;
        }
        if form.title.trim().is_empty() || form.exe_path.trim().is_empty() {
            self.toast("Укажите название и путь к файлу игры");
            cx.notify();
            return;
        }
        let input = form.to_input();
        match self.db.add_local_game(&input) {
            Ok(new_id) => {
                self.close_modal();
                self.refresh_data();
                if let Some(g) = self.games.iter().find(|x| x.id == new_id).cloned() {
                    art_cache::prefetch_missing_covers(
                        vec![g.clone()],
                        self.settings.steamgriddb_api_key.clone(),
                        self.events.clone(),
                    );
                    self.open_game(&g, cx);
                }
                self.toast(format!("Игра «{}» добавлена!", input.title));
            }
            Err(e) => self.toast(e),
        }
        cx.notify();
    }

    fn submit_game_config(&mut self, cx: &mut Context<Self>) {
        let Some(ActiveModal::GameConfig(form)) = self.active_modal.clone() else {
            return;
        };
        let input = form.to_input();
        match self.db.update_launch_target(&input) {
            Ok(_) => {
                self.close_modal();
                self.refresh_data();
                self.toast("Настройки запуска сохранены");
            }
            Err(e) => self.toast(e),
        }
        cx.notify();
    }

    fn run_fts5_search(&mut self) {
        let q = self.dl_query.trim();
        if q.len() < 2 {
            self.dl_results.clear();
            return;
        }
        self.dl_results = self
            .db
            .search_download_source_items(q, "relevance", None, 30)
            .map(|r| r.items)
            .unwrap_or_default();
    }

    fn refresh_aria2(&mut self, cx: &mut Context<Self>) {
        let dl = self.downloads.clone();
        let down = self.settings.download_max_down_kbps;
        let up = self.settings.download_max_up_kbps;
        let bg = cx.background_executor().clone();
        cx.spawn(async move |view, cx| {
            let status = bg
                .spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .ok()?;
                    Some(rt.block_on(dl.get_status(down, up)))
                })
                .await;
            let _ = view.update(cx, |app, cx| {
                if let Some(st) = status {
                    app.aria2_status = Some(st);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn open_game(&mut self, game: &Game, cx: &mut Context<Self>) {
        self.sfx(audio_sfx::SfxKind::Click);
        self.selected_game_id = Some(game.id.clone());
        self.section = NavSection::Library;
        self.search_focused = false;
        self.game_backups = backups::list_save_backups(&game.id);
        self.game_achievements = self.db.list_game_achievements(&game.id).unwrap_or_default();
        self.game_sessions = self
            .db
            .list_play_sessions(Some(&game.id))
            .unwrap_or_default();
        self.game_news.clear();
        self.news_loaded_at = None;
        self.game_anticheat = None;
        self.apply_ambient_for_game(Some(game));
        self.trigger_page_transition();
        art_cache::prefetch_detail_art(game.clone(), self.events.clone());

        // Async AreWeAntiCheatYet lookup (memory + 24h local cache)
        {
            let gid_ac = game.id.clone();
            let title_ac = game.title.clone();
            let aid_ac = game.steam_app_id.clone();
            let bg_ac = cx.background_executor().clone();
            cx.spawn(async move |view, cx| {
                let info = bg_ac
                    .spawn(async move {
                        art_cache::fetch_anticheat_info(&title_ac, aid_ac.as_deref())
                    })
                    .await;
                let _ = view.update(cx, |app, cx| {
                    if app.selected_game_id.as_deref() == Some(gid_ac.as_str()) {
                        app.game_anticheat = info;
                        cx.notify();
                    }
                });
            })
            .detach();
        }

        if let Some(aid) = game.steam_app_id.clone().filter(|s| !s.trim().is_empty()) {
            let gid_expected = game.id.clone();
            let bg = cx.background_executor().clone();
            cx.spawn(async move |view, cx| {
                let items = bg
                    .spawn(async move {
                        let rt = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .ok()?;
                        rt.block_on(fetch_steam_news_light(&aid)).ok()
                    })
                    .await
                    .unwrap_or_default();
                let _ = view.update(cx, |app, cx| {
                    if app.selected_game_id.as_deref() == Some(gid_expected.as_str()) {
                        app.game_news = items;
                        app.news_loaded_at = Some(Instant::now());
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }

    fn filtered_games(&self) -> Vec<Game> {
        let q = self.search_query.trim().to_lowercase();
        let active_col_smart: Option<SmartFilter> = self
            .selected_collection_id
            .as_deref()
            .and_then(|cid| self.collections.iter().find(|c| c.id == cid))
            .and_then(|c| c.filter_json.as_deref())
            .and_then(|j| serde_json::from_str::<SmartFilter>(j).ok());

        let mut list: Vec<Game> = self
            .games
            .iter()
            .filter(|g| if self.show_hidden { g.is_hidden } else { !g.is_hidden })
            .filter(|g| !self.installed_only || g.targets.iter().any(|t| t.is_installed))
            .filter(|g| {
                if let Some(ref sf) = active_col_smart {
                    sf.matches(g)
                } else if let Some(ref cid) = self.selected_collection_id {
                    g.collections.contains(cid)
                } else {
                    true
                }
            })
            .filter(|g| !self.smart_filter.is_active() || self.smart_filter.matches(g))
            .filter(|g| {
                if q.is_empty() {
                    true
                } else {
                    g.title.to_lowercase().contains(&q)
                        || g.tags.iter().any(|t| t.to_lowercase().contains(&q))
                        || g.genres.iter().any(|gn| gn.to_lowercase().contains(&q))
                }
            })
            .cloned()
            .collect();

        match self.sort_mode {
            SortMode::Recent => list.sort_by(|a, b| {
                b.last_played_at
                    .unwrap_or(0)
                    .cmp(&a.last_played_at.unwrap_or(0))
                    .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            }),
            SortMode::Title => list.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
            SortMode::Playtime => list.sort_by(|a, b| b.total_playtime_sec.cmp(&a.total_playtime_sec)),
            SortMode::Size => list.sort_by(|a, b| game_size_bytes(b).cmp(&game_size_bytes(a))),
        }
        list
    }

    fn launch_game(&mut self, game: &Game, cx: &mut Context<Self>) {
        let target = game
            .default_target_id
            .as_deref()
            .and_then(|tid| game.targets.iter().find(|t| t.id == tid))
            .or_else(|| game.targets.first());
        let Some(target) = target else {
            self.toast("У игры нет настроенной цели запуска");
            cx.notify();
            return;
        };
        match launch_game_target(
            self.events.clone(),
            self.db.clone(),
            self.tracker.clone(),
            self.discord.clone(),
            game,
            target,
        ) {
            Ok(_) => {
                self.running_ids.insert(game.id.clone());
                self.sfx(audio_sfx::SfxKind::Launch);
                self.cat.trigger_celebrate("Удачной катки!");
                self.toast(format!("Запуск {}...", game.title));

                // Open standalone compact 420x216 floating launch splash window on niri
                let sp_game = game.clone();
                let sp_runner = runner_badge_label(game).to_string();
                let sp_theme = self.theme.clone();
                let sp_events = self.events.clone();
                let sp_db = self.db.clone();
                let sp_tracker = self.tracker.clone();
                let splash_bounds = Bounds::centered(None, size(px(420.0), px(216.0)), cx);
                cx.open_window(
                    WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(splash_bounds)),
                        titlebar: None,
                        is_resizable: false,
                        window_background: WindowBackgroundAppearance::Transparent,
                        app_id: Some("dev.nopox.yoru.splash".to_string()),
                        ..Default::default()
                    },
                    move |_, cx| {
                        cx.new(|cx| {
                            splash::LaunchSplashView::new(
                                sp_game,
                                sp_runner,
                                sp_theme,
                                sp_events,
                                sp_db,
                                sp_tracker,
                                cx,
                            )
                        })
                    },
                )
                .detach();
            }
            Err(e) => {
                self.sfx(audio_sfx::SfxKind::Panic);
        self.cat.trigger_panic();
                self.set_bubble("Ошибка запуска!", 5);
                self.toast(e);
            }
        }
        cx.notify();
    }

    fn debug_launch_game(&mut self, game: &Game, cx: &mut Context<Self>) {
        let target = game
            .default_target_id
            .as_deref()
            .and_then(|tid| game.targets.iter().find(|t| t.id == tid))
            .or_else(|| game.targets.first());
        let Some(target) = target else {
            self.toast("У игры нет настроенной цели запуска");
            cx.notify();
            return;
        };
        let mut dbg_target = target.clone();
        let log_path = debug_logs::game_log_path(&game.id);
        dbg_target
            .env_vars
            .insert("PROTON_LOG".to_string(), "1".to_string());
        dbg_target.env_vars.insert(
            "PROTON_LOG_DIR".to_string(),
            log_path
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default(),
        );
        dbg_target
            .env_vars
            .insert("WINEDEBUG".to_string(), "+err,+warn".to_string());
        let _ = std::fs::write(
            &log_path,
            format!(
                "[Yoru Debug Launch] {}\nRunner: {} | Proton: {}\nPROTON_LOG=1 WINEDEBUG=+err,+warn\n----------------------------------------\n",
                game.title,
                dbg_target.runner_type,
                dbg_target.proton_version.as_deref().unwrap_or("Auto")
            ),
        );
        match launch_game_target(
            self.events.clone(),
            self.db.clone(),
            self.tracker.clone(),
            self.discord.clone(),
            game,
            &dbg_target,
        ) {
            Ok(_) => {
                self.running_ids.insert(game.id.clone());
                self.open_modal(ActiveModal::DebugLog(debug_logs::load_game_log(game)));
                self.toast(format!("Дебаг-запуск {} (PROTON_LOG=1)", game.title));
            }
            Err(e) => {
                let _ = std::fs::write(&log_path, format!("[Launch Error] {e}\n"));
                self.open_modal(ActiveModal::DebugLog(debug_logs::load_game_log(game)));
                self.toast(e);
            }
        }
        cx.notify();
    }

    fn kill_game(&mut self, game_id: String, cx: &mut Context<Self>) {
        let events = self.events.clone();
        let db = self.db.clone();
        let tracker = self.tracker.clone();
        self.running_ids.remove(&game_id);
        self.sfx(audio_sfx::SfxKind::Panic);
        self.cat.trigger_panic();
        self.set_bubble("Ш-ш-ш! Panic Kill!", 4);
        self.toast("Panic Kill выполнен");
        std::thread::spawn(move || {
            let _ = panic_kill_game(events, &db, tracker, &game_id);
        });
        cx.notify();
    }

    fn compute_visible_card_perches(&self, vp_w: f32, vp_h: f32) -> Vec<(String, String, f32, f32)> {
        let games = self.filtered_games();
        let mut out = Vec::new();
        let grid_left = 272.0_f32;
        let body_top = 96.0 - self.scroll_current_y;
        let show_recent = self.search_query.is_empty()
            && self.selected_collection_id.is_none()
            && !self.smart_filter.is_active();
        let recent_count = if show_recent {
            games
                .iter()
                .filter(|g| g.is_pinned || g.last_played_at.is_some())
                .take(8)
                .count()
        } else {
            0
        };
        if recent_count > 0 {
            let ry = body_top + 46.0;
            if ry > 96.0 && ry < vp_h - 90.0 {
                for (i, g) in games
                    .iter()
                    .filter(|g| g.is_pinned || g.last_played_at.is_some())
                    .take(8)
                    .enumerate()
                {
                    let cx = grid_left + i as f32 * 128.0 + 58.0;
                    if cx < vp_w - 60.0 {
                        out.push((g.id.clone(), g.title.clone(), cx, ry));
                    }
                }
            }
        }
        let cw = self.card_width;
        let ch = cw * 1.5;
        let avail_w = (vp_w - 240.0 - 64.0).max(cw);
        let cols = ((avail_w + 16.0) / (cw + 16.0)).floor().max(1.0) as usize;
        let main_top = if recent_count > 0 {
            body_top + 276.0
        } else {
            body_top + 46.0
        };
        for (i, g) in games.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let cx = grid_left + col as f32 * (cw + 16.0) + cw * 0.5;
            let ty = main_top + row as f32 * (ch + 16.0);
            if ty > 96.0 && ty < vp_h - 90.0 && cx < vp_w - 60.0 {
                out.push((g.id.clone(), g.title.clone(), cx, ty));
            }
        }
        out
    }

    fn pet_mascot(&mut self, vp_w: f32, vp_h: f32, cx: &mut Context<Self>) {
        const LINES: &[&str] = &[
            "Мрр~",
            "Мяу 🌙",
            "Во что поиграем?",
            "Тёплый GPU~",
            "Ночное лобби",
        ];
        let now_s = self.started_at.elapsed().as_secs_f32();
        if now_s - self.cat.last_click_t < 1.3 {
            self.cat.click_streak = self.cat.click_streak.saturating_add(1);
        } else {
            self.cat.click_streak = 1;
        }
        self.cat.last_click_t = now_s;
        self.pet_count += 1;

        // #24: Clicking the cat 3 times -> cat runs to an ACTUAL visible installed game card & taps it!
        if self.cat.click_streak >= 3 {
            self.cat.click_streak = 0;
            self.section = NavSection::Library;
            self.selected_game_id = None;
            let perches = self.compute_visible_card_perches(vp_w, vp_h);
            let installed_perches: Vec<_> = perches
                .into_iter()
                .filter(|(gid, _, _, _)| {
                    self.games
                        .iter()
                        .find(|g| &g.id == gid)
                        .map(|g| g.targets.iter().any(|t| t.is_installed))
                        .unwrap_or(false)
                })
                .collect();
            if !installed_perches.is_empty() {
                let idx =
                    (self.pet_count * 7 + (now_s * 100.0) as usize) % installed_perches.len();
                let (gid, title, tx, ty) = installed_perches[idx].clone();
                self.cat.trigger_pick_game(gid, title, tx, ty);
                cx.notify();
                return;
            }
        }
        self.set_bubble(LINES[self.pet_count % LINES.len()], 3);
        cx.notify();
    }

    fn spin_roulette(&mut self, cx: &mut Context<Self>) {
        let pool = self.filtered_games();
        if pool.is_empty() {
            self.toast("Нет игр в текущем пуле");
            cx.notify();
            return;
        }
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9);
        let mut strip = Vec::with_capacity(34);
        for _ in 0..34 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let idx = ((seed >> 33) as usize) % pool.len();
            strip.push(pool[idx].clone());
        }
        let winner_index = 26;
        self.open_modal(ActiveModal::Roulette(RouletteState {
            strip,
            winner_index,
            started_at: Instant::now(),
            duration_secs: 4.2,
        }));
        self.sfx(audio_sfx::SfxKind::RouletteWin);
        self.cat.trigger_celebrate("Крутим барабан!");
        cx.notify();
    }

    fn trigger_steam_sync(&mut self, cx: &mut Context<Self>) {
        let db = self.db.clone();
        let settings = self.settings.clone();
        let events = self.events.clone();
        let bg = cx.background_executor().clone();
        self.toast("Синхронизация Steam...");
        cx.notify();
        cx.spawn(async move |view, cx| {
            let res = bg
                .spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .ok()?;
                    Some(rt.block_on(steam::sync_steam_library(&db, &settings)))
                })
                .await;
            let _ = view.update(cx, |app, cx| {
                app.refresh_data();
                art_cache::prefetch_missing_covers(
                    app.games.clone(),
                    app.settings.steamgriddb_api_key.clone(),
                    events,
                );
                match res {
                    Some(Ok(r)) => app.toast(format!(
                        "Steam: +{} новых, {} обновлено",
                        r.imported, r.updated
                    )),
                    Some(Err(e)) => app.toast(e),
                    None => app.toast("Ошибка синхронизации Steam"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn render_poster_card(
        &self,
        g: &Game,
        key_prefix: &str,
        cw: f32,
        ch: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let t = &self.theme;
        let game_clone = g.clone();
        let game_hover = g.clone();
        let game_ctx_id = g.id.clone();
        let card_key = format!("{key_prefix}-{}", g.id);
        let hover_key = card_key.clone();
        let hover_t = self.card_hover_t.get(&card_key).copied().unwrap_or(0.0);
        let lift_px = hover_t * 6.0;
        let is_running = self.running_ids.contains(&g.id);
        let cover_file = art_cache::resolve_local_cover(g);
        let is_mc = g.id == "prism-minecraft";
        let runner_badge = runner_badge_label(g);
        let time_str = format_playtime(g.total_playtime_sec);

        let mut card = div()
            .id(SharedString::from(card_key))
            .w(px(cw))
            .h(px(ch))
            .mt(px(6.0 - lift_px))
            .mb(px(lift_px))
            .rounded_2xl()
            .overflow_hidden()
            .cursor_pointer()
            .relative()
            .bg(t.surface_container)
            .border_1()
            .border_color(if is_running {
                t.emerald
            } else if hover_t > 0.05 {
                t.primary_alpha(0.25 + hover_t * 0.55)
            } else {
                t.border_subtle
            })
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.hovered_card_key = Some(hover_key.clone());
                    this.sfx(audio_sfx::SfxKind::Hover);
                    this.update_ambient_for_game(Some(&game_hover));
                } else if this.hovered_card_key.as_deref() == Some(hover_key.as_str()) {
                    this.hovered_card_key = None;
                    if this.selected_game_id.is_none() && this.running_ids.is_empty() {
                        this.update_ambient_for_game(None);
                    }
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.ctx_menu_anim_t = 0.0;
                    this.ctx_menu = Some((
                        game_ctx_id.clone(),
                        f32::from(ev.position.x),
                        f32::from(ev.position.y),
                    ));
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.ctx_menu = None;
                this.open_game(&game_clone, cx);
            }));

        if let Some(path) = cover_file {
            card = card.child(
                img(path)
                    .w_full()
                    .h_full()
                    .rounded_2xl()
                    .object_fit(gpui::ObjectFit::Cover),
            );
        } else if is_mc {
            card = card.child(
                img(self.sprites.mc_poster.clone())
                    .w_full()
                    .h_full()
                    .rounded_2xl()
                    .object_fit(gpui::ObjectFit::Cover),
            );
        } else {
            card = card.child(
                div()
                    .size_full()
                    .rounded_2xl()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p_4()
                    .bg(linear_gradient(
                        155.0,
                        linear_color_stop(t.primary_alpha(0.18), 0.0),
                        linear_color_stop(t.surface_container, 1.0),
                    ))
                    .child(
                        div()
                            .w_full()
                            .text_center()
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .child(g.title.clone()),
                    ),
            );
        }

        // Top-left runner pill
        card = card.child(
            div()
                .absolute()
                .top_2()
                .left_2()
                .px_2()
                .py(px(2.0))
                .rounded_md()
                .bg(rgba(0x090a0fb0))
                .border_1()
                .border_color(rgba(0xffffff1a))
                .text_xs()
                .text_color(rgb(0xe8eaf6))
                .child(runner_badge),
        );

        // Smooth bottom gradient scrim (rounded_b_2xl matches poster radius!)
        card.child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .pt_10()
                .pb_2()
                .px_3()
                .rounded_b_2xl()
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(rgba(0x090a0f00), 0.0),
                    linear_color_stop(rgba(0x090a0feb), 0.92),
                ))
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(rgb(0xf4f5fb))
                        .truncate()
                        .child(g.title.clone()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(if is_running {
                            t.emerald
                        } else {
                            t.text_secondary
                        })
                        .child(if is_running {
                            "● В игре".to_string()
                        } else {
                            time_str
                        }),
                ),
        )
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let visible_count = self.games.iter().filter(|g| !g.is_hidden).count();
        let active_running = self
            .running_ids
            .iter()
            .find_map(|id| self.games.iter().find(|g| &g.id == id))
            .cloned();

        let mut nav = div()
            .w(px(248.0))
            .h_full()
            .flex()
            .flex_col()
            .justify_between()
            .bg(t.surface_low)
            .border_r_1()
            .border_color(t.border_subtle)
            .p_4()
            .gap_3();

        let mut top = div().flex().flex_col().gap_5();

        // Brand Header: Yoru
        top = top.child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .px_2()
                .py_1()
                .child(
                    div()
                        .w(px(36.0))
                        .h(px(36.0))
                        .rounded_xl()
                        .bg(t.surface_high)
                        .border_1()
                        .border_color(t.primary_alpha(0.35))
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .child(
                            img(self.sprites.logo.clone())
                                .w(px(30.0))
                                .h(px(30.0))
                                .object_fit(gpui::ObjectFit::Contain),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(t.text_primary)
                                .child("Yoru"),
                        ),
                ),
        );

        // Exact 5 Navigation Tabs with authentic Lucide SVG icons!
        let nav_items: [(NavSection, &str, &str, Option<usize>); 5] = [
            (NavSection::Library, "icons/gamepad-2.svg", "Библиотека", Some(visible_count)),
            (NavSection::Stats, "icons/bar-chart-3.svg", "Статистика", None),
            (NavSection::Downloads, "icons/download.svg", "Загрузки", None),
            (NavSection::Tools, "icons/wrench.svg", "Инструменты", None),
            (NavSection::Settings, "icons/settings.svg", "Настройки", None),
        ];

        let mut nav_list = div()
            .relative()
            .flex()
            .flex_col()
            .gap_1()
            .child(ui::sliding_indicator_v(
                self.sidebar_pill_y,
                38.0,
                self.sidebar_pill_op,
                t.primary_alpha(0.18),
                t.primary_alpha(0.42),
            ));
        for (sec, icon_path, label, badge) in nav_items {
            let active = self.section == sec && self.selected_collection_id.is_none();
            let pt = self.pill_t(&format!("nav-{label}"), active);
            let icon_color = lerp_color(t.text_secondary, t.primary, pt);
            let mut btn = div()
                .id(SharedString::from(format!("nav-{label}")))
                .h(px(38.0))
                .px_3()
                .rounded_xl()
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .text_sm()
                .text_color(lerp_color(t.text_secondary, t.text_primary, pt))
                .hover(|s| s.bg(t.primary_alpha(0.12)).text_color(t.text_primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.section = sec;
                    this.selected_collection_id = None;
                    this.selected_game_id = None;
                    this.trigger_page_transition();
                    this.sfx(audio_sfx::SfxKind::Click);
                    if sec == NavSection::Downloads {
                        this.refresh_aria2(cx);
                    }
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(svg().path(icon_path).size(px(16.0)).text_color(icon_color))
                        .child(label),
                );

            if let Some(cnt) = badge {
                btn = btn.child(
                    div()
                        .text_xs()
                        .px_2()
                        .py(px(1.0))
                        .rounded_full()
                        .bg(t.surface_high)
                        .text_color(t.text_secondary)
                        .child(cnt.to_string()),
                );
            }
            nav_list = nav_list.child(btn);
        }
        top = top.child(nav_list);

        // Collections Header with Lucide Layers + FolderPlus icon
        let mut cols = div().flex().flex_col().gap_1();
        cols = cols.child(
            div()
                .px_3()
                .pb_1()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.text_secondary)
                        .child(
                            svg()
                                .path("icons/layers.svg")
                                .size(px(13.0))
                                .text_color(t.text_secondary),
                        )
                        .child("КОЛЛЕКЦИИ"),
                )
                .child(
                    div()
                        .id("btn-new-collection")
                        .p_1()
                        .rounded_lg()
                        .cursor_pointer()
                        .hover(|s| s.bg(t.primary_alpha(0.18)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_modal(ActiveModal::CreateCollection {
                                name: String::new(),
                                from_smart_filter: false,
                            });
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path("icons/folder-plus.svg")
                                .size(px(14.0))
                                .text_color(t.text_secondary),
                        ),
                ),
        );
        for col in &self.collections {
            let cid = col.id.clone();
            let cid_del = col.id.clone();
            let cname_del = col.name.clone();
            let is_smart = col.filter_json.is_some();
            let active = self.selected_collection_id.as_deref() == Some(col.id.as_str());
            cols = cols.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .px_2()
                    .py_1()
                    .rounded_lg()
                    .bg(if active {
                        t.primary_alpha(0.2)
                    } else {
                        rgba(0x00000000).into()
                    })
                    .hover(|s| s.bg(t.primary_alpha(0.12)))
                    .child(
                        div()
                            .id(SharedString::from(format!("col-{}", col.id)))
                            .flex_1()
                            .min_w_0()
                            .cursor_pointer()
                            .text_xs()
                            .truncate()
                            .text_color(if active {
                                t.text_primary
                            } else {
                                t.text_secondary
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.section = NavSection::Library;
                                this.selected_collection_id = Some(cid.clone());
                                this.selected_game_id = None;
                                this.trigger_page_transition();
                                cx.notify();
                            }))
                            .child(if is_smart {
                                format!("⚡ {}", col.name)
                            } else {
                                format!("# {}", col.name)
                            }),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("del-col-{}", col.id)))
                            .p_1()
                            .rounded_md()
                            .cursor_pointer()
                            .opacity(0.45)
                            .hover(|s| s.opacity(1.0).bg(t.error_alpha(0.2)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_modal(ActiveModal::ConfirmDeleteCollection {
                                    id: cid_del.clone(),
                                    name: cname_del.clone(),
                                });
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("icons/trash-2.svg")
                                    .size(px(12.0))
                                    .text_color(t.error),
                            ),
                    ),
            );
        }
        top = top.child(cols);
        nav = nav.child(top);

        // Bottom: Live Now Playing + Free-Floating Mathematical Silhouette Cat (NO box!)
        let mut bottom = div().flex().flex_col().items_center().gap_2();

        if let Some(rg) = active_running {
            let rg_id = rg.id.clone();
            let rg_open = rg.clone();
            bottom = bottom.child(
                div()
                    .w_full()
                    .p_3()
                    .rounded_2xl()
                    .bg(t.emerald_alpha(0.15))
                    .border_1()
                    .border_color(t.emerald_alpha(0.45))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .id("running-open")
                            .cursor_pointer()
                            .flex()
                            .flex_col()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.open_game(&rg_open, cx);
                            }))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.emerald)
                                    .child("● В ИГРЕ"),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .truncate()
                                    .child(rg.title),
                            ),
                    )
                    .child(
                        div()
                            .id("sidebar-kill")
                            .px_3()
                            .py_1()
                            .rounded_lg()
                            .cursor_pointer()
                            .bg(t.error_alpha(0.22))
                            .border_1()
                            .border_color(t.error_alpha(0.45))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_1()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.error)
                            .hover(|s| s.bg(t.error_alpha(0.35)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.kill_game(rg_id.clone(), cx);
                            }))
                            .child(svg().path("icons/skull.svg").size(px(13.0)).text_color(t.error))
                            .child("Panic Kill"),
                    ),
            );
        }

        nav.child(bottom)
    }

    fn render_library(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let games = self.filtered_games();
        let cw = self.card_width;
        let ch = (cw * 1.5).round();

        let show_recent_row = self.search_query.trim().is_empty()
            && self.selected_collection_id.is_none()
            && !self.show_hidden;
        let recent_games: Vec<&Game> = if show_recent_row {
            let mut r: Vec<&Game> = games.iter().filter(|g| g.is_pinned).collect();
            for g in games
                .iter()
                .filter(|g| !g.is_pinned && g.last_played_at.unwrap_or(0) > 0)
            {
                r.push(g);
            }
            r.into_iter().take(6).collect()
        } else {
            Vec::new()
        };

        let sort_label = match self.sort_mode {
            SortMode::Recent => "По последнему запуску",
            SortMode::Title => "По алфавиту",
            SortMode::Playtime => "По часам",
            SortMode::Size => "По размеру",
        };

        // Top Bar with authentic Lucide SVG icons
        let header = div()
            .px_8()
            .pt_6()
            .pb_4()
            .border_b_1()
            .border_color(t.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .id("search-box")
                    .flex_1()
                    .max_w(px(460.0))
                    .px_3p5()
                    .py_2p5()
                    .rounded_xl()
                    .cursor_text()
                    .bg(rgba(0x00000045))
                    .border_1()
                    .border_color(if self.search_focused {
                        t.primary
                    } else {
                        rgba(0xffffff1a).into()
                    })
                    .hover(|s| {
                        s.border_color(if self.search_focused {
                            t.primary
                        } else {
                            t.border_strong
                        })
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2p5()
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.search_focused = true;
                        window.focus(&this.focus_handle, cx);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                svg()
                                    .path("icons/search.svg")
                                    .size(px(15.0))
                                    .text_color(if self.search_focused {
                                        t.primary
                                    } else {
                                        t.text_secondary
                                    }),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(if self.search_query.is_empty() {
                                        t.text_secondary
                                    } else {
                                        t.text_primary
                                    })
                                    .child(if self.search_query.is_empty() {
                                        if self.search_focused {
                                            "Поиск игр...|".to_string()
                                        } else {
                                            "Поиск игр...".to_string()
                                        }
                                    } else if self.search_focused {
                                        format!("{}|", self.search_query)
                                    } else {
                                        self.search_query.clone()
                                    }),
                            ),
                    )
                    .when(!self.search_query.is_empty(), |el| {
                        el.child(
                            div()
                                .id("clear-search")
                                .cursor_pointer()
                                .text_xs()
                                .text_color(t.text_secondary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.search_query.clear();
                                    cx.notify();
                                }))
                                .child("✕"),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("btn-smart-filters")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_xs()
                            .bg(if self.show_smart_filters
                                || self.smart_filter.is_active()
                                || !self.installed_only
                                || self.show_hidden
                            {
                                t.primary_alpha(0.22)
                            } else {
                                t.surface_container
                            })
                            .border_1()
                            .border_color(if self.smart_filter.is_active()
                                || !self.installed_only
                                || self.show_hidden
                            {
                                t.primary
                            } else {
                                t.border_subtle
                            })
                            .text_color(t.text_primary)
                            .hover(|s| s.border_color(t.primary_alpha(0.5)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_smart_filters = !this.show_smart_filters;
                                this.show_sort_menu = false;
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("icons/sliders.svg")
                                    .size(px(13.0))
                                    .text_color(if self.smart_filter.is_active()
                                        || !self.installed_only
                                        || self.show_hidden
                                    {
                                        t.primary
                                    } else {
                                        t.text_secondary
                                    }),
                            )
                            .child("Фильтры"),
                    )
                    .child(
                        div()
                            .id("cycle-sort")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .bg(if self.show_sort_menu {
                                t.primary_alpha(0.22)
                            } else {
                                t.surface_container
                            })
                            .border_1()
                            .border_color(if self.show_sort_menu {
                                t.primary
                            } else {
                                t.border_subtle
                            })
                            .text_color(t.text_primary)
                            .hover(|s| s.border_color(t.primary_alpha(0.45)))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_sort_menu = !this.show_sort_menu;
                                cx.notify();
                            }))
                            .child(sort_label)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.text_secondary)
                                    .child(if self.show_sort_menu { "▴" } else { "▾" }),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-roulette")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_xs()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .text_color(t.text_primary)
                            .hover(|s| s.bg(t.primary_alpha(0.18)).border_color(t.primary_alpha(0.45)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.spin_roulette(cx);
                            }))
                            .child(
                                svg()
                                    .path("icons/dices.svg")
                                    .size(px(14.0))
                                    .text_color(t.primary),
                            )
                            .child("Рулетка"),
                    )
                    .child(
                        div()
                            .id("btn-add-game")
                            .px_4()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap_1()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .bg(t.primary)
                            .text_color(t.on_primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.installed_protons = list_installed_protons();
                                this.open_modal(ActiveModal::AddGame(AddGameForm::default()));
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("icons/plus.svg")
                                    .size(px(14.0))
                                    .text_color(t.on_primary),
                            )
                            .child("Добавить игру"),
                    ),
            );

        // Scrollable Body with exact v0.2.5 card proportions
        let mut body = div().flex().flex_col().gap_6().px_8().pt_4().pb_12();

        if !recent_games.is_empty() {
            let mut row = div().flex().flex_wrap().gap_3();
            for g in &recent_games {
                // Compact 116x174 recent/pinned cards (exact match to v0.2.5!)
                row = row.child(self.render_poster_card(g, "recent", 116.0, 174.0, cx));
            }
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.text_secondary)
                            .child("ЗАКРЕПЛЁННЫЕ И НЕДАВНИЕ"),
                    )
                    .child(row),
            );
        }

        let mut all_grid = div().flex().flex_wrap().gap_4();
        for g in &games {
            all_grid = all_grid.child(self.render_poster_card(g, "all", cw, ch, cx));
        }

        let active_col = self
            .selected_collection_id
            .as_deref()
            .and_then(|cid| self.collections.iter().find(|c| c.id == cid))
            .cloned();
        let section_heading = match &active_col {
            Some(c) if c.filter_json.is_some() => format!("⚡ {} ({})", c.name.to_uppercase(), games.len()),
            Some(c) => format!("# {} ({})", c.name.to_uppercase(), games.len()),
            None => format!("ВСЯ БИБЛИОТЕКА ({})", games.len()),
        };

        body = body.child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(t.text_secondary)
                                .child(section_heading),
                        )
                        .when_some(
                            active_col.filter(|c| c.filter_json.is_none()),
                            |el, col| {
                                let col_id = col.id.clone();
                                let col_name = col.name.clone();
                                el.child(
                                    div()
                                        .id("btn-col-add-games")
                                        .px_3()
                                        .py_1p5()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .bg(t.primary_alpha(0.22))
                                        .border_1()
                                        .border_color(t.primary_alpha(0.55))
                                        .hover(|s| s.bg(t.primary_alpha(0.35)))
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_modal(ActiveModal::AddGamesToCollection {
                                                col_id: col_id.clone(),
                                                col_name: col_name.clone(),
                                                query: String::new(),
                                            });
                                            cx.notify();
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/plus.svg")
                                                .size(px(13.0))
                                                .text_color(t.primary),
                                        )
                                        .child("Добавить игры в коллекцию"),
                                )
                            },
                        ),
                )
                .child(all_grid),
        );

        let scroll_area = div()
            .id("library-scroll")
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&self.scroll_handle)
            .on_scroll(cx.listener(Self::handle_library_wheel))
            .child(body);

        let f_anim = self.filters_anim_t;
        let smart_panel = if f_anim > 0.01 {
            let sf = &self.smart_filter;
            let runner_opts: [(Option<&str>, &str); 5] = [
                (None, "Все"),
                (Some("steam"), "Steam"),
                (Some("umu"), "Proton (umu)"),
                (Some("native"), "Native"),
                (Some("prism"), "Minecraft"),
            ];
            let play_opts: [(Option<&str>, &str); 4] = [
                (None, "Любое"),
                (Some("unplayed"), "Неигранные"),
                (Some("short"), "< 5 ч"),
                (Some("long"), "20+ ч"),
            ];
            Some(
                div()
                    .overflow_hidden()
                    .max_h(px(f_anim * 190.0))
                    .opacity(f_anim)
                    .child(
                        div()
                            .relative()
                            .top(px((1.0 - f_anim) * -10.0))
                            .mx_8()
                            .mt_2()
                            .p_4()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_strong)
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_3p5()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_3p5()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .id("sf-installed")
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_lg()
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .bg(if self.installed_only {
                                                        t.primary_alpha(0.25)
                                                    } else {
                                                        t.surface_high
                                                    })
                                                    .border_1()
                                                    .border_color(if self.installed_only {
                                                        t.primary
                                                    } else {
                                                        t.border_subtle
                                                    })
                                                    .text_color(t.text_primary)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.installed_only = !this.installed_only;
                                                        this.scroll_target_y = 0.0;
                                                        cx.notify();
                                                    }))
                                                    .child("Только установленные"),
                                            )
                                            .child(
                                                div()
                                                    .id("sf-hidden")
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_lg()
                                                    .cursor_pointer()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .text_xs()
                                                    .bg(if self.show_hidden {
                                                        t.primary_alpha(0.25)
                                                    } else {
                                                        t.surface_high
                                                    })
                                                    .border_1()
                                                    .border_color(if self.show_hidden {
                                                        t.primary
                                                    } else {
                                                        t.border_subtle
                                                    })
                                                    .text_color(t.text_primary)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.show_hidden = !this.show_hidden;
                                                        this.scroll_target_y = 0.0;
                                                        cx.notify();
                                                    }))
                                                    .child(
                                                        svg()
                                                            .path("icons/eye-off.svg")
                                                            .size(px(12.0))
                                                            .text_color(t.text_primary),
                                                    )
                                                    .child("Скрытые"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(div().text_xs().text_color(t.text_secondary).child("Раннер:"))
                                            .children(runner_opts.into_iter().map(|(val, lbl)| {
                                                let active = sf.runner.as_deref() == val;
                                                let v_owned = val.map(str::to_string);
                                                div()
                                                    .id(SharedString::from(format!("sf-run-{lbl}")))
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_lg()
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .bg(if active {
                                                        t.primary_alpha(0.25)
                                                    } else {
                                                        t.surface_high
                                                    })
                                                    .border_1()
                                                    .border_color(if active {
                                                        t.primary
                                                    } else {
                                                        t.border_subtle
                                                    })
                                                    .text_color(t.text_primary)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.smart_filter.runner = v_owned.clone();
                                                        cx.notify();
                                                    }))
                                                    .child(lbl)
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1p5()
                                            .child(div().text_xs().text_color(t.text_secondary).child("Время:"))
                                            .children(play_opts.into_iter().map(|(val, lbl)| {
                                                let active = sf.playtime.as_deref() == val;
                                                let v_owned = val.map(str::to_string);
                                                div()
                                                    .id(SharedString::from(format!("sf-pt-{lbl}")))
                                                    .px_2p5()
                                                    .py_1()
                                                    .rounded_lg()
                                                    .cursor_pointer()
                                                    .text_xs()
                                                    .bg(if active {
                                                        t.primary_alpha(0.25)
                                                    } else {
                                                        t.surface_high
                                                    })
                                                    .border_1()
                                                    .border_color(if active {
                                                        t.primary
                                                    } else {
                                                        t.border_subtle
                                                    })
                                                    .text_color(t.text_primary)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.smart_filter.playtime = v_owned.clone();
                                                        cx.notify();
                                                    }))
                                                    .child(lbl)
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("sf-pinned")
                                            .px_2p5()
                                            .py_1()
                                            .rounded_lg()
                                            .cursor_pointer()
                                            .text_xs()
                                            .bg(if sf.pinned_only {
                                                t.primary_alpha(0.25)
                                            } else {
                                                t.surface_high
                                            })
                                            .border_1()
                                            .border_color(if sf.pinned_only {
                                                t.primary
                                            } else {
                                                t.border_subtle
                                            })
                                            .text_color(t.text_primary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.smart_filter.pinned_only = !this.smart_filter.pinned_only;
                                                cx.notify();
                                            }))
                                            .child("Закреплённые"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("sf-reset")
                                            .px_3()
                                            .py_1p5()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .text_xs()
                                            .bg(t.surface_high)
                                            .text_color(t.text_secondary)
                                            .hover(|s| s.text_color(t.text_primary))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.smart_filter = SmartFilter::default();
                                                this.installed_only = true;
                                                this.show_hidden = false;
                                                cx.notify();
                                            }))
                                            .child("Сбросить"),
                                    )
                                    .child(
                                        div()
                                            .id("sf-save-col")
                                            .px_3()
                                            .py_1p5()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .bg(t.primary)
                                            .text_color(t.on_primary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_modal(ActiveModal::CreateCollection {
                                                    name: String::new(),
                                                    from_smart_filter: true,
                                                });
                                                cx.notify();
                                            }))
                                            .child("⚡ В авто-коллекцию"),
                                    ),
                            ),
                    ),
            )
        } else {
            None
        };

        let s_anim = self.sort_anim_t;
        let sort_dropdown = if s_anim > 0.01 {
            let opts = [
                (SortMode::Recent, "По последнему запуску"),
                (SortMode::Title, "По алфавиту"),
                (SortMode::Playtime, "По часам"),
                (SortMode::Size, "По размеру"),
            ];
            Some(
                div()
                    .absolute()
                    .top(px(64.0 + (1.0 - s_anim) * -8.0))
                    .right(px(236.0))
                    .w(px(210.0))
                    .p_1p5()
                    .rounded_2xl()
                    .bg(rgb(0x161926))
                    .border_1()
                    .border_color(t.border_strong)
                    .opacity(s_anim)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .children(opts.into_iter().map(|(mode, lbl)| {
                        let active = self.sort_mode == mode;
                        div()
                            .id(SharedString::from(format!("sort-opt-{lbl}")))
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .bg(if active {
                                t.primary_alpha(0.22)
                            } else {
                                rgba(0x00000000).into()
                            })
                            .text_color(if active { t.primary } else { t.text_primary })
                            .hover(|s| s.bg(t.surface_high))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.sort_mode = mode;
                                this.show_sort_menu = false;
                                cx.notify();
                            }))
                            .child(lbl)
                            .when(active, |el| el.child("✓"))
                    })),
            )
        } else {
            None
        };

        div()
            .relative()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .when_some(smart_panel, |el, p| el.child(p))
            .child(scroll_area)
            .when_some(sort_dropdown, |el, d| el.child(d))
    }

    fn render_game_detail(&self, game: Game, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let is_running = self.running_ids.contains(&game.id);
        let is_mc = game.id == "prism-minecraft";
        let hero_file = art_cache::resolve_local_hero(&game);
        let cover_file = art_cache::resolve_local_cover(&game);
        let logo_file = art_cache::resolve_local_logo(&game);
        let game_for_launch = game.clone();
        let game_id_kill = game.id.clone();
        let gid_pin = game.id.clone();
        let gid_hide = game.id.clone();
        let gid_del = game.id.clone();

        let playtime_label = format_playtime(game.total_playtime_sec);
        let last_played_label = format_relative_ts(game.last_played_at);
        let disk_label = format_bytes(game_size_bytes(&game));
        let hltb_label = match game.hltb_main_min {
            Some(m) if m > 0 => format!("~{} ч", (m as f32 / 60.0).round() as i64),
            _ => "—".to_string(),
        };

        let mut page = div()
            .id("game-detail-scroll")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll_handle)
            .on_scroll(cx.listener(Self::handle_library_wheel))
            .flex()
            .flex_col();

        // 1. Hero Banner (340px fixed, flex_shrink_0 so it NEVER shifts when news loads!)
        let mut hero = div()
            .w_full()
            .h(px(340.0))
            .min_h(px(340.0))
            .flex_shrink_0()
            .relative()
            .overflow_hidden()
            .bg(t.surface_high);

        if let Some(hp) = hero_file {
            hero = hero.child(img(hp).w_full().h_full().object_fit(gpui::ObjectFit::Cover));
        } else if is_mc {
            hero = hero.child(
                img(self.sprites.mc_hero.clone())
                    .w_full()
                    .h_full()
                    .object_fit(gpui::ObjectFit::Cover),
            );
        } else {
            hero = hero.child(div().size_full().bg(linear_gradient(
                135.0,
                linear_color_stop(t.primary_alpha(0.36), 0.0),
                linear_color_stop(t.surface_dim, 1.0),
            )));
        }

        let _ = cover_file; // Hero intentionally shows only logo + year/genres like v0.2.5

        // Scroll-driven logo fade & subtle upward parallax (smoothly hides as you scroll down)
        let scroll_y = self.scroll_current_y.max(0.0);
        let logo_raw = (1.0 - scroll_y / 145.0).clamp(0.0, 1.0);
        let logo_op = logo_raw * logo_raw * (3.0 - 2.0 * logo_raw);
        let logo_shift_y = -(scroll_y * 0.16).min(24.0);

        let title_or_logo = if let Some(lp) = logo_file {
            let (lw, lh) = compute_logo_box(&lp, 134.0, 620.0);
            div()
                .relative()
                .top(px(logo_shift_y))
                .opacity(logo_op)
                .w(px(lw))
                .h(px(lh))
                .flex()
                .items_end()
                .justify_start()
                .child(img(lp).w(px(lw)).h(px(lh)).object_fit(gpui::ObjectFit::Contain))
        } else if is_mc {
            div()
                .relative()
                .top(px(logo_shift_y))
                .opacity(logo_op)
                .h(px(114.0))
                .w(px(440.0))
                .flex()
                .items_end()
                .justify_start()
                .child(
                    img(self.sprites.mc_logo.clone())
                        .h_full()
                        .w_full()
                        .object_fit(gpui::ObjectFit::Contain),
                )
        } else {
            div()
                .relative()
                .top(px(logo_shift_y))
                .opacity(logo_op)
                .text_size(px(36.0))
                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                .text_color(t.text_primary)
                .child(game.title.clone())
        };

        let active_target = game
            .default_target_id
            .as_deref()
            .and_then(|tid| game.targets.iter().find(|tg| tg.id == tid))
            .or_else(|| game.targets.first())
            .cloned();
        let is_non_steam = active_target
            .as_ref()
            .map(|tg| tg.runner_type != "steam" && tg.runner_type != "prism")
            .unwrap_or(false);

        let glass_pill_bg = rgba(0x12141ecc);
        let glass_panel_bg = t.surface_container;

        hero = hero
            // Smooth hero scrim matching v0.2.5
            .child(
                div().absolute().inset_0().bg(linear_gradient(
                    180.0,
                    linear_color_stop(rgba(0x090a0f40), 0.0),
                    linear_color_stop(t.surface_dim, 1.0),
                )),
            )
            // Top-right action bar inside hero (Back button is pinned absolute to viewport)
            .child(
                div()
                    .absolute()
                    .top_5()
                    .right_8()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .when_some(active_target.clone(), |el, tgt_cfg| {
                                let g_cfg = game.clone();
                                el.child(
                                    div()
                                        .id("detail-config")
                                        .px_3()
                                        .py_2()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .bg(glass_pill_bg)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.text_primary)
                                        .hover(|s| s.border_color(t.primary))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.installed_protons = list_installed_protons();
                                            this.open_modal(ActiveModal::GameConfig(
                                                GameConfigForm::from_target(&g_cfg, &tgt_cfg),
                                            ));
                                            cx.notify();
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/settings.svg")
                                                .size(px(14.0))
                                                .text_color(t.text_primary),
                                        )
                                        .child("Настройки"),
                                )
                            })
                            .child(
                                div()
                                    .id("detail-pin")
                                    .p_2p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(glass_pill_bg)
                                    .border_1()
                                    .border_color(if game.is_pinned {
                                        t.primary_alpha(0.55)
                                    } else {
                                        t.border_subtle
                                    })
                                    .hover(|s| s.border_color(t.primary))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let _ = this.db.toggle_pin(&gid_pin);
                                        this.refresh_data();
                                        cx.notify();
                                    }))
                                    .child(
                                        svg()
                                            .path("icons/pin.svg")
                                            .size(px(15.0))
                                            .text_color(if game.is_pinned {
                                                t.primary
                                            } else {
                                                t.text_primary
                                            }),
                                    ),
                            )
                            .child({
                                let gid_art = game.id.clone();
                                div()
                                    .id("detail-art")
                                    .p_2p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(glass_pill_bg)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .hover(|s| s.border_color(t.primary))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        let gid = gid_art.clone();
                                        let bg = cx.background_executor().clone();
                                        cx.spawn(async move |view, cx| {
                                            let picked = bg
                                                .spawn(async {
                                                    modals::pick_file_native(
                                                        "Выберите постер (PNG / JPG / WebP)",
                                                    )
                                                })
                                                .await;
                                            if let Some(path) = picked {
                                                let _ = view.update(cx, |app, cx| {
                                                    let _ = app.db.update_game_art(
                                                        &gid,
                                                        Some(path),
                                                        None,
                                                        None,
                                                    );
                                                    app.refresh_data();
                                                    app.toast("Обложка игры обновлена!");
                                                    cx.notify();
                                                });
                                            }
                                        })
                                        .detach();
                                    }))
                                    .child(
                                        svg()
                                            .path("icons/image.svg")
                                            .size(px(15.0))
                                            .text_color(t.text_primary),
                                    )
                            })
                            .child(
                                div()
                                    .id("detail-hide")
                                    .p_2p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(glass_pill_bg)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .hover(|s| s.border_color(t.primary))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let _ = this.db.toggle_hide(&gid_hide);
                                        this.refresh_data();
                                        cx.notify();
                                    }))
                                    .child(
                                        svg()
                                            .path(if game.is_hidden {
                                                "icons/eye.svg"
                                            } else {
                                                "icons/eye-off.svg"
                                            })
                                            .size(px(15.0))
                                            .text_color(t.text_primary),
                                    ),
                            )
                            .child(
                                div()
                                    .id("detail-delete")
                                    .p_2p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(glass_pill_bg)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .hover(|s| s.bg(t.error_alpha(0.22)).border_color(t.error))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let _ = this.db.delete_game(&gid_del);
                                        this.selected_game_id = None;
                                        this.refresh_data();
                                        this.toast("Игра удалена из библиотеки");
                                        cx.notify();
                                    }))
                                    .child(
                                        svg()
                                            .path("icons/trash-2.svg")
                                            .size(px(15.0))
                                            .text_color(t.error),
                                    ),
                            ),
                    ),
            )
            // Bottom Hero Row: Logo + Year/Genres (left) | Play / Debug / Logs / Panic Kill (right)
            .child(
                div()
                    .absolute()
                    .bottom_6()
                    .left_8()
                    .right_8()
                    .flex()
                    .flex_wrap()
                    .items_end()
                    .justify_between()
                    .gap_6()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2p5()
                            .max_w(px(540.0))
                            .when(is_running, |el| {
                                el.child(
                                    div()
                                        .px_3()
                                        .py_1()
                                        .rounded_full()
                                        .bg(t.emerald_alpha(0.2))
                                        .border_1()
                                        .border_color(t.emerald_alpha(0.5))
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.emerald)
                                        .child("● СЕЙЧАС В ИГРЕ"),
                                )
                            })
                            .child(title_or_logo)
                            .when(game.release_year.is_some() || !game.genres.is_empty(), |el| {
                                let mut row = div().flex().flex_wrap().items_center().gap_1p5();
                                if let Some(yr) = game.release_year {
                                    row = row.child(
                                        div()
                                            .px_2p5()
                                            .py(px(2.0))
                                            .rounded_lg()
                                            .bg(rgba(0x0000008c))
                                            .border_1()
                                            .border_color(rgba(0xffffff26))
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(rgba(0xffffffe6))
                                            .child(yr.to_string()),
                                    );
                                }
                                for genre in game.genres.iter().take(5) {
                                    row = row.child(
                                        div()
                                            .px_2p5()
                                            .py(px(2.0))
                                            .rounded_lg()
                                            .bg(rgba(0x00000073))
                                            .border_1()
                                            .border_color(rgba(0xffffff1a))
                                            .text_xs()
                                            .text_color(rgba(0xffffffcc))
                                            .child(genre.clone()),
                                    );
                                }
                                el.child(row)
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2p5()
                            .child(
                                div()
                                    .id("btn-play-game")
                                    .px_7()
                                    .py_3()
                                    .rounded_2xl()
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .bg(if is_running { t.emerald } else { t.primary })
                                    .text_color(t.on_primary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.launch_game(&game_for_launch, cx);
                                    }))
                                    .child(
                                        svg()
                                            .path("icons/play.svg")
                                            .size(px(15.0))
                                            .text_color(t.on_primary),
                                    )
                                    .child(if is_running { "В игре" } else { "Играть" }),
                            )
                            .when(is_non_steam, |el| {
                                let g_dbg = game.clone();
                                let g_logs = game.clone();
                                el.child(
                                    div()
                                        .id("btn-detail-debug")
                                        .px_4()
                                        .py_3()
                                        .rounded_2xl()
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .bg(glass_pill_bg)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .hover(|s| s.border_color(t.primary))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.debug_launch_game(&g_dbg, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/bug.svg")
                                                .size(px(15.0))
                                                .text_color(t.primary),
                                        )
                                        .child("Дебаг"),
                                )
                                .child(
                                    div()
                                        .id("btn-detail-logs")
                                        .px_3p5()
                                        .py_3()
                                        .rounded_2xl()
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .bg(glass_pill_bg)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.text_primary)
                                        .hover(|s| s.border_color(t.primary))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.open_modal(ActiveModal::DebugLog(
                                                debug_logs::load_game_log(&g_logs),
                                            ));
                                            cx.notify();
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/terminal.svg")
                                                .size(px(15.0))
                                                .text_color(t.text_primary),
                                        )
                                        .child("Логи"),
                                )
                            })
                            .when(!is_mc, |el| {
                                el.child(
                                    div()
                                        .id("btn-detail-kill")
                                        .px_3p5()
                                        .py_3()
                                        .rounded_2xl()
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .bg(glass_pill_bg)
                                        .border_1()
                                        .border_color(t.error_alpha(0.32))
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xfca5a5))
                                        .hover(|s| s.bg(t.error_alpha(0.24)).border_color(t.error))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.kill_game(game_id_kill.clone(), cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/skull.svg")
                                                .size(px(15.0))
                                                .text_color(rgb(0xfca5a5)),
                                        )
                                        .child("Panic Kill"),
                                )
                            }),
                    ),
            );

        page = page.child(hero);

        let mut body = div()
            .w_full()
            .max_w(px(1280.0))
            .px_8()
            .py_6()
            .flex()
            .flex_col()
            .gap_6();

        // 2. 4-Card Meta Strip with Lucide icons in rounded white/5 boxes (exact v0.2.5)
        body = body.child(
            div()
                .flex()
                .gap_4()
                .child(detail_meta_card(t, "icons/clock.svg", "НАИГРАНО", playtime_label))
                .child(detail_meta_card(
                    t,
                    "icons/calendar.svg",
                    "ПОСЛЕДНИЙ ЗАПУСК",
                    last_played_label,
                ))
                .child(detail_meta_card(
                    t,
                    "icons/hard-drive.svg",
                    "НА ДИСКЕ",
                    disk_label,
                ))
                .child(detail_meta_card(
                    t,
                    "icons/hourglass.svg",
                    "ПРОХОЖДЕНИЕ (HLTB)",
                    hltb_label,
                )),
        );

        // 3. Single Glass-Panel External Links + ProtonDB Badge Bar (exact v0.2.5)
        {
            let tier_raw = game
                .protondb_tier
                .clone()
                .unwrap_or_else(|| "unknown".to_string())
                .to_lowercase();
            let (tier_label, tier_color, tier_bg, tier_border) = match tier_raw.as_str() {
                "platinum" => (
                    "PROTONDB: PLATINUM",
                    rgb(0xbae6fd),
                    rgba(0x38bdf826),
                    rgba(0x38bdf866),
                ),
                "gold" => (
                    "PROTONDB: GOLD",
                    rgb(0xfde68a),
                    rgba(0xfbbf2426),
                    rgba(0xfbbf2466),
                ),
                "silver" => (
                    "PROTONDB: SILVER",
                    rgb(0xe2e8f0),
                    rgba(0x94a3b826),
                    rgba(0x94a3b866),
                ),
                "bronze" => (
                    "PROTONDB: BRONZE",
                    rgb(0xfdba74),
                    rgba(0xf9731626),
                    rgba(0xf9731666),
                ),
                "native" => (
                    "LINUX NATIVE",
                    rgb(0x6ee7b7),
                    rgba(0x10b98126),
                    rgba(0x10b98166),
                ),
                _ => (
                    "PROTONDB",
                    rgb(0x9ea5bd),
                    rgba(0xffffff0f),
                    rgba(0xffffff24),
                ),
            };
            let title_enc = game.title.replace(' ', "%20");
            let mut links: Vec<(&str, String)> = Vec::new();
            links.push((
                "ProtonDB",
                if let Some(ref aid) = game.steam_app_id {
                    format!("https://www.protondb.com/app/{aid}")
                } else {
                    format!("https://www.protondb.com/search?q={title_enc}")
                },
            ));
            links.push((
                "PCGamingWiki",
                format!("https://www.pcgamingwiki.com/w/index.php?search={title_enc}"),
            ));
            if let Some(ref aid) = game.steam_app_id {
                links.push(("SteamDB", format!("https://steamdb.info/app/{aid}/")));
            }
            links.push((
                "SteamGridDB",
                format!("https://www.steamgriddb.com/search/grids?term={title_enc}"),
            ));
            links.push((
                "HLTB",
                format!("https://howlongtobeat.com/?q={title_enc}"),
            ));

            let mut link_row = div()
                .p_4()
                .rounded_2xl()
                .bg(glass_panel_bg)
                .border_1()
                .border_color(t.border_subtle)
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .px_3()
                        .py_1p5()
                        .rounded_xl()
                        .bg(tier_bg)
                        .border_1()
                        .border_color(tier_border)
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(tier_color)
                        .child(
                            svg()
                                .path("icons/shield-check.svg")
                                .size(px(14.0))
                                .text_color(tier_color),
                        )
                        .child(tier_label),
                );

            if let Some(ref ac) = self.game_anticheat {
                let (ac_status_ru, ac_col, ac_bg, ac_border) = match ac.status.to_lowercase().as_str()
                {
                    "supported" => (
                        "Поддерживается",
                        rgb(0x6ee7b7),
                        rgba(0x10b98126),
                        rgba(0x10b98166),
                    ),
                    "running" => (
                        "Работает",
                        rgb(0x86efac),
                        rgba(0x22c55e24),
                        rgba(0x22c55e60),
                    ),
                    "planned" => (
                        "Планируется",
                        rgb(0x93c5fd),
                        rgba(0x3b82f626),
                        rgba(0x3b82f666),
                    ),
                    "denied" => (
                        "Заблокирован",
                        rgb(0xfca5a5),
                        rgba(0xef444426),
                        rgba(0xef444466),
                    ),
                    "broken" => (
                        "Не работает",
                        rgb(0xfdba74),
                        rgba(0xf9731626),
                        rgba(0xf9731666),
                    ),
                    _ => (
                        ac.status.as_str(),
                        rgb(0x9ea5bd),
                        rgba(0xffffff0f),
                        rgba(0xffffff24),
                    ),
                };
                let ac_name = if ac.anticheats.is_empty() {
                    "Античит".to_string()
                } else {
                    ac.anticheats.join(", ")
                };
                link_row = link_row.child(
                    div()
                        .px_3()
                        .py_1p5()
                        .rounded_xl()
                        .bg(ac_bg)
                        .border_1()
                        .border_color(ac_border)
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(ac_col)
                        .child(
                            svg()
                                .path("icons/shield-check.svg")
                                .size(px(14.0))
                                .text_color(ac_col),
                        )
                        .child(format!("{ac_name}: {ac_status_ru}")),
                );
            }

            for (lbl, url) in links {
                link_row = link_row.child(
                    div()
                        .id(SharedString::from(format!("link-{lbl}")))
                        .px_3()
                        .py_1p5()
                        .rounded_xl()
                        .cursor_pointer()
                        .bg(glass_pill_bg)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .text_color(t.text_primary)
                        .hover(|s| s.border_color(t.primary_alpha(0.55)))
                        .on_click(cx.listener(move |_, _, _, _| {
                            open_external_url(&url);
                        }))
                        .child(lbl)
                        .child(
                            svg()
                                .path("icons/external-link.svg")
                                .size(px(11.0))
                                .text_color(t.text_secondary),
                        ),
                );
            }

            if !is_mc {
                link_row = link_row.child(
                    div()
                        .id("btn-fetch-meta")
                        .px_3()
                        .py_1p5()
                        .rounded_xl()
                        .cursor_pointer()
                        .bg(glass_pill_bg)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .text_color(t.text_primary)
                        .hover(|s| s.border_color(t.primary))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toast("Метаданные актуальны");
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path("icons/sparkles.svg")
                                .size(px(13.0))
                                .text_color(t.primary),
                        )
                        .child("Метаданные"),
                );
            }
            body = body.child(link_row);
        }

        // 4. Clean Description Card (NO genres inside — genres are in hero!)
        if let Some(ref desc) = game.description {
            if !desc.trim().is_empty() {
                body = body.child(
                    div()
                        .px_5()
                        .py_3p5()
                        .rounded_2xl()
                        .bg(glass_panel_bg)
                        .border_1()
                        .border_color(t.border_subtle)
                        .text_xs()
                        .text_color(rgba(0xffffffcc))
                        .child(desc.clone()),
                );
            }
        }

        // 6. 2-Column Main Content (Left 2/3 | Right 1/3 — exact v0.2.5 grid-cols-3)
        let mut left_col = div().flex().flex_col().gap_6().w(relative(0.66));
        let mut right_col = div().flex().flex_col().gap_6().w(relative(0.34));

        // Left: PrismLauncher Instances (if Minecraft) OR Steam News FIRST + Achievements SECOND
        if is_mc {
            let mut list = div()
                .p_5()
                .rounded_2xl()
                .bg(glass_panel_bg)
                .border_1()
                .border_color(t.border_subtle)
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(
                            svg()
                                .path("icons/box.svg")
                                .size(px(16.0))
                                .text_color(t.primary),
                        )
                        .child(format!(
                            "Сборки PrismLauncher ({})",
                            self.prism_instances.len()
                        )),
                );
            for inst in &self.prism_instances {
                let id_run = inst.id.clone();
                let id_cfg = inst.id.clone();
                let meta = format!(
                    "{} • {} • {} модов",
                    inst.mc_version.as_deref().unwrap_or("?"),
                    inst.loader_name.as_deref().unwrap_or("Vanilla"),
                    inst.mod_count
                );
                list = list.child(
                    div()
                        .p_3p5()
                        .rounded_xl()
                        .bg(rgba(0x00000038))
                        .border_1()
                        .border_color(rgba(0xffffff12))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.text_primary)
                                        .child(inst.name.clone()),
                                )
                                .child(div().text_xs().text_color(t.text_secondary).child(meta)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("prism-cfg-{}", inst.id)))
                                        .px_3()
                                        .py_1p5()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .text_xs()
                                        .bg(glass_pill_bg)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .text_color(t.text_primary)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Err(e) = prism::show_prism_instance_settings(
                                                &this.settings,
                                                &id_cfg,
                                            ) {
                                                this.toast(e);
                                                cx.notify();
                                            }
                                        }))
                                        .child("Настройки"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("prism-run-{}", inst.id)))
                                        .px_3p5()
                                        .py_1p5()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .bg(t.primary)
                                        .text_color(t.on_primary)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            match prism::launch_prism_instance(
                                                &this.settings,
                                                &id_run,
                                            ) {
                                                Ok(_) => this.toast("Запуск сборки Minecraft..."),
                                                Err(e) => this.toast(e),
                                            }
                                            cx.notify();
                                        }))
                                        .child("Играть"),
                                ),
                        ),
                );
            }
            left_col = left_col.child(list);
        } else {
            // Left #1: Steam News & Updates (FIRST, just like v0.2.5!)
            let mut news_box = div()
                .p_5()
                .rounded_2xl()
                .bg(glass_panel_bg)
                .border_1()
                .border_color(t.border_subtle)
                .flex()
                .flex_col()
                .gap_3p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(
                            svg()
                                .path("icons/newspaper.svg")
                                .size(px(16.0))
                                .text_color(t.primary),
                        )
                        .child("Новости и обновления"),
                );

            if self.game_news.is_empty() {
                news_box = news_box.child(
                    div()
                        .text_xs()
                        .text_color(t.text_secondary)
                        .child(if game.steam_app_id.is_some() {
                            "Загрузка новостей..."
                        } else {
                            "Новостей пока нет"
                        }),
                );
            } else {
                let news_elapsed = self
                    .news_loaded_at
                    .map(|t0| t0.elapsed().as_secs_f32())
                    .unwrap_or(10.0);
                let slide_p = (news_elapsed / 0.52).clamp(0.0, 1.0);
                let slide_ease = 1.0 - (1.0 - slide_p).powi(3);
                let mut news_list = div().flex().flex_col().gap_3();
                if slide_p < 1.0 {
                    news_list = news_list
                        .overflow_hidden()
                        .max_h(px(24.0 + slide_ease * 680.0));
                }
                for (idx, item) in self.game_news.iter().take(6).enumerate() {
                    let delay = idx as f32 * 0.055;
                    let prog = ((news_elapsed - delay) / 0.42).clamp(0.0, 1.0);
                    let ease = 1.0 - (1.0 - prog).powi(3);
                    let offset_y = (1.0 - ease) * 10.0;
                    let url = item.url.clone();
                    news_list = news_list.child(
                        div()
                            .id(SharedString::from(format!("news-{}", item.gid)))
                            .relative()
                            .top(px(offset_y))
                            .opacity(ease)
                            .p_3p5()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(rgba(0x00000033))
                            .border_1()
                            .border_color(rgba(0xffffff0d))
                            .hover(|s| s.bg(rgba(0x00000059)).border_color(rgba(0xffffff26)))
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .on_click(cx.listener(move |_, _, _, _| {
                                open_external_url(&url);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(rgba(0xfffffff2))
                                            .truncate()
                                            .child(item.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_secondary)
                                                    .child(format_relative_ts(Some(item.date))),
                                            )
                                            .child(
                                                svg()
                                                    .path("icons/external-link.svg")
                                                    .size(px(13.0))
                                                    .text_color(t.text_secondary),
                                            ),
                                    ),
                            )
                            .when(!item.contents.is_empty(), |el| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(t.text_secondary)
                                        .child(item.contents.clone()),
                                )
                            }),
                    );
                }
                news_box = news_box.child(news_list);
            }
            left_col = left_col.child(news_box);

            // Left #2: Achievements Card (below news, just like v0.2.5)
            let total = self.game_achievements.len();
            let unlocked = self.game_achievements.iter().filter(|a| a.unlocked).count();
            let pct = if total > 0 {
                (unlocked as f32 / total as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut ach_box = div()
                .p_5()
                .rounded_2xl()
                .bg(glass_panel_bg)
                .border_1()
                .border_color(t.border_subtle)
                .flex()
                .flex_col()
                .gap_3p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child(
                                    svg()
                                        .path("icons/trophy.svg")
                                        .size(px(16.0))
                                        .text_color(t.primary),
                                )
                                .child("Достижения")
                                .when(total > 0, |el| {
                                    el.child(
                                        div()
                                            .px_2p5()
                                            .py(px(2.0))
                                            .rounded_full()
                                            .bg(t.surface_high)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.text_secondary)
                                            .child(format!(
                                                "{unlocked} / {total} ({}%)",
                                                (pct * 100.0).round() as u32
                                            )),
                                    )
                                }),
                        ),
                );

            if total > 0 {
                ach_box = ach_box.child(
                    div()
                        .w_full()
                        .h(px(8.0))
                        .rounded_full()
                        .bg(rgba(0x00000066))
                        .overflow_hidden()
                        .child(div().h_full().w(relative(pct)).rounded_full().bg(t.primary)),
                );
                for ach in self.game_achievements.iter().take(12) {
                    let gid_a = game.id.clone();
                    let api_n = ach.api_name.clone();
                    let next_state = !ach.unlocked;
                    let rare = ach
                        .global_percent
                        .map(|p| format!("{p:.1}%"))
                        .unwrap_or_default();
                    ach_box = ach_box.child(
                        div()
                            .id(SharedString::from(format!("ach-{}", ach.api_name)))
                            .p_3()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(if ach.unlocked {
                                rgba(0x0000004d)
                            } else {
                                rgba(0x00000026)
                            })
                            .border_1()
                            .border_color(if ach.unlocked {
                                rgba(0xffffff24)
                            } else {
                                rgba(0xffffff0d)
                            })
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let _ = this.db.set_achievement_manual(&gid_a, &api_n, next_state);
                                this.game_achievements =
                                    this.db.list_game_achievements(&gid_a).unwrap_or_default();
                                this.refresh_data();
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(if ach.unlocked {
                                                t.text_primary
                                            } else {
                                                t.text_secondary
                                            })
                                            .truncate()
                                            .child(ach.display_name.clone()),
                                    )
                                    .when(!ach.description.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(t.text_secondary)
                                                .truncate()
                                                .child(ach.description.clone()),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .when(!rare.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .px_1p5()
                                                .py(px(1.0))
                                                .rounded_md()
                                                .bg(rgba(0xffffff14))
                                                .text_xs()
                                                .text_color(t.text_secondary)
                                                .child(rare),
                                        )
                                    })
                                    .child(
                                        svg()
                                            .path("icons/check.svg")
                                            .size(px(14.0))
                                            .text_color(if ach.unlocked {
                                                t.emerald
                                            } else {
                                                rgba(0xffffff40).into()
                                            }),
                                    ),
                            ),
                    );
                }
            } else {
                ach_box = ach_box.child(
                    div()
                        .text_xs()
                        .text_color(t.text_secondary)
                        .child("Достижения подтягиваются из Steam API или локального эмулятора префикса."),
                );
            }
            left_col = left_col.child(ach_box);
        }

        // Right #1: Activity & Sessions + 14-day mini bar chart (exact v0.2.5!)
        {
            let now_ts = chrono::Utc::now().timestamp();
            let day_sec = 86400_i64;
            let today_start = now_ts - (now_ts % day_sec);
            let mut day_mins = [0_i64; 14];
            for s in &self.game_sessions {
                let days_ago = (today_start - (s.started_at - (s.started_at % day_sec))) / day_sec;
                if (0..14).contains(&days_ago) {
                    let idx = (13 - days_ago) as usize;
                    day_mins[idx] += ((s.ended_at - s.started_at).max(60)) / 60;
                }
            }
            let max_min = day_mins.iter().copied().max().unwrap_or(1).max(1);

            let mut bars = div().h(px(108.0)).flex().items_end().gap_1p5().pt_2();
            for mins in day_mins {
                let h_px = if mins > 0 {
                    ((mins as f32 / max_min as f32) * 94.0).clamp(14.0, 94.0)
                } else {
                    6.0
                };
                bars = bars.child(
                    div()
                        .flex_1()
                        .h(px(h_px))
                        .rounded_t_md()
                        .bg(if mins > 0 {
                            t.primary
                        } else {
                            rgba(0xffffff24).into()
                        }),
                );
            }

            let mut sess_box = div()
                .p_5()
                .rounded_2xl()
                .bg(glass_panel_bg)
                .border_1()
                .border_color(t.border_subtle)
                .flex()
                .flex_col()
                .gap_3p5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(
                            svg()
                                .path("icons/clock.svg")
                                .size(px(16.0))
                                .text_color(t.primary),
                        )
                        .child("Активность и сессии"),
                )
                .child(bars);

            if self.game_sessions.is_empty() {
                sess_box = sess_box.child(
                    div()
                        .text_xs()
                        .text_color(t.text_secondary)
                        .child("Сессий пока не записано"),
                );
            } else {
                let mut s_list = div().flex().flex_col().gap_1p5();
                for s in self.game_sessions.iter().take(6) {
                    let dur = (s.ended_at - s.started_at).max(0);
                    s_list = s_list.child(
                        div()
                            .py_1()
                            .border_b_1()
                            .border_color(rgba(0xffffff0d))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .child(
                                div()
                                    .text_color(t.text_secondary)
                                    .child(format_relative_ts(Some(s.started_at))),
                            )
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(rgba(0xffffffd9))
                                    .child(format_playtime(dur)),
                            ),
                    );
                }
                sess_box = sess_box.child(s_list);
            }
            right_col = right_col.child(sess_box);
        }

        // Right #2: Target Info + 2-column Prefix Tools Grid + Btrfs Snapshots (exact v0.2.5)
        if let Some(ref active_target) = active_target {
            if !is_mc {
                let mut target_card = div()
                    .p_5()
                    .rounded_2xl()
                    .bg(glass_panel_bg)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_3p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(
                                        svg()
                                            .path("icons/wrench.svg")
                                            .size(px(16.0))
                                            .text_color(t.primary),
                                    )
                                    .child(format!(
                                        "{} ({})",
                                        active_target.label, active_target.runner_type
                                    )),
                            )
                            .child({
                                let g_cfg2 = game.clone();
                                let tgt_cfg2 = active_target.clone();
                                div()
                                    .id("target-configure-link")
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(t.primary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.installed_protons = list_installed_protons();
                                        this.open_modal(ActiveModal::GameConfig(
                                            GameConfigForm::from_target(&g_cfg2, &tgt_cfg2),
                                        ));
                                        cx.notify();
                                    }))
                                    .child("Настроить")
                            }),
                    );

                if let Some(ref dir) = active_target.install_dir {
                    let tgt_dir = active_target.clone();
                    target_card = target_card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("btn-open-install-dir")
                                    .flex_1()
                                    .min_w_0()
                                    .px_3()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(glass_pill_bg)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .hover(|s| s.border_color(t.primary))
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_xs()
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Err(e) =
                                            prefix_tools::run_prefix_tool(&tgt_dir, "open_game_dir")
                                        {
                                            this.toast(e);
                                            cx.notify();
                                        }
                                    }))
                                    .child(
                                        svg()
                                            .path("icons/folder-open.svg")
                                            .size(px(14.0))
                                            .text_color(t.primary),
                                    )
                                    .child(div().flex_1().truncate().child(dir.clone())),
                            )
                            .when(is_non_steam, |el| {
                                el.child(
                                    div()
                                        .id("btn-move-disk")
                                        .px_2p5()
                                        .py_2()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .bg(glass_pill_bg)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .hover(|s| s.border_color(t.primary))
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .text_xs()
                                        .text_color(t.text_primary)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toast("Перемещение игры на другой диск скоро в v1.0.0");
                                            cx.notify();
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/hard-drive.svg")
                                                .size(px(14.0))
                                                .text_color(t.primary),
                                        )
                                        .child("Диск"),
                                )
                            }),
                    );
                }

                if active_target.wine_prefix.is_some() {
                    let rows: [[(&str, &str, Option<&str>, bool); 2]; 4] = [
                        [
                            ("terminal", "kitty", Some("icons/terminal.svg"), false),
                            ("winecfg", "winecfg", Some("icons/settings.svg"), false),
                        ],
                        [
                            ("winetricks", "winetricks", Some("icons/wrench.svg"), false),
                            ("regedit", "regedit", None, false),
                        ],
                        [
                            ("taskmgr", "taskmgr", None, false),
                            ("open_saves_dir", "Сейвы", Some("icons/folder-open.svg"), false),
                        ],
                        [
                            ("open_prefix_dir", "Префикс", Some("icons/folder-open.svg"), false),
                            ("wineserver_kill", "wineserver -k", Some("icons/skull.svg"), true),
                        ],
                    ];
                    let mut grid = div().flex().flex_col().gap_2();
                    for pair in rows {
                        let mut r = div().flex().gap_2();
                        for (tool_id, label, icon_opt, is_danger) in pair {
                            let tgt = active_target.clone();
                            let icon_color = if is_danger {
                                rgb(0xfca5a5).into()
                            } else if icon_opt == Some("icons/folder-open.svg") {
                                t.text_primary
                            } else {
                                t.primary
                            };
                            let mut btn = div()
                                .id(SharedString::from(format!("pfx-{tool_id}")))
                                .flex_1()
                                .py_2()
                                .px_2p5()
                                .rounded_xl()
                                .cursor_pointer()
                                .bg(glass_pill_bg)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(move |s| {
                                    if is_danger {
                                        s.bg(t.error_alpha(0.22)).border_color(t.error)
                                    } else {
                                        s.border_color(t.primary_alpha(0.55))
                                    }
                                })
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_xs()
                                .text_color(if is_danger {
                                    rgb(0xfca5a5).into()
                                } else {
                                    t.text_primary
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    match prefix_tools::run_prefix_tool(&tgt, tool_id) {
                                        Ok(_) => this.toast(format!("Выполнено: {label}")),
                                        Err(e) => this.toast(e),
                                    }
                                    cx.notify();
                                }));
                            if let Some(ic) = icon_opt {
                                btn = btn.child(
                                    svg().path(ic).size(px(13.0)).text_color(icon_color),
                                );
                            }
                            r = r.child(btn.child(label));
                        }
                        grid = grid.child(r);
                    }
                    target_card = target_card.child(grid).child(
                        div()
                            .pt_3()
                            .border_t_1()
                            .border_color(rgba(0xffffff1a))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(
                                        svg()
                                            .path("icons/camera.svg")
                                            .size(px(14.0))
                                            .text_color(t.primary),
                                    )
                                    .child("Снапшоты префикса"),
                            )
                            .child(
                                div()
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_full()
                                    .bg(rgba(0x5ef2a529))
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x5ef2a5))
                                    .child("Btrfs zero-copy"),
                            ),
                    );
                }

                right_col = right_col.child(target_card);
            }
        }

        // Right #3: Save Backups (exact v0.2.5)
        if !is_mc {
            let g_bak = game.clone();
            let mut b_section = div()
                .p_5()
                .rounded_2xl()
                .bg(glass_panel_bg)
                .border_1()
                .border_color(t.border_subtle)
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child(
                                    svg()
                                        .path("icons/database.svg")
                                        .size(px(16.0))
                                        .text_color(t.primary),
                                )
                                .child("Бэкап сейвов"),
                        )
                        .child(
                            div()
                                .id("btn-backup-now")
                                .px_3()
                                .py_1p5()
                                .rounded_xl()
                                .cursor_pointer()
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .bg(glass_pill_bg)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.border_color(t.primary))
                                .text_color(t.text_primary)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let keep = this.settings.save_backup_keep_count;
                                    match backups::backup_game_saves(&g_bak, keep) {
                                        Ok(entry) => {
                                            this.game_backups =
                                                backups::list_save_backups(&g_bak.id);
                                            this.toast(format!(
                                                "Бэкап создан ({})",
                                                format_bytes(entry.size_bytes as i64)
                                            ));
                                        }
                                        Err(e) => this.toast(e),
                                    }
                                    cx.notify();
                                }))
                                .child("+ Бэкап сейчас"),
                        ),
                );
            if self.game_backups.is_empty() {
                b_section = b_section.child(
                    div()
                        .text_xs()
                        .text_color(t.text_secondary)
                        .child("Нет сохранённых копий (использует Ludusavi или авто-архив сейвов префикса)."),
                );
            } else {
                for bak in self.game_backups.iter().take(5) {
                    let g_res = game.clone();
                    let bid = bak.id.clone();
                    b_section = b_section.child(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded_lg()
                            .bg(rgba(0x00000040))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.text_primary)
                                    .child(format!(
                                        "{} • {}",
                                        bak.id,
                                        format_bytes(bak.size_bytes as i64)
                                    )),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("res-bak-{}", bak.id)))
                                    .px_2p5()
                                    .py(px(2.0))
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(glass_pill_bg)
                                    .text_color(t.primary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        match backups::restore_save_backup(&g_res, &bid) {
                                            Ok(_) => this.toast("Сохранения восстановлены!"),
                                            Err(e) => this.toast(e),
                                        }
                                        cx.notify();
                                    }))
                                    .child("Восстановить"),
                            ),
                    );
                }
            }
            right_col = right_col.child(b_section);
        }

        body = body.child(div().flex().gap_6().child(left_col).child(right_col));
        let scroll_page = page.child(div().w_full().flex_shrink_0().flex().justify_center().child(body));
        // Floating Back button pinned absolute to top-left so it follows scroll
        div()
            .relative()
            .flex_1()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(scroll_page)
            .child(
                div()
                    .id("btn-back")
                    .absolute()
                    .top_5()
                    .left_8()
                    .px_4()
                    .py_2()
                    .rounded_xl()
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap_2()
                    .bg(rgba(0x12141ee0))
                    .border_1()
                    .border_color(t.border_subtle)
                    .text_xs()
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(t.text_primary)
                    .hover(|s| s.border_color(t.primary))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_game_id = None;
                        this.trigger_page_transition();
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path("icons/arrow-left.svg")
                            .size(px(15.0))
                            .text_color(t.text_primary),
                    )
                    .child("Назад"),
            )
    }

    fn render_stats(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let stats = self.global_stats.as_ref();
        let total_sec = stats
            .map(|s| s.total_playtime_sec)
            .unwrap_or_else(|| self.games.iter().map(|g| g.total_playtime_sec).sum());
        let total_games = stats.map(|s| s.total_games).unwrap_or(self.games.len());
        let total_sessions = stats.map(|s| s.total_sessions).unwrap_or(0);
        let ach_unlocked = stats.map(|s| s.total_achievements_unlocked).unwrap_or(0);
        let ach_possible = stats.map(|s| s.total_achievements_possible).unwrap_or(0);
        let platinums = stats.map(|s| s.platinum_games).unwrap_or(0);

        // Build 26-week GitHub-style Activity Heatmap from play sessions
        let now_ts = chrono::Utc::now().timestamp();
        let day_sec = 86_400_i64;
        let today_day = now_ts / day_sec;
        let mut day_mins: HashMap<i64, i64> = HashMap::new();
        if let Some(st) = stats {
            for s in &st.sessions {
                let d = s.started_at / day_sec;
                let mins = ((s.ended_at - s.started_at).max(60)) / 60;
                *day_mins.entry(d).or_insert(0) += mins;
            }
        }
        let heat_color = |lvl: u8| -> gpui::Hsla {
            match lvl {
                0 => rgba(0xffffff10).into(),
                1 => t.primary_alpha(0.28),
                2 => t.primary_alpha(0.50),
                3 => t.primary_alpha(0.75),
                _ => t.primary,
            }
        };

        let total_days = 26 * 7;
        let start_day = today_day - (total_days - 1);
        let mut weeks_row = div().flex().gap_1p5();
        for w in 0..26_i64 {
            let mut col = div().flex().flex_col().gap_1p5();
            for d_off in 0..7_i64 {
                let day_idx = start_day + w * 7 + d_off;
                let mins = day_mins.get(&day_idx).copied().unwrap_or(0);
                let lvl = if mins == 0 {
                    0
                } else if mins < 30 {
                    1
                } else if mins < 90 {
                    2
                } else if mins < 180 {
                    3
                } else {
                    4
                };
                col = col.child(
                    div()
                        .w(px(14.0))
                        .h(px(14.0))
                        .rounded(px(4.0))
                        .bg(heat_color(lvl)),
                );
            }
            weeks_row = weeks_row.child(col);
        }

        // Top games by playtime
        let mut top: Vec<&Game> = self
            .games
            .iter()
            .filter(|g| g.total_playtime_sec > 0)
            .collect();
        top.sort_by(|a, b| b.total_playtime_sec.cmp(&a.total_playtime_sec));
        let max_sec = top.first().map(|g| g.total_playtime_sec.max(1)).unwrap_or(1);

        let mut top_list = div().flex().flex_col().gap_3();
        if top.is_empty() {
            top_list = top_list.child(
                div()
                    .py_6()
                    .text_xs()
                    .text_color(t.text_secondary)
                    .child("Пока нет данных о времени игры."),
            );
        } else {
            for g in top.into_iter().take(10) {
                let pct = (g.total_playtime_sec as f32 / max_sec as f32).clamp(0.04, 1.0);
                let g_open = g.clone();
                top_list = top_list.child(
                    div()
                        .id(SharedString::from(format!("stats-top-{}", g.id)))
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.section = NavSection::Library;
                            this.open_game(&g_open, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_xs()
                                .child(
                                    div()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .truncate()
                                        .pr_3()
                                        .child(g.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_color(t.text_secondary)
                                        .child(format_playtime(g.total_playtime_sec)),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(8.0))
                                .rounded_full()
                                .bg(rgba(0x00000059))
                                .overflow_hidden()
                                .child(div().h_full().w(relative(pct)).rounded_full().bg(
                                    linear_gradient(
                                        90.0,
                                        linear_color_stop(t.primary, 0.0),
                                        linear_color_stop(t.secondary, 1.0),
                                    ),
                                )),
                        ),
                );
            }
        }

        // Recent Achievements feed
        let mut recent_ach_list = div().flex().flex_col().gap_2p5();
        let recents = stats
            .map(|s| s.recent_achievements.as_slice())
            .unwrap_or(&[]);
        if recents.is_empty() {
            recent_ach_list = recent_ach_list.child(
                div()
                    .py_6()
                    .text_xs()
                    .text_color(t.text_secondary)
                    .child("Открытых достижений пока нет — синхронизируй Steam или открой игру!"),
            );
        } else {
            for item in recents.iter().take(8) {
                let gid_open = item.game_id.clone();
                let pct_badge = item.global_percent.map(|p| format!("{p:.1}%"));
                recent_ach_list = recent_ach_list.child(
                    div()
                        .id(SharedString::from(format!(
                            "stats-ach-{}-{}",
                            item.game_id, item.api_name
                        )))
                        .p_2p5()
                        .rounded_xl()
                        .cursor_pointer()
                        .bg(rgba(0x00000040))
                        .border_1()
                        .border_color(rgba(0xffffff0d))
                        .hover(|s| s.bg(rgba(0x00000066)))
                        .flex()
                        .items_center()
                        .gap_3()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(g) = this.games.iter().find(|x| x.id == gid_open).cloned()
                            {
                                this.section = NavSection::Library;
                                this.open_game(&g, cx);
                            }
                        }))
                        .child(
                            div()
                                .w(px(38.0))
                                .h(px(38.0))
                                .rounded_xl()
                                .bg(rgba(0x00000066))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .path("icons/trophy.svg")
                                        .size(px(16.0))
                                        .text_color(t.primary),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.text_primary)
                                        .truncate()
                                        .child(item.display_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.text_secondary)
                                        .truncate()
                                        .child(format!(
                                            "{} • {}",
                                            item.game_title,
                                            format_relative_ts(Some(item.unlocked_at))
                                        )),
                                ),
                        )
                        .when_some(pct_badge, |el, pb| {
                            el.child(
                                div()
                                    .px_2()
                                    .py(px(2.0))
                                    .rounded_md()
                                    .bg(rgba(0xffffff1a))
                                    .text_xs()
                                    .text_color(t.text_secondary)
                                    .child(pb),
                            )
                        }),
                );
            }
        }

        // Auto-show Yoru Wrapped only at end of month (last 3 days) or end of year (Dec 25..31)
        let today = chrono::Local::now().date_naive();
        let next_month = if today.month() == 12 {
            chrono::NaiveDate::from_ymd_opt(today.year() + 1, 1, 1)
        } else {
            chrono::NaiveDate::from_ymd_opt(today.year(), today.month() + 1, 1)
        };
        let days_in_month = next_month
            .and_then(|d| d.pred_opt())
            .map(|d| d.day())
            .unwrap_or(30);
        let is_year_end = today.month() == 12 && today.day() >= 25;
        let is_month_end = today.day() + 2 >= days_in_month;
        let show_wrapped_btn = is_year_end || is_month_end;
        let wrapped_label = if is_year_end {
            format!("Yoru Wrapped {}", today.year())
        } else {
            "Итоги месяца".to_string()
        };

        // Sticky Header + max-w-6xl Centered Scrollable Body (1:1 with StatsView.svelte)
        div()
            .flex_1()
            .h_full()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .px_8()
                    .pt_6()
                    .pb_5()
                    .border_b_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                svg()
                                    .path("icons/bar-chart-3.svg")
                                    .size(px(22.0))
                                    .text_color(t.primary),
                            )
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child("Статистика и активность"),
                            ),
                    )
                    .when(show_wrapped_btn, |el| {
                        el.child(
                            div()
                                .id("stats-wrapped-btn")
                                .px_4()
                                .py_2()
                                .rounded_full()
                                .cursor_pointer()
                                .bg(t.primary)
                                .hover(|s| s.opacity(0.9))
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.on_primary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.wrapped_open = true;
                                    cx.notify();
                                }))
                                .child(
                                    svg()
                                        .path("icons/sparkles.svg")
                                        .size(px(14.0))
                                        .text_color(t.on_primary),
                                )
                                .child(wrapped_label.clone()),
                        )
                    }),
            )
            .child(
                div()
                    .id("stats-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_handle)
                    .on_scroll(cx.listener(Self::handle_library_wheel))
                    .px_8()
                    .py_6()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(
                                div()
                                    .w_full()
                                    .max_w(px(1152.0))
                                    .flex()
                                    .flex_col()
                                    .gap_6()
                                    .pb_10()
                                    // 4 KPI Cards Row
                                    .child(
                                        div()
                                            .flex()
                                            .gap_4()
                                            .child(detail_meta_card(
                                                t,
                                                "icons/clock.svg",
                                                "ВСЕГО НАИГРАНО",
                                                format_playtime(total_sec),
                                            ))
                                            .child(detail_meta_card(
                                                t,
                                                "icons/gamepad-2.svg",
                                                "ИГР / СЕССИЙ",
                                                format!("{total_games} / {total_sessions}"),
                                            ))
                                            .child(detail_meta_card(
                                                t,
                                                "icons/trophy.svg",
                                                "ОТКРЫТО АЧИВОК",
                                                if ach_possible > 0 {
                                                    format!("{ach_unlocked} / {ach_possible}")
                                                } else {
                                                    ach_unlocked.to_string()
                                                },
                                            ))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .p_4()
                                                    .rounded_2xl()
                                                    .bg(t.surface_container)
                                                    .border_1()
                                                    .border_color(t.border_subtle)
                                                    .flex()
                                                    .items_center()
                                                    .gap_3p5()
                                                    .child(
                                                        div()
                                                            .p_2p5()
                                                            .rounded_xl()
                                                            .bg(rgba(0x22d3ee26))
                                                            .child(
                                                                svg()
                                                                    .path("icons/award.svg")
                                                                    .size(px(19.0))
                                                                    .text_color(rgb(0x67e8f9)),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_0p5()
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .text_color(t.text_secondary)
                                                                    .child("ИГР НА 100%"),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_base()
                                                                    .font_weight(
                                                                        gpui::FontWeight::EXTRA_BOLD,
                                                                    )
                                                                    .text_color(rgb(0xa5f3fc))
                                                                    .child(platinums.to_string()),
                                                            ),
                                                    ),
                                            ),
                                    )
                                    // GitHub-style 6-Month Activity Heatmap
                                    .child(
                                        div()
                                            .p_6()
                                            .rounded_2xl()
                                            .bg(t.surface_container)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .flex()
                                            .flex_col()
                                            .gap_4()
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_2()
                                                            .text_sm()
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_color(t.text_primary)
                                                            .child(
                                                                svg()
                                                                    .path("icons/flame.svg")
                                                                    .size(px(16.0))
                                                                    .text_color(t.primary),
                                                            )
                                                            .child("Календарь игровой активности (последние 6 месяцев)"),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .text_xs()
                                                            .text_color(t.text_secondary)
                                                            .child("Меньше")
                                                            .children((0..5_u8).map(|lv| {
                                                                div()
                                                                    .w(px(12.0))
                                                                    .h(px(12.0))
                                                                    .rounded(px(3.0))
                                                                    .bg(heat_color(lv))
                                                            }))
                                                            .child("Больше"),
                                                    ),
                                            )
                                            .child(weeks_row),
                                    )
                                    // Bottom 50/50 Grid: Top Games + Recent Achievements
                                    .child(
                                        div()
                                            .flex()
                                            .gap_6()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .p_6()
                                                    .rounded_2xl()
                                                    .bg(t.surface_container)
                                                    .border_1()
                                                    .border_color(t.border_subtle)
                                                    .flex()
                                                    .flex_col()
                                                    .gap_4()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_color(t.text_primary)
                                                            .child("Топ игр по времени"),
                                                    )
                                                    .child(top_list),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .p_6()
                                                    .rounded_2xl()
                                                    .bg(t.surface_container)
                                                    .border_1()
                                                    .border_color(t.border_subtle)
                                                    .flex()
                                                    .flex_col()
                                                    .gap_4()
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap_2()
                                                            .text_sm()
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .text_color(t.text_primary)
                                                            .child(
                                                                svg()
                                                                    .path("icons/trophy.svg")
                                                                    .size(px(16.0))
                                                                    .text_color(t.primary),
                                                            )
                                                            .child("Последние достижения"),
                                                    )
                                                    .child(recent_ach_list),
                                            ),
                                    ),
                            ),
                    ),
            )
    }

    fn render_downloads(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let glass_pill_bg = rgba(0x161926cc);

        let all_tasks = self
            .aria2_status
            .as_ref()
            .map(|s| s.downloads.as_slice())
            .unwrap_or(&[]);
        let active_count = all_tasks
            .iter()
            .filter(|d| d.status == "active" || d.status == "waiting")
            .count();

        let dl_tabs: [(&str, &str, &str, f32); 2] = [
            ("queue", "Очередь", "icons/download.svg", 122.0),
            ("catalog", "Каталоги", "icons/search.svg", 112.0),
        ];

        // Sticky Header (matches Stats & Tools)
        let header = div()
            .px_8()
            .pt_6()
            .pb_5()
            .border_b_1()
            .border_color(t.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        svg()
                            .path("icons/download.svg")
                            .size(px(22.0))
                            .text_color(t.primary),
                    )
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .child("Загрузки"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .relative()
                            .p_1()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(ui::sliding_indicator_h(
                                self.dl_pill_x,
                                self.dl_pill_w,
                                t.primary_alpha(0.25),
                                t.primary_alpha(0.45),
                            ))
                            .children(dl_tabs.into_iter().map(|(id, lbl, icon, tab_w)| {
                                let active = self.dl_tab == id;
                                let pt = self.pill_t(&format!("dl-tab-{id}"), active);
                                let badge = if id == "queue" && active_count > 0 {
                                    Some(active_count.to_string())
                                } else {
                                    None
                                };
                                div()
                                    .id(SharedString::from(format!("dl-tab-{id}")))
                                    .w(px(tab_w))
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap_2()
                                    .text_xs()
                                    .font_weight(if active {
                                        gpui::FontWeight::BOLD
                                    } else {
                                        gpui::FontWeight::MEDIUM
                                    })
                                    .text_color(lerp_color(t.text_secondary, t.text_primary, pt))
                                    .hover(|s| s.text_color(t.text_primary))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.dl_tab != id {
                                            this.dl_tab = id;
                                            this.subtab_anim_t = 0.0;
                                            this.scroll_target_y = 0.0;
                                            this.scroll_current_y = 0.0;
                                            this.sfx(audio_sfx::SfxKind::Click);
                                            if id == "queue" {
                                                this.refresh_aria2(cx);
                                            }
                                            cx.notify();
                                        }
                                    }))
                                    .child(
                                        svg()
                                            .path(icon)
                                            .size(px(14.0))
                                            .text_color(lerp_color(t.text_secondary, t.primary, pt)),
                                    )
                                    .child(lbl)
                                    .when_some(badge, |el, b| {
                                        el.child(
                                            div()
                                                .px_1p5()
                                                .py(px(1.0))
                                                .rounded_full()
                                                .bg(t.primary)
                                                .text_color(t.on_primary)
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .child(b),
                                        )
                                    })
                            })),
                    )
                    .child(
                        div()
                            .id("dl-refresh")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(glass_pill_bg)
                            .border_1()
                            .border_color(t.border_subtle)
                            .hover(|s| s.border_color(t.primary))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .text_color(t.text_primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_aria2(cx);
                                this.toast("Список загрузок обновлён");
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("icons/refresh-cw.svg")
                                    .size(px(13.0))
                                    .text_color(t.text_primary),
                            )
                            .child("Обновить"),
                    ),
            );

        let mut content = div()
            .w_full()
            .max_w(px(1024.0))
            .flex()
            .flex_col()
            .gap_5()
            .pb_10();

        if self.dl_tab == "queue" {
            let down_spd: u64 = all_tasks.iter().map(|d| d.download_speed).sum();
            let up_spd: u64 = all_tasks.iter().map(|d| d.upload_speed).sum();

            if all_tasks.is_empty() {
                content = content.child(
                    div()
                        .p_10()
                        .rounded_2xl()
                        .bg(t.surface_container)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .child(
                            div()
                                .w(px(52.0))
                                .h(px(52.0))
                                .rounded_2xl()
                                .bg(t.primary_alpha(0.16))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    svg()
                                        .path("icons/download.svg")
                                        .size(px(24.0))
                                        .text_color(t.primary),
                                ),
                        )
                        .child(
                            div()
                                .text_base()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.text_primary)
                                .child("Загрузок пока нет"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.text_secondary)
                                .child("Найди игру во вкладке «Каталоги» или добавь Magnet / .torrent через «+ Добавить игру»"),
                        )
                        .child(
                            div()
                                .id("dl-empty-go-catalog")
                                .mt_2()
                                .px_4()
                                .py_2()
                                .rounded_xl()
                                .cursor_pointer()
                                .bg(t.primary)
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.on_primary)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.dl_tab = "catalog";
                                    this.dl_search_focused = true;
                                    window.focus(&this.focus_handle, cx);
                                    cx.notify();
                                }))
                                .child("Открыть каталоги"),
                        ),
                );
            } else {
                // Compact speed summary bar
                if down_spd > 0 || up_spd > 0 {
                    content = content.child(
                        div()
                            .px_5()
                            .py_3()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(format!("Задач в очереди: {}", all_tasks.len())),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_4()
                                    .text_xs()
                                    .child(
                                        div()
                                            .text_color(t.primary)
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .child(format!("↓ {}/с", format_bytes(down_spd as i64))),
                                    )
                                    .child(
                                        div()
                                            .text_color(t.text_secondary)
                                            .child(format!("↑ {}/с", format_bytes(up_spd as i64))),
                                    ),
                            ),
                    );
                }

                for task in all_tasks {
                    let pct = if task.total_length > 0 {
                        (task.completed_length as f32 / task.total_length as f32).clamp(0.0, 1.0)
                    } else if task.status == "complete" {
                        1.0
                    } else {
                        0.0
                    };
                    let (st_lbl, st_col, st_bg) = match task.status.as_str() {
                        "active" => ("Загрузка", t.primary, t.primary_alpha(0.18)),
                        "paused" => ("Пауза", rgb(0xfbbf24).into(), rgba(0xfbbf2422).into()),
                        "complete" => ("Готово", t.emerald, t.emerald_alpha(0.18)),
                        "waiting" => ("Ожидание", t.text_secondary, rgba(0xffffff12).into()),
                        "error" => ("Ошибка", t.error, t.error_alpha(0.18)),
                        _ => ("В очереди", t.text_secondary, rgba(0xffffff12).into()),
                    };

                    let gid_toggle = task.gid.clone();
                    let gid_rm = task.gid.clone();
                    let dir_open = task.dir.clone();
                    let dir_inst = task.dir.clone();
                    let name_inst = task.name.clone();
                    let is_active = task.status == "active";
                    let is_paused = task.status == "paused";
                    let is_complete = task.status == "complete";

                    let mut actions = div().flex().items_center().gap_1p5();
                    if is_active || is_paused {
                        actions = actions.child(
                            div()
                                .id(SharedString::from(format!("dl-pr-{}", task.gid)))
                                .px_3()
                                .py_1p5()
                                .rounded_xl()
                                .cursor_pointer()
                                .bg(glass_pill_bg)
                                .border_1()
                                .border_color(t.border_subtle)
                                .hover(|s| s.border_color(t.primary))
                                .text_xs()
                                .text_color(t.text_primary)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let dl = this.downloads.clone();
                                    let g = gid_toggle.clone();
                                    let bg = cx.background_executor().clone();
                                    cx.spawn(async move |view, cx| {
                                        bg.spawn(async move {
                                            if let Ok(rt) =
                                                tokio::runtime::Builder::new_current_thread()
                                                    .enable_all()
                                                    .build()
                                            {
                                                if is_active {
                                                    let _ = rt.block_on(dl.pause(&g));
                                                } else {
                                                    let _ = rt.block_on(dl.resume(&g));
                                                }
                                            }
                                        })
                                        .await;
                                        let _ = view.update(cx, |app, cx| {
                                            app.refresh_aria2(cx);
                                        });
                                    })
                                    .detach();
                                }))
                                .child(if is_active { "Пауза" } else { "Продолжить" }),
                        );
                    }
                    if is_complete {
                        actions = actions
                            .child(
                                div()
                                    .id(SharedString::from(format!("dl-inst-{}", task.gid)))
                                    .px_3()
                                    .py_1p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.on_primary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let staging = dir_inst.clone();
                                        let title = name_inst.clone();
                                        let title_done = name_inst.clone();
                                        let games_root = this.settings.default_download_dir.clone();
                                        let protected = vec![
                                            this.settings.default_download_dir.clone(),
                                        ];
                                        let bg = cx.background_executor().clone();
                                        this.toast(format!("Подготовка и добавление «{title}»..."));
                                        cx.notify();
                                        cx.spawn(async move |view, cx| {
                                            let res = bg
                                                .spawn(async move {
                                                    let _ = yoru_core::downloads::extract_archives_in_dir(&staging);
                                                    let scan = yoru_core::downloads::scan_download_dir(&staging);
                                                    let exe = scan
                                                        .executables
                                                        .first()
                                                        .or_else(|| scan.installers.first())
                                                        .cloned()
                                                        .ok_or_else(|| "Исполняемый файл игры не найден".to_string())?;
                                                    yoru_core::downloads::finalize_downloaded_game(
                                                        &staging,
                                                        &exe,
                                                        &title,
                                                        &games_root,
                                                        &protected,
                                                    )
                                                })
                                                .await;
                                            let _ = view.update(cx, |app, cx| {
                                                match res {
                                                    Ok(fin) => {
                                                        let inp = yoru_core::models::AddLocalGameInput {
                                                            title: title_done.clone(),
                                                            steam_app_id: None,
                                                            runner_type: "umu".to_string(),
                                                            exe_path: fin.exe_path.clone(),
                                                            install_dir: Some(fin.install_dir.clone()),
                                                            wine_prefix: None,
                                                            proton_version: None,
                                                            use_gamemode: true,
                                                            label: None,
                                                            cover_path: None,
                                                            hero_path: None,
                                                        };
                                                        if let Ok(new_id) = app.db.add_local_game(&inp) {
                                                            app.refresh_data();
                                                            if let Some(g) = app.games.iter().find(|x| x.id == new_id).cloned() {
                                                                art_cache::prefetch_missing_covers(
                                                                    vec![g.clone()],
                                                                    app.settings.steamgriddb_api_key.clone(),
                                                                    app.events.clone(),
                                                                );
                                                                app.open_game(&g, cx);
                                                            }
                                                            app.toast(format!("«{}» добавлена в библиотеку!", title_done));
                                                        }
                                                    }
                                                    Err(e) => app.toast(e),
                                                }
                                                cx.notify();
                                            });
                                        })
                                        .detach();
                                    }))
                                    .child("В библиотеку"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("dl-dir-{}", task.gid)))
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(glass_pill_bg)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .hover(|s| s.border_color(t.primary))
                                    .text_xs()
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(move |_, _, _, _| {
                                        let _ = std::process::Command::new("xdg-open")
                                            .arg(&dir_open)
                                            .spawn();
                                    }))
                                    .child("Папка"),
                            );
                    }
                    actions = actions.child(
                        div()
                            .id(SharedString::from(format!("rm-dl-{}", task.gid)))
                            .p_1p5()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(t.error_alpha(0.16))
                            .hover(|s| s.bg(t.error_alpha(0.28)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let dl = this.downloads.clone();
                                let g = gid_rm.clone();
                                let bg = cx.background_executor().clone();
                                cx.spawn(async move |view, cx| {
                                    bg.spawn(async move {
                                        if let Ok(rt) =
                                            tokio::runtime::Builder::new_current_thread()
                                                .enable_all()
                                                .build()
                                        {
                                            let _ = rt.block_on(dl.remove(&g));
                                        }
                                    })
                                    .await;
                                    let _ = view.update(cx, |app, cx| {
                                        app.refresh_aria2(cx);
                                    });
                                })
                                .detach();
                            }))
                            .child(
                                svg()
                                    .path("icons/trash-2.svg")
                                    .size(px(14.0))
                                    .text_color(t.error),
                            ),
                    );

                    content = content.child(
                        div()
                            .p_4()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .items_center()
                                            .gap_2p5()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.text_primary)
                                                    .truncate()
                                                    .child(task.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .px_2()
                                                    .py(px(2.0))
                                                    .rounded_lg()
                                                    .bg(st_bg)
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(st_col)
                                                    .child(st_lbl),
                                            ),
                                    )
                                    .child(actions),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(6.0))
                                    .rounded_full()
                                    .bg(rgba(0xffffff14))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(pct))
                                            .rounded_full()
                                            .bg(if is_complete { t.emerald } else { t.primary }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_xs()
                                    .text_color(t.text_secondary)
                                    .child(format!(
                                        "{} / {}  ({:.0}%)",
                                        format_bytes(task.completed_length as i64),
                                        format_bytes(task.total_length as i64),
                                        pct * 100.0
                                    ))
                                    .when(task.download_speed > 0, |el| {
                                        el.child(
                                            div()
                                                .text_color(t.primary)
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .child(format!(
                                                    "↓ {}/с",
                                                    format_bytes(task.download_speed as i64)
                                                )),
                                        )
                                    }),
                            ),
                    );
                }
            }
        } else {
            // Tab 2: Catalog Search (zero technical jargon)
            if self.dl_sources.is_empty() {
                content = content.child(
                    div()
                        .p_10()
                        .rounded_2xl()
                        .bg(t.surface_container)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_base()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.text_primary)
                                .child("Каталоги не подключены"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.text_secondary)
                                .child("Добавь источники каталогов в Настройках, чтобы искать и скачивать игры прямо отсюда"),
                        )
                        .child(
                            div()
                                .id("dl-go-settings")
                                .mt_2()
                                .px_4()
                                .py_2()
                                .rounded_xl()
                                .cursor_pointer()
                                .bg(t.primary)
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.on_primary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.section = NavSection::Settings;
                                    this.trigger_page_transition();
                                    cx.notify();
                                }))
                                .child("Открыть настройки"),
                        ),
                );
            } else {
                let mut search_card = div()
                    .p_5()
                    .rounded_2xl()
                    .bg(t.surface_container)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(ui::text_input(
                        t,
                        "dl-fts-input",
                        &self.dl_query,
                        "Поиск игр в каталогах...",
                        self.dl_search_focused,
                        false,
                        Some("icons/search.svg"),
                        cx.listener(|this, _, window, cx| {
                            this.dl_search_focused = true;
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }),
                    ));

                if self.dl_sources.len() > 1 {
                    let mut src_row = div().flex().flex_wrap().gap_1p5();
                    let all_active = self.dl_source_filter.is_none();
                    src_row = src_row.child(
                        div()
                            .id("dl-src-all")
                            .px_3()
                            .py_1()
                            .rounded_lg()
                            .cursor_pointer()
                            .text_xs()
                            .bg(if all_active {
                                t.primary_alpha(0.24)
                            } else {
                                rgba(0x00000040).into()
                            })
                            .border_1()
                            .border_color(if all_active {
                                t.primary
                            } else {
                                rgba(0xffffff18).into()
                            })
                            .text_color(t.text_primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dl_source_filter = None;
                                cx.notify();
                            }))
                            .child("Все каталоги"),
                    );
                    for s in &self.dl_sources {
                        let sname = s.name.clone();
                        let active = self.dl_source_filter.as_deref() == Some(s.name.as_str());
                        src_row = src_row.child(
                            div()
                                .id(SharedString::from(format!("dl-src-{}", s.id)))
                                .px_3()
                                .py_1()
                                .rounded_lg()
                                .cursor_pointer()
                                .text_xs()
                                .bg(if active {
                                    t.primary_alpha(0.24)
                                } else {
                                    rgba(0x00000040).into()
                                })
                                .border_1()
                                .border_color(if active {
                                    t.primary
                                } else {
                                    rgba(0xffffff18).into()
                                })
                                .text_color(t.text_primary)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dl_source_filter = Some(sname.clone());
                                    cx.notify();
                                }))
                                .child(s.name.clone()),
                        );
                    }
                    search_card = search_card.child(src_row);
                }

                let filtered: Vec<_> = self
                    .dl_results
                    .iter()
                    .filter(|item| {
                        self.dl_source_filter
                            .as_deref()
                            .map(|f| item.source_name == f)
                            .unwrap_or(true)
                    })
                    .collect();

                for (idx, item) in filtered.into_iter().enumerate() {
                    let first_uri = item.uris.first().cloned().unwrap_or_default();
                    let title_dl = item.title.clone();
                    let is_direct =
                        first_uri.starts_with("magnet:") || first_uri.ends_with(".torrent");
                    search_card = search_card.child(
                        div()
                            .p_3p5()
                            .rounded_xl()
                            .bg(rgba(0x00000040))
                            .border_1()
                            .border_color(rgba(0xffffff12))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.text_primary)
                                            .truncate()
                                            .child(item.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .child(format!(
                                                "{}  •  {}",
                                                item.source_name,
                                                item.file_size.as_deref().unwrap_or("—")
                                            )),
                                    ),
                            )
                            .when(is_direct, |el| {
                                el.child(
                                    div()
                                        .id(SharedString::from(format!("fts-dl-{idx}")))
                                        .px_3p5()
                                        .py_1p5()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .bg(t.primary)
                                        .text_color(t.on_primary)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let dl = this.downloads.clone();
                                            let dest = this.settings.default_download_dir.clone();
                                            let down = this.settings.download_max_down_kbps;
                                            let up = this.settings.download_max_up_kbps;
                                            let u = first_uri.clone();
                                            let tt = title_dl.clone();
                                            let bg = cx.background_executor().clone();
                                            this.dl_tab = "queue";
                                            this.toast(format!("Загрузка начата: {tt}"));
                                            cx.notify();
                                            cx.spawn(async move |view, cx| {
                                                bg.spawn(async move {
                                                    if let Ok(rt) =
                                                        tokio::runtime::Builder::new_current_thread()
                                                            .enable_all()
                                                            .build()
                                                    {
                                                        let _ = rt.block_on(
                                                            dl.add_uri(&u, &dest, down, up),
                                                        );
                                                    }
                                                })
                                                .await;
                                                let _ = view.update(cx, |app, cx| {
                                                    app.refresh_aria2(cx);
                                                });
                                            })
                                            .detach();
                                        }))
                                        .child("Скачать"),
                                )
                            }),
                    );
                }

                content = content.child(search_card);
            }
        }

        let st_ease = 1.0 - (1.0 - self.subtab_anim_t.clamp(0.0, 1.0)).powi(3);
        let st_slide = (1.0 - st_ease) * 10.0;

        div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(
                div()
                    .id("downloads-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_handle)
                    .on_scroll(cx.listener(Self::handle_library_wheel))
                    .px_8()
                    .py_6()
                    .pt(px(24.0 + st_slide))
                    .opacity(st_ease)
                    .child(div().w_full().flex().justify_center().child(content)),
            )
    }

    #[allow(dead_code)]
    fn render_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let inner = div()
            .w_full()
            .max_w(px(768.0))
            .flex()
            .flex_col()
            .gap_6()
            .pb_10()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2p5()
                            .child(
                                svg()
                                    .path("icons/settings.svg")
                                    .size(px(22.0))
                                    .text_color(t.primary),
                            )
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child("Настройки"),
                            ),
                    )
                    .child(
                        div()
                            .id("set-top-save")
                            .px_5()
                            .py_2p5()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(t.primary)
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.on_primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings_focus = None;
                                match this.db.save_settings(&this.settings) {
                                    Ok(_) => this.toast("Настройки сохранены!"),
                                    Err(e) => this.toast(e),
                                }
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("icons/save.svg")
                                    .size(px(15.0))
                                    .text_color(t.on_primary),
                            )
                            .child("Сохранить настройки"),
                    ),
            )
            .child({
                const CARD_STOPS: [f32; 11] = [
                    120.0, 134.0, 148.0, 162.0, 174.0, 186.0, 200.0, 214.0, 228.0, 244.0, 260.0,
                ];
                let cur_w = self.card_width;
                let cur_h = (cur_w * 1.5).round();
                div()
                    .p_5()
                    .rounded_2xl()
                    .bg(t.surface_container)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_3p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child("Размер карточек в библиотеке"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.primary)
                                    .child(format!("{:.0} × {:.0} px", cur_w, cur_h)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("card-size-minus")
                                    .px_2p5()
                                    .py_1()
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .bg(t.surface_high)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.card_width = (this.card_width - 14.0).clamp(120.0, 260.0);
                                        cx.notify();
                                    }))
                                    .child("−"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .children(CARD_STOPS.into_iter().enumerate().map(|(i, w)| {
                                        let filled = w <= cur_w + 1.0;
                                        let is_cur = (w - cur_w).abs() < 8.0;
                                        div()
                                            .id(SharedString::from(format!("card-stop-{i}")))
                                            .flex_1()
                                            .h(px(if is_cur { 16.0 } else { 10.0 }))
                                            .rounded_full()
                                            .cursor_pointer()
                                            .bg(if is_cur {
                                                t.primary
                                            } else if filled {
                                                t.primary_alpha(0.5)
                                            } else {
                                                t.surface_high
                                            })
                                            .border_1()
                                            .border_color(if is_cur {
                                                rgba(0xffffff80).into()
                                            } else {
                                                t.border_subtle
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.card_width = w;
                                                cx.notify();
                                            }))
                                    })),
                            )
                            .child(
                                div()
                                    .id("card-size-plus")
                                    .px_2p5()
                                    .py_1()
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .bg(t.surface_high)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.card_width = (this.card_width + 14.0).clamp(120.0, 260.0);
                                        cx.notify();
                                    }))
                                    .child("+"),
                            ),
                    )
            })
            .child(
                div()
                    .p_5()
                    .rounded_2xl()
                    .bg(t.surface_container)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .child("Маскот и Вайб"),
                    )
                    .child(
                        div()
                            .id("set-mascot")
                            .px_4()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(t.surface_high)
                            .text_sm()
                            .text_color(t.text_primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.mascot_enabled = !this.mascot_enabled;
                                cx.notify();
                            }))
                            .child(format!(
                                "Силуэтный котик Yoru: {}",
                                if self.mascot_enabled { "ВКЛ" } else { "ВЫКЛ" }
                            )),
                    )
                    .child(
                        div()
                            .id("set-bubbles")
                            .px_4()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(t.surface_high)
                            .text_sm()
                            .text_color(t.text_primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.mascot_bubbles = !this.mascot_bubbles;
                                cx.notify();
                            }))
                            .child(format!(
                                "Реплики котика: {}",
                                if self.mascot_bubbles { "ВКЛ" } else { "ВЫКЛ" }
                            )),
                    )
                    .child(
                        div()
                            .id("set-audio-wave")
                            .px_4()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(t.surface_high)
                            .text_sm()
                            .text_color(t.text_primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.audio_wave_enabled = !this.settings.audio_wave_enabled;
                                let _ = this.db.save_settings(&this.settings);
                                this.audio_viz.set_enabled(
                                    this.events.clone(),
                                    this.settings.audio_wave_enabled,
                                );
                                cx.notify();
                            }))
                            .child(format!(
                                "Живая музыкальная аудио-волна (PipeWire): {}",
                                if self.settings.audio_wave_enabled {
                                    "ВКЛ"
                                } else {
                                    "ВЫКЛ"
                                }
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                div()
                                    .id("set-ambient")
                                    .px_3p5()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(if self.settings.dynamic_ambient_enabled {
                                        t.primary_alpha(0.22)
                                    } else {
                                        t.surface_high
                                    })
                                    .border_1()
                                    .border_color(if self.settings.dynamic_ambient_enabled {
                                        t.primary
                                    } else {
                                        t.border_subtle
                                    })
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.settings.dynamic_ambient_enabled =
                                            !this.settings.dynamic_ambient_enabled;
                                        let _ = this.db.save_settings(&this.settings);
                                        if !this.settings.dynamic_ambient_enabled {
                                            this.apply_ambient_for_game(None);
                                        }
                                        cx.notify();
                                    }))
                                    .child(if self.settings.dynamic_ambient_enabled {
                                        "✓ Динамический Ambient"
                                    } else {
                                        "Динамический Ambient"
                                    }),
                            )
                            .child(
                                div()
                                    .id("set-discord")
                                    .px_3p5()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(if self.settings.discord_rpc_enabled {
                                        t.primary_alpha(0.22)
                                    } else {
                                        t.surface_high
                                    })
                                    .border_1()
                                    .border_color(if self.settings.discord_rpc_enabled {
                                        t.primary
                                    } else {
                                        t.border_subtle
                                    })
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.settings.discord_rpc_enabled =
                                            !this.settings.discord_rpc_enabled;
                                        let _ = this.db.save_settings(&this.settings);
                                        cx.notify();
                                    }))
                                    .child(if self.settings.discord_rpc_enabled {
                                        "✓ Discord Rich Presence"
                                    } else {
                                        "Discord Rich Presence"
                                    }),
                            )
                            .child(
                                div()
                                    .id("set-dvd")
                                    .px_3p5()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(if self.settings.dvd_screensaver_enabled {
                                        t.primary_alpha(0.22)
                                    } else {
                                        t.surface_high
                                    })
                                    .border_1()
                                    .border_color(if self.settings.dvd_screensaver_enabled {
                                        t.primary
                                    } else {
                                        t.border_subtle
                                    })
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.settings.dvd_screensaver_enabled =
                                            !this.settings.dvd_screensaver_enabled;
                                        let _ = this.db.save_settings(&this.settings);
                                        cx.notify();
                                    }))
                                    .child(if self.settings.dvd_screensaver_enabled {
                                        "✓ DVD-заставка при простое"
                                    } else {
                                        "DVD-заставка при простое"
                                    }),
                            )
                            .child(
                                div()
                                    .id("set-dvd-test")
                                    .px_3()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(t.surface_high)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .hover(|s| s.border_color(t.primary))
                                    .text_color(t.primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.dvd_screensaver = Some(
                                            vibe::DvdScreensaverState::from_games(&this.games),
                                        );
                                        cx.notify();
                                    }))
                                    .child("Тест DVD"),
                            )
                            .child(
                                div()
                                    .id("set-autobackup")
                                    .px_3p5()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(if self.settings.auto_backup_saves {
                                        t.primary_alpha(0.22)
                                    } else {
                                        t.surface_high
                                    })
                                    .border_1()
                                    .border_color(if self.settings.auto_backup_saves {
                                        t.primary
                                    } else {
                                        t.border_subtle
                                    })
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.settings.auto_backup_saves =
                                            !this.settings.auto_backup_saves;
                                        let _ = this.db.save_settings(&this.settings);
                                        cx.notify();
                                    }))
                                    .child(if self.settings.auto_backup_saves {
                                        "✓ Авто-бэкап сейвов"
                                    } else {
                                        "Авто-бэкап сейвов"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .child(div().text_xs().text_color(t.text_secondary).child("Сезонные частицы:"))
                            .children(
                                [
                                    ("auto", "Авто"),
                                    ("off", "Выкл"),
                                    ("snow", "Снег"),
                                    ("sakura", "Сакура"),
                                    ("leaves", "Листья"),
                                    ("fireflies", "Светлячки"),
                                ]
                                .into_iter()
                                .map(|(id, lbl)| {
                                    let active = self.settings.seasonal_effect == id;
                                    div()
                                        .id(SharedString::from(format!("set-season-{id}")))
                                        .px_2p5()
                                        .py_1()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .text_xs()
                                        .bg(if active {
                                            t.primary_alpha(0.24)
                                        } else {
                                            t.surface_high
                                        })
                                        .border_1()
                                        .border_color(if active { t.primary } else { t.border_subtle })
                                        .text_color(t.text_primary)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.settings.seasonal_effect = id.to_string();
                                            let _ = this.db.save_settings(&this.settings);
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                }),
                            ),
                    ),
            )
            // Opacity Slider
            .child({
                const OP_STOPS: [f32; 9] = [0.58, 0.64, 0.70, 0.76, 0.82, 0.86, 0.90, 0.94, 0.98];
                let cur_op = self.settings.glass_opacity;
                div()
                    .p_5()
                    .rounded_2xl()
                    .bg(t.surface_container)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child("Прозрачность фона"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.primary)
                                    .child(format!("{:.0}%", cur_op * 100.0)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .children(OP_STOPS.into_iter().enumerate().map(|(i, val)| {
                                let filled = val <= cur_op + 0.01;
                                let is_cur = (val - cur_op).abs() < 0.03;
                                div()
                                    .id(SharedString::from(format!("op-stop-{i}")))
                                    .flex_1()
                                    .h(px(if is_cur { 16.0 } else { 10.0 }))
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(if is_cur {
                                        t.primary
                                    } else if filled {
                                        t.primary_alpha(0.5)
                                    } else {
                                        t.surface_high
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.settings.glass_opacity = val;
                                        let _ = this.db.save_settings(&this.settings);
                                        this.theme = YoruTheme::from_inir(
                                            &this.palette,
                                            this.settings.glass_opacity,
                                        );
                                        this.ambient_base_img =
                                            bake_base_theme_ambient(&this.theme);
                                        cx.notify();
                                    }))
                            })),
                    )
            })
            // Integrations & Paths
            .child(
                div()
                    .p_5()
                    .rounded_2xl()
                    .bg(t.surface_container)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_3p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child("Интеграции и папки (клик для ввода / Ctrl+V)"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("set-dress-library")
                                            .px_3()
                                            .py_1p5()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .bg(t.surface_high)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .text_xs()
                                            .text_color(t.text_primary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                art_cache::prefetch_missing_covers(
                                                    this.games.clone(),
                                                    this.settings.steamgriddb_api_key.clone(),
                                                    this.events.clone(),
                                                );
                                                this.toast("Запущена авто-загрузка недостающих обложек...");
                                                cx.notify();
                                            }))
                                            .child("Одеть библиотеку"),
                                    )
                                    .child(
                                        div()
                                            .id("set-save-all")
                                            .px_4()
                                            .py_1p5()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .bg(t.primary)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.on_primary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.settings_focus = None;
                                                match this.db.save_settings(&this.settings) {
                                                    Ok(_) => this.toast("Настройки сохранены!"),
                                                    Err(e) => this.toast(e),
                                                }
                                                cx.notify();
                                            }))
                                            .child("Сохранить"),
                                    ),
                            ),
                    )
                    .child(modal_input_row(
                        t,
                        "set-in-steam-key",
                        "Steam Web API Key",
                        &self.settings.steam_api_key,
                        "Ключ Steam API...",
                        self.settings_focus == Some(0),
                        cx.listener(|this, _, window, cx| {
                            this.settings_focus = Some(0);
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }),
                    ))
                    .child(modal_input_row(
                        t,
                        "set-in-steam-id",
                        "SteamID64",
                        &self.settings.steam_id,
                        "76561198...",
                        self.settings_focus == Some(1),
                        cx.listener(|this, _, window, cx| {
                            this.settings_focus = Some(1);
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }),
                    ))
                    .child(modal_input_row(
                        t,
                        "set-in-sgdb-key",
                        "SteamGridDB API Key",
                        &self.settings.steamgriddb_api_key,
                        "Ключ SteamGridDB (для обложек и логотипов)...",
                        self.settings_focus == Some(2),
                        cx.listener(|this, _, window, cx| {
                            this.settings_focus = Some(2);
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }),
                    ))
                    .child(modal_input_row(
                        t,
                        "set-in-prism",
                        "Папка данных PrismLauncher",
                        &self.settings.prism_data_dir,
                        "~/.local/share/PrismLauncher",
                        self.settings_focus == Some(3),
                        cx.listener(|this, _, window, cx| {
                            this.settings_focus = Some(3);
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }),
                    ))
                    .child(modal_input_row(
                        t,
                        "set-in-dldir",
                        "Служебная папка загрузок",
                        &self.settings.default_download_dir,
                        "~/.local/share/yoru/downloads",
                        self.settings_focus == Some(4),
                        cx.listener(|this, _, window, cx| {
                            this.settings_focus = Some(4);
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }),
                    ))
                    .child(modal_input_row(
                        t,
                        "set-in-instdir",
                        "Папка установленных игр",
                        &self.settings.default_install_dir,
                        "~/Games",
                        self.settings_focus == Some(5),
                        cx.listener(|this, _, window, cx| {
                            this.settings_focus = Some(5);
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }),
                    )),
            )
            // Download JSON Sources
            .child({
                let mut srcs = div().flex().flex_col().gap_1p5();
                for s in &self.dl_sources {
                    let sid = s.id.clone();
                    let sname = s.name.clone();
                    srcs = srcs.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .bg(t.surface_high)
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.text_primary)
                                    .child(format!("{} ({} игр)", s.name, s.item_count)),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("del-src-{}", s.id)))
                                    .px_2p5()
                                    .py_1()
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .bg(t.error_alpha(0.18))
                                    .text_xs()
                                    .text_color(t.error)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let _ = this.db.delete_download_source(&sid);
                                        this.dl_sources =
                                            this.db.list_download_sources().unwrap_or_default();
                                        this.toast(format!("Источник «{sname}» удалён"));
                                        cx.notify();
                                    }))
                                    .child("Удалить"),
                            ),
                    );
                }
                div()
                    .p_5()
                    .rounded_2xl()
                    .bg(t.surface_container)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .child(format!("Источники загрузок ({})", self.dl_sources.len())),
                    )
                    .child(srcs)
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap_2()
                            .child(div().flex_1().child(modal_input_row(
                                t,
                                "set-in-newsrc",
                                "Добавить JSON-источник (URL)",
                                &self.new_source_url,
                                "https://.../source.json",
                                self.settings_focus == Some(7),
                                cx.listener(|this, _, window, cx| {
                                    this.settings_focus = Some(7);
                                    window.focus(&this.focus_handle, cx);
                                    cx.notify();
                                }),
                            )))
                            .child(
                                div()
                                    .id("set-add-src")
                                    .px_4()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.on_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let url = this.new_source_url.trim().to_string();
                                        if url.is_empty() {
                                            this.toast("Вставьте URL JSON-источника");
                                            cx.notify();
                                            return;
                                        }
                                        let db = this.db.clone();
                                        let dl = this.downloads.clone();
                                        let bg = cx.background_executor().clone();
                                        this.new_source_url.clear();
                                        this.settings_focus = None;
                                        this.toast("Индексируем JSON-источник...");
                                        cx.notify();
                                        cx.spawn(async move |view, cx| {
                                            let res = bg
                                                .spawn(async move {
                                                    let rt = tokio::runtime::Builder::new_current_thread()
                                                        .enable_all()
                                                        .build()
                                                        .map_err(|e| e.to_string())?;
                                                    rt.block_on(dl.fetch_hydra_source(&db, &url))
                                                })
                                                .await;
                                            let _ = view.update(cx, |app, cx| {
                                                app.dl_sources = app
                                                    .db
                                                    .list_download_sources()
                                                    .unwrap_or_default();
                                                match res {
                                                    Ok(src) => app.toast(format!(
                                                        "Источник «{}» добавлен ({} игр)",
                                                        src.name, src.item_count
                                                    )),
                                                    Err(e) => app.toast(e),
                                                }
                                                cx.notify();
                                            });
                                        })
                                        .detach();
                                    }))
                                    .child("+ Добавить"),
                            ),
                    )
            })
            // Git Sync & Cloud Saves
            .child(
                div()
                    .p_5()
                    .rounded_2xl()
                    .bg(t.surface_container)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_3p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child("Git Sync и облачные сейвы"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if self.git_status.initialized {
                                        t.emerald
                                    } else {
                                        t.text_secondary
                                    })
                                    .child(if self.git_status.initialized {
                                        format!(
                                            "● Подключён ({})",
                                            self.git_status
                                                .last_commit
                                                .as_deref()
                                                .unwrap_or("ok")
                                        )
                                    } else {
                                        "Не инициализирован".to_string()
                                    }),
                            ),
                    )
                    .child(modal_input_row(
                        t,
                        "set-in-giturl",
                        "Приватный Git-репозиторий (SSH / HTTPS)",
                        &self.settings.git_sync_repo_url,
                        "git@github.com:user/yoru-sync.git",
                        self.settings_focus == Some(6),
                        cx.listener(|this, _, window, cx| {
                            this.settings_focus = Some(6);
                            window.focus(&this.focus_handle, cx);
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("set-git-saves")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(if self.settings.git_sync_include_saves {
                                        t.primary_alpha(0.22)
                                    } else {
                                        t.surface_high
                                    })
                                    .border_1()
                                    .border_color(if self.settings.git_sync_include_saves {
                                        t.primary
                                    } else {
                                        t.border_subtle
                                    })
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.settings.git_sync_include_saves =
                                            !this.settings.git_sync_include_saves;
                                        let _ = this.db.save_settings(&this.settings);
                                        cx.notify();
                                    }))
                                    .child(if self.settings.git_sync_include_saves {
                                        "✓ Синхронизировать сейвы"
                                    } else {
                                        "Синхронизировать сейвы"
                                    }),
                            )
                            .child(
                                div()
                                    .id("set-git-autopush")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(if self.settings.git_sync_auto_push_saves {
                                        t.primary_alpha(0.22)
                                    } else {
                                        t.surface_high
                                    })
                                    .border_1()
                                    .border_color(if self.settings.git_sync_auto_push_saves {
                                        t.primary
                                    } else {
                                        t.border_subtle
                                    })
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.settings.git_sync_auto_push_saves =
                                            !this.settings.git_sync_auto_push_saves;
                                        let _ = this.db.save_settings(&this.settings);
                                        cx.notify();
                                    }))
                                    .child(if self.settings.git_sync_auto_push_saves {
                                        "✓ Авто-пуш после выхода из игры"
                                    } else {
                                        "Авто-пуш после выхода из игры"
                                    }),
                            )
                            .child(
                                div()
                                    .id("set-git-sync-now")
                                    .ml_auto()
                                    .px_4()
                                    .py_1p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.on_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let _ = this.db.save_settings(&this.settings);
                                        let db = this.db.clone();
                                        let url = this.settings.git_sync_repo_url.clone();
                                        let bg = cx.background_executor().clone();
                                        this.toast("Git Sync: синхронизация...");
                                        cx.notify();
                                        cx.spawn(async move |view, cx| {
                                            let res = bg
                                                .spawn(async move {
                                                    git_sync::git_sync_now(&db, &url)
                                                })
                                                .await;
                                            let _ = view.update(cx, |app, cx| {
                                                match res {
                                                    Ok(st) => {
                                                        app.git_status = st;
                                                        app.toast("Git Sync выполнен!");
                                                    }
                                                    Err(e) => app.toast(e),
                                                }
                                                cx.notify();
                                            });
                                        })
                                        .detach();
                                    }))
                                    .child("Синхронизировать"),
                            )
                            .child(
                                div()
                                    .id("set-git-pull-saves")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.surface_high)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .text_xs()
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let db = this.db.clone();
                                        let url = this.settings.git_sync_repo_url.clone();
                                        let bg = cx.background_executor().clone();
                                        this.toast("Подтягиваем сейвы из Git...");
                                        cx.notify();
                                        cx.spawn(async move |view, cx| {
                                            let res = bg
                                                .spawn(async move {
                                                    git_sync::git_sync_pull_saves(&db, &url)
                                                })
                                                .await;
                                            let _ = view.update(cx, |app, cx| {
                                                match res {
                                                    Ok(n) => app.toast(format!(
                                                        "Подтянуто архивов сейвов: {n}"
                                                    )),
                                                    Err(e) => app.toast(e),
                                                }
                                                cx.notify();
                                            });
                                        })
                                        .detach();
                                    }))
                                    .child("Подтянуть сейвы"),
                            ),
                    ),
            );
        div()
            .id("settings-scroll")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll_handle)
            .on_scroll(cx.listener(Self::handle_library_wheel))
            .px_8()
            .py_6()
            .child(div().w_full().flex().justify_center().child(inner))
    }

    #[allow(dead_code)]
    fn render_audio_wave(&self) -> impl IntoElement {
        let t = &self.theme;
        let mut bar_row = div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(44.0))
            .px_4()
            .flex()
            .items_end()
            .gap_1();

        for &val in &self.audio_bands {
            let h = (val * 40.0).max(2.0);
            bar_row = bar_row.child(
                div()
                    .flex_1()
                    .h(px(h))
                    .rounded_t_sm()
                    .bg(t.primary_alpha(0.35)),
            );
        }
        bar_row
    }

    fn render_active_modal(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let (modal, is_closing, m_elapsed) = if let Some(ref m) = self.active_modal {
            (
                m.clone(),
                false,
                self.modal_opened_at
                    .map(|t0| t0.elapsed().as_secs_f32())
                    .unwrap_or(1.0),
            )
        } else if let Some((ref m, closed_at)) = self.closing_modal {
            (m.clone(), true, closed_at.elapsed().as_secs_f32())
        } else {
            return None;
        };
        let t = &self.theme;

        let top_anchored = matches!(modal, ActiveModal::GameConfig(_) | ActiveModal::AddGame(_));
        let card = match modal {
            ActiveModal::CreateCollection {
                name,
                from_smart_filter,
            } => div()
                .w(px(420.0))
                .p_6()
                .rounded_2xl()
                .bg(rgb(0x141724))
                .border_1()
                .border_color(t.border_strong)
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .text_base()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child(if from_smart_filter {
                            "⚡ Новая авто-коллекция"
                        } else {
                            "Новая коллекция"
                        }),
                )
                .child(
                    div()
                        .px_3p5()
                        .py_2p5()
                        .rounded_xl()
                        .bg(t.surface_high)
                        .border_1()
                        .border_color(t.primary)
                        .text_sm()
                        .text_color(if name.is_empty() {
                            t.text_secondary
                        } else {
                            t.text_primary
                        })
                        .child(if name.is_empty() {
                            "Введите название коллекции...".to_string()
                        } else {
                            format!("{name}|")
                        }),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            div()
                                .id("modal-col-cancel")
                                .px_4()
                                .py_2()
                                .rounded_xl()
                                .cursor_pointer()
                                .bg(t.surface_high)
                                .text_xs()
                                .text_color(t.text_secondary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_modal();
                                    cx.notify();
                                }))
                                .child("Отмена"),
                        )
                        .child(
                            div()
                                .id("modal-col-submit")
                                .px_4()
                                .py_2()
                                .rounded_xl()
                                .cursor_pointer()
                                .bg(t.primary)
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.on_primary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.submit_create_collection(cx);
                                }))
                                .child("Создать"),
                        ),
                ),

            ActiveModal::ConfirmDeleteCollection { id, name } => div()
                .w(px(400.0))
                .p_6()
                .rounded_2xl()
                .bg(rgb(0x141724))
                .border_1()
                .border_color(t.error_alpha(0.5))
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .text_base()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child("Удалить коллекцию?"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(t.text_secondary)
                        .child(format!(
                            "Коллекция «{name}» будет удалена. Сами игры останутся в библиотеке."
                        )),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            div()
                                .id("modal-delcol-cancel")
                                .px_4()
                                .py_2()
                                .rounded_xl()
                                .cursor_pointer()
                                .bg(t.surface_high)
                                .text_xs()
                                .text_color(t.text_primary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_modal();
                                    cx.notify();
                                }))
                                .child("Отмена"),
                        )
                        .child(
                            div()
                                .id("modal-delcol-confirm")
                                .px_4()
                                .py_2()
                                .rounded_xl()
                                .cursor_pointer()
                                .bg(t.error)
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(rgb(0x1a090d))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.close_modal();
                                    let _ = this.db.delete_collection(&id);
                                    if this.selected_collection_id.as_deref() == Some(id.as_str()) {
                                        this.selected_collection_id = None;
                                    }
                                    this.refresh_data();
                                    this.toast(format!("Коллекция «{name}» удалена"));
                                    cx.notify();
                                }))
                                .child("Удалить"),
                        ),
                ),

            ActiveModal::AddGame(form) => {
                let mut protons_row = div().flex().flex_wrap().gap_1p5();
                let is_def = form.proton_version.is_none();
                let def_t = self.pill_t("add-proton-default", is_def);
                protons_row = protons_row.child(
                    div()
                        .id("add-proton-default")
                        .px_2p5()
                        .py_1()
                        .rounded_lg()
                        .cursor_pointer()
                        .text_xs()
                        .bg(lerp_color(t.surface_high, t.primary_alpha(0.25), def_t))
                        .border_1()
                        .border_color(lerp_color(t.border_subtle, t.primary, def_t))
                        .text_color(t.text_primary)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(ActiveModal::AddGame(ref mut f)) = this.active_modal {
                                f.proton_version = None;
                            }
                            cx.notify();
                        }))
                        .child("Авто"),
                );
                for p in self.installed_protons.iter().take(10) {
                    let pname = p.name.clone();
                    let active = form.proton_version.as_deref() == Some(p.name.as_str());
                    let pt = self.pill_t(&format!("add-pr-{}", p.name), active);
                    protons_row = protons_row.child(
                        div()
                            .id(SharedString::from(format!("add-pr-{}", p.name)))
                            .px_2p5()
                            .py_1()
                            .rounded_lg()
                            .cursor_pointer()
                            .text_xs()
                            .bg(lerp_color(t.surface_high, t.primary_alpha(0.25), pt))
                            .border_1()
                            .border_color(lerp_color(t.border_subtle, t.primary, pt))
                            .text_color(t.text_primary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(ActiveModal::AddGame(ref mut f)) = this.active_modal {
                                    f.proton_version = Some(pname.clone());
                                }
                                cx.notify();
                            }))
                            .child(p.name.clone()),
                    );
                }

                div()
                    .w(px(560.0))
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(0x141724))
                    .border_1()
                    .border_color(t.border_strong)
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .child("Добавить игру"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .children(
                                [
                                    ("umu", "Proton"),
                                    ("native", "Linux Native"),
                                    ("download", "Magnet / .torrent"),
                                ]
                                .map(|(rid, lbl)| {
                                    let active = form.runner_type == rid;
                                    let pt = self.pill_t(&format!("add-run-{rid}"), active);
                                    div()
                                        .id(SharedString::from(format!("add-run-{rid}")))
                                        .px_3()
                                        .py_1p5()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(if active {
                                            gpui::FontWeight::BOLD
                                        } else {
                                            gpui::FontWeight::MEDIUM
                                        })
                                        .bg(lerp_color(t.surface_high, t.primary_alpha(0.25), pt))
                                        .border_1()
                                        .border_color(lerp_color(t.border_subtle, t.primary, pt))
                                        .text_color(t.text_primary)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(ActiveModal::AddGame(ref mut f)) =
                                                this.active_modal
                                            {
                                                if f.runner_type != rid {
                                                    f.runner_type = rid.to_string();
                                                    this.add_mode_anim_t = 0.0;
                                                }
                                                if rid == "download" {
                                                    f.focused_field = 3;
                                                } else if f.focused_field == 3 {
                                                    f.focused_field = 0;
                                                }
                                            }
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                }),
                            )
                            .when(self.add_dl_t < 0.98, |el| {
                                let gm_op = (1.0 - self.add_dl_t).clamp(0.0, 1.0);
                                let gm_t = self.pill_t("add-gamemode", form.use_gamemode);
                                el.child(
                                    div()
                                        .id("add-gamemode")
                                        .ml_auto()
                                        .opacity(gm_op)
                                        .px_3()
                                        .py_1p5()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .text_xs()
                                        .bg(lerp_color(t.surface_high, t.emerald_alpha(0.2), gm_t))
                                        .border_1()
                                        .border_color(lerp_color(t.border_subtle, t.emerald, gm_t))
                                        .text_color(t.text_primary)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(ActiveModal::AddGame(ref mut f)) =
                                                this.active_modal
                                            {
                                                f.use_gamemode = !f.use_gamemode;
                                            }
                                            cx.notify();
                                        }))
                                        .child(if form.use_gamemode {
                                            "✓ GameMode"
                                        } else {
                                            "GameMode"
                                        }),
                                )
                            }),
                    )
                    .when(self.add_dl_t > 0.01, |el| {
                        let dl_t = self.add_dl_t.clamp(0.0, 1.0);
                        el.child(
                            div()
                                .max_h(px(108.0 * dl_t))
                                .opacity(dl_t)
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .items_end()
                                        .gap_2()
                                        .child(div().flex_1().child(modal_input_row(
                                            t,
                                            "add-f-dl-uri",
                                            "Magnet-ссылка, URL или .torrent (Ctrl+V)",
                                            &form.download_uri,
                                            "magnet:?xt=urn:btih:... или путь к .torrent",
                                            form.focused_field == 3,
                                            cx.listener(|this, _, _, cx| {
                                                if let Some(ActiveModal::AddGame(ref mut f)) =
                                                    this.active_modal
                                                {
                                                    f.focused_field = 3;
                                                }
                                                cx.notify();
                                            }),
                                        )))
                                        .child(
                                            div()
                                                .id("add-pick-torrent")
                                                .px_3()
                                                .py_2p5()
                                                .rounded_xl()
                                                .cursor_pointer()
                                                .bg(t.surface_high)
                                                .border_1()
                                                .border_color(t.border_subtle)
                                                .hover(|s| s.border_color(t.primary))
                                                .text_xs()
                                                .text_color(t.text_primary)
                                                .on_click(cx.listener(|_, _, _, cx| {
                                                    let bg = cx.background_executor().clone();
                                                    cx.spawn(async move |view, cx| {
                                                        let picked = bg
                                                            .spawn(async {
                                                                modals::pick_file_native(
                                                                    "Выберите .torrent файл",
                                                                )
                                                            })
                                                            .await;
                                                        if let Some(path) = picked {
                                                            let _ = view.update(cx, |app, cx| {
                                                                if let Some(ActiveModal::AddGame(
                                                                    ref mut f,
                                                                )) = app.active_modal
                                                                {
                                                                    f.download_uri = path;
                                                                    f.focused_field = 3;
                                                                }
                                                                cx.notify();
                                                            });
                                                        }
                                                    })
                                                    .detach();
                                                }))
                                                .child("Выбрать .torrent"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.text_secondary)
                                        .child("После запуска загрузки откроется вкладка «Загрузки»."),
                                ),
                        )
                    })
                    .when(self.add_dl_t < 0.99, |el| {
                        let loc_t = (1.0 - self.add_dl_t).clamp(0.0, 1.0);
                        el.child(
                            div()
                                .max_h(px(164.0 * loc_t))
                                .opacity(loc_t)
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .gap_4()
                                .child(modal_input_row(
                                    t,
                                    "add-f-title",
                                    "Название игры",
                                    &form.title,
                                    "Введите название игры...",
                                    form.focused_field == 0,
                                    cx.listener(|this, _, _, cx| {
                                        if let Some(ActiveModal::AddGame(ref mut f)) =
                                            this.active_modal
                                        {
                                            f.focused_field = 0;
                                        }
                                        cx.notify();
                                    }),
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .items_end()
                                        .gap_2()
                                        .child(div().flex_1().child(modal_input_row(
                                            t,
                                            "add-f-exe",
                                            "Путь к .exe или бинарнику (Ctrl+V или выбрать)",
                                            &form.exe_path,
                                            "/mnt/Games/Game/game.exe",
                                            form.focused_field == 1,
                                            cx.listener(|this, _, _, cx| {
                                                if let Some(ActiveModal::AddGame(ref mut f)) =
                                                    this.active_modal
                                                {
                                                    f.focused_field = 1;
                                                }
                                                cx.notify();
                                            }),
                                        )))
                                        .child(
                                            div()
                                                .id("add-pick-exe")
                                                .px_3()
                                                .py_2p5()
                                                .rounded_xl()
                                                .cursor_pointer()
                                                .bg(t.surface_high)
                                                .border_1()
                                                .border_color(t.border_subtle)
                                                .hover(|s| s.border_color(t.primary))
                                                .text_xs()
                                                .text_color(t.text_primary)
                                                .on_click(cx.listener(|_, _, _, cx| {
                                                    let bg = cx.background_executor().clone();
                                                    cx.spawn(async move |view, cx| {
                                                        let picked = bg
                                                            .spawn(async {
                                                                modals::pick_file_native(
                                                                    "Выберите исполняемый файл игры",
                                                                )
                                                            })
                                                            .await;
                                                        if let Some(path) = picked {
                                                            let _ = view.update(cx, |app, cx| {
                                                                if let Some(ActiveModal::AddGame(
                                                                    ref mut f,
                                                                )) = app.active_modal
                                                                {
                                                                    f.exe_path = path.clone();
                                                                    if f.title.trim().is_empty() {
                                                                        if let Some(stem) =
                                                                            std::path::Path::new(&path)
                                                                                .file_stem()
                                                                                .and_then(|s| s.to_str())
                                                                        {
                                                                            f.title = stem.to_string();
                                                                        }
                                                                    }
                                                                }
                                                                cx.notify();
                                                            });
                                                        }
                                                    })
                                                    .detach();
                                                }))
                                                .child("Обзор..."),
                                        ),
                                ),
                        )
                    })
                    .when(self.add_proton_t > 0.01, |el| {
                        let pr_t = self.add_proton_t.clamp(0.0, 1.0);
                        el.child(
                            div()
                                .max_h(px(195.0 * pr_t))
                                .opacity(pr_t)
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .gap_3p5()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.text_secondary)
                                                .child("Версия Proton:"),
                                        )
                                        .child(protons_row),
                                )
                                .child(modal_input_row(
                                    t,
                                    "add-f-pfx",
                                    "Wine префикс (необязательно — создастся автоматически)",
                                    &form.wine_prefix,
                                    "Автоматический префикс",
                                    form.focused_field == 2,
                                    cx.listener(|this, _, _, cx| {
                                        if let Some(ActiveModal::AddGame(ref mut f)) =
                                            this.active_modal
                                        {
                                            f.focused_field = 2;
                                        }
                                        cx.notify();
                                    }),
                                )),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                div()
                                    .id("add-cancel")
                                    .px_4()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.surface_high)
                                    .text_xs()
                                    .text_color(t.text_secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_modal();
                                        cx.notify();
                                    }))
                                    .child("Отмена"),
                            )
                            .child(
                                div()
                                    .id("add-submit")
                                    .px_5()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.on_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.submit_add_game(cx);
                                    }))
                                    .child(if form.runner_type == "download" {
                                        "Начать загрузку"
                                    } else {
                                        "Добавить игру"
                                    }),
                            ),
                    )
            }

            ActiveModal::GameConfig(form) => {
                let mut protons_row = div().flex().flex_wrap().gap_1p5();
                let is_def = form.proton_version.is_none();
                let def_t = self.pill_t("cfg-proton-default", is_def);
                protons_row = protons_row.child(
                    div()
                        .id("cfg-proton-default")
                        .px_2p5()
                        .py_1()
                        .rounded_lg()
                        .cursor_pointer()
                        .text_xs()
                        .bg(lerp_color(t.surface_high, t.primary_alpha(0.25), def_t))
                        .border_1()
                        .border_color(lerp_color(t.border_subtle, t.primary, def_t))
                        .text_color(t.text_primary)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(ActiveModal::GameConfig(ref mut f)) = this.active_modal {
                                f.proton_version = None;
                            }
                            cx.notify();
                        }))
                        .child("Авто"),
                );
                for p in self.installed_protons.iter().take(12) {
                    let pname = p.name.clone();
                    let active = form.proton_version.as_deref() == Some(p.name.as_str());
                    let pt = self.pill_t(&format!("cfg-pr-{}", p.name), active);
                    protons_row = protons_row.child(
                        div()
                            .id(SharedString::from(format!("cfg-pr-{}", p.name)))
                            .px_2p5()
                            .py_1()
                            .rounded_lg()
                            .cursor_pointer()
                            .text_xs()
                            .bg(lerp_color(t.surface_high, t.primary_alpha(0.25), pt))
                            .border_1()
                            .border_color(lerp_color(t.border_subtle, t.primary, pt))
                            .text_color(t.text_primary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(ActiveModal::GameConfig(ref mut f)) = this.active_modal
                                {
                                    f.proton_version = Some(pname.clone());
                                }
                                cx.notify();
                            }))
                            .child(p.name.clone()),
                    );
                }

                div()
                    .w(px(620.0))
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(0x141724))
                    .border_1()
                    .border_color(t.border_strong)
                    .flex()
                    .flex_col()
                    .gap_3p5()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .child(format!("Настройки запуска — {}", form.game_title)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                div()
                                    .id("cfg-gamemode")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(if form.use_gamemode {
                                        t.emerald_alpha(0.2)
                                    } else {
                                        t.surface_high
                                    })
                                    .border_1()
                                    .border_color(if form.use_gamemode {
                                        t.emerald
                                    } else {
                                        t.border_subtle
                                    })
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(ActiveModal::GameConfig(ref mut f)) =
                                            this.active_modal
                                        {
                                            f.use_gamemode = !f.use_gamemode;
                                        }
                                        cx.notify();
                                    }))
                                    .child(if form.use_gamemode {
                                        "✓ GameMode"
                                    } else {
                                        "GameMode"
                                    }),
                            )
                            .child(
                                div()
                                    .id("cfg-wayland")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(if form.use_wayland {
                                        t.primary_alpha(0.25)
                                    } else {
                                        t.surface_high
                                    })
                                    .border_1()
                                    .border_color(if form.use_wayland {
                                        t.primary
                                    } else {
                                        t.border_subtle
                                    })
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(ActiveModal::GameConfig(ref mut f)) =
                                            this.active_modal
                                        {
                                            f.use_wayland = !f.use_wayland;
                                        }
                                        cx.notify();
                                    }))
                                    .child(if form.use_wayland {
                                        "✓ PROTON_ENABLE_WAYLAND"
                                    } else {
                                        "PROTON_ENABLE_WAYLAND"
                                    }),
                            )
                            .child(
                                div()
                                    .id("cfg-gamescope")
                                    .px_3()
                                    .py_1p5()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .text_xs()
                                    .bg(if form.gamescope_enabled {
                                        t.primary_alpha(0.25)
                                    } else {
                                        t.surface_high
                                    })
                                    .border_1()
                                    .border_color(if form.gamescope_enabled {
                                        t.primary
                                    } else {
                                        t.border_subtle
                                    })
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(ActiveModal::GameConfig(ref mut f)) =
                                            this.active_modal
                                        {
                                            f.gamescope_enabled = !f.gamescope_enabled;
                                        }
                                        cx.notify();
                                    }))
                                    .child(if form.gamescope_enabled {
                                        format!("✓ Gamescope ({}x{})", form.gamescope_w, form.gamescope_h)
                                    } else {
                                        "Gamescope".to_string()
                                    }),
                            ),
                    )
                    .when(self.gamescope_anim_t > 0.01, |el| {
                        let gs_t = self.gamescope_anim_t;
                        let res_presets: [(u32, u32, &str); 5] = [
                            (1280, 720, "720p"),
                            (1920, 1080, "1080p"),
                            (2560, 1440, "1440p"),
                            (3440, 1440, "3440×1440"),
                            (3840, 2160, "4K"),
                        ];
                        let fps_presets: [(u32, &str); 6] = [
                            (0, "Без лимита"),
                            (60, "60"),
                            (120, "120"),
                            (144, "144"),
                            (165, "165"),
                            (240, "240"),
                        ];
                        el.child(
                            div()
                                .overflow_hidden()
                                .max_h(px(gs_t * 175.0))
                                .opacity(gs_t)
                                .child(
                                    div()
                                        .relative()
                                        .top(px((1.0 - gs_t) * -8.0))
                                        .p_3p5()
                                        .rounded_xl()
                                        .bg(rgba(0x00000038))
                                        .border_1()
                                        .border_color(t.primary_alpha(0.35))
                                        .flex()
                                        .flex_col()
                                        .gap_2p5()
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.text_secondary)
                                                .child("Разрешение:"),
                                        )
                                        .children(res_presets.into_iter().map(|(w, h, lbl)| {
                                            let active = form.gamescope_w == w && form.gamescope_h == h;
                                            div()
                                                .id(SharedString::from(format!("gs-res-{lbl}")))
                                                .px_2p5()
                                                .py_1()
                                                .rounded_lg()
                                                .cursor_pointer()
                                                .text_xs()
                                                .bg(if active {
                                                    t.primary_alpha(0.28)
                                                } else {
                                                    t.surface_high
                                                })
                                                .border_1()
                                                .border_color(if active {
                                                    t.primary
                                                } else {
                                                    t.border_subtle
                                                })
                                                .text_color(t.text_primary)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(ActiveModal::GameConfig(ref mut f)) =
                                                        this.active_modal
                                                    {
                                                        f.gamescope_w = w;
                                                        f.gamescope_h = h;
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(lbl)
                                        })),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.text_secondary)
                                                .child("Лимит FPS:"),
                                        )
                                        .children(fps_presets.into_iter().map(|(fps, lbl)| {
                                            let active = form.gamescope_fps == fps;
                                            div()
                                                .id(SharedString::from(format!("gs-fps-{fps}")))
                                                .px_2p5()
                                                .py_1()
                                                .rounded_lg()
                                                .cursor_pointer()
                                                .text_xs()
                                                .bg(if active {
                                                    t.primary_alpha(0.28)
                                                } else {
                                                    t.surface_high
                                                })
                                                .border_1()
                                                .border_color(if active {
                                                    t.primary
                                                } else {
                                                    t.border_subtle
                                                })
                                                .text_color(t.text_primary)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    if let Some(ActiveModal::GameConfig(ref mut f)) =
                                                        this.active_modal
                                                    {
                                                        f.gamescope_fps = fps;
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(lbl)
                                        })),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("gs-fsr")
                                                .px_2p5()
                                                .py_1()
                                                .rounded_lg()
                                                .cursor_pointer()
                                                .text_xs()
                                                .bg(if form.gamescope_fsr {
                                                    t.emerald_alpha(0.22)
                                                } else {
                                                    t.surface_high
                                                })
                                                .border_1()
                                                .border_color(if form.gamescope_fsr {
                                                    t.emerald
                                                } else {
                                                    t.border_subtle
                                                })
                                                .text_color(t.text_primary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if let Some(ActiveModal::GameConfig(ref mut f)) =
                                                        this.active_modal
                                                    {
                                                        f.gamescope_fsr = !f.gamescope_fsr;
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(if form.gamescope_fsr { "✓ FSR" } else { "FSR" }),
                                        )
                                        .child(
                                            div()
                                                .id("gs-hdr")
                                                .px_2p5()
                                                .py_1()
                                                .rounded_lg()
                                                .cursor_pointer()
                                                .text_xs()
                                                .bg(if form.gamescope_hdr {
                                                    t.emerald_alpha(0.22)
                                                } else {
                                                    t.surface_high
                                                })
                                                .border_1()
                                                .border_color(if form.gamescope_hdr {
                                                    t.emerald
                                                } else {
                                                    t.border_subtle
                                                })
                                                .text_color(t.text_primary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if let Some(ActiveModal::GameConfig(ref mut f)) =
                                                        this.active_modal
                                                    {
                                                        f.gamescope_hdr = !f.gamescope_hdr;
                                                    }
                                                    cx.notify();
                                                }))
                                                .child(if form.gamescope_hdr { "✓ HDR" } else { "HDR" }),
                                        ),
                                ),
                                ),
                        )
                    })
                    .when(form.runner_type != "steam", |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.text_secondary)
                                        .child("Версия Proton / Wine:"),
                                )
                                .child(protons_row),
                        )
                        .child(modal_input_row(
                            t,
                            "cfg-f-exe",
                            "Исполняемый файл",
                            &form.exe_path,
                            "/mnt/Games/.../game.exe",
                            form.focused_field == 1,
                            cx.listener(|this, _, _, cx| {
                                if let Some(ActiveModal::GameConfig(ref mut f)) = this.active_modal
                                {
                                    f.focused_field = 1;
                                }
                                cx.notify();
                            }),
                        ))
                        .child(modal_input_row(
                            t,
                            "cfg-f-pfx",
                            "Wine префикс",
                            &form.wine_prefix,
                            "~/.local/share/yoru/prefixes/...",
                            form.focused_field == 2,
                            cx.listener(|this, _, _, cx| {
                                if let Some(ActiveModal::GameConfig(ref mut f)) = this.active_modal
                                {
                                    f.focused_field = 2;
                                }
                                cx.notify();
                            }),
                        ))
                    })
                    .child(modal_input_row(
                        t,
                        "cfg-f-env",
                        "Переменные окружения (KEY=VAL; KEY2=VAL2)",
                        &form.env_vars_str,
                        "MANGOHUD=1; DXVK_ASYNC=1",
                        form.focused_field == 3,
                        cx.listener(|this, _, _, cx| {
                            if let Some(ActiveModal::GameConfig(ref mut f)) = this.active_modal {
                                f.focused_field = 3;
                            }
                            cx.notify();
                        }),
                    ))
                    .child(modal_input_row(
                        t,
                        "cfg-f-dll",
                        "WINEDLLOVERRIDES (dll=n,b; ...)",
                        &form.dll_overrides_str,
                        "dinput8=n,b; version=n,b",
                        form.focused_field == 4,
                        cx.listener(|this, _, _, cx| {
                            if let Some(ActiveModal::GameConfig(ref mut f)) = this.active_modal {
                                f.focused_field = 4;
                            }
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                div()
                                    .id("cfg-cancel")
                                    .px_4()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.surface_high)
                                    .text_xs()
                                    .text_color(t.text_secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_modal();
                                        cx.notify();
                                    }))
                                    .child("Отмена"),
                            )
                            .child(
                                div()
                                    .id("cfg-submit")
                                    .px_5()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.on_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.submit_game_config(cx);
                                    }))
                                    .child("Сохранить"),
                            ),
                    )
            }

            ActiveModal::AddGamesToCollection {
                col_id,
                col_name,
                query,
            } => {
                let q = query.trim().to_lowercase();
                let mut rows = div().flex().flex_col().gap_1p5();
                for g in self
                    .games
                    .iter()
                    .filter(|g| !g.is_hidden)
                    .filter(|g| q.is_empty() || g.title.to_lowercase().contains(&q))
                    .take(40)
                {
                    let in_col = g.collections.contains(&col_id);
                    let gid = g.id.clone();
                    let cid = col_id.clone();
                    rows = rows.child(
                        div()
                            .id(SharedString::from(format!("pick-g-{}", g.id)))
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(if in_col {
                                t.primary_alpha(0.22)
                            } else {
                                t.surface_high
                            })
                            .border_1()
                            .border_color(if in_col { t.primary } else { t.border_subtle })
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .text_color(t.text_primary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let _ = this.db.toggle_game_collection(&gid, &cid);
                                this.refresh_data();
                                cx.notify();
                            }))
                            .child(g.title.clone())
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(if in_col { t.primary } else { t.text_secondary })
                                    .child(if in_col { "✓ В коллекции" } else { "+ Добавить" }),
                            ),
                    );
                }

                div()
                    .w(px(520.0))
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(0x141724))
                    .border_1()
                    .border_color(t.border_strong)
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .child(format!("Добавить игры в «{col_name}»")),
                    )
                    .child(
                        div()
                            .px_3p5()
                            .py_2()
                            .rounded_xl()
                            .bg(t.surface_high)
                            .border_1()
                            .border_color(t.primary)
                            .text_xs()
                            .text_color(if query.is_empty() {
                                t.text_secondary
                            } else {
                                t.text_primary
                            })
                            .child(if query.is_empty() {
                                "Поиск игры по названию...|".to_string()
                            } else {
                                format!("{query}|")
                            }),
                    )
                    .child(
                        div()
                            .id("pick-games-scroll")
                            .max_h(px(360.0))
                            .overflow_y_scroll()
                            .child(rows),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .child(
                                div()
                                    .id("pick-games-done")
                                    .px_5()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.on_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_modal();
                                        cx.notify();
                                    }))
                                    .child("Готово"),
                            ),
                    )
            }

            ActiveModal::Roulette(rs) => {
                let elapsed = rs.started_at.elapsed().as_secs_f32();
                let prog = (elapsed / rs.duration_secs).clamp(0.0, 1.0);
                // Smooth quartic ease-out deceleration (real case-opening feel!)
                let ease = 1.0 - (1.0 - prog).powi(4);
                let finished = prog >= 1.0;

                let card_w = 132.0_f32;
                let card_h = 198.0_f32;
                let gap = 12.0_f32;
                let step = card_w + gap;
                let viewport_w = 720.0_f32;
                let target_x = rs.winner_index as f32 * step + card_w * 0.5 - viewport_w * 0.5;
                let cur_x = ease * target_x;

                let winner = rs.strip.get(rs.winner_index).cloned();
                let mut strip_row = div()
                    .flex()
                    .items_center()
                    .gap(px(gap))
                    .ml(px(-cur_x));
                for (i, g) in rs.strip.iter().enumerate() {
                    let is_win = finished && i == rs.winner_index;
                    let cover = art_cache::resolve_local_cover(g);
                    let is_mc = g.id == "prism-minecraft";
                    let mut c = div()
                        .w(px(card_w))
                        .h(px(card_h))
                        .flex_shrink_0()
                        .rounded_2xl()
                        .overflow_hidden()
                        .relative()
                        .bg(t.surface_container)
                        .border_2()
                        .border_color(if is_win {
                            t.primary
                        } else {
                            t.border_subtle
                        });
                    if let Some(p) = cover {
                        c = c.child(
                            img(p)
                                .w_full()
                                .h_full()
                                .rounded_2xl()
                                .object_fit(gpui::ObjectFit::Cover),
                        );
                    } else if is_mc {
                        c = c.child(
                            img(self.sprites.mc_poster.clone())
                                .w_full()
                                .h_full()
                                .rounded_2xl()
                                .object_fit(gpui::ObjectFit::Cover),
                        );
                    }
                    c = c.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .px_2()
                            .py_1p5()
                            .bg(rgba(0x090a0fcc))
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .truncate()
                            .child(g.title.clone()),
                    );
                    strip_row = strip_row.child(c);
                }

                div()
                    .w(px(768.0))
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(0x141724))
                    .border_1()
                    .border_color(t.border_strong)
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child(
                                        svg()
                                            .path("icons/dices.svg")
                                            .size(px(18.0))
                                            .text_color(t.primary),
                                    )
                                    .child("Игровая рулетка"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.text_secondary)
                                    .child(if finished {
                                        winner
                                            .as_ref()
                                            .map(|w| format!("Выпало: {}", w.title))
                                            .unwrap_or_default()
                                    } else {
                                        "Выбираем во что поиграть...".to_string()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .relative()
                            .w(px(viewport_w))
                            .h(px(card_h + 24.0))
                            .rounded_2xl()
                            .overflow_hidden()
                            .bg(rgba(0x090a0fb0))
                            .border_1()
                            .border_color(t.border_subtle)
                            .flex()
                            .items_center()
                            .child(strip_row)
                            // Center golden pointer line
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(px(viewport_w * 0.5 - 1.5))
                                    .w(px(3.0))
                                    .bg(t.primary),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .id("roulette-respin")
                                    .px_4()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.surface_high)
                                    .border_1()
                                    .border_color(t.border_subtle)
                                    .text_xs()
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.spin_roulette(cx);
                                    }))
                                    .child("Крутить ещё"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .when_some(
                                        winner.filter(|_| finished),
                                        |el, w_game| {
                                            let w_open = w_game.clone();
                                            let w_play = w_game.clone();
                                            el.child(
                                                div()
                                                    .id("roulette-open")
                                                    .px_4()
                                                    .py_2()
                                                    .rounded_xl()
                                                    .cursor_pointer()
                                                    .bg(t.surface_high)
                                                    .border_1()
                                                    .border_color(t.primary_alpha(0.5))
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.text_primary)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.close_modal();
                                                        this.open_game(&w_open, cx);
                                                    }))
                                                    .child("Открыть карточку"),
                                            )
                                            .child(
                                                div()
                                                    .id("roulette-play")
                                                    .px_5()
                                                    .py_2()
                                                    .rounded_xl()
                                                    .cursor_pointer()
                                                    .bg(t.primary)
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.on_primary)
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.close_modal();
                                                        this.launch_game(&w_play, cx);
                                                    }))
                                                    .child("▶ Играть сейчас"),
                                            )
                                        },
                                    )
                                    .child(
                                        div()
                                            .id("roulette-close")
                                            .px_4()
                                            .py_2()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .bg(t.surface_high)
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.close_modal();
                                                cx.notify();
                                            }))
                                            .child("Закрыть"),
                                    ),
                            ),
                    )
            }

            ActiveModal::DebugLog(ls) => {
                let gid_ref = ls.game_id.clone();
                let copy_text = ls.lines.join("\n");
                let log_file_path = ls.log_path.to_string_lossy().to_string();
                let mut log_lines_div = div().flex().flex_col().gap_0p5();
                if ls.lines.is_empty() {
                    log_lines_div = log_lines_div.child(
                        div()
                            .text_xs()
                            .text_color(t.text_secondary)
                            .child("Лог пока пуст. Запусти игру через кнопку «Дебаг» (PROTON_LOG=1), чтобы записать диагностику."),
                    );
                } else {
                    for line in &ls.lines {
                        let is_err = line.to_ascii_lowercase().contains("err")
                            || line.to_ascii_lowercase().contains("fail");
                        log_lines_div = log_lines_div.child(
                            div()
                                .text_xs()
                                .text_color(if is_err {
                                    rgb(0xfca5a5).into()
                                } else {
                                    t.text_secondary
                                })
                                .child(line.clone()),
                        );
                    }
                }

                div()
                    .w(px(740.0))
                    .p_6()
                    .rounded_2xl()
                    .bg(rgb(0x141724))
                    .border_1()
                    .border_color(t.border_strong)
                    .flex()
                    .flex_col()
                    .gap_3p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child(
                                        svg()
                                            .path("icons/terminal.svg")
                                            .size(px(16.0))
                                            .text_color(t.primary),
                                    )
                                    .child(format!("Логи запуска — {}", ls.game_title)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.text_secondary)
                                    .truncate()
                                    .max_w(px(300.0))
                                    .child(log_file_path.clone()),
                            ),
                    )
                    .when_some(ls.diagnosis.clone(), |el, (title, hint)| {
                        el.child(
                            div()
                                .p_3p5()
                                .rounded_xl()
                                .bg(t.error_alpha(0.16))
                                .border_1()
                                .border_color(t.error_alpha(0.45))
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(rgb(0xfca5a5))
                                        .child(format!("Crash Doctor: {title}")),
                                )
                                .child(div().text_xs().text_color(t.text_primary).child(hint)),
                        )
                    })
                    .child(
                        div()
                            .id("dbg-log-scroll")
                            .h(px(340.0))
                            .p_3()
                            .rounded_xl()
                            .bg(rgba(0x07080de6))
                            .border_1()
                            .border_color(t.border_subtle)
                            .overflow_y_scroll()
                            .child(log_lines_div),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("dbg-refresh")
                                            .px_3()
                                            .py_2()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .bg(t.surface_high)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .text_xs()
                                            .text_color(t.text_primary)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(g) = this
                                                    .games
                                                    .iter()
                                                    .find(|x| x.id == gid_ref)
                                                    .cloned()
                                                {
                                                    this.active_modal = Some(ActiveModal::DebugLog(
                                                        debug_logs::load_game_log(&g),
                                                    ));
                                                }
                                                cx.notify();
                                            }))
                                            .child("Обновить"),
                                    )
                                    .child(
                                        div()
                                            .id("dbg-copy")
                                            .px_3()
                                            .py_2()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .bg(t.surface_high)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .text_xs()
                                            .text_color(t.text_primary)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                                    copy_text.clone(),
                                                ));
                                                this.toast("Лог скопирован в буфер обмена");
                                                cx.notify();
                                            }))
                                            .child("Копировать"),
                                    )
                                    .child(
                                        div()
                                            .id("dbg-open-file")
                                            .px_3()
                                            .py_2()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .bg(t.surface_high)
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .text_xs()
                                            .text_color(t.text_primary)
                                            .on_click(cx.listener(move |_, _, _, _| {
                                                open_external_url(&log_file_path);
                                            }))
                                            .child("Открыть файл"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("dbg-close")
                                    .px_4()
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .bg(t.primary)
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.on_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_modal();
                                        cx.notify();
                                    }))
                                    .child("Закрыть"),
                            ),
                    )
            }
        };

        let (m_ease, m_slide_y) = if is_closing {
            let p = (m_elapsed / 0.20).clamp(0.0, 1.0);
            let inv = 1.0 - p;
            let ease = inv * inv;
            (ease, p * 14.0)
        } else {
            let p = (m_elapsed / 0.24).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - p).powi(3);
            (ease, (1.0 - ease) * 18.0)
        };

        let mut backdrop = div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x06070cb8))
            .opacity(m_ease)
            .flex()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.close_modal();
                    cx.notify();
                }),
            );
        if top_anchored {
            backdrop = backdrop.items_start().pt(px(110.0));
        } else {
            backdrop = backdrop.items_center();
        }
        Some(
            backdrop
                .child(
                    div()
                        .relative()
                        .top(px(m_slide_y))
                        .opacity(m_ease)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| {
                            cx.stop_propagation();
                        })
                        .child(card),
                )
                .into_any_element(),
        )
    }
}

fn modal_input_row(
    t: &YoruTheme,
    id: &'static str,
    label: &'static str,
    value: &str,
    placeholder: &'static str,
    focused: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    ui::labeled_input(t, id, label, value, placeholder, focused, false, on_click)
}

impl Render for YoruApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.step_animations(window, cx);

        let t = &self.theme;
        let selected_game = self
            .selected_game_id
            .as_deref()
            .and_then(|id| self.games.iter().find(|g| g.id == id))
            .cloned();

        let active_toast = self
            .status_toast
            .as_ref()
            .filter(|(_, until)| Instant::now() < *until)
            .map(|(msg, _)| msg.clone());

        let main_content = match self.section {
            NavSection::Library => {
                if let Some(g) = selected_game {
                    self.render_game_detail(g, cx).into_any_element()
                } else {
                    self.render_library(cx).into_any_element()
                }
            }
            NavSection::Stats => self.render_stats(cx).into_any_element(),
            NavSection::Downloads => self.render_downloads(cx).into_any_element(),
            NavSection::Tools => self.render_tools(cx).into_any_element(),
            NavSection::Settings => self.render_settings_page(cx).into_any_element(),
        };

        // Smooth ease-out cubic page entrance animation
        let ease = 1.0 - (1.0 - self.page_enter_t).powi(3);
        let slide_y = (1.0 - ease) * 14.0;

        let amb_op_a = self.ambient_op_a;
        let amb_op_b = self.ambient_op_b;
        let base_op = (1.0 - (amb_op_a + amb_op_b).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let amb_base = self.ambient_base_img.clone();
        let amb_a = self.ambient_img_a.clone();
        let amb_b = self.ambient_img_b.clone();

        let mut root = div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.last_activity_at = Instant::now();
                    let mut changed = false;
                    if this.ctx_menu.is_some() {
                        this.ctx_menu = None;
                        changed = true;
                    }
                    if this.show_sort_menu {
                        this.show_sort_menu = false;
                        changed = true;
                    }
                    if changed {
                        cx.notify();
                    }
                }),
            )
            .size_full()
            .flex()
            .relative()
            .bg(t.surface_dim)
            .text_color(t.text_primary)
            // Silky-smooth 640x360 radial ambient bubbles:
            // Default top-left/bottom-right iNiR glow fades out as game ambient fades in (taking over top-left too!)
            .when(base_op > 0.004, |el| {
                el.child(
                    div().absolute().inset_0().opacity(base_op).child(
                        img(amb_base)
                            .size_full()
                            .object_fit(gpui::ObjectFit::Fill),
                    ),
                )
            })
            .when_some(amb_a.filter(|_| amb_op_a > 0.004), |el, tex| {
                el.child(
                    div().absolute().inset_0().opacity(amb_op_a).child(
                        img(tex)
                            .size_full()
                            .object_fit(gpui::ObjectFit::Fill),
                    ),
                )
            })
            .when_some(amb_b.filter(|_| amb_op_b > 0.004), |el, tex| {
                el.child(
                    div().absolute().inset_0().opacity(amb_op_b).child(
                        img(tex)
                            .size_full()
                            .object_fit(gpui::ObjectFit::Fill),
                    ),
                )
            })
            // 240Hz GPU Vector Seasonal Particles (Snow / Sakura / Maple Leaves / Fireflies)
            .when(self.running_ids.is_empty(), |el| {
                let season = vibe::resolve_season(&self.settings.seasonal_effect);
                if season != vibe::SeasonKind::Off {
                    let t_sec = self.started_at.elapsed().as_secs_f32();
                    el.child(vibe::render_seasonal_canvas(season, t_sec))
                } else {
                    el
                }
            })
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .relative()
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_1()
                            .size_full()
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .pt(px(slide_y))
                            .opacity(ease)
                            .child(main_content),
                    ),
            )
            .when(
                self.settings.audio_wave_enabled && self.running_ids.is_empty(),
                |el| {
                    el.child(vibe::render_bezier_audio_wave(
                        self.audio_bands.clone(),
                        self.started_at.elapsed().as_secs_f32(),
                        &self.theme,
                    ))
                },
            );

        // Yoru Wrapped summary modal (240Hz smooth open/close)
        if self.wrapped_open || self.wrapped_anim_t > 0.01 {
            let wt = self.wrapped_anim_t.clamp(0.0, 1.0);
            let w_slide = (1.0 - wt) * 14.0;
            let total_sec: i64 = self.games.iter().map(|g| g.total_playtime_sec).sum();
            let mut top5: Vec<_> = self.games.iter().filter(|g| g.total_playtime_sec > 0).collect();
            top5.sort_by(|a, b| b.total_playtime_sec.cmp(&a.total_playtime_sec));
            let top5: Vec<(String, String)> = top5
                .into_iter()
                .take(5)
                .map(|g| (g.title.clone(), format_playtime(g.total_playtime_sec)))
                .collect();
            let sess_cnt = self
                .global_stats
                .as_ref()
                .map(|s| s.total_sessions)
                .unwrap_or(0);
            root = root.child(
                div()
                    .id("wrapped-backdrop")
                    .absolute()
                    .inset_0()
                    .opacity(wt)
                    .bg(rgba(0x05060ccc))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.wrapped_open = false;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(520.0))
                            .mt(px(w_slide))
                            .p_6()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.primary_alpha(0.45))
                            .flex()
                            .flex_col()
                            .gap_4()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .text_xl()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.text_primary)
                                            .child(
                                                svg()
                                                    .path("icons/sparkles.svg")
                                                    .size(px(20.0))
                                                    .text_color(t.primary),
                                            )
                                            .child("Yoru Wrapped"),
                                    )
                                    .child(
                                        div()
                                            .id("wrapped-close")
                                            .px_3()
                                            .py_1()
                                            .rounded_lg()
                                            .cursor_pointer()
                                            .bg(rgba(0xffffff12))
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.wrapped_open = false;
                                                cx.notify();
                                            }))
                                            .child("Закрыть"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex_1()
                                            .p_4()
                                            .rounded_xl()
                                            .bg(rgba(0x00000040))
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(div().text_xs().text_color(t.text_secondary).child("Всего наиграно"))
                                            .child(
                                                div()
                                                    .text_xl()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.primary)
                                                    .child(format_playtime(total_sec)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .p_4()
                                            .rounded_xl()
                                            .bg(rgba(0x00000040))
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(div().text_xs().text_color(t.text_secondary).child("Игр / Сессий"))
                                            .child(
                                                div()
                                                    .text_xl()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.text_primary)
                                                    .child(format!("{} / {}", self.games.len(), sess_cnt)),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(t.text_secondary)
                                            .child("ТОП-5 ИГР"),
                                    )
                                    .children(top5.into_iter().enumerate().map(|(i, (title, pt))| {
                                        div()
                                            .px_3p5()
                                            .py_2()
                                            .rounded_xl()
                                            .bg(rgba(0x00000038))
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::MEDIUM)
                                                    .text_color(t.text_primary)
                                                    .child(format!("{}. {title}", i + 1)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.primary)
                                                    .child(pt),
                                            )
                                    })),
                            ),
                    ),
            );
        }

        // Card Right-Click Context Menu
        if let Some((ref cid, mx, my)) = self.ctx_menu.clone() {
            if let Some(cg) = self.games.iter().find(|g| &g.id == cid).cloned() {
                let g_play = cg.clone();
                let gid_pin = cg.id.clone();
                let gid_hide = cg.id.clone();
                let gid_del = cg.id.clone();
                let pin_lbl = if cg.is_pinned { "Открепить" } else { "Закрепить" };
                let hide_lbl = if cg.is_hidden { "Показать" } else { "Скрыть" };

                let manual_cols: Vec<_> = self
                    .collections
                    .iter()
                    .filter(|c| c.filter_json.is_none())
                    .cloned()
                    .collect();
                let vp = window.viewport_size();
                let max_x = (f32::from(vp.width) - 224.0).max(20.0);
                let max_y = (f32::from(vp.height) - 260.0).max(20.0);
                let ctx_t = self.ctx_menu_anim_t.clamp(0.0, 1.0);
                let mut menu_box = div()
                    .absolute()
                    .left(px(mx.clamp(8.0, max_x)))
                    .top(px(my.clamp(8.0, max_y) - (1.0 - ctx_t) * 6.0))
                    .opacity(ctx_t)
                    .w(px(212.0))
                    .p_2()
                    .rounded_2xl()
                    .bg(rgb(0x181b28))
                    .border_1()
                    .border_color(t.border_strong)
                    .flex()
                    .flex_col()
                    .gap_1()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                        cx.stop_propagation();
                    })
                    .child(
                        div()
                            .id("ctx-play")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.primary)
                            .hover(|s| s.bg(t.primary_alpha(0.18)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                this.launch_game(&g_play, cx);
                            }))
                            .child("▶ Играть"),
                    )
                    .child(
                        div()
                            .id("ctx-pin")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(t.text_primary)
                            .hover(|s| s.bg(t.surface_high))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                let _ = this.db.toggle_pin(&gid_pin);
                                this.refresh_data();
                                cx.notify();
                            }))
                            .child(pin_lbl),
                    )
                    .child(
                        div()
                            .id("ctx-hide")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .text_xs()
                            .text_color(t.text_primary)
                            .hover(|s| s.bg(t.surface_high))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.ctx_menu = None;
                                let _ = this.db.toggle_hide(&gid_hide);
                                this.refresh_data();
                                cx.notify();
                            }))
                            .child(hide_lbl),
                    );
                if !manual_cols.is_empty() {
                    menu_box = menu_box.child(
                        div()
                            .my_1()
                            .h(px(1.0))
                            .w_full()
                            .bg(t.border_subtle),
                    );
                    for col in manual_cols.into_iter().take(6) {
                        let in_col = cg.collections.contains(&col.id);
                        let gid_c = cg.id.clone();
                        let col_id = col.id.clone();
                        let col_name = col.name.clone();
                        menu_box = menu_box.child(
                            div()
                                .id(SharedString::from(format!("ctx-col-{}", col.id)))
                                .px_3()
                                .py_1p5()
                                .rounded_xl()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(if in_col { t.primary } else { t.text_secondary })
                                .hover(|s| s.bg(t.surface_high).text_color(t.text_primary))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.ctx_menu = None;
                                    let _ = this.db.toggle_game_collection(&gid_c, &col_id);
                                    this.refresh_data();
                                    this.toast(if in_col {
                                        format!("Убрано из «{col_name}»")
                                    } else {
                                        format!("Добавлено в «{col_name}»")
                                    });
                                    cx.notify();
                                }))
                                .child(format!("{} # {}", if in_col { "✓" } else { "+" }, col.name)),
                        );
                    }
                }
                menu_box = menu_box.child(
                    div()
                        .id("ctx-del")
                        .px_3()
                        .py_2()
                        .rounded_xl()
                        .cursor_pointer()
                        .text_xs()
                        .text_color(t.error)
                        .hover(|s| s.bg(t.error_alpha(0.18)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.ctx_menu = None;
                            let _ = this.db.delete_game(&gid_del);
                            this.refresh_data();
                            this.toast("Игра удалена из библиотеки");
                            cx.notify();
                        }))
                        .child("Удалить"),
                );
                root = root.child(menu_box);
            }
        }

        if let Some(modal_el) = self.render_active_modal(cx) {
            root = root.child(modal_el);
        }

        if let Some(ref dvd) = self.dvd_screensaver {
            root = root.child(vibe::render_dvd_overlay(
                dvd,
                &self.theme,
                cx.listener(|this, _, _, cx| {
                    this.dvd_screensaver = None;
                    this.last_activity_at = Instant::now();
                    cx.notify();
                }),
            ));
        }

        if let Some(msg) = active_toast {
            root = root.child(
                div()
                    .absolute()
                    .bottom_6()
                    .right_6()
                    .px_4()
                    .py_3()
                    .rounded_2xl()
                    .bg(rgb(0x181b28))
                    .border_1()
                    .border_color(t.primary_alpha(0.55))
                    .text_xs()
                    .text_color(t.text_primary)
                    .child(msg),
            );
        }

        // Living Full-Window Roaming Cat Overlay (click-through everywhere outside cat's own 124x104 box!)
        if self.mascot_enabled {
            let music_energy: f32 = if self.audio_bands.is_empty() {
                0.0
            } else {
                self.audio_bands.iter().take(6).sum::<f32>() / 6.0
            };
            let snap = CatRenderSnap {
                time_sec: self.started_at.elapsed().as_secs_f32(),
                facing: self.cat.facing,
                walk_cycle: self.cat.walk_cycle,
                squash_x: self.cat.squash_x,
                squash_y: self.cat.squash_y,
                pet_t: self.cat.pet_t,
                music_energy,
                in_roulette: matches!(self.active_modal, Some(ActiveModal::Roulette(_))),
                action: self.cat.action.clone(),
                hearts: self.cat.hearts.clone(),
                accent: t.primary,
            };
            let active_bubble = if self.mascot_bubbles {
                self.cat.bubble.as_ref().map(|(txt, _)| txt.clone())
            } else {
                None
            };
            let mut cat_el = div()
                .id("yoru-roaming-cat")
                .absolute()
                .left(px(self.cat.x - 62.0))
                .top(px(self.cat.y - 96.0))
                .cursor_grab()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                        let mx = f32::from(ev.position.x);
                        let my = f32::from(ev.position.y);
                        this.cat.start_press(mx, my);
                        cx.stop_propagation();
                    }),
                )
                .on_mouse_move(cx.listener(|this, ev: &gpui::MouseMoveEvent, _, cx| {
                    if !this.cat.grabbed {
                        let mx = f32::from(ev.position.x);
                        let my = f32::from(ev.position.y);
                        let dist =
                            ((mx - this.cat.last_mx).powi(2) + (my - this.cat.last_my).powi(2)).sqrt();
                        if dist > 1.5 {
                            let now_s = this.started_at.elapsed().as_secs_f32();
                            this.cat.on_pet_rub(now_s, dist);
                            cx.notify();
                        }
                    }
                }))
                .child(render_world_cat(snap));

            if let Some(bubble) = active_bubble {
                cat_el = cat_el.child(
                    div()
                        .absolute()
                        .top(px(-22.0))
                        .left(px(8.0))
                        .px_2p5()
                        .py(px(3.0))
                        .rounded_full()
                        .bg(rgba(0x141724e8))
                        .border_1()
                        .border_color(t.primary_alpha(0.45))
                        .text_xs()
                        .text_color(t.text_primary)
                        .whitespace_nowrap()
                        .child(bubble),
                );
            }

            root = root
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        if this.cat.press_origin.is_some() || this.cat.grabbed {
                            let vp = window.viewport_size();
                            let vp_w = f32::from(vp.width);
                            let vp_h = f32::from(vp.height);
                            let was_click = this.cat.end_press(vp_h);
                            if was_click {
                                this.pet_mascot(vp_w, vp_h, cx);
                            }
                            cx.notify();
                        }
                    }),
                )
                .child(cat_el);
        }

        root
    }
}

fn compute_logo_box(path: &std::path::Path, max_h: f32, max_w: f32) -> (f32, f32) {
    if let Ok((w, h)) = image::image_dimensions(path) {
        if w > 0 && h > 0 {
            let ar = w as f32 / h as f32;
            let mut draw_h = max_h;
            let mut draw_w = draw_h * ar;
            if draw_w > max_w {
                draw_w = max_w;
                draw_h = (draw_w / ar).max(28.0);
            }
            return (draw_w, draw_h);
        }
    }
    (360.0, max_h)
}

fn bake_radial_bubbles_image(
    bubbles: &[(f32, f32, f32, f32, f32, f32, f32, f32)],
) -> Arc<gpui::RenderImage> {
    const W: u32 = 640;
    const H: u32 = 360;
    let mut buf = image::RgbaImage::new(W, H);
    for py in 0..H {
        let v = (py as f32 + 0.5) / H as f32;
        for px_i in 0..W {
            let u = (px_i as f32 + 0.5) / W as f32;
            let mut out_r = 0.0_f32;
            let mut out_g = 0.0_f32;
            let mut out_b = 0.0_f32;
            let mut out_a = 0.0_f32;

            for &(cx, cy, rx, ry, r, g, b, peak_a) in bubbles {
                let dx = (u - cx) / rx;
                let dy = (v - cy) / ry;
                let d2 = dx * dx + dy * dy;
                if d2 >= 1.0 {
                    continue;
                }
                let t = 1.0 - d2.sqrt();
                // Ultra-smooth quintic smootherstep radial falloff (C2 continuous, zero creases)
                let s = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
                let a = peak_a * s;
                if a <= 0.00005 {
                    continue;
                }
                let inv = 1.0 - a;
                out_r = r * a + out_r * inv;
                out_g = g * a + out_g * inv;
                out_b = b * a + out_b * inv;
                out_a = a + out_a * inv;
            }

            let (sr, sg, sb) = if out_a > 0.00005 {
                (out_r / out_a, out_g / out_a, out_b / out_a)
            } else {
                (0.0, 0.0, 0.0)
            };

            // Pure constant RGB (zero chromatic speckle) + tiny 0.35-LSB alpha micro-dither
            let ign = (52.9829189_f32
                * ((px_i as f32 * 0.06711056_f32 + py as f32 * 0.00583715_f32).fract()))
            .fract()
                - 0.5;
            let a_dither = (ign * 0.35) / 255.0;

            let r8 = (sr.clamp(0.0, 1.0) * 255.0).round() as u8;
            let g8 = (sg.clamp(0.0, 1.0) * 255.0).round() as u8;
            let b8 = (sb.clamp(0.0, 1.0) * 255.0).round() as u8;
            let a8 = ((out_a + a_dither).clamp(0.0, 1.0) * 255.0).round() as u8;
            buf.put_pixel(px_i, py, image::Rgba([b8, g8, r8, a8]));
        }
    }
    Arc::new(gpui::RenderImage::new(vec![image::Frame::new(buf)]))
}

fn bake_base_theme_ambient(t: &YoruTheme) -> Arc<gpui::RenderImage> {
    let p: gpui::Rgba = t.primary.into();
    let s: gpui::Rgba = t.secondary.into();
    bake_radial_bubbles_image(&[
        (0.10, 0.00, 0.66, 0.50, p.r, p.g, p.b, 0.14),
        (0.95, 1.00, 0.50, 0.44, s.r, s.g, s.b, 0.10),
    ])
}

fn bake_dynamic_ambient(r: f32, g: f32, b: f32) -> Arc<gpui::RenderImage> {
    bake_radial_bubbles_image(&[
        (0.10, 0.00, 0.66, 0.50, r, g, b, 0.16),
        (0.58, 0.16, 0.59, 0.50, r, g, b, 0.27),
        (0.15, 0.88, 0.44, 0.41, r, g, b, 0.15),
    ])
}

fn detail_meta_card(
    t: &YoruTheme,
    icon_path: &'static str,
    label: &'static str,
    value: String,
) -> impl IntoElement {
    div()
        .flex_1()
        .p_4()
        .rounded_2xl()
        .bg(t.surface_container)
        .border_1()
        .border_color(t.border_subtle)
        .flex()
        .items_center()
        .gap_3p5()
        .child(
            div()
                .p_2p5()
                .rounded_xl()
                .bg(rgba(0xffffff0d))
                .child(svg().path(icon_path).size(px(19.0)).text_color(t.primary)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_xs()
                        .text_color(t.text_secondary)
                        .child(label),
                )
                .child(
                    div()
                        .text_base()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(t.text_primary)
                        .child(value),
                ),
        )
}

#[allow(dead_code)]
fn stat_card(t: &YoruTheme, label: &'static str, value: String) -> impl IntoElement {
    div()
        .flex_1()
        .px_4()
        .py_3()
        .rounded_2xl()
        .bg(t.surface_container)
        .border_1()
        .border_color(t.border_subtle)
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(t.text_secondary).child(label))
        .child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(t.text_primary)
                .child(value),
        )
}

fn runner_badge_label(g: &Game) -> &'static str {
    if g.id == "prism-minecraft" {
        return "Prism";
    }
    match g.targets.first().map(|t| t.runner_type.as_str()) {
        Some("steam") => "Steam",
        Some("umu") => "Proton",
        Some("prism") => "Prism",
        Some("native") => "Linux",
        _ => "Game",
    }
}

fn game_size_bytes(g: &Game) -> i64 {
    g.targets.iter().filter_map(|t| t.disk_size_bytes).max().unwrap_or(0)
}

fn format_playtime(sec: i64) -> String {
    let hours = sec / 3600;
    let mins = (sec % 3600) / 60;
    if hours > 0 {
        format!("{hours} ч {mins} м")
    } else if mins > 0 {
        format!("{mins} мин")
    } else {
        "< 1 мин".to_string()
    }
}

fn format_relative_ts(ts: Option<i64>) -> String {
    let Some(t) = ts.filter(|&v| v > 0) else {
        return "Никогда".to_string();
    };
    let now = chrono::Utc::now().timestamp();
    let diff = (now - t).max(0);
    if diff < 3600 {
        "Только что".to_string()
    } else if diff < 86400 {
        format!("{} ч назад", diff / 3600)
    } else if diff < 86400 * 30 {
        format!("{} дн. назад", diff / 86400)
    } else {
        chrono::DateTime::from_timestamp(t, 0)
            .map(|dt| dt.format("%d.%m.%Y").to_string())
            .unwrap_or_else(|| "—".to_string())
    }
}

fn open_external_url(url: &str) {
    let u = url.to_string();
    std::thread::spawn(move || {
        let mut cmd = std::process::Command::new("gio");
        cmd.args(["open", &u])
            .env_remove("XDG_ACTIVATION_TOKEN")
            .env_remove("DESKTOP_STARTUP_ID");
        if cmd.status().map(|s| s.success()).unwrap_or(false) {
            return;
        }
        let _ = std::process::Command::new("xdg-open")
            .arg(&u)
            .env_remove("XDG_ACTIVATION_TOKEN")
            .env_remove("DESKTOP_STARTUP_ID")
            .spawn();
    });
}

async fn fetch_steam_news_light(app_id: &str) -> Result<Vec<SteamNewsItem>, String> {
    let url = format!(
        "https://api.steampowered.com/ISteamNews/GetNewsForApp/v0002/?appid={app_id}&count=6&maxlength=220&format=json"
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;
    let val: serde_json::Value = client
        .get(&url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let arr = val["appnews"]["newsitems"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    Ok(arr
        .into_iter()
        .map(|it| SteamNewsItem {
            gid: it["gid"].as_str().unwrap_or("").to_string(),
            title: it["title"].as_str().unwrap_or("").to_string(),
            url: it["url"].as_str().unwrap_or("").to_string(),
            author: it["author"].as_str().unwrap_or("").to_string(),
            contents: it["contents"].as_str().unwrap_or("").to_string(),
            date: it["date"].as_i64().unwrap_or(0),
            feed_label: it["feedlabel"].as_str().unwrap_or("").to_string(),
        })
        .collect())
}

fn format_bytes(bytes: i64) -> String {
    if bytes <= 0 {
        return "—".to_string();
    }
    let gb = bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{gb:.1} ГБ")
    } else {
        format!("{:.0} МБ", bytes as f64 / (1024.0 * 1024.0))
    }
}

fn focus_existing_yoru_on_niri() {
    let Ok(out) = std::process::Command::new("niri")
        .args(["msg", "-j", "windows"])
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }
    let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        return;
    };
    let Some(arr) = val.as_array() else {
        return;
    };
    for w in arr {
        let app_id = w
            .get("app_id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if app_id.contains("yoru") {
            if let Some(id) = w.get("id").and_then(|v| v.as_u64()) {
                let _ = std::process::Command::new("niri")
                    .args(["msg", "action", "focus-window", "--id", &id.to_string()])
                    .output();
                break;
            }
        }
    }
}

fn acquire_single_instance() -> Option<std::os::unix::net::UnixListener> {
    use std::io::Write;
    use std::os::unix::net::{UnixListener, UnixStream};
    let sock_path = std::env::var("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("yoru.sock");
    if let Ok(mut stream) = UnixStream::connect(&sock_path) {
        let _ = stream.write_all(b"FOCUS\n");
        let _ = stream.flush();
        focus_existing_yoru_on_niri();
        return None;
    }
    let _ = std::fs::remove_file(&sock_path);
    UnixListener::bind(&sock_path).ok()
}

fn main() {
    let Some(instance_listener) = acquire_single_instance() else {
        return;
    };

    let (tray_tx, tray_rx) = std::sync::mpsc::channel::<tray::TrayCommand>();
    let sock_tx = tray_tx.clone();
    std::thread::spawn(move || {
        for conn in instance_listener.incoming().flatten() {
            drop(conn);
            let _ = sock_tx.send(tray::TrayCommand::Show);
        }
    });

    let db = Arc::new(Database::open().expect("Failed to open Yoru SQLite database"));
    let tracker = Arc::new(RunningTracker::default());
    let discord = Arc::new(DiscordRpc::default());
    let audio_viz = Arc::new(AudioVizManager::default());
    let events = EventBus::default();

    // Native Wayland StatusNotifierItem tray (left-click focus/reopen, right-click recent 5 games + Quit)
    tray::spawn_wayland_tray(tray_tx, db.clone());

    let settings = db.get_settings().unwrap_or_default();
    theme_sync::spawn_inir_watcher(events.clone(), Some(settings.inir_colors_path.clone()));

    gpui_platform::application()
        .with_assets(YoruAssets)
        .run(move |cx: &mut App| {
            let open_main = {
                let db = db.clone();
                let tracker = tracker.clone();
                let discord = discord.clone();
                let audio_viz = audio_viz.clone();
                let events = events.clone();
                move |cx: &mut App| {
                    let bounds = Bounds::centered(None, size(px(1380.0), px(860.0)), cx);
                    let db_c = db.clone();
                    let tracker_c = tracker.clone();
                    let discord_c = discord.clone();
                    let audio_c = audio_viz.clone();
                    let events_c = events.clone();
                    cx.open_window(
                        WindowOptions {
                            window_bounds: Some(WindowBounds::Windowed(bounds)),
                            titlebar: None,
                            window_background: WindowBackgroundAppearance::Transparent,
                            app_id: Some("dev.nopox.yoru".to_string()),
                            ..Default::default()
                        },
                        move |_, cx| {
                            cx.new(|cx| {
                                YoruApp::new(db_c, tracker_c, discord_c, audio_c, events_c, cx)
                            })
                        },
                    )
                    .detach();
                }
            };

            open_main(cx);

            // Background tray & single-instance command loop (re-opens window from tray, launches recent games, quits)
            let db_tray = db.clone();
            let tracker_tray = tracker.clone();
            let discord_tray = discord.clone();
            let events_tray = events.clone();
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(80))
                        .await;
                    while let Ok(cmd) = tray_rx.try_recv() {
                        match cmd {
                            tray::TrayCommand::Show => {
                                let _ = cx.update(|cx| {
                                    if cx.windows().is_empty() {
                                        open_main(cx);
                                    } else {
                                        focus_existing_yoru_on_niri();
                                    }
                                });
                            }
                            tray::TrayCommand::LaunchGame(gid) => {
                                if let Ok(Some(game)) = db_tray.get_game(&gid) {
                                    let target = game
                                        .default_target_id
                                        .as_deref()
                                        .and_then(|tid| game.targets.iter().find(|t| t.id == tid))
                                        .or_else(|| game.targets.first())
                                        .cloned();
                                    if let Some(t) = target {
                                        let _ = launch_game_target(
                                            events_tray.clone(),
                                            db_tray.clone(),
                                            tracker_tray.clone(),
                                            discord_tray.clone(),
                                            &game,
                                            &t,
                                        );
                                    }
                                }
                            }
                            tray::TrayCommand::Quit => {
                                let _ = cx.update(|cx| cx.quit());
                                std::process::exit(0);
                            }
                        }
                    }
                }
            })
            .detach();
        });
}

/// Physically smooth RGBA crossfade between two HSLA colors (no hue-wheel rainbow artifacts).
pub(crate) fn lerp_color(a: gpui::Hsla, b: gpui::Hsla, t: f32) -> gpui::Hsla {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.001 {
        return a;
    }
    if t >= 0.999 {
        return b;
    }
    let ra = gpui::Rgba::from(a);
    let rb = gpui::Rgba::from(b);
    gpui::Hsla::from(gpui::Rgba {
        r: ra.r + (rb.r - ra.r) * t,
        g: ra.g + (rb.g - ra.g) * t,
        b: ra.b + (rb.b - ra.b) * t,
        a: ra.a + (rb.a - ra.a) * t,
    })
}
