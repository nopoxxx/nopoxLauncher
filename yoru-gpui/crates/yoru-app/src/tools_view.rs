use crate::{format_bytes, YoruApp};
use gpui::{
    canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, relative, rgb, rgba,
    svg, Context, PathBuilder, SharedString,
};
use yoru_core::importers::external;
use yoru_core::runners::{
    fetch_proton_releases, install_proton_release, list_installed_protons,
};
use yoru_core::{disks, mangohud, prefix_tools};

impl YoruApp {
    fn fetch_proton_list(&mut self, flavor: &'static str, cx: &mut Context<Self>) {
        self.proton_flavor = flavor;
        self.proton_loading = true;
        self.proton_releases.clear();
        let bg = cx.background_executor().clone();
        cx.notify();
        cx.spawn(async move |view, cx| {
            let res = bg
                .spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(fetch_proton_releases(flavor))
                })
                .await;
            let _ = view.update(cx, |app, cx| {
                app.proton_loading = false;
                match res {
                    Ok(list) => {
                        let n = list.len();
                        app.proton_releases = list;
                        app.toast(format!("Загружено релизов: {n}"));
                    }
                    Err(e) => app.toast(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn start_install_proton(
        &mut self,
        tag: String,
        url: String,
        cx: &mut Context<Self>,
    ) {
        let prog = self.proton_dl_progress.clone();
        if let Ok(mut g) = prog.lock() {
            *g = Some((tag.clone(), 0, 0, "downloading".to_string()));
        }
        let flavor = self.proton_flavor;
        let bg = cx.background_executor().clone();
        let tag_toast = tag.clone();
        self.toast(format!("Скачиваем {tag_toast}..."));
        cx.notify();
        cx.spawn(async move |view, cx| {
            let prog_cb = prog.clone();
            let tag_inner = tag.clone();
            let res = bg
                .spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(install_proton_release(&tag_inner, &url, |dl, tot, st| {
                        if let Ok(mut g) = prog_cb.lock() {
                            *g = Some((tag_inner.clone(), dl, tot, st.to_string()));
                        }
                    }))
                })
                .await;
            if let Ok(mut g) = prog.lock() {
                *g = None;
            }
            let _ = view.update(cx, |app, cx| {
                app.installed_protons = list_installed_protons();
                match res {
                    Ok(_) => {
                        app.toast(format!("{tag} установлен!"));
                        app.fetch_proton_list(flavor, cx);
                    }
                    Err(e) => app.toast(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_tools(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;
        let glass_pill_bg = rgba(0x12141ecc);

        let tabs: [(&'static str, &'static str, &'static str, f32); 5] = [
            ("proton", "Proton", "icons/cpu.svg", 92.0),
            ("mangohud", "MangoHud", "icons/gauge.svg", 116.0),
            ("shaders", "Шейдеры", "icons/flame.svg", 112.0),
            ("storage", "Место на диске", "icons/pie-chart.svg", 152.0),
            ("import", "Синхр. и импорт", "icons/folder-input.svg", 158.0),
        ];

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
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .child(
                        svg()
                            .path("icons/wrench.svg")
                            .size(px(22.0))
                            .text_color(t.primary),
                    )
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .child("Инструменты Linux"),
                    ),
            )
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
                    .child(crate::ui::sliding_indicator_h(
                        self.tools_pill_x,
                        self.tools_pill_w,
                        t.primary_alpha(0.25),
                        t.primary_alpha(0.45),
                    ))
                    .children(tabs.into_iter().map(|(id, lbl, icon, tab_w)| {
                        let active = self.active_tool_tab == id;
                        let pt = self.pill_t(&format!("tool-tab-{id}"), active);
                        div()
                            .id(SharedString::from(format!("tool-tab-{id}")))
                            .w(px(tab_w))
                            .py_2()
                            .rounded_xl()
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .text_xs()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(crate::lerp_color(t.text_secondary, t.text_primary, pt))
                            .hover(|s| s.text_color(t.text_primary))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.active_tool_tab != id {
                                    this.active_tool_tab = id;
                                    this.subtab_anim_t = 0.0;
                                    this.mangohud_pos_open = false;
                                    this.sfx(crate::audio_sfx::SfxKind::Click);
                                }
                                this.scroll_target_y = 0.0;
                                this.scroll_current_y = 0.0;
                                if id == "storage" && this.storage_breakdown.is_none() {
                                    let db = this.db.clone();
                                    let bg = cx.background_executor().clone();
                                    cx.spawn(async move |view, cx| {
                                        let res = bg
                                            .spawn(async move { disks::analyze_storage(&db).ok() })
                                            .await;
                                        let _ = view.update(cx, |app, cx| {
                                            app.storage_breakdown = res;
                                            cx.notify();
                                        });
                                    })
                                    .detach();
                                }
                                cx.notify();
                            }))
                            .child(
                                svg()
                                    .path(icon)
                                    .size(px(14.0))
                                    .text_color(crate::lerp_color(t.text_secondary, t.primary, pt)),
                            )
                            .child(lbl)
                    })),
            );

        let st_ease = 1.0 - (1.0 - self.subtab_anim_t.clamp(0.0, 1.0)).powi(3);
        let st_slide = (1.0 - st_ease) * 10.0;

        let mut page = div()
            .w_full()
            .max_w(px(if self.active_tool_tab == "mangohud" {
                1152.0
            } else {
                1024.0
            }))
            .pt(px(st_slide))
            .opacity(st_ease)
            .flex()
            .flex_col()
            .gap_6()
            .pb_10();

        match self.active_tool_tab {
            "proton" => {
                // Active Proton Download Progress Bar (if installing)
                let dl_snap = self.proton_dl_progress.lock().ok().and_then(|g| g.clone());
                if let Some((tag, dl_b, tot_b, stage)) = dl_snap {
                    let pct = if stage == "extracting" {
                        1.0
                    } else if tot_b > 0 {
                        (dl_b as f32 / tot_b as f32).clamp(0.02, 1.0)
                    } else {
                        0.15
                    };
                    let status_txt = if stage == "extracting" {
                        format!("{tag} — Распаковка в compatibilitytools.d...")
                    } else {
                        format!(
                            "{tag} — {:.0}% ({} / {})",
                            pct * 100.0,
                            format_bytes(dl_b as i64),
                            format_bytes(tot_b as i64)
                        )
                    };
                    page = page.child(
                        div()
                            .p_4()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.primary_alpha(0.55))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(status_txt),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .h(px(8.0))
                                    .rounded_full()
                                    .bg(rgba(0x00000066))
                                    .overflow_hidden()
                                    .child(div().h_full().w(relative(pct)).bg(t.primary)),
                            ),
                    );
                }

                // Card 1: Installed Protons (2-col grid of dark cards matching ToolsView.svelte)
                let mut rows = div().flex().flex_col().gap_3();
                for pair in self.installed_protons.chunks(2) {
                    let mut r = div().flex().gap_3();
                    for p in pair {
                        let p_path = p.path.clone();
                        let p_name = p.name.clone();
                        r = r.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .p_3p5()
                                .rounded_xl()
                                .bg(rgba(0x00000040))
                                .border_1()
                                .border_color(rgba(0xffffff18))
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
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.text_primary)
                                                .truncate()
                                                .child(p.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.text_secondary)
                                                .child(format!(
                                                    "{}  •  {}",
                                                    p.source,
                                                    format_bytes(p.size_bytes as i64)
                                                )),
                                        ),
                                )
                                .when(p.removable, |el| {
                                    el.child(
                                        div()
                                            .id(SharedString::from(format!("rm-proton-{}", p_name)))
                                            .p_2()
                                            .rounded_xl()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(t.error_alpha(0.2)))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if std::fs::remove_dir_all(&p_path).is_ok() {
                                                    this.installed_protons =
                                                        list_installed_protons();
                                                    this.toast(format!("Удалён {p_name}"));
                                                } else {
                                                    this.toast("Не удалось удалить версию Proton");
                                                }
                                                cx.notify();
                                            }))
                                            .child(
                                                svg()
                                                    .path("icons/trash-2.svg")
                                                    .size(px(15.0))
                                                    .text_color(t.error),
                                            ),
                                    )
                                }),
                        );
                    }
                    if pair.len() == 1 {
                        r = r.child(div().flex_1());
                    }
                    rows = rows.child(r);
                }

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
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.text_primary)
                                        .child(format!(
                                            "Установленные версии Proton ({})",
                                            self.installed_protons.len()
                                        )),
                                )
                                .child(
                                    div()
                                        .id("tools-refresh-protons")
                                        .px_3()
                                        .py_1p5()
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
                                            this.installed_protons = list_installed_protons();
                                            this.toast(format!(
                                                "Найдено версий Proton: {}",
                                                this.installed_protons.len()
                                            ));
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
                        )
                        .child(rows),
                );

                // Card 2: Proton Releases Downloader (GE-Proton / CachyOS / EM / Wine-GE)
                let flavors: [(&str, &str, &str); 4] = [
                    ("ge", "GE-Proton", "GloriousEggroll/proton-ge-custom"),
                    ("cachyos", "Proton-CachyOS (SLR)", "CachyOS/proton-cachyos"),
                    ("em", "Proton-EM", "Etaash-mathamsetty/Proton"),
                    ("wine-ge", "Wine-GE", "GloriousEggroll/wine-ge-custom"),
                ];
                let (cur_id, cur_lbl, cur_repo) = flavors
                    .iter()
                    .find(|(id, _, _)| *id == self.proton_flavor)
                    .copied()
                    .unwrap_or(flavors[0]);
                let is_installing = self
                    .proton_dl_progress
                    .lock()
                    .ok()
                    .map(|g| g.is_some())
                    .unwrap_or(false);

                let mut rel_list = div().flex().flex_col().gap_2();
                if self.proton_loading {
                    rel_list = rel_list.child(
                        div()
                            .py_3()
                            .text_xs()
                            .text_color(t.text_secondary)
                            .child(format!("Загружаем релизы {cur_lbl} с GitHub...")),
                    );
                } else {
                    for rel in &self.proton_releases {
                        let tag_dl = rel.tag_name.clone();
                        let url_dl = rel.download_url.clone();
                        let date_s = rel.published_at.get(0..10).unwrap_or("");
                        rel_list = rel_list.child(
                            div()
                                .p_3p5()
                                .rounded_xl()
                                .bg(rgba(0x00000040))
                                .border_1()
                                .border_color(rgba(0xffffff18))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_4()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(t.text_primary)
                                                .child(rel.tag_name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.text_secondary)
                                                .child(format!(
                                                    "{date_s}  •  {}",
                                                    format_bytes(rel.size_bytes as i64)
                                                )),
                                        ),
                                )
                                .child(if rel.installed {
                                    div()
                                        .px_3()
                                        .py_1p5()
                                        .rounded_xl()
                                        .bg(t.emerald_alpha(0.2))
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.emerald)
                                        .child(
                                            svg()
                                                .path("icons/check.svg")
                                                .size(px(13.0))
                                                .text_color(t.emerald),
                                        )
                                        .child("Установлено")
                                        .into_any_element()
                                } else {
                                    div()
                                        .id(SharedString::from(format!("inst-pr-{}", rel.tag_name)))
                                        .px_3p5()
                                        .py_2()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .bg(glass_pill_bg)
                                        .border_1()
                                        .border_color(t.border_subtle)
                                        .hover(|s| s.border_color(t.primary))
                                        .opacity(if is_installing { 0.45 } else { 1.0 })
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(t.text_primary)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if is_installing {
                                                return;
                                            }
                                            this.start_install_proton(
                                                tag_dl.clone(),
                                                url_dl.clone(),
                                                cx,
                                            );
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/download.svg")
                                                .size(px(13.0))
                                                .text_color(t.primary),
                                        )
                                        .child("Установить")
                                        .into_any_element()
                                }),
                        );
                    }
                }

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
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.text_primary)
                                                .child(format!("{cur_lbl} ({cur_repo})")),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.text_secondary)
                                                .child("Устанавливается в ~/.local/share/Steam/compatibilitytools.d/ (доступно и в Steam, и в umu-run)"),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("tools-fetch-proton-rel")
                                        .px_4()
                                        .py_2()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .bg(t.primary)
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.on_primary)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.fetch_proton_list(cur_id, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/refresh-cw.svg")
                                                .size(px(13.0))
                                                .text_color(t.on_primary),
                                        )
                                        .child(if self.proton_loading {
                                            "Загрузка..."
                                        } else {
                                            "Загрузить список релизов"
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_2()
                                .children(flavors.into_iter().map(|(id, lbl, _)| {
                                    let active = self.proton_flavor == id;
                                    let pt = self.pill_t(&format!("pflv-{id}"), active);
                                    div()
                                        .id(SharedString::from(format!("pflv-{id}")))
                                        .px_3p5()
                                        .py_1p5()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .bg(crate::lerp_color(
                                            rgba(0x00000000).into(),
                                            t.primary_alpha(0.24),
                                            pt,
                                        ))
                                        .border_1()
                                        .border_color(crate::lerp_color(
                                            t.border_subtle,
                                            t.primary_alpha(0.55),
                                            pt,
                                        ))
                                        .text_color(crate::lerp_color(
                                            t.text_secondary,
                                            t.text_primary,
                                            pt,
                                        ))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.fetch_proton_list(id, cx);
                                        }))
                                        .child(lbl)
                                })),
                        )
                        .when(self.proton_loading || !self.proton_releases.is_empty(), |el| {
                            el.child(rel_list)
                        }),
                );
            }

            "mangohud" => {
                let m = &self.mangohud_cfg;
                // 3-column grid of dark checkbox cards matching screenshot 2
                let cb_items: [(&str, &str, bool); 13] = [
                    ("fps", "FPS", m.fps),
                    ("frametime", "Frametime (ms)", m.frametime),
                    ("frame_timing", "График frametime", m.frame_timing),
                    ("gpu", "GPU %", m.gpu_stats),
                    ("gpu_temp", "GPU °C", m.gpu_temp),
                    ("vram", "VRAM", m.vram),
                    ("cpu", "CPU %", m.cpu_stats),
                    ("cpu_temp", "CPU °C", m.cpu_temp),
                    ("ram", "RAM", m.ram),
                    ("gamemode", "GameMode", m.gamemode),
                    ("wine", "Wine / Proton", m.wine),
                    ("vulkan", "Vulkan Driver", m.vulkan_driver),
                    ("horizontal", "Горизонтальный HUD", m.horizontal),
                ];

                let mut cb_grid = div().flex().flex_col().gap_2p5();
                for row in cb_items.chunks(3) {
                    let mut r = div().flex().gap_2p5();
                    for &(id, lbl, on) in row {
                        r = r.child(
                            div()
                                .id(SharedString::from(format!("mh-{id}")))
                                .flex_1()
                                .px_3()
                                .py_2p5()
                                .rounded_xl()
                                .cursor_pointer()
                                .bg(rgba(0x00000040))
                                .border_1()
                                .border_color(rgba(0xffffff14))
                                .hover(|s| s.border_color(t.primary_alpha(0.45)))
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let c = &mut this.mangohud_cfg;
                                    match id {
                                        "fps" => c.fps = !c.fps,
                                        "frametime" => c.frametime = !c.frametime,
                                        "frame_timing" => c.frame_timing = !c.frame_timing,
                                        "cpu" => c.cpu_stats = !c.cpu_stats,
                                        "cpu_temp" => c.cpu_temp = !c.cpu_temp,
                                        "gpu" => c.gpu_stats = !c.gpu_stats,
                                        "gpu_temp" => c.gpu_temp = !c.gpu_temp,
                                        "vram" => c.vram = !c.vram,
                                        "ram" => c.ram = !c.ram,
                                        "gamemode" => c.gamemode = !c.gamemode,
                                        "wine" => c.wine = !c.wine,
                                        "vulkan" => c.vulkan_driver = !c.vulkan_driver,
                                        "horizontal" => c.horizontal = !c.horizontal,
                                        _ => {}
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .w(px(15.0))
                                        .h(px(15.0))
                                        .rounded(px(4.0))
                                        .bg(if on { t.primary } else { rgba(0x00000055).into() })
                                        .border_1()
                                        .border_color(if on { t.primary } else { rgba(0xffffff30).into() })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .when(on, |el| {
                                            el.child(
                                                svg()
                                                    .path("icons/check.svg")
                                                    .size(px(11.0))
                                                    .text_color(t.on_primary),
                                            )
                                        }),
                                )
                                .child(div().text_xs().text_color(t.text_primary).child(lbl)),
                        );
                    }
                    for _ in row.len()..3 {
                        r = r.child(div().flex_1());
                    }
                    cb_grid = cb_grid.child(r);
                }

                let positions = [
                    ("top-left", "Top Left"),
                    ("top-right", "Top Right"),
                    ("bottom-left", "Bottom Left"),
                    ("bottom-right", "Bottom Right"),
                ];
                let cur_pos_lbl = positions
                    .iter()
                    .find(|(id, _)| *id == m.position)
                    .map(|(_, lbl)| *lbl)
                    .unwrap_or("Top Left");
                let fps_stops = [0_u32, 30, 60, 75, 90, 120, 144, 165, 240];
                let font_stops = [14_u32, 16, 18, 20, 22, 24, 28, 32];
                let alpha_stops = [0.0_f32, 0.15, 0.30, 0.45, 0.60, 0.75, 0.90, 1.0];
                let corner_stops = [0_u32, 2, 4, 6, 8, 10, 14, 18];

                let fps_idx = fps_stops
                    .iter()
                    .position(|&v| v == m.fps_limit)
                    .unwrap_or(0);
                let fps_pct = fps_idx as f32 / (fps_stops.len() - 1) as f32;
                let font_idx = font_stops
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, &v)| v.abs_diff(m.font_size))
                    .map(|(i, _)| i)
                    .unwrap_or(3);
                let font_pct = font_idx as f32 / (font_stops.len() - 1) as f32;
                let alpha_idx = alpha_stops
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| {
                        ((*a - m.background_alpha).abs())
                            .partial_cmp(&((*b - m.background_alpha).abs()))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(3);
                let alpha_pct = alpha_idx as f32 / (alpha_stops.len() - 1) as f32;
                let corner_idx = corner_stops
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, &v)| v.abs_diff(m.round_corners))
                    .map(|(i, _)| i)
                    .unwrap_or(5);
                let corner_pct = corner_idx as f32 / (corner_stops.len() - 1) as f32;

                let mh_left = div()
                    .flex_1()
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
                                    .child("~/.config/MangoHud/MangoHud.conf"),
                            )
                            .child(
                                div()
                                    .id("tools-save-mangohud")
                                    .px_4()
                                    .py_2()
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
                                        match mangohud::save_mangohud_config(&this.mangohud_cfg) {
                                            Ok(_) => this.toast("MangoHud.conf сохранён!"),
                                            Err(e) => this.toast(e),
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        svg()
                                            .path("icons/save.svg")
                                            .size(px(14.0))
                                            .text_color(t.on_primary),
                                    )
                                    .child("Сохранить конфиг"),
                            ),
                    )
                    .child(cb_grid)
                    .child(
                        div()
                            .pt_3p5()
                            .border_t_1()
                            .border_color(rgba(0xffffff1a))
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .gap_5()
                                    .child(
                                        // Dropdown Position selector (matching nopoxLauncher)
                                        div()
                                            .flex_1()
                                            .relative()
                                            .flex()
                                            .flex_col()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_secondary)
                                                    .child("Позиция на экране"),
                                            )
                                            .child(
                                                div()
                                                    .id("mh-pos-trigger")
                                                    .px_3p5()
                                                    .py_2()
                                                    .rounded_xl()
                                                    .cursor_pointer()
                                                    .bg(rgba(0x00000040))
                                                    .border_1()
                                                    .border_color(if self.mangohud_pos_open {
                                                        t.primary
                                                    } else {
                                                        rgba(0xffffff1a).into()
                                                    })
                                                    .hover(|s| s.border_color(t.primary))
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .text_xs()
                                                    .text_color(t.text_primary)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.mangohud_pos_open =
                                                            !this.mangohud_pos_open;
                                                        cx.notify();
                                                    }))
                                                    .child(cur_pos_lbl)
                                                    .child(
                                                        div()
                                                            .text_color(t.text_secondary)
                                                            .child(if self.mangohud_pos_open {
                                                                "▴"
                                                            } else {
                                                                "▾"
                                                            }),
                                                    ),
                                            )
                                            .when(self.mangohud_pos_open || self.mangohud_pos_anim_t > 0.02, |el| {
                                                let pt = self.mangohud_pos_anim_t.clamp(0.0, 1.0);
                                                el.child(
                                                    div()
                                                        .absolute()
                                                        .top(px(62.0 - (1.0 - pt) * 6.0))
                                                        .left_0()
                                                        .right_0()
                                                        .opacity(pt)
                                                        .p_1()
                                                        .rounded_xl()
                                                        .bg(t.surface_container)
                                                        .border_1()
                                                        .border_color(t.border_subtle)
                                                        .shadow_lg()
                                                        .flex()
                                                        .flex_col()
                                                        .gap_0p5()
                                                        .children(positions.into_iter().map(
                                                            |(id, lbl)| {
                                                                let active = m.position == id;
                                                                div()
                                                                    .id(SharedString::from(
                                                                        format!("mh-pos-{id}"),
                                                                    ))
                                                                    .px_3()
                                                                    .py_1p5()
                                                                    .rounded_lg()
                                                                    .cursor_pointer()
                                                                    .text_xs()
                                                                    .bg(if active {
                                                                        t.primary_alpha(0.24)
                                                                    } else {
                                                                        rgba(0x00000000).into()
                                                                    })
                                                                    .hover(|s| {
                                                                        s.bg(rgba(0xffffff12))
                                                                    })
                                                                    .text_color(t.text_primary)
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            this.mangohud_cfg
                                                                                .position =
                                                                                id.to_string();
                                                                            this.mangohud_pos_open =
                                                                                false;
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .child(lbl)
                                                            },
                                                        )),
                                                )
                                            }),
                                    )
                                    .child(
                                        // Smooth continuous FPS Limit slider with round thumb
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_secondary)
                                                    .child(if m.fps_limit == 0 {
                                                        "FPS Limit (без лимита)".to_string()
                                                    } else {
                                                        format!("FPS Limit ({})", m.fps_limit)
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .h(px(22.0))
                                                    .w_full()
                                                    .flex()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .left_0()
                                                            .right_0()
                                                            .h(px(5.0))
                                                            .rounded_full()
                                                            .bg(rgba(0xffffff1c)),
                                                    )
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .left_0()
                                                            .w(relative(fps_pct))
                                                            .h(px(5.0))
                                                            .rounded_full()
                                                            .bg(t.primary),
                                                    )
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .left(relative(fps_pct))
                                                            .ml(px(-8.0))
                                                            .w(px(16.0))
                                                            .h(px(16.0))
                                                            .rounded_full()
                                                            .bg(rgb(0xf4f4f8))
                                                            .shadow_md(),
                                                    )
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .inset_0()
                                                            .flex()
                                                            .children(fps_stops.into_iter().map(
                                                                |lim| {
                                                                    div()
                                                                        .id(SharedString::from(
                                                                            format!(
                                                                                "mh-fps-{lim}"
                                                                            ),
                                                                        ))
                                                                        .flex_1()
                                                                        .h_full()
                                                                        .cursor_pointer()
                                                                        .on_click(cx.listener(
                                                                            move |this, _, _, cx| {
                                                                                this.mangohud_cfg
                                                                                    .fps_limit =
                                                                                    lim;
                                                                                cx.notify();
                                                                            },
                                                                        ))
                                                                },
                                                            )),
                                                    ),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_5()
                                    .child(
                                        // Smooth Font Size slider with round thumb
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_secondary)
                                                    .child(format!(
                                                        "Размер шрифта ({}px)",
                                                        m.font_size
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .h(px(22.0))
                                                    .w_full()
                                                    .flex()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .left_0()
                                                            .right_0()
                                                            .h(px(5.0))
                                                            .rounded_full()
                                                            .bg(rgba(0xffffff1c)),
                                                    )
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .left_0()
                                                            .w(relative(font_pct))
                                                            .h(px(5.0))
                                                            .rounded_full()
                                                            .bg(t.primary),
                                                    )
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .left(relative(font_pct))
                                                            .ml(px(-8.0))
                                                            .w(px(16.0))
                                                            .h(px(16.0))
                                                            .rounded_full()
                                                            .bg(rgb(0xf4f4f8))
                                                            .shadow_md(),
                                                    )
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .inset_0()
                                                            .flex()
                                                            .children(font_stops.into_iter().map(
                                                                |fs| {
                                                                    div()
                                                                        .id(SharedString::from(
                                                                            format!("mh-fs-{fs}"),
                                                                        ))
                                                                        .flex_1()
                                                                        .h_full()
                                                                        .cursor_pointer()
                                                                        .on_click(cx.listener(
                                                                            move |this, _, _, cx| {
                                                                                this.mangohud_cfg
                                                                                    .font_size = fs;
                                                                                cx.notify();
                                                                            },
                                                                        ))
                                                                },
                                                            )),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        // Smooth Background Alpha slider with round thumb
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_secondary)
                                                    .child(format!(
                                                        "Прозрачность фона ({:.0}%)",
                                                        m.background_alpha * 100.0
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .relative()
                                                    .h(px(22.0))
                                                    .w_full()
                                                    .flex()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .left_0()
                                                            .right_0()
                                                            .h(px(5.0))
                                                            .rounded_full()
                                                            .bg(rgba(0xffffff1c)),
                                                    )
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .left_0()
                                                            .w(relative(alpha_pct))
                                                            .h(px(5.0))
                                                            .rounded_full()
                                                            .bg(t.primary),
                                                    )
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .left(relative(alpha_pct))
                                                            .ml(px(-8.0))
                                                            .w(px(16.0))
                                                            .h(px(16.0))
                                                            .rounded_full()
                                                            .bg(rgb(0xf4f4f8))
                                                            .shadow_md(),
                                                    )
                                                    .child(
                                                        div()
                                                            .absolute()
                                                            .inset_0()
                                                            .flex()
                                                            .children(
                                                                alpha_stops
                                                                    .into_iter()
                                                                    .enumerate()
                                                                    .map(|(i, a)| {
                                                                        div()
                                                                            .id(SharedString::from(
                                                                                format!(
                                                                                    "mh-al-{i}"
                                                                                ),
                                                                            ))
                                                                            .flex_1()
                                                                            .h_full()
                                                                            .cursor_pointer()
                                                                            .on_click(cx.listener(
                                                                                move |this,
                                                                                      _,
                                                                                      _,
                                                                                      cx| {
                                                                                    this.mangohud_cfg
                                                                                        .background_alpha = a;
                                                                                    cx.notify();
                                                                                },
                                                                            ))
                                                                    }),
                                                            ),
                                                    ),
                                            ),
                                    ),
                            )
                            .child(
                                // Smooth Corner Radius slider with round thumb
                                div()
                                    .w(relative(0.48))
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .child(format!(
                                                "Скругление углов ({}px)",
                                                m.round_corners
                                            )),
                                    )
                                    .child(
                                        div()
                                            .relative()
                                            .h(px(22.0))
                                            .w_full()
                                            .flex()
                                            .items_center()
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left_0()
                                                    .right_0()
                                                    .h(px(5.0))
                                                    .rounded_full()
                                                    .bg(rgba(0xffffff1c)),
                                            )
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left_0()
                                                    .w(relative(corner_pct))
                                                    .h(px(5.0))
                                                    .rounded_full()
                                                    .bg(t.primary),
                                            )
                                            .child(
                                                div()
                                                    .absolute()
                                                    .left(relative(corner_pct))
                                                    .ml(px(-8.0))
                                                    .w(px(16.0))
                                                    .h(px(16.0))
                                                    .rounded_full()
                                                    .bg(rgb(0xf4f4f8))
                                                    .shadow_md(),
                                            )
                                            .child(
                                                div()
                                                    .absolute()
                                                    .inset_0()
                                                    .flex()
                                                    .children(corner_stops.into_iter().map(|rc| {
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "mh-rc-{rc}"
                                                            )))
                                                            .flex_1()
                                                            .h_full()
                                                            .cursor_pointer()
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.mangohud_cfg
                                                                        .round_corners = rc;
                                                                    cx.notify();
                                                                },
                                                            ))
                                                    })),
                                            ),
                                    ),
                            ),
                    );

                // Authentic Multi-Color Live MangoHud Preview (matching screenshot 2!)
                let bg_a = ((m.background_alpha.clamp(0.0, 1.0) * 255.0) as u32) & 0xff;
                let mut hud_box = div()
                    .w(px(195.0))
                    .p_3()
                    .rounded(px(m.round_corners as f32))
                    .bg(rgba(0x0a0b1000 | bg_a))
                    .border_1()
                    .border_color(rgba(0xffffff14))
                    .flex()
                    .flex_col()
                    .gap_1();

                let hud_row = |lbl: &'static str, lbl_col: gpui::Hsla, val: String, val_col: gpui::Hsla| {
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_xs()
                        .child(div().font_weight(gpui::FontWeight::BOLD).text_color(lbl_col).child(lbl))
                        .child(div().text_color(val_col).child(val))
                };
                if m.gpu_stats || m.gpu_temp {
                    hud_box = hud_box.child(hud_row(
                        "GPU",
                        rgb(0x4ade80).into(),
                        format!(
                            "{}{}",
                            if m.gpu_stats { "78% " } else { "" },
                            if m.gpu_temp { "64°C" } else { "" }
                        ),
                        t.text_primary,
                    ));
                }
                if m.vram {
                    hud_box = hud_box.child(hud_row("VRAM", rgb(0x34d399).into(), "6.4 GB".to_string(), t.text_primary));
                }
                if m.cpu_stats || m.cpu_temp {
                    hud_box = hud_box.child(hud_row(
                        "CPU",
                        rgb(0x38bdf8).into(),
                        format!(
                            "{}{}",
                            if m.cpu_stats { "42% " } else { "" },
                            if m.cpu_temp { "58°C" } else { "" }
                        ),
                        t.text_primary,
                    ));
                }
                if m.ram {
                    hud_box = hud_box.child(hud_row("RAM", rgb(0xc084fc).into(), "14.2 GB".to_string(), t.text_primary));
                }
                if m.fps || m.frametime {
                    hud_box = hud_box.child(hud_row(
                        "VULKAN",
                        rgb(0xfacc15).into(),
                        format!(
                            "{}{}",
                            if m.fps { "144 FPS " } else { "" },
                            if m.frametime { "6.9ms" } else { "" }
                        ),
                        t.text_primary,
                    ));
                }
                if m.gamemode {
                    hud_box = hud_box.child(hud_row("GAMEMODE", rgb(0xf472b6).into(), "ON".to_string(), rgb(0x4ade80).into()));
                }
                if m.wine {
                    hud_box = hud_box.child(div().text_xs().text_color(t.text_secondary).child("GE-Proton10-1"));
                }
                if m.frame_timing {
                    hud_box = hud_box.child(
                        div()
                            .mt_1()
                            .w_full()
                            .h(px(16.0))
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        let w: f32 = bounds.size.width.into();
                                        let h: f32 = bounds.size.height.into();
                                        if w <= 2.0 || h <= 2.0 {
                                            return;
                                        }
                                        let ox: f32 = bounds.origin.x.into();
                                        let oy: f32 = bounds.origin.y.into();
                                        let samples: [f32; 16] = [
                                            0.52, 0.48, 0.55, 0.44, 0.50, 0.58, 0.46, 0.51,
                                            0.35, 0.48, 0.54, 0.49, 0.52, 0.46, 0.50, 0.48,
                                        ];
                                        let mut pb = PathBuilder::stroke(px(1.6));
                                        for (i, &v) in samples.iter().enumerate() {
                                            let x = ox + (i as f32 / (samples.len() - 1) as f32) * w;
                                            let y = oy + v * h;
                                            if i == 0 {
                                                pb.move_to(point(px(x), px(y)));
                                            } else {
                                                pb.line_to(point(px(x), px(y)));
                                            }
                                        }
                                        if let Ok(path) = pb.build() {
                                            window.paint_path(path, rgb(0x34d399));
                                        }
                                    },
                                )
                                .size_full(),
                            ),
                    );
                }

                let preview_right = div()
                    .w(px(390.0))
                    .flex_shrink_0()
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
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(t.text_secondary)
                            .child("ЖИВОЕ ПРЕВЬЮ ОВЕРЛЕЯ"),
                    )
                    .child({
                        let mut screen = div()
                            .flex_1()
                            .min_h(px(340.0))
                            .p_4()
                            .rounded_2xl()
                            .bg(linear_gradient(
                                145.0,
                                linear_color_stop(rgba(0x141724e0), 0.0),
                                linear_color_stop(t.primary_alpha(0.22), 1.0),
                            ))
                            .border_1()
                            .border_color(t.border_subtle)
                            .flex();
                        screen = match m.position.as_str() {
                            "top-right" => screen.items_start().justify_end(),
                            "bottom-left" => screen.items_end().justify_start(),
                            "bottom-right" => screen.items_end().justify_end(),
                            _ => screen.items_start().justify_start(),
                        };
                        screen.child(hud_box)
                    });

                page = page.child(div().flex().gap_6().child(mh_left).child(preview_right));
            }

            "shaders" => {
                let total_sh: u64 = self.shader_caches.iter().map(|s| s.total_bytes).sum();
                page = page.child(
                    div()
                        .p_5()
                        .rounded_2xl()
                        .bg(t.surface_container)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3p5()
                                .child(
                                    div()
                                        .p_3()
                                        .rounded_xl()
                                        .bg(rgba(0xffffff0d))
                                        .child(
                                            svg()
                                                .path("icons/hard-drive.svg")
                                                .size(px(20.0))
                                                .text_color(t.primary),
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
                                                .child("Общий объём кэша шейдеров (DXVK + VKD3D + Steam)"),
                                        )
                                        .child(
                                            div()
                                                .text_lg()
                                                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                .text_color(t.text_primary)
                                                .child(if total_sh == 0 {
                                                    "—".to_string()
                                                } else {
                                                    format_bytes(total_sh as i64)
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("tools-scan-shaders")
                                .px_3p5()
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
                                    this.shader_caches = prefix_tools::list_shader_caches(
                                        &this.db,
                                        &this.settings,
                                    )
                                    .unwrap_or_default();
                                    this.toast("Кэш шейдеров просканирован");
                                    cx.notify();
                                }))
                                .child(
                                    svg()
                                        .path("icons/refresh-cw.svg")
                                        .size(px(13.0))
                                        .text_color(t.text_primary),
                                )
                                .child("Сканировать"),
                        ),
                );

                if self.shader_caches.is_empty() {
                    page = page.child(
                        div()
                            .p_10()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(t.text_secondary)
                            .child("Кэш шейдеров пуст (или ещё не создан запусками игр)."),
                    );
                } else {
                    let mut slist = div().flex().flex_col().gap_2();
                    for sc in self.shader_caches.iter().take(20) {
                        let gid = sc.game_id.clone();
                        slist = slist.child(
                            div()
                                .px_4()
                                .py_3()
                                .rounded_xl()
                                .bg(rgba(0x00000040))
                                .border_1()
                                .border_color(rgba(0xffffff10))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(format!(
                                            "{}  •  {}",
                                            sc.game_title,
                                            format_bytes(sc.total_bytes as i64)
                                        )),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("clear-sh-{}", sc.game_id)))
                                        .px_3()
                                        .py_1()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .bg(t.error_alpha(0.2))
                                        .text_xs()
                                        .text_color(t.error)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Ok(freed) = prefix_tools::clear_shader_cache(
                                                &this.db,
                                                &this.settings,
                                                &gid,
                                            ) {
                                                this.shader_caches =
                                                    prefix_tools::list_shader_caches(
                                                        &this.db,
                                                        &this.settings,
                                                    )
                                                    .unwrap_or_default();
                                                this.toast(format!(
                                                    "Очищено шейдеров: {}",
                                                    format_bytes(freed as i64)
                                                ));
                                            }
                                            cx.notify();
                                        }))
                                        .child("Очистить"),
                                ),
                        );
                    }
                    page = page.child(
                        div()
                            .p_5()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .child(slist),
                    );
                }
            }

            "storage" => {
                let sb = self.storage_breakdown.as_ref();
                let total = sb.map(|s| s.total_bytes).unwrap_or(0);
                let g_b = sb.map(|s| s.games_bytes).unwrap_or(0);
                let p_b = sb.map(|s| s.prefixes_bytes).unwrap_or(0);
                let s_b = sb.map(|s| s.shaders_bytes).unwrap_or(0);
                let b_b = sb.map(|s| s.backups_bytes).unwrap_or(0);
                let denom = total.max(1) as f32;
                let pct = |v: u64| -> f32 { (v as f32 / denom) * 100.0 };

                let seg_card = |dot_col: gpui::Hsla, lbl: &'static str, bytes: u64| {
                    div()
                        .flex_1()
                        .p_3p5()
                        .rounded_xl()
                        .bg(rgba(0x00000040))
                        .border_1()
                        .border_color(rgba(0xffffff12))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(div().w(px(8.0)).h(px(8.0)).rounded_full().bg(dot_col))
                                .child(div().text_xs().text_color(t.text_secondary).child(lbl)),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.text_primary)
                                .child(if bytes == 0 {
                                    "—".to_string()
                                } else {
                                    format_bytes(bytes as i64)
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(t.text_secondary)
                                .child(format!("{:.1}%", pct(bytes))),
                        )
                };

                // Card 1: Total + Stacked Colored Bar + 4 Colored-Dot Subcards (1:1 screenshot 7!)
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
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_3p5()
                                        .child(
                                            div()
                                                .p_3()
                                                .rounded_xl()
                                                .bg(rgba(0xffffff0d))
                                                .child(
                                                    svg()
                                                        .path("icons/pie-chart.svg")
                                                        .size(px(20.0))
                                                        .text_color(t.primary),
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
                                                        .child("Игры, Wine-префиксы, кэш шейдеров и бэкапы сейвов"),
                                                )
                                                .child(
                                                    div()
                                                        .text_lg()
                                                        .font_weight(gpui::FontWeight::EXTRA_BOLD)
                                                        .text_color(t.text_primary)
                                                        .child(if total == 0 {
                                                            "—".to_string()
                                                        } else {
                                                            format_bytes(total as i64)
                                                        }),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("tools-analyze-storage")
                                        .px_4()
                                        .py_2()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .bg(t.primary)
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(t.on_primary)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let db = this.db.clone();
                                            let bg = cx.background_executor().clone();
                                            this.toast("Пересчитываем место на диске...");
                                            cx.notify();
                                            cx.spawn(async move |view, cx| {
                                                let res = bg
                                                    .spawn(async move {
                                                        disks::analyze_storage(&db).ok()
                                                    })
                                                    .await;
                                                let _ = view.update(cx, |app, cx| {
                                                    app.storage_breakdown = res;
                                                    app.toast("Анализ завершён");
                                                    cx.notify();
                                                });
                                            })
                                            .detach();
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/refresh-cw.svg")
                                                .size(px(13.0))
                                                .text_color(t.on_primary),
                                        )
                                        .child("Пересчитать"),
                                ),
                        )
                        // Stacked multi-color progress bar
                        .child(
                            div()
                                .w_full()
                                .h(px(12.0))
                                .rounded_full()
                                .bg(rgba(0x00000055))
                                .overflow_hidden()
                                .flex()
                                .when(g_b > 0, |el| {
                                    el.child(div().h_full().w(relative(g_b as f32 / denom)).bg(rgb(0x818cf8)))
                                })
                                .when(p_b > 0, |el| {
                                    el.child(div().h_full().w(relative((p_b as f32 / denom).max(0.008))).bg(rgb(0xfbbf24)))
                                })
                                .when(s_b > 0, |el| {
                                    el.child(div().h_full().w(relative((s_b as f32 / denom).max(0.008))).bg(rgb(0xf43f5e)))
                                })
                                .when(b_b > 0, |el| {
                                    el.child(div().h_full().w(relative((b_b as f32 / denom).max(0.008))).bg(rgb(0x34d399)))
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_3()
                                .child(seg_card(rgb(0x818cf8).into(), "Игры", g_b))
                                .child(seg_card(rgb(0xfbbf24).into(), "Wine-префиксы", p_b))
                                .child(seg_card(rgb(0xf43f5e).into(), "Кэш шейдеров", s_b))
                                .child(seg_card(rgb(0x34d399).into(), "Бэкапы сейвов", b_b)),
                        ),
                );

                // Card 2: Orphaned Prefixes
                let orphans = sb.map(|s| s.orphaned_prefixes.as_slice()).unwrap_or(&[]);
                let mut orph_card = div()
                    .p_5()
                    .rounded_2xl()
                    .bg(t.surface_container)
                    .border_1()
                    .border_color(t.border_subtle)
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::BOLD)
                            .text_color(t.text_primary)
                            .child(format!("⚠ Осиротевшие Wine-префиксы ({})", orphans.len())),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.text_secondary)
                            .child("Префиксы внутри ~/.local/share/yoru/prefixes/, которые больше не привязаны ни к одной игре в библиотеке."),
                    );
                if orphans.is_empty() {
                    orph_card = orph_card.child(
                        div()
                            .text_xs()
                            .text_color(t.emerald)
                            .child("Осиротевших префиксов не найдено — всё чисто!"),
                    );
                } else {
                    for op in orphans {
                        let p_del = op.path.clone();
                        orph_card = orph_card.child(
                            div()
                                .px_3()
                                .py_2()
                                .rounded_xl()
                                .bg(rgba(0x00000040))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(t.text_primary)
                                        .child(format!(
                                            "{} ({})",
                                            op.name,
                                            format_bytes(op.size_bytes as i64)
                                        )),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("del-orph-{}", op.name)))
                                        .px_3()
                                        .py_1()
                                        .rounded_lg()
                                        .cursor_pointer()
                                        .bg(t.error_alpha(0.2))
                                        .text_xs()
                                        .text_color(t.error)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Ok(freed) =
                                                disks::delete_orphaned_prefix(&p_del)
                                            {
                                                this.toast(format!(
                                                    "Удалён префикс: {}",
                                                    format_bytes(freed as i64)
                                                ));
                                                this.storage_breakdown =
                                                    disks::analyze_storage(&this.db).ok();
                                            }
                                            cx.notify();
                                        }))
                                        .child("Удалить"),
                                ),
                        );
                    }
                }
                page = page.child(orph_card);

                // Card 3: Heaviest Games (1:1 screenshot 7!)
                if let Some(sb) = sb {
                    if !sb.top_games.is_empty() {
                        let mut heavy = div().flex().flex_col().gap_2();
                        for g in sb.top_games.iter().take(12) {
                            let tot = g.game_bytes + g.prefix_bytes + g.shader_bytes;
                            let mut sub = format!("Игра: {}", format_bytes(g.game_bytes as i64));
                            if g.prefix_bytes > 0 {
                                sub.push_str(&format!(
                                    "   Префикс: {}",
                                    format_bytes(g.prefix_bytes as i64)
                                ));
                            }
                            if g.shader_bytes > 0 {
                                sub.push_str(&format!(
                                    "   Шейдеры: {}",
                                    format_bytes(g.shader_bytes as i64)
                                ));
                            }
                            heavy = heavy.child(
                                div()
                                    .px_4()
                                    .py_3()
                                    .rounded_xl()
                                    .bg(rgba(0x00000040))
                                    .border_1()
                                    .border_color(rgba(0xffffff10))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::BOLD)
                                                    .text_color(t.text_primary)
                                                    .child(g.title.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.text_secondary)
                                                    .child(sub),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(t.primary)
                                            .child(format_bytes(tot as i64)),
                                    ),
                            );
                        }
                        page = page.child(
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
                                        .child("Самые тяжёлые игры"),
                                )
                                .child(heavy),
                        );
                    }
                }
            }

            _ => {
                // "import" tab (1:1 screenshot 9!)
                // Card 1: Steam Library Sync
                page = page.child(
                    div()
                        .p_5()
                        .rounded_2xl()
                        .bg(t.surface_container)
                        .border_1()
                        .border_color(t.border_subtle)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_3p5()
                                .child(
                                    div()
                                        .p_3()
                                        .rounded_xl()
                                        .bg(rgba(0xffffff0d))
                                        .child(
                                            svg()
                                                .path("icons/gamepad-2.svg")
                                                .size(px(20.0))
                                                .text_color(t.primary),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.text_primary)
                                                .child("Синхронизация библиотеки Steam"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.text_secondary)
                                                .child("Сканирует локальные appmanifest-файлы Steam и (если указан Steam API Key) подтягивает все игры аккаунта и часы."),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("tools-sync-steam")
                                .px_4()
                                .py_2()
                                .rounded_xl()
                                .cursor_pointer()
                                .bg(t.primary)
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(t.on_primary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.trigger_steam_sync(cx);
                                }))
                                .child(
                                    svg()
                                        .path("icons/refresh-cw.svg")
                                        .size(px(13.0))
                                        .text_color(t.on_primary),
                                )
                                .child("Синхр. Steam"),
                        ),
                );

                // Card 2: Lutris & Heroic Import
                let ext_count = self.external_games.len();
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
                                .flex()
                                .items_center()
                                .gap_3p5()
                                .child(
                                    div()
                                        .p_3()
                                        .rounded_xl()
                                        .bg(rgba(0xffffff0d))
                                        .child(
                                            svg()
                                                .path("icons/folder-input.svg")
                                                .size(px(20.0))
                                                .text_color(t.primary),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_weight(gpui::FontWeight::BOLD)
                                                .text_color(t.text_primary)
                                                .child("Импорт из Lutris и Heroic"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(t.text_secondary)
                                                .child("Читает ~/.local/share/lutris/pga.db (+ YAML) и конфиги Heroic (Sideload / Legendary) вместе с существующими Wine-префиксами."),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2p5()
                                .child(
                                    div()
                                        .id("tools-scan-ext")
                                        .px_3p5()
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
                                            match external::scan_external_launchers(&this.db) {
                                                Ok(list) => {
                                                    let n = list.len();
                                                    this.external_games = list;
                                                    this.toast(format!("Найдено в Lutris/Heroic: {n}"));
                                                }
                                                Err(e) => this.toast(e),
                                            }
                                            cx.notify();
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/refresh-cw.svg")
                                                .size(px(13.0))
                                                .text_color(t.text_primary),
                                        )
                                        .child("Сканировать"),
                                )
                                .child(
                                    div()
                                        .id("tools-import-ext")
                                        .px_4()
                                        .py_2()
                                        .rounded_xl()
                                        .cursor_pointer()
                                        .bg(if ext_count > 0 {
                                            t.primary
                                        } else {
                                            t.primary_alpha(0.32)
                                        })
                                        .flex()
                                        .items_center()
                                        .gap_1p5()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::BOLD)
                                        .text_color(if ext_count > 0 {
                                            t.on_primary
                                        } else {
                                            t.text_secondary
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if this.external_games.is_empty() {
                                                return;
                                            }
                                            let items = this.external_games.clone();
                                            match external::import_external_games(&this.db, &items) {
                                                Ok(n) => {
                                                    this.external_games.clear();
                                                    this.refresh_data();
                                                    this.toast(format!("Импортировано игр: {n}"));
                                                }
                                                Err(e) => this.toast(e),
                                            }
                                            cx.notify();
                                        }))
                                        .child(
                                            svg()
                                                .path("icons/download.svg")
                                                .size(px(13.0))
                                                .text_color(if ext_count > 0 {
                                                    t.on_primary
                                                } else {
                                                    t.text_secondary
                                                }),
                                        )
                                        .child(format!("Импортировать ({ext_count})")),
                                ),
                        ),
                );

                // Card 3: Empty state or found external games list
                if self.external_games.is_empty() {
                    page = page.child(
                        div()
                            .p_10()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(t.text_secondary)
                            .child("Установленных игр в Lutris или Heroic не обнаружено."),
                    );
                } else {
                    let mut list = div().flex().flex_col().gap_2();
                    for g in &self.external_games {
                        list = list.child(
                            div()
                                .px_4()
                                .py_3()
                                .rounded_xl()
                                .bg(rgba(0x00000040))
                                .border_1()
                                .border_color(rgba(0xffffff10))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(g.title.clone()),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py(px(2.0))
                                        .rounded_md()
                                        .bg(t.primary_alpha(0.2))
                                        .text_xs()
                                        .text_color(t.primary)
                                        .child(g.source.clone()),
                                ),
                        );
                    }
                    page = page.child(
                        div()
                            .p_5()
                            .rounded_2xl()
                            .bg(t.surface_container)
                            .border_1()
                            .border_color(t.border_subtle)
                            .child(list),
                    );
                }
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
                    .id("tools-scroll")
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
