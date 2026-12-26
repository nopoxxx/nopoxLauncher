use crate::{audio_sfx, lerp_color, ui, vibe, YoruApp};
use gpui::{div, prelude::*, px, rgba, svg, Context, SharedString};
use yoru_core::{art_cache, git_sync, theme_sync};

pub const SETTINGS_TABS: [(&str, &str, &str, f32); 6] = [
    ("general", "Общие", "icons/settings.svg", 90.0),
    ("appearance", "Внешний вид", "icons/palette.svg", 128.0),
    ("audio", "Звук", "icons/sliders.svg", 82.0),
    ("accounts", "Аккаунты", "icons/gamepad-2.svg", 108.0),
    ("downloads", "Загрузки", "icons/download.svg", 106.0),
    ("cloud", "Облако", "icons/database.svg", 94.0),
];

pub fn settings_tab_rect(tab: &str) -> (f32, f32) {
    let mut x = 0.0_f32;
    for (id, _, _, w) in SETTINGS_TABS {
        if id == tab {
            return (x, w);
        }
        x += w + 4.0;
    }
    (0.0, SETTINGS_TABS[0].3)
}

impl YoruApp {
    pub(crate) fn render_settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let glass_pill_bg = rgba(0x12141ecc);

        let header = div()
            .px_8()
            .pt_6()
            .pb_4()
            .border_b_1()
            .border_color(t.border_subtle)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_3()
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
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        div()
                            .relative()
                            .p_1()
                            .rounded_2xl()
                            .bg(glass_pill_bg)
                            .border_1()
                            .border_color(t.border_subtle)
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(ui::sliding_indicator_h(
                                self.settings_pill_x,
                                self.settings_pill_w,
                                t.primary_alpha(0.25),
                                t.primary_alpha(0.45),
                            ))
                            .children(SETTINGS_TABS.into_iter().map(|(id, lbl, icon, tab_w)| {
                                let active = self.active_settings_tab == id;
                                let pt = self.pill_t(&format!("set-tab-{id}"), active);
                                div()
                                    .id(SharedString::from(format!("set-tab-{id}")))
                                    .w(px(tab_w))
                                    .py_2()
                                    .rounded_xl()
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .font_weight(if active {
                                        gpui::FontWeight::BOLD
                                    } else {
                                        gpui::FontWeight::MEDIUM
                                    })
                                    .text_color(lerp_color(t.text_secondary, t.text_primary, pt))
                                    .hover(|s| s.text_color(t.text_primary))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.active_settings_tab != id {
                                            this.active_settings_tab = id;
                                            this.subtab_anim_t = 0.0;
                                            this.settings_focus = None;
                                            this.scroll_target_y = 0.0;
                                            this.scroll_current_y = 0.0;
                                            if this.settings.ui_sounds_enabled {
                                                audio_sfx::play_ui_sound(
                                                    &this.settings.sound_pack,
                                                    this.settings.ui_sounds_volume,
                                                    false,
                                                );
                                            }
                                            cx.notify();
                                        }
                                    }))
                                    .child(
                                        svg()
                                            .path(icon)
                                            .size(px(13.0))
                                            .text_color(lerp_color(t.text_secondary, t.primary, pt)),
                                    )
                                    .child(lbl)
                            })),
                    )
                    .child(
                        div()
                            .id("set-save-top")
                            .px_4()
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .bg(t.primary)
                            .hover(|s| s.opacity(0.92))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .text_xs()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.on_primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let _ = this.db.save_settings(&this.settings);
                                this.settings_focus = None;
                                // Apply theme path immediately if edited
                                let pal = theme_sync::load_inir_palette(
                                    Some(this.settings.inir_colors_path.as_str()),
                                );
                                this.theme = crate::theme::YoruTheme::from_inir(
                                    &pal,
                                    this.settings.glass_opacity,
                                );
                                this.palette = pal;
                                // Apply download speed limits live
                                let dl = this.downloads.clone();
                                let down = this.settings.download_max_down_kbps;
                                let up = this.settings.download_max_up_kbps;
                                let bg = cx.background_executor().clone();
                                cx.spawn(async move |_, _| {
                                    bg.spawn(async move {
                                        if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                                            .enable_all()
                                            .build()
                                        {
                                            let _ = rt.block_on(dl.set_speed_limits(down, up));
                                        }
                                    })
                                    .await;
                                })
                                .detach();
                                if this.settings.ui_sounds_enabled {
                                    audio_sfx::play_ui_sound(
                                        &this.settings.sound_pack,
                                        this.settings.ui_sounds_volume,
                                        true,
                                    );
                                }
                                this.toast("Настройки сохранены");
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path("icons/save.svg")
                                    .size(px(14.0))
                                    .text_color(t.on_primary),
                            )
                            .child("Сохранить"),
                    ),
            );

        let st_ease = 1.0 - (1.0 - self.subtab_anim_t.clamp(0.0, 1.0)).powi(3);
        let st_slide = (1.0 - st_ease) * 10.0;

        let mut page = div()
            .w_full()
            .max_w(px(860.0))
            .pt(px(st_slide))
            .opacity(st_ease)
            .flex()
            .flex_col()
            .gap_5()
            .pb_10();

        match self.active_settings_tab {
            "general" => {
                // Language & core behavior
                let langs = [("ru", "Русский (RU)"), ("en", "English (EN)")];
                page = page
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
                                    .child("Язык и основные параметры"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .child("Язык интерфейса"),
                                    )
                                    .child(div().flex().gap_2().children(langs.into_iter().map(
                                        |(code, lbl)| {
                                            let active = self.settings.language == code;
                                            let pt = self.pill_t(&format!("set-lang-{code}"), active);
                                            div()
                                                .id(SharedString::from(format!("set-lang-{code}")))
                                                .px_4()
                                                .py_2()
                                                .rounded_xl()
                                                .cursor_pointer()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::MEDIUM)
                                                .bg(lerp_color(
                                                    rgba(0x00000038).into(),
                                                    t.primary_alpha(0.24),
                                                    pt,
                                                ))
                                                .border_1()
                                                .border_color(lerp_color(
                                                    rgba(0xffffff18).into(),
                                                    t.primary,
                                                    pt,
                                                ))
                                                .text_color(t.text_primary)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.settings.language = code.to_string();
                                                    let _ = this.db.save_settings(&this.settings);
                                                    cx.notify();
                                                }))
                                                .child(lbl)
                                        },
                                    ))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(ui::checkbox_row(
                                        t,
                                        "set-discord",
                                        "Discord Rich Presence (показывать текущую игру в статусе)",
                                        self.settings.discord_rpc_enabled,
                                        cx.listener(|this, _, _, cx| {
                                            this.settings.discord_rpc_enabled =
                                                !this.settings.discord_rpc_enabled;
                                            let _ = this.db.save_settings(&this.settings);
                                            cx.notify();
                                        }),
                                    ))
                                    .child(ui::checkbox_row(
                                        t,
                                        "set-def-gm",
                                        "Включать GameMode по умолчанию для новых игр",
                                        self.settings.default_use_gamemode,
                                        cx.listener(|this, _, _, cx| {
                                            this.settings.default_use_gamemode =
                                                !this.settings.default_use_gamemode;
                                            let _ = this.db.save_settings(&this.settings);
                                            cx.notify();
                                        }),
                                    )),
                            ),
                    );
            }

            "appearance" => {
                // Card size slider (11 stops: 120..260px)
                let card_stops: [f32; 11] = [
                    120.0, 134.0, 148.0, 162.0, 174.0, 186.0, 200.0, 214.0, 228.0, 244.0, 260.0,
                ];
                let card_idx = card_stops
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        ((*a - self.card_width).abs())
                            .partial_cmp(&((*b - self.card_width).abs()))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(5);
                let card_pct = card_idx as f32 / (card_stops.len() - 1) as f32;
                let card_stop_els: Vec<gpui::AnyElement> = card_stops
                    .into_iter()
                    .enumerate()
                    .map(|(i, w)| {
                        div()
                            .id(SharedString::from(format!("set-cw-{i}")))
                            .flex_1()
                            .h_full()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.card_width = w;
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect();

                // Opacity slider (0.40..1.00)
                let op_stops: [f32; 10] = [0.40, 0.48, 0.56, 0.64, 0.72, 0.78, 0.82, 0.88, 0.94, 1.00];
                let op_idx = op_stops
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        ((*a - self.settings.glass_opacity).abs())
                            .partial_cmp(&((*b - self.settings.glass_opacity).abs()))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(6);
                let op_pct = op_idx as f32 / (op_stops.len() - 1) as f32;
                let op_stop_els: Vec<gpui::AnyElement> = op_stops
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| {
                        div()
                            .id(SharedString::from(format!("set-op-{i}")))
                            .flex_1()
                            .h_full()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.glass_opacity = v;
                                this.theme =
                                    crate::theme::YoruTheme::from_inir(&this.palette, v);
                                let _ = this.db.save_settings(&this.settings);
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect();

                let seasons = [
                    ("auto", "Авто"),
                    ("off", "Выкл"),
                    ("snow", "Снег"),
                    ("sakura", "Сакура"),
                    ("leaves", "Листья"),
                    ("fireflies", "Светлячки"),
                ];

                page = page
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
                                    .child("Интерфейс и цвета"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_6()
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex()
                                                    .justify_between()
                                                    .text_xs()
                                                    .child(
                                                        div()
                                                            .text_color(t.text_secondary)
                                                            .child("Размер карточек"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(t.primary)
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .child(format!(
                                                                "{:.0} × {:.0} px",
                                                                self.card_width,
                                                                self.card_width * 1.5
                                                            )),
                                                    ),
                                            )
                                            .child(ui::slider_bar(t, card_pct, card_stop_els)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex()
                                                    .justify_between()
                                                    .text_xs()
                                                    .child(
                                                        div()
                                                            .text_color(t.text_secondary)
                                                            .child("Прозрачность фона"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(t.primary)
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .child(format!(
                                                                "{:.0}%",
                                                                self.settings.glass_opacity * 100.0
                                                            )),
                                                    ),
                                            )
                                            .child(ui::slider_bar(t, op_pct, op_stop_els)),
                                    ),
                            )
                            .child(ui::labeled_input(
                                t,
                                "set-colors-path",
                                "Путь к файлу палитры (colors.json)",
                                &self.settings.inir_colors_path,
                                "~/.local/state/quickshell/user/generated/colors.json",
                                self.settings_focus == Some(8),
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.settings_focus = Some(8);
                                    window.focus(&this.focus_handle, cx);
                                    cx.notify();
                                }),
                            )),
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
                            .gap_3p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(t.text_primary)
                                    .child("Атмосфера, Вайб и Маскот"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_3()
                                    .child(div().flex_1().child(ui::checkbox_row(
                                        t,
                                        "set-amb",
                                        "Динамический Ambient при наведении",
                                        self.settings.dynamic_ambient_enabled,
                                        cx.listener(|this, _, _, cx| {
                                            this.settings.dynamic_ambient_enabled =
                                                !this.settings.dynamic_ambient_enabled;
                                            let _ = this.db.save_settings(&this.settings);
                                            cx.notify();
                                        }),
                                    )))
                                    .child(div().flex_1().child(ui::checkbox_row(
                                        t,
                                        "set-wave",
                                        "Живая аудио-волна музыки",
                                        self.settings.audio_wave_enabled,
                                        cx.listener(|this, _, _, cx| {
                                            this.settings.audio_wave_enabled =
                                                !this.settings.audio_wave_enabled;
                                            let _ = this.db.save_settings(&this.settings);
                                            cx.notify();
                                        }),
                                    ))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_3()
                                    .child(div().flex_1().child(ui::checkbox_row(
                                        t,
                                        "set-cat",
                                        "Маскот-котик Yoru",
                                        self.mascot_enabled,
                                        cx.listener(|this, _, _, cx| {
                                            this.mascot_enabled = !this.mascot_enabled;
                                            cx.notify();
                                        }),
                                    )))
                                    .child(div().flex_1().child(ui::checkbox_row(
                                        t,
                                        "set-cat-bub",
                                        "Реплики котика",
                                        self.mascot_bubbles,
                                        cx.listener(|this, _, _, cx| {
                                            this.mascot_bubbles = !this.mascot_bubbles;
                                            cx.notify();
                                        }),
                                    ))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_3()
                                    .child(div().flex_1().child(ui::checkbox_row(
                                        t,
                                        "set-dvd",
                                        "DVD-заставка из постера при простое",
                                        self.settings.dvd_screensaver_enabled,
                                        cx.listener(|this, _, _, cx| {
                                            this.settings.dvd_screensaver_enabled =
                                                !this.settings.dvd_screensaver_enabled;
                                            let _ = this.db.save_settings(&this.settings);
                                            cx.notify();
                                        }),
                                    )))
                                    .child(
                                        div()
                                            .id("set-dvd-test")
                                            .px_3p5()
                                            .py_2()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .bg(rgba(0x00000040))
                                            .border_1()
                                            .border_color(rgba(0xffffff1a))
                                            .hover(|s| s.border_color(t.primary))
                                            .text_xs()
                                            .text_color(t.text_primary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.dvd_screensaver =
                                                    Some(vibe::DvdScreensaverState::from_games(
                                                        &this.games,
                                                    ));
                                                cx.notify();
                                            }))
                                            .child("Тест DVD"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .child("Сезонные частицы"),
                                    )
                                    .child(div().flex().flex_wrap().gap_1p5().children(
                                        seasons.into_iter().map(|(id, lbl)| {
                                            let active = self.settings.seasonal_effect == id;
                                            let pt = self.pill_t(&format!("set-sea-{id}"), active);
                                            div()
                                                .id(SharedString::from(format!("set-sea-{id}")))
                                                .px_3()
                                                .py_1p5()
                                                .rounded_xl()
                                                .cursor_pointer()
                                                .text_xs()
                                                .bg(lerp_color(
                                                    rgba(0x00000038).into(),
                                                    t.primary_alpha(0.24),
                                                    pt,
                                                ))
                                                .border_1()
                                                .border_color(lerp_color(
                                                    rgba(0xffffff18).into(),
                                                    t.primary,
                                                    pt,
                                                ))
                                                .text_color(t.text_primary)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.settings.seasonal_effect = id.to_string();
                                                    let _ = this.db.save_settings(&this.settings);
                                                    cx.notify();
                                                }))
                                                .child(lbl)
                                        }),
                                    )),
                            ),
                    );
            }

            "audio" => {
                let packs = [
                    ("glass", "Тёплое стекло"),
                    ("soft", "Мягкий клик"),
                    ("arcade", "Аркада"),
                ];
                let vol_stops: [f32; 11] = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
                let sfx_idx = vol_stops
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        ((*a - self.settings.ui_sounds_volume).abs())
                            .partial_cmp(&((*b - self.settings.ui_sounds_volume).abs()))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(5);
                let sfx_pct = sfx_idx as f32 / (vol_stops.len() - 1) as f32;
                let sfx_els: Vec<gpui::AnyElement> = vol_stops
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| {
                        div()
                            .id(SharedString::from(format!("set-sfxv-{i}")))
                            .flex_1()
                            .h_full()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.ui_sounds_volume = v;
                                let _ = this.db.save_settings(&this.settings);
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect();

                let amb_idx = vol_stops
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        ((*a - self.settings.ambient_music_volume).abs())
                            .partial_cmp(&((*b - self.settings.ambient_music_volume).abs()))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(2);
                let amb_pct = amb_idx as f32 / (vol_stops.len() - 1) as f32;
                let amb_els: Vec<gpui::AnyElement> = vol_stops
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| {
                        div()
                            .id(SharedString::from(format!("set-ambv-{i}")))
                            .flex_1()
                            .h_full()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.ambient_music_volume = v;
                                let _ = this.db.save_settings(&this.settings);
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect();

                let cur_pack = match self.settings.sound_pack.as_str() {
                    "soft" | "switch" => "soft",
                    "arcade" | "ps5" => "arcade",
                    _ => "glass",
                };

                page = page.child(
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
                                .child("Звуки интерфейса и эмбиент"),
                        )
                        .child(ui::checkbox_row(
                            t,
                            "set-sfx-en",
                            "Звуки интерфейса при кликах и переключениях",
                            self.settings.ui_sounds_enabled,
                            cx.listener(|this, _, _, cx| {
                                this.settings.ui_sounds_enabled = !this.settings.ui_sounds_enabled;
                                let _ = this.db.save_settings(&this.settings);
                                if this.settings.ui_sounds_enabled {
                                    audio_sfx::play_ui_sound(
                                        &this.settings.sound_pack,
                                        this.settings.ui_sounds_volume,
                                        true,
                                    );
                                }
                                cx.notify();
                            }),
                        ))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(div().flex().gap_2().children(packs.into_iter().map(
                                    |(id, lbl)| {
                                        let active = cur_pack == id;
                                        let pt = self.pill_t(&format!("set-pack-{id}"), active);
                                        div()
                                            .id(SharedString::from(format!("set-pack-{id}")))
                                            .px_3p5()
                                            .py_1p5()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .text_xs()
                                            .bg(lerp_color(
                                                rgba(0x00000038).into(),
                                                t.primary_alpha(0.24),
                                                pt,
                                            ))
                                            .border_1()
                                            .border_color(lerp_color(
                                                rgba(0xffffff18).into(),
                                                t.primary,
                                                pt,
                                            ))
                                            .text_color(t.text_primary)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.settings.sound_pack = id.to_string();
                                                let _ = this.db.save_settings(&this.settings);
                                                audio_sfx::play_ui_sound(
                                                    id,
                                                    this.settings.ui_sounds_volume,
                                                    true,
                                                );
                                                cx.notify();
                                            }))
                                            .child(lbl)
                                    },
                                )))
                                .child(
                                    div()
                                        .id("set-sfx-test")
                                        .px_3p5()
                                        .py_1p5()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .bg(rgba(0x00000040))
                                        .border_1()
                                        .border_color(rgba(0xffffff1a))
                                        .hover(|s| s.border_color(t.primary))
                                        .text_xs()
                                        .text_color(t.text_primary)
                                        .on_click(cx.listener(|this, _, _, _| {
                                            audio_sfx::play_ui_sound(
                                                &this.settings.sound_pack,
                                                this.settings.ui_sounds_volume.max(0.25),
                                                true,
                                            );
                                        }))
                                        .child("Тест"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .justify_between()
                                        .text_xs()
                                        .child(
                                            div()
                                                .text_color(t.text_secondary)
                                                .child("Громкость звуков интерфейса"),
                                        )
                                        .child(
                                            div()
                                                .text_color(t.primary)
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .child(format!(
                                                    "{:.0}%",
                                                    self.settings.ui_sounds_volume * 100.0
                                                )),
                                        ),
                                )
                                .child(ui::slider_bar(t, sfx_pct, sfx_els)),
                        )
                        .child(
                            div()
                                .pt_3()
                                .border_t_1()
                                .border_color(rgba(0xffffff14))
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(ui::checkbox_row(
                                    t,
                                    "set-amb-mus",
                                    "Фоновый эмбиент в меню (авто-затухание при запуске игры)",
                                    self.settings.ambient_music_enabled,
                                    cx.listener(|this, _, _, cx| {
                                        this.settings.ambient_music_enabled =
                                            !this.settings.ambient_music_enabled;
                                        let _ = this.db.save_settings(&this.settings);
                                        cx.notify();
                                    }),
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex()
                                                .justify_between()
                                                .text_xs()
                                                .child(
                                                    div()
                                                        .text_color(t.text_secondary)
                                                        .child("Громкость эмбиента"),
                                                )
                                                .child(
                                                    div()
                                                        .text_color(t.primary)
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .child(format!(
                                                            "{:.0}%",
                                                            self.settings.ambient_music_volume
                                                                * 100.0
                                                        )),
                                                ),
                                        )
                                        .child(ui::slider_bar(t, amb_pct, amb_els)),
                                ),
                        ),
                );
            }

            "accounts" => {
                let masked = !self.reveal_api_keys;
                page = page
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
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.text_primary)
                                            .child("Steam, SteamGridDB и PrismLauncher"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .id("set-toggle-keys")
                                                    .px_3()
                                                    .py_1p5()
                                                    .rounded_xl()
                                                    .cursor_pointer()
                                                    .bg(rgba(0x00000040))
                                                    .border_1()
                                                    .border_color(rgba(0xffffff1a))
                                                    .hover(|s| s.border_color(t.primary))
                                                    .text_xs()
                                                    .text_color(t.text_secondary)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.reveal_api_keys =
                                                            !this.reveal_api_keys;
                                                        cx.notify();
                                                    }))
                                                    .child(if self.reveal_api_keys {
                                                        "Скрыть ключи"
                                                    } else {
                                                        "Показать ключи"
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .id("set-dress-lib")
                                                    .px_3p5()
                                                    .py_1p5()
                                                    .rounded_xl()
                                                    .cursor_pointer()
                                                    .bg(t.primary_alpha(0.22))
                                                    .border_1()
                                                    .border_color(t.primary)
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(t.text_primary)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        art_cache::prefetch_missing_covers(
                                                            this.games.clone(),
                                                            this.settings.steamgriddb_api_key.clone(),
                                                            this.events.clone(),
                                                        );
                                                        this.toast(
                                                            "Подбираем недостающие обложки и арты...",
                                                        );
                                                        cx.notify();
                                                    }))
                                                    .child("Одеть библиотеку"),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_4()
                                    .child(div().flex_1().child(ui::labeled_input(
                                        t,
                                        "set-steam-key",
                                        "Steam Web API Key",
                                        &self.settings.steam_api_key,
                                        "Вставьте ключ (Ctrl+V)",
                                        self.settings_focus == Some(0),
                                        masked,
                                        cx.listener(|this, _, window, cx| {
                                            this.settings_focus = Some(0);
                                            window.focus(&this.focus_handle, cx);
                                            cx.notify();
                                        }),
                                    )))
                                    .child(div().flex_1().child(ui::labeled_input(
                                        t,
                                        "set-steam-id",
                                        "SteamID64",
                                        &self.settings.steam_id,
                                        "7656119...",
                                        self.settings_focus == Some(1),
                                        false,
                                        cx.listener(|this, _, window, cx| {
                                            this.settings_focus = Some(1);
                                            window.focus(&this.focus_handle, cx);
                                            cx.notify();
                                        }),
                                    ))),
                            )
                            .child(ui::labeled_input(
                                t,
                                "set-steam-path",
                                "Кастомный путь к Steam (опционально)",
                                &self.settings.steam_path,
                                "~/.local/share/Steam",
                                self.settings_focus == Some(9),
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.settings_focus = Some(9);
                                    window.focus(&this.focus_handle, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(ui::labeled_input(
                                t,
                                "set-sgdb-key",
                                "SteamGridDB API Key",
                                &self.settings.steamgriddb_api_key,
                                "Для автоматических постеров, баннеров и логотипов",
                                self.settings_focus == Some(2),
                                masked,
                                cx.listener(|this, _, window, cx| {
                                    this.settings_focus = Some(2);
                                    window.focus(&this.focus_handle, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(ui::labeled_input(
                                t,
                                "set-prism-dir",
                                "Папка данных PrismLauncher",
                                &self.settings.prism_data_dir,
                                "~/.local/share/PrismLauncher",
                                self.settings_focus == Some(3),
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.settings_focus = Some(3);
                                    window.focus(&this.focus_handle, cx);
                                    cx.notify();
                                }),
                            )),
                    );
            }

            "downloads" => {
                // Speed limits (KB/s): 0=unlimited, 5MB/s, 10, 25, 50, 100
                let down_stops: [u64; 6] = [0, 5_120, 10_240, 25_600, 51_200, 102_400];
                let up_stops: [u64; 6] = [0, 1_024, 2_048, 5_120, 10_240, 25_600];
                let d_idx = down_stops
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, &v)| v.abs_diff(self.settings.download_max_down_kbps))
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                let d_pct = d_idx as f32 / (down_stops.len() - 1) as f32;
                let d_els: Vec<gpui::AnyElement> = down_stops
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| {
                        div()
                            .id(SharedString::from(format!("set-dlim-{i}")))
                            .flex_1()
                            .h_full()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.download_max_down_kbps = v;
                                let _ = this.db.save_settings(&this.settings);
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect();

                let u_idx = up_stops
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, &v)| v.abs_diff(self.settings.download_max_up_kbps))
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                let u_pct = u_idx as f32 / (up_stops.len() - 1) as f32;
                let u_els: Vec<gpui::AnyElement> = up_stops
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| {
                        div()
                            .id(SharedString::from(format!("set-ulim-{i}")))
                            .flex_1()
                            .h_full()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.settings.download_max_up_kbps = v;
                                let _ = this.db.save_settings(&this.settings);
                                cx.notify();
                            }))
                            .into_any_element()
                    })
                    .collect();

                let fmt_lim = |kbps: u64| -> String {
                    if kbps == 0 {
                        "Без лимита".to_string()
                    } else {
                        format!("{} МБ/с", kbps / 1024)
                    }
                };

                let mut src_list = div().flex().flex_col().gap_2();
                for s in &self.dl_sources {
                    let sid_del = s.id.clone();
                    src_list = src_list.child(
                        div()
                            .px_3p5()
                            .py_2p5()
                            .rounded_xl()
                            .bg(rgba(0x00000038))
                            .border_1()
                            .border_color(rgba(0xffffff12))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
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
                                            .child(s.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .truncate()
                                            .child(format!("{} записей • {}", s.item_count, s.url)),
                                    ),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("set-del-src-{}", s.id)))
                                    .p_1p5()
                                    .rounded_lg()
                                    .cursor_pointer()
                                    .bg(t.error_alpha(0.16))
                                    .hover(|st| st.bg(t.error_alpha(0.28)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let _ = this.db.delete_download_source(&sid_del);
                                        this.dl_sources = this
                                            .db
                                            .list_download_sources()
                                            .unwrap_or_default();
                                        this.toast("Каталог удалён");
                                        cx.notify();
                                    }))
                                    .child(
                                        svg()
                                            .path("icons/trash-2.svg")
                                            .size(px(14.0))
                                            .text_color(t.error),
                                    ),
                            ),
                    );
                }

                page = page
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
                                    .child("Папки и лимиты скорости"),
                            )
                            .child(ui::labeled_input(
                                t,
                                "set-dl-dir",
                                "Служебная папка загрузок",
                                &self.settings.default_download_dir,
                                "~/.local/share/yoru/downloads",
                                self.settings_focus == Some(4),
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.settings_focus = Some(4);
                                    window.focus(&this.focus_handle, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(ui::labeled_input(
                                t,
                                "set-inst-dir",
                                "Папка установленных игр",
                                &self.settings.default_install_dir,
                                "~/Games",
                                self.settings_focus == Some(5),
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.settings_focus = Some(5);
                                    window.focus(&this.focus_handle, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .gap_6()
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex()
                                                    .justify_between()
                                                    .text_xs()
                                                    .child(
                                                        div()
                                                            .text_color(t.text_secondary)
                                                            .child("Лимит скачивания"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(t.primary)
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .child(fmt_lim(
                                                                self.settings
                                                                    .download_max_down_kbps,
                                                            )),
                                                    ),
                                            )
                                            .child(ui::slider_bar(t, d_pct, d_els)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex()
                                                    .justify_between()
                                                    .text_xs()
                                                    .child(
                                                        div()
                                                            .text_color(t.text_secondary)
                                                            .child("Лимит отдачи"),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(t.primary)
                                                            .font_weight(gpui::FontWeight::BOLD)
                                                            .child(fmt_lim(
                                                                self.settings.download_max_up_kbps,
                                                            )),
                                                    ),
                                            )
                                            .child(ui::slider_bar(t, u_pct, u_els)),
                                    ),
                            )
                            .child(ui::checkbox_row(
                                t,
                                "set-autopause",
                                "Автоматически ставить загрузки на паузу во время игры",
                                self.settings.auto_pause_downloads_in_game,
                                cx.listener(|this, _, _, cx| {
                                    this.settings.auto_pause_downloads_in_game =
                                        !this.settings.auto_pause_downloads_in_game;
                                    let _ = this.db.save_settings(&this.settings);
                                    cx.notify();
                                }),
                            )),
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
                                            .child(format!(
                                                "Каталоги загрузок ({})",
                                                self.dl_sources.len()
                                            )),
                                    )
                                    .child(
                                        div()
                                            .id("set-refresh-srcs")
                                            .px_3()
                                            .py_1p5()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .bg(rgba(0x00000040))
                                            .border_1()
                                            .border_color(rgba(0xffffff1a))
                                            .hover(|s| s.border_color(t.primary))
                                            .text_xs()
                                            .text_color(t.text_primary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let dl = this.downloads.clone();
                                                let db = this.db.clone();
                                                let bg = cx.background_executor().clone();
                                                this.toast("Обновление каталогов...");
                                                cx.notify();
                                                cx.spawn(async move |view, cx| {
                                                    let res = bg
                                                        .spawn(async move {
                                                            let rt = tokio::runtime::Builder::new_current_thread()
                                                                .enable_all()
                                                                .build()
                                                                .ok()?;
                                                            rt.block_on(dl.refresh_all_sources(&db)).ok()
                                                        })
                                                        .await;
                                                    let _ = view.update(cx, |app, cx| {
                                                        if let Some(srcs) = res {
                                                            app.dl_sources = srcs;
                                                            app.toast("Каталоги обновлены");
                                                        }
                                                        cx.notify();
                                                    });
                                                })
                                                .detach();
                                            }))
                                            .child("Обновить все"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().flex_1().child(ui::text_input(
                                        t,
                                        "set-new-src",
                                        &self.new_source_url,
                                        "Вставьте ссылку на JSON-каталог (Ctrl+V)...",
                                        self.settings_focus == Some(7),
                                        false,
                                        None,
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
                                            .py_2p5()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .bg(t.primary)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.on_primary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let url = this.new_source_url.trim().to_string();
                                                if url.is_empty() {
                                                    return;
                                                }
                                                let dl = this.downloads.clone();
                                                let db = this.db.clone();
                                                let bg = cx.background_executor().clone();
                                                this.new_source_url.clear();
                                                this.settings_focus = None;
                                                this.toast("Загружаем каталог...");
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
                                                        match res {
                                                            Ok(s) => {
                                                                app.dl_sources = app
                                                                    .db
                                                                    .list_download_sources()
                                                                    .unwrap_or_default();
                                                                app.toast(format!(
                                                                    "Каталог «{}» подключён",
                                                                    s.name
                                                                ));
                                                            }
                                                            Err(e) => app.toast(e),
                                                        }
                                                        cx.notify();
                                                    });
                                                })
                                                .detach();
                                            }))
                                            .child("Добавить"),
                                    ),
                            )
                            .child(src_list),
                    );
            }

            _ => {
                // "cloud": Save Backups + Git Sync
                let sync_status_txt = if self.git_status.initialized {
                    format!(
                        "Подключено • {}",
                        self.git_status.last_commit.as_deref().unwrap_or("готово к синхронизации")
                    )
                } else {
                    "Репозиторий не инициализирован".to_string()
                };

                page = page.child(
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
                                .child("Бэкапы сейвов и облачная синхронизация"),
                        )
                        .child(ui::checkbox_row(
                            t,
                            "set-autobackup",
                            "Автоматический бэкап сохранений после выхода из игры",
                            self.settings.auto_backup_saves,
                            cx.listener(|this, _, _, cx| {
                                this.settings.auto_backup_saves = !this.settings.auto_backup_saves;
                                let _ = this.db.save_settings(&this.settings);
                                cx.notify();
                            }),
                        ))
                        .child(ui::labeled_input(
                            t,
                            "set-git-url",
                            "Git-репозиторий для синхронизации библиотеки и сейвов",
                            &self.settings.git_sync_repo_url,
                            "git@github.com:user/yoru-sync.git",
                            self.settings_focus == Some(6),
                            false,
                            cx.listener(|this, _, window, cx| {
                                this.settings_focus = Some(6);
                                window.focus(&this.focus_handle, cx);
                                cx.notify();
                            }),
                        ))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.text_secondary)
                                        .child(sync_status_txt),
                                )
                                .child(
                                    div()
                                        .id("set-git-sync")
                                        .px_4()
                                        .py_2()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .bg(t.primary)
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.on_primary)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let db = this.db.clone();
                                            let url = this.settings.git_sync_repo_url.clone();
                                            let bg = cx.background_executor().clone();
                                            this.toast("Синхронизация Git...");
                                            cx.notify();
                                            cx.spawn(async move |view, cx| {
                                                let res = bg
                                                    .spawn(async move {
                                                        if !url.trim().is_empty() {
                                                            let _ = git_sync::git_sync_init(&db, &url);
                                                        }
                                                        git_sync::git_sync_now(&db, &url)
                                                    })
                                                    .await;
                                                let _ = view.update(cx, |app, cx| {
                                                    match res {
                                                        Ok(st) => {
                                                            app.git_status = st;
                                                            app.toast("Синхронизация завершена");
                                                        }
                                                        Err(e) => app.toast(e),
                                                    }
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        }))
                                        .child("Синхронизировать"),
                                ),
                        ),
                );
            }
        }

        div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(header)
            .child(
                div()
                    .id("settings-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_handle)
                    .on_scroll(cx.listener(Self::handle_library_wheel))
                    .px_8()
                    .py_6()
                    .child(div().w_full().flex().justify_center().child(page)),
            )
    }
}
