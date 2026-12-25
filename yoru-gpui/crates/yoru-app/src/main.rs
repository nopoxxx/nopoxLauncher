mod assets;
mod theme;

use assets::YoruAssets;
use gpui::{
    div, img, prelude::*, px, relative, rgb, rgba, size, svg, App, Bounds, Context,
    Render, ScrollHandle, SharedString, Window, WindowBackgroundAppearance, WindowBounds,
    WindowOptions,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::YoruTheme;
use yoru_core::audio_viz::AudioVizManager;
use yoru_core::db::Database;
use yoru_core::discord_rpc::DiscordRpc;
use yoru_core::events::{EventBus, YoruEvent};
use yoru_core::importers::{prism, steam};
use yoru_core::models::{AppSettings, Collection, Game, InirPalette, PrismInstance};
use yoru_core::runners::{launch_game_target, panic_kill_game, RunningTracker};
use yoru_core::theme_sync;

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavSection {
    Library,
    Stats,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortMode {
    Recent,
    Title,
    Playtime,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MascotMood {
    Idle,
    Petted,
    Gaming,
    Panic,
}

struct YoruApp {
    db: Arc<Database>,
    tracker: Arc<RunningTracker>,
    discord: Arc<DiscordRpc>,
    audio_viz: Arc<AudioVizManager>,
    events: EventBus,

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
    installed_only: bool,
    sort_mode: SortMode,
    scroll_handle: ScrollHandle,

    mascot_enabled: bool,
    mascot_bubbles: bool,
    mascot_mood: MascotMood,
    mascot_mood_until: Option<Instant>,
    mascot_bubble: Option<SharedString>,
    pet_count: usize,

    audio_bands: Vec<f32>,
    status_toast: Option<(SharedString, Instant)>,
}

impl YoruApp {
    fn new(
        db: Arc<Database>,
        tracker: Arc<RunningTracker>,
        discord: Arc<DiscordRpc>,
        audio_viz: Arc<AudioVizManager>,
        events: EventBus,
        cx: &mut Context<Self>,
    ) -> Self {
        let settings = db.get_settings().unwrap_or_default();
        let palette = theme_sync::load_inir_palette(Some(&settings.inir_colors_path));
        let theme = YoruTheme::from_inir(&palette, settings.glass_opacity);
        let prism_instances = prism::list_prism_instances(&settings);
        let games = db.list_games().unwrap_or_default();
        let collections = db.list_collections().unwrap_or_default();
        let running_ids: HashSet<String> = tracker.list_running().into_iter().collect();

        if settings.audio_wave_enabled {
            audio_viz.set_enabled(events.clone(), true);
        }

        // Background event bridge from yoru-core EventBus -> gpui view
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
                        }
                        YoruEvent::GameStateChanged { game_id, state } => {
                            if state == "running" {
                                app.running_ids.insert(game_id);
                                app.mascot_mood = MascotMood::Gaming;
                                app.mascot_mood_until = None;
                                app.mascot_bubble = Some("Удачной катки!".into());
                            } else {
                                app.running_ids.remove(&game_id);
                                if state == "crashed" {
                                    app.mascot_mood = MascotMood::Panic;
                                    app.mascot_mood_until =
                                        Some(Instant::now() + Duration::from_secs(6));
                                    app.mascot_bubble = Some("Ой! Вылет < 15с".into());
                                } else if app.running_ids.is_empty() {
                                    app.mascot_mood = MascotMood::Idle;
                                    app.mascot_bubble = None;
                                }
                                app.refresh_data();
                            }
                        }
                        YoruEvent::AudioSpectrum(bands) => {
                            app.audio_bands = bands;
                        }
                        YoruEvent::MascotMood(m) => {
                            if m == "panic" {
                                app.mascot_mood = MascotMood::Panic;
                                app.mascot_mood_until =
                                    Some(Instant::now() + Duration::from_secs(5));
                                app.mascot_bubble = Some("Ш-ш-ш! Убито!".into());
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

        Self {
            db,
            tracker,
            discord,
            audio_viz,
            events,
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
            installed_only: true,
            sort_mode: SortMode::Recent,
            scroll_handle: ScrollHandle::new(),
            mascot_enabled: true,
            mascot_bubbles: true,
            mascot_mood: MascotMood::Idle,
            mascot_mood_until: None,
            mascot_bubble: None,
            pet_count: 0,
            audio_bands: vec![0.0; 24],
            status_toast: None,
        }
    }

    fn refresh_data(&mut self) {
        self.prism_instances = prism::list_prism_instances(&self.settings);
        self.games = self.db.list_games().unwrap_or_default();
        self.collections = self.db.list_collections().unwrap_or_default();
        self.running_ids = self.tracker.list_running().into_iter().collect();
    }

    fn toast(&mut self, msg: impl Into<SharedString>) {
        self.status_toast = Some((msg.into(), Instant::now() + Duration::from_secs(4)));
    }

    fn filtered_games(&self) -> Vec<Game> {
        let mut list: Vec<Game> = self
            .games
            .iter()
            .filter(|g| !g.is_hidden)
            .filter(|g| !self.installed_only || g.targets.iter().any(|t| t.is_installed))
            .filter(|g| {
                if let Some(ref cid) = self.selected_collection_id {
                    g.collections.contains(cid)
                } else {
                    true
                }
            })
            .cloned()
            .collect();

        match self.sort_mode {
            SortMode::Recent => list.sort_by(|a, b| {
                b.is_pinned
                    .cmp(&a.is_pinned)
                    .then_with(|| b.last_played_at.unwrap_or(0).cmp(&a.last_played_at.unwrap_or(0)))
                    .then_with(|| a.title.cmp(&b.title))
            }),
            SortMode::Title => list.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
            SortMode::Playtime => list.sort_by(|a, b| b.total_playtime_sec.cmp(&a.total_playtime_sec)),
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
                self.mascot_mood = MascotMood::Gaming;
                self.mascot_bubble = Some("Удачной катки!".into());
                self.toast(format!("Запуск {}...", game.title));
            }
            Err(e) => {
                self.mascot_mood = MascotMood::Panic;
                self.mascot_mood_until = Some(Instant::now() + Duration::from_secs(5));
                self.mascot_bubble = Some("Ошибка запуска!".into());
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
        self.mascot_mood = MascotMood::Panic;
        self.mascot_mood_until = Some(Instant::now() + Duration::from_secs(5));
        self.mascot_bubble = Some("Ш-ш-ш! Panic Kill!".into());
        self.toast("Panic Kill выполнен");
        std::thread::spawn(move || {
            let _ = panic_kill_game(events, &db, tracker, &game_id);
        });
        cx.notify();
    }

    fn pet_mascot(&mut self, cx: &mut Context<Self>) {
        const LINES: &[&str] = &[
            "Мрр~",
            "Мяу 🌙",
            "Поиграем во что-нибудь?",
            "Тёплый GPU, кайф...",
            "240 Гц мурчание~",
        ];
        self.pet_count += 1;
        self.mascot_mood = MascotMood::Petted;
        self.mascot_mood_until = Some(Instant::now() + Duration::from_secs(3));
        self.mascot_bubble = Some(LINES[self.pet_count % LINES.len()].into());
        cx.notify();
    }

    fn spin_roulette(&mut self, cx: &mut Context<Self>) {
        let pool = self.filtered_games();
        if pool.is_empty() {
            self.toast("Нет игр для рулетки");
            cx.notify();
            return;
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as usize)
            .unwrap_or(0);
        let picked = &pool[nanos % pool.len()];
        self.selected_game_id = Some(picked.id.clone());
        self.section = NavSection::Library;
        self.mascot_mood = MascotMood::Petted;
        self.mascot_mood_until = Some(Instant::now() + Duration::from_secs(4));
        self.mascot_bubble = Some(format!("Выпало: {}!", picked.title).into());
        self.toast(format!("🎰 Рулетка выбрала: {}", picked.title));
        cx.notify();
    }

    fn current_mascot_svg(&self) -> &'static str {
        let effective = match self.mascot_mood_until {
            Some(until) if Instant::now() < until => self.mascot_mood,
            Some(_) => {
                if !self.running_ids.is_empty() {
                    MascotMood::Gaming
                } else {
                    MascotMood::Idle
                }
            }
            None => self.mascot_mood,
        };
        match effective {
            MascotMood::Panic => "mascot/cat-panic.svg",
            MascotMood::Petted | MascotMood::Gaming => "mascot/cat-petted.svg",
            MascotMood::Idle => "mascot/cat-idle.svg",
        }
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
            .w(px(252.0))
            .h_full()
            .flex()
            .flex_col()
            .justify_between()
            .bg(t.surface_low)
            .border_r_1()
            .border_color(t.border_subtle)
            .p_4()
            .gap_4();

        // Top section: Brand + Navigation + Collections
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
                        .w(px(40.0))
                        .h(px(40.0))
                        .rounded_xl()
                        .bg(t.surface_high)
                        .border_1()
                        .border_color(t.primary_alpha(0.35))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(svg().path("icons/yoru-logo.svg").size(px(30.0))),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_base()
                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                .text_color(t.text_primary)
                                .child("Yoru"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.text_secondary)
                                .child(if self.palette.source == "inir" {
                                    "Твоё ночное лобби • iNiR"
                                } else {
                                    "Твоё ночное лобби"
                                }),
                        ),
                ),
        );

        // Nav Buttons
        let nav_items: [(NavSection, &str, Option<usize>); 3] = [
            (NavSection::Library, "Библиотека", Some(visible_count)),
            (NavSection::Stats, "Статистика", None),
            (NavSection::Settings, "Настройки", None),
        ];

        let mut nav_list = div().flex().flex_col().gap_1();
        for (sec, label, badge) in nav_items {
            let active = self.section == sec && self.selected_collection_id.is_none();
            let btn = div()
                .id(SharedString::from(format!("nav-{label}")))
                .px_3()
                .py_2()
                .rounded_xl()
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .text_sm()
                .bg(if active {
                    t.primary_alpha(0.2)
                } else {
                    rgba(0x00000000).into()
                })
                .border_1()
                .border_color(if active {
                    t.primary_alpha(0.45)
                } else {
                    rgba(0x00000000).into()
                })
                .text_color(if active {
                    t.text_primary
                } else {
                    t.text_secondary
                })
                .hover(|s| s.bg(t.primary_alpha(0.14)).text_color(t.text_primary))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.section = sec;
                    this.selected_collection_id = None;
                    this.selected_game_id = None;
                    cx.notify();
                }))
                .child(label);

            let btn = if let Some(cnt) = badge {
                btn.child(
                    div()
                        .text_xs()
                        .px_2()
                        .py(px(2.0))
                        .rounded_full()
                        .bg(t.surface_high)
                        .text_color(t.text_secondary)
                        .child(cnt.to_string()),
                )
            } else {
                btn
            };
            nav_list = nav_list.child(btn);
        }
        top = top.child(nav_list);

        // Collections
        if !self.collections.is_empty() {
            let mut cols = div().flex().flex_col().gap_1();
            cols = cols.child(
                div()
                    .px_3()
                    .pb_1()
                    .text_xs()
                    .text_color(t.text_secondary)
                    .child("КОЛЛЕКЦИИ"),
            );
            for col in &self.collections {
                let cid = col.id.clone();
                let active = self.selected_collection_id.as_deref() == Some(col.id.as_str());
                cols = cols.child(
                    div()
                        .id(SharedString::from(format!("col-{}", col.id)))
                        .px_3()
                        .py_1()
                        .rounded_lg()
                        .cursor_pointer()
                        .text_xs()
                        .bg(if active {
                            t.primary_alpha(0.2)
                        } else {
                            rgba(0x00000000).into()
                        })
                        .text_color(if active {
                            t.text_primary
                        } else {
                            t.text_secondary
                        })
                        .hover(|s| s.bg(t.primary_alpha(0.12)).text_color(t.text_primary))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.section = NavSection::Library;
                            this.selected_collection_id = Some(cid.clone());
                            this.selected_game_id = None;
                            cx.notify();
                        }))
                        .child(format!("# {}", col.name)),
                );
            }
            top = top.child(cols);
        }

        nav = nav.child(top);

        // Bottom section: Now Playing capsule + Silhouette Black Cat Mascot!
        let mut bottom = div().flex().flex_col().gap_3();

        if let Some(rg) = active_running {
            let rg_id = rg.id.clone();
            let rg_open = rg.id.clone();
            bottom = bottom.child(
                div()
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
                                this.selected_game_id = Some(rg_open.clone());
                                this.section = NavSection::Library;
                                cx.notify();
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
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.error)
                            .hover(|s| s.bg(t.error_alpha(0.35)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.kill_game(rg_id.clone(), cx);
                            }))
                            .child("Panic Kill"),
                    ),
            );
        }

        if self.mascot_enabled {
            let cat_path = self.current_mascot_svg();
            let mut mascot_box = div()
                .id("yoru-mascot")
                .cursor_pointer()
                .p_3()
                .rounded_2xl()
                .bg(t.primary_alpha(0.1))
                .border_1()
                .border_color(t.primary_alpha(0.22))
                .hover(|s| s.bg(t.primary_alpha(0.16)).border_color(t.primary_alpha(0.42)))
                .flex()
                .items_center()
                .gap_3()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.pet_mascot(cx);
                }))
                .child(svg().path(cat_path).w(px(58.0)).h(px(62.0)));

            let bubble_text: SharedString = if self.mascot_bubbles {
                self.mascot_bubble
                    .clone()
                    .unwrap_or_else(|| "Погладь меня 🌙".into())
            } else {
                "Yoru • 240Hz GPU".into()
            };

            mascot_box = mascot_box.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .flex_1()
                    .overflow_hidden()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child(bubble_text),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.text_secondary)
                            .child("gpui • Vulkan"),
                    ),
            );
            bottom = bottom.child(mascot_box);
        }

        nav.child(bottom)
    }

    fn render_library(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let games = self.filtered_games();

        let sort_label = match self.sort_mode {
            SortMode::Recent => "Сортировка: Недавние",
            SortMode::Title => "Сортировка: А-Я",
            SortMode::Playtime => "Сортировка: Часы",
        };

        let header = div()
            .px_6()
            .py_4()
            .border_b_1()
            .border_color(t.border_subtle)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(t.text_primary)
                            .child(format!("Библиотека ({})", games.len())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .id("toggle-installed")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .text_xs()
                            .bg(if self.installed_only {
                                t.primary_alpha(0.24)
                            } else {
                                t.surface_container
                            })
                            .border_1()
                            .border_color(if self.installed_only {
                                t.primary_alpha(0.55)
                            } else {
                                t.border_subtle
                            })
                            .text_color(t.text_primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.installed_only = !this.installed_only;
                                cx.notify();
                            }))
                            .child("Только установленные"),
                    )
                    .child(
                        div()
                            .id("cycle-sort")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .text_xs()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .text_color(t.text_primary)
                            .hover(|s| s.bg(t.surface_high))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sort_mode = match this.sort_mode {
                                    SortMode::Recent => SortMode::Title,
                                    SortMode::Title => SortMode::Playtime,
                                    SortMode::Playtime => SortMode::Recent,
                                };
                                cx.notify();
                            }))
                            .child(sort_label),
                    )
                    .child(
                        div()
                            .id("btn-roulette")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .bg(t.primary_alpha(0.22))
                            .border_1()
                            .border_color(t.primary_alpha(0.5))
                            .text_color(t.text_primary)
                            .hover(|s| s.bg(t.primary_alpha(0.32)))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.spin_roulette(cx);
                            }))
                            .child("🎰 Рулетка"),
                    )
                    .child(
                        div()
                            .id("btn-sync-steam")
                            .px_3()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .text_xs()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .text_color(t.text_primary)
                            .hover(|s| s.bg(t.surface_high))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let db = this.db.clone();
                                let settings = this.settings.clone();
                                this.toast("Синхронизация Steam...");
                                cx.notify();
                                cx.spawn(async move |view, cx| {
                                    let res = tokio::task::spawn_blocking(move || {
                                        let rt = tokio::runtime::Runtime::new().ok()?;
                                        Some(rt.block_on(steam::sync_steam_library(&db, &settings)))
                                    })
                                    .await
                                    .ok()
                                    .flatten();
                                    let _ = view.update(cx, |app, cx| {
                                        app.refresh_data();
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
                            }))
                            .child("Синхр. Steam"),
                    ),
            );

        // GPU-accelerated 2:3 poster grid
        let grid = div()
            .id("library-scroll")
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&self.scroll_handle)
            .p_6()
            .child({
                let mut wrap = div().flex().flex_wrap().gap_5();
                for g in games {
                    let gid = g.id.clone();
                    let is_running = self.running_ids.contains(&g.id);
                    let cover_file = g
                        .cover_path
                        .as_deref()
                        .map(PathBuf::from)
                        .filter(|p| p.is_file());
                    let hours = g.total_playtime_sec / 3600;
                    let mins = (g.total_playtime_sec % 3600) / 60;
                    let time_str = if hours > 0 {
                        format!("{hours} ч {mins} м")
                    } else if mins > 0 {
                        format!("{mins} мин")
                    } else {
                        "Новая".to_string()
                    };

                    let mut card = div()
                        .id(SharedString::from(format!("game-{}", g.id)))
                        .w(px(164.0))
                        .h(px(246.0))
                        .rounded_2xl()
                        .overflow_hidden()
                        .cursor_pointer()
                        .relative()
                        .bg(t.surface_container)
                        .border_1()
                        .border_color(if is_running {
                            t.emerald
                        } else {
                            t.border_subtle
                        })
                        .hover(|s| s.border_color(t.primary))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_game_id = Some(gid.clone());
                            cx.notify();
                        }));

                    if let Some(path) = cover_file {
                        card = card.child(
                            img(path)
                                .w_full()
                                .h_full()
                                .object_fit(gpui::ObjectFit::Cover),
                        );
                    } else {
                        card = card.child(
                            div()
                                .size_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .p_3()
                                .bg(t.surface_high)
                                .text_sm()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.text_primary)
                                .child(g.title.clone()),
                        );
                    }

                    // Bottom title/playtime bar
                    card = card.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .px_3()
                            .py_2()
                            .bg(rgba(0x090a0fd8))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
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
                    );

                    wrap = wrap.child(card);
                }
                wrap
            });

        div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(grid)
    }

    fn render_game_detail(&self, game: Game, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let is_running = self.running_ids.contains(&game.id);
        let hero_file = game
            .hero_path
            .as_deref()
            .map(PathBuf::from)
            .filter(|p| p.is_file());
        let cover_file = game
            .cover_path
            .as_deref()
            .map(PathBuf::from)
            .filter(|p| p.is_file());
        let game_for_launch = game.clone();
        let game_id_kill = game.id.clone();

        let hours = game.total_playtime_sec / 3600;
        let mins = (game.total_playtime_sec % 3600) / 60;
        let playtime_label = if hours > 0 {
            format!("{hours} ч {mins} м")
        } else {
            format!("{mins} мин")
        };

        let mut page = div()
            .id("game-detail-scroll")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col();

        // Hero Banner
        let mut hero = div()
            .w_full()
            .h(px(300.0))
            .relative()
            .overflow_hidden()
            .bg(t.surface_high);

        if let Some(hp) = hero_file {
            hero = hero.child(img(hp).w_full().h_full().object_fit(gpui::ObjectFit::Cover));
        }

        // Back button + Bottom Hero Content
        hero = hero
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(rgba(0x0b0c14a8)),
            )
            .child(
                div()
                    .id("btn-back")
                    .absolute()
                    .top_5()
                    .left_6()
                    .px_3()
                    .py_2()
                    .rounded_xl()
                    .cursor_pointer()
                    .bg(rgba(0x090a0fc0))
                    .border_1()
                    .border_color(t.border_subtle)
                    .text_xs()
                    .text_color(t.text_primary)
                    .hover(|s| s.border_color(t.primary))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selected_game_id = None;
                        cx.notify();
                    }))
                    .child("← Назад в библиотеку"),
            )
            .child(
                div()
                    .absolute()
                    .bottom_6()
                    .left_6()
                    .right_6()
                    .flex()
                    .items_end()
                    .gap_5()
                    .child(
                        div()
                            .w(px(120.0))
                            .h(px(180.0))
                            .rounded_2xl()
                            .overflow_hidden()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_strong)
                            .when_some(cover_file, |el, cf| {
                                el.child(img(cf).w_full().h_full().object_fit(gpui::ObjectFit::Cover))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .flex_1()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(t.text_primary)
                                    .child(game.title.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .id("btn-play-game")
                                            .px_6()
                                            .py_3()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .bg(if is_running { t.emerald } else { t.primary })
                                            .text_color(t.on_primary)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.launch_game(&game_for_launch, cx);
                                            }))
                                            .child(if is_running {
                                                "● В игре (запустить ещё)"
                                            } else {
                                                "▶ Играть"
                                            }),
                                    )
                                    .when(is_running, |el| {
                                        el.child(
                                            div()
                                                .id("btn-detail-kill")
                                                .px_4()
                                                .py_3()
                                                .rounded_xl()
                                                .cursor_pointer()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .bg(t.error_alpha(0.22))
                                                .border_1()
                                                .border_color(t.error_alpha(0.55))
                                                .text_color(t.error)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.kill_game(game_id_kill.clone(), cx);
                                                }))
                                                .child("Panic Kill"),
                                        )
                                    }),
                            ),
                    ),
            );

        page = page.child(hero);

        // Info & Prism Instances Body
        let mut body = div().p_6().flex().flex_col().gap_5();

        // Stats Strip
        body = body.child(
            div()
                .flex()
                .gap_4()
                .child(
                    div()
                        .px_4()
                        .py_3()
                        .rounded_2xl()
                        .bg(t.surface_container)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .flex_col()
                        .child(div().text_xs().text_color(t.text_secondary).child("НАИГРАНО"))
                        .child(
                            div()
                                .text_base()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.text_primary)
                                .child(playtime_label),
                        ),
                )
                .child(
                    div()
                        .px_4()
                        .py_3()
                        .rounded_2xl()
                        .bg(t.surface_container)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .flex_col()
                        .child(div().text_xs().text_color(t.text_secondary).child("АЧИВКИ"))
                        .child(
                            div()
                                .text_base()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.text_primary)
                                .child(format!(
                                    "{} / {}",
                                    game.achievement_unlocked, game.achievement_total
                                )),
                        ),
                ),
        );

        if let Some(ref desc) = game.description {
            if !desc.trim().is_empty() {
                body = body.child(
                    div()
                        .p_4()
                        .rounded_2xl()
                        .bg(t.surface_container)
                        .border_1()
                        .border_color(t.border_subtle)
                        .text_sm()
                        .text_color(t.text_secondary)
                        .child(desc.clone()),
                );
            }
        }

        // Minecraft PrismLauncher Instances
        if game.id == "prism-minecraft" && !self.prism_instances.is_empty() {
            let mut list = div().flex().flex_col().gap_2().child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(t.text_primary)
                    .child("Сборки PrismLauncher"),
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
                        .p_3()
                        .rounded_xl()
                        .bg(t.surface_container)
                        .border_1()
                        .border_color(t.border_subtle)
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
                                        .py_1()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .text_xs()
                                        .bg(t.surface_high)
                                        .text_color(t.text_primary)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Err(e) =
                                                prism::show_prism_instance_settings(&this.settings, &id_cfg)
                                            {
                                                this.toast(e);
                                                cx.notify();
                                            }
                                        }))
                                        .child("Настройки"),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("prism-run-{}", inst.id)))
                                        .px_3()
                                        .py_1()
                                        .rounded_lg()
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
            body = body.child(list);
        }

        page.child(body)
    }

    fn render_stats(&self) -> impl IntoElement {
        let t = &self.theme;
        let total_sec: i64 = self.games.iter().map(|g| g.total_playtime_sec).sum();
        let total_hours = total_sec / 3600;
        let installed = self
            .games
            .iter()
            .filter(|g| g.targets.iter().any(|tg| tg.is_installed))
            .count();

        let mut top: Vec<&Game> = self.games.iter().collect();
        top.sort_by(|a, b| b.total_playtime_sec.cmp(&a.total_playtime_sec));
        let max_sec = top.first().map(|g| g.total_playtime_sec.max(1)).unwrap_or(1);

        let mut container = div()
            .id("stats-scroll")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                    .text_color(t.text_primary)
                    .child("Статистика"),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .p_4()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .child(div().text_xs().text_color(t.text_secondary).child("ВСЕГО ЧАСОВ"))
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(t.primary)
                                    .child(format!("{total_hours} ч")),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .p_4()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .child(div().text_xs().text_color(t.text_secondary).child("УСТАНОВЛЕНО"))
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(t.text_primary)
                                    .child(format!("{installed} / {}", self.games.len())),
                            ),
                    ),
            );

        let mut list = div().flex().flex_col().gap_2();
        for g in top.into_iter().take(12) {
            let pct = (g.total_playtime_sec as f32 / max_sec as f32).clamp(0.02, 1.0);
            list = list.child(
                div()
                    .p_3()
                    .rounded_xl()
                    .bg(t.surface_container)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_sm()
                            .child(div().text_color(t.text_primary).child(g.title.clone()))
                            .child(
                                div()
                                    .text_color(t.text_secondary)
                                    .child(format!("{} ч", g.total_playtime_sec / 3600)),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(6.0))
                            .rounded_full()
                            .bg(t.surface_high)
                            .child(div().h_full().w(relative(pct)).rounded_full().bg(t.primary)),
                    ),
            );
        }

        container = container.child(list);
        container
    }

    fn render_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        div()
            .id("settings-scroll")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .p_6()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                    .text_color(t.text_primary)
                    .child("Настройки Yoru (v1.0.0-alpha • gpui)"),
            )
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
                                "Силуэтный котик Yoru в сайдбаре: {}",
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
                                "Реплики котика в баблах: {}",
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
                                this.audio_viz
                                    .set_enabled(this.events.clone(), this.settings.audio_wave_enabled);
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
                    ),
            )
    }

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
}

impl Render for YoruApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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

        let mut root = div()
            .size_full()
            .flex()
            .relative()
            .bg(t.surface_dim)
            .text_color(t.text_primary)
            .child(self.render_sidebar(cx));

        let main_content = match self.section {
            NavSection::Library => {
                if let Some(g) = selected_game {
                    self.render_game_detail(g, cx).into_any_element()
                } else {
                    self.render_library(cx).into_any_element()
                }
            }
            NavSection::Stats => self.render_stats().into_any_element(),
            NavSection::Settings => self.render_settings(cx).into_any_element(),
        };

        root = root.child(
            div()
                .flex_1()
                .h_full()
                .relative()
                .flex()
                .flex_col()
                .overflow_hidden()
                .child(main_content)
                .when(self.settings.audio_wave_enabled && self.running_ids.is_empty(), |el| {
                    el.child(self.render_audio_wave())
                }),
        );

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

        root
    }
}

fn main() {
    let db = Arc::new(Database::open().expect("Failed to open Yoru SQLite database"));
    let tracker = Arc::new(RunningTracker::default());
    let discord = Arc::new(DiscordRpc::default());
    let audio_viz = Arc::new(AudioVizManager::default());
    let events = EventBus::default();

    let settings = db.get_settings().unwrap_or_default();
    theme_sync::spawn_inir_watcher(events.clone(), Some(settings.inir_colors_path.clone()));

    gpui_platform::application()
        .with_assets(YoruAssets)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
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
                    cx.new(|cx| YoruApp::new(db_c, tracker_c, discord_c, audio_c, events_c, cx))
                },
            )
            .detach();
        });
}
