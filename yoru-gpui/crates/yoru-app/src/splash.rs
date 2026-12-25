use crate::theme::YoruTheme;
use gpui::{
    div, img, linear_color_stop, linear_gradient, prelude::*, px, rgb, rgba, svg, Context,
    MouseButton, Render, Window,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use yoru_core::art_cache;
use yoru_core::db::Database;
use yoru_core::events::{EventBus, YoruEvent};
use yoru_core::models::Game;
use yoru_core::runners::{panic_kill_game, RunningTracker};

pub struct LaunchSplashView {
    game: Game,
    runner_label: String,
    hero_path: Option<PathBuf>,
    cover_path: Option<PathBuf>,
    theme: YoruTheme,
    events: EventBus,
    db: Arc<Database>,
    tracker: Arc<RunningTracker>,
    started_at: Instant,
    baseline_windows: HashSet<u64>,
    last_poll: Instant,
    should_close: bool,
}

impl LaunchSplashView {
    pub fn new(
        game: Game,
        runner_label: String,
        theme: YoruTheme,
        events: EventBus,
        db: Arc<Database>,
        tracker: Arc<RunningTracker>,
        cx: &mut Context<Self>,
    ) -> Self {
        let hero_path = art_cache::resolve_local_hero(&game);
        let cover_path = art_cache::resolve_local_cover(&game);
        let baseline_windows = snapshot_niri_window_ids();
        let gid = game.id.clone();

        // Float, resize to exact 420x216, and center this splash window on niri as soon as it maps
        std::thread::spawn(|| {
            for delay in [40, 80, 140, 240] {
                std::thread::sleep(Duration::from_millis(delay));
                if float_splash_on_niri() {
                    break;
                }
            }
        });

        // Listen for game stop event so splash closes automatically
        let mut rx = events.subscribe();
        cx.spawn(async move |this, cx| {
            while let Ok(ev) = rx.recv().await {
                if let YoruEvent::GameStateChanged { game_id, state } = ev {
                    if game_id == gid && (state == "stopped" || state == "crashed") {
                        let _ = this.update(cx, |v, cx| {
                            v.should_close = true;
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        })
        .detach();

        Self {
            game,
            runner_label,
            hero_path,
            cover_path,
            theme,
            events,
            db,
            tracker,
            started_at: Instant::now(),
            baseline_windows,
            last_poll: Instant::now(),
            should_close: false,
        }
    }
}

impl Render for LaunchSplashView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.should_close || self.started_at.elapsed() > Duration::from_secs(45) {
            window.remove_window();
            return div().into_any_element();
        }

        // Poll niri window list every 350ms to auto-close as soon as the game window appears!
        if self.started_at.elapsed() > Duration::from_millis(900)
            && self.last_poll.elapsed() > Duration::from_millis(350)
        {
            self.last_poll = Instant::now();
            if has_new_game_window_on_niri(&self.baseline_windows) {
                self.should_close = true;
                window.remove_window();
                return div().into_any_element();
            }
        }

        // Continuous smooth 60/240Hz sweep animation
        let view = cx.entity().downgrade();
        window.on_next_frame(move |_, cx| {
            if let Some(e) = view.upgrade() {
                e.update(cx, |_, cx| cx.notify());
            }
        });

        let t = &self.theme;
        let elapsed = self.started_at.elapsed().as_secs_f32();
        let sweep = ((elapsed * 0.72) % 1.0) * 440.0 - 110.0;

        let mut banner = div()
            .w_full()
            .h(px(94.0))
            .relative()
            .overflow_hidden()
            .bg(t.surface_high);
        if let Some(ref hp) = self.hero_path {
            banner = banner.child(
                img(hp.clone())
                    .w_full()
                    .h_full()
                    .object_fit(gpui::ObjectFit::Cover),
            );
        }
        banner = banner
            .child(
                div().absolute().inset_0().bg(linear_gradient(
                    180.0,
                    linear_color_stop(rgba(0x090a0f55), 0.0),
                    linear_color_stop(rgb(0x131520), 1.0),
                )),
            )
            .child(
                div()
                    .absolute()
                    .bottom_2()
                    .left_4()
                    .right_4()
                    .flex()
                    .items_end()
                    .gap_3()
                    .when_some(self.cover_path.clone(), |el, cp| {
                        el.child(
                            div()
                                .w(px(42.0))
                                .h(px(62.0))
                                .rounded_lg()
                                .overflow_hidden()
                                .border_1()
                                .border_color(t.border_strong)
                                .child(
                                    img(cp)
                                        .w_full()
                                        .h_full()
                                        .rounded_lg()
                                        .object_fit(gpui::ObjectFit::Cover),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                    .text_color(t.text_primary)
                                    .truncate()
                                    .child(self.game.title.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .px_2()
                                            .py(px(1.0))
                                            .rounded_md()
                                            .bg(rgba(0x00000078))
                                            .border_1()
                                            .border_color(t.border_subtle)
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .child(self.runner_label.clone()),
                                    ),
                            ),
                    ),
            );

        div()
            .size_full()
            .bg(rgb(0x131520))
            .border_1()
            .border_color(t.primary_alpha(0.45))
            .rounded_2xl()
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_between()
            .child(banner)
            .child(
                div()
                    .px_4()
                    .py_2()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(if elapsed < 1.6 {
                                        "Запуск игры..."
                                    } else {
                                        "Ожидание окна игры..."
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.text_secondary)
                                    .child(format!("{:.0} с", elapsed)),
                            ),
                    )
                    // Glowing sweeping progress bar
                    .child(
                        div()
                            .w_full()
                            .h(px(4.0))
                            .rounded_full()
                            .bg(rgba(0xffffff18))
                            .overflow_hidden()
                            .relative()
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(px(sweep))
                                    .w(px(120.0))
                                    .rounded_full()
                                    .bg(t.primary),
                            ),
                    ),
            )
            .child(
                div()
                    .px_4()
                    .pb_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("splash-cancel")
                            .px_3()
                            .py_1p5()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(t.error_alpha(0.18))
                            .border_1()
                            .border_color(t.error_alpha(0.45))
                            .hover(|s| s.bg(t.error_alpha(0.32)))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(0xfca5a5))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, _| {
                                    let events = this.events.clone();
                                    let db = this.db.clone();
                                    let tracker = this.tracker.clone();
                                    let gid = this.game.id.clone();
                                    std::thread::spawn(move || {
                                        let _ = panic_kill_game(events, &db, tracker, &gid);
                                    });
                                    this.should_close = true;
                                    window.remove_window();
                                }),
                            )
                            .child(
                                svg()
                                    .path("icons/skull.svg")
                                    .size(px(13.0))
                                    .text_color(rgb(0xfca5a5)),
                            )
                            .child("Отменить"),
                    )
                    .child(
                        div()
                            .id("splash-hide")
                            .px_3()
                            .py_1p5()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(t.surface_high)
                            .border_1()
                            .border_color(t.border_subtle)
                            .text_xs()
                            .text_color(t.text_secondary)
                            .hover(|s| s.text_color(t.text_primary))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, _| {
                                    this.should_close = true;
                                    window.remove_window();
                                }),
                            )
                            .child("Скрыть"),
                    ),
            )
            .into_any_element()
    }
}

fn snapshot_niri_window_ids() -> HashSet<u64> {
    let mut set = HashSet::new();
    let Ok(out) = std::process::Command::new("niri")
        .args(["msg", "-j", "windows"])
        .output()
    else {
        return set;
    };
    if let Ok(serde_json::Value::Array(arr)) = serde_json::from_slice(&out.stdout) {
        for w in arr {
            if let Some(id) = w["id"].as_u64() {
                set.insert(id);
            }
        }
    }
    set
}

fn float_splash_on_niri() -> bool {
    let Ok(out) = std::process::Command::new("niri")
        .args(["msg", "-j", "windows"])
        .output()
    else {
        return false;
    };
    let Ok(serde_json::Value::Array(arr)) = serde_json::from_slice(&out.stdout) else {
        return false;
    };
    for w in arr {
        let app_id = w["app_id"].as_str().unwrap_or("");
        if app_id == "dev.nopox.yoru.splash" {
            if let Some(id) = w["id"].as_u64() {
                let id_str = id.to_string();
                let _ = std::process::Command::new("niri")
                    .args(["msg", "action", "move-window-to-floating", "--id", &id_str])
                    .status();
                let _ = std::process::Command::new("niri")
                    .args(["msg", "action", "set-window-width", "--id", &id_str, "420"])
                    .status();
                let _ = std::process::Command::new("niri")
                    .args(["msg", "action", "set-window-height", "--id", &id_str, "216"])
                    .status();
                let _ = std::process::Command::new("niri")
                    .args(["msg", "action", "center-window", "--id", &id_str])
                    .status();
                return true;
            }
        }
    }
    false
}

fn has_new_game_window_on_niri(baseline: &HashSet<u64>) -> bool {
    let Ok(out) = std::process::Command::new("niri")
        .args(["msg", "-j", "windows"])
        .output()
    else {
        return false;
    };
    let Ok(serde_json::Value::Array(arr)) = serde_json::from_slice(&out.stdout) else {
        return false;
    };
    for w in arr {
        let Some(id) = w["id"].as_u64() else {
            continue;
        };
        if baseline.contains(&id) {
            continue;
        }
        let app_id = w["app_id"].as_str().unwrap_or("").to_ascii_lowercase();
        if app_id.contains("yoru") || app_id == "steam" {
            continue;
        }
        return true;
    }
    false
}
