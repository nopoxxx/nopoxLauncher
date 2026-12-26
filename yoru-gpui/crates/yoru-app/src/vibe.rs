use crate::theme::YoruTheme;
use chrono::Datelike;
use gpui::{
    canvas, div, hsla, img, point, prelude::*, px, rgb, rgba, Hsla, PathBuilder, Window,
};
use std::path::PathBuf;
use yoru_core::art_cache;
use yoru_core::models::Game;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SeasonKind {
    Off,
    Snow,
    Sakura,
    Fireflies,
    Leaves,
}

pub fn resolve_season(setting: &str) -> SeasonKind {
    match setting {
        "off" => SeasonKind::Off,
        "snow" => SeasonKind::Snow,
        "sakura" => SeasonKind::Sakura,
        "fireflies" => SeasonKind::Fireflies,
        "leaves" => SeasonKind::Leaves,
        _ => match chrono::Local::now().month() {
            12 | 1 | 2 => SeasonKind::Snow,
            3 | 4 | 5 => SeasonKind::Sakura,
            6 | 7 | 8 => SeasonKind::Fireflies,
            _ => SeasonKind::Leaves,
        },
    }
}

pub fn render_seasonal_canvas(season: SeasonKind, time_sec: f32) -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let w: f32 = bounds.size.width.into();
                    let h: f32 = bounds.size.height.into();
                    if w <= 1.0 || h <= 1.0 || season == SeasonKind::Off {
                        return;
                    }
                    let ox: f32 = bounds.origin.x.into();
                    let oy: f32 = bounds.origin.y.into();

                    match season {
                        SeasonKind::Off => {}
                        SeasonKind::Snow => paint_snow(window, ox, oy, w, h, time_sec),
                        SeasonKind::Sakura => paint_sakura(window, ox, oy, w, h, time_sec),
                        SeasonKind::Leaves => paint_leaves(window, ox, oy, w, h, time_sec),
                        SeasonKind::Fireflies => paint_fireflies(window, ox, oy, w, h, time_sec),
                    }
                },
            )
            .size_full(),
        )
}

fn hash01(i: u32, salt: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9e37_79b9).wrapping_add(salt.wrapping_mul(0x85eb_ca6b));
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    (x & 0xffff) as f32 / 65535.0
}

fn paint_disc(window: &mut Window, cx: f32, cy: f32, r: f32, color: Hsla) {
    const K: f32 = 0.55228475;
    let k = r * K;
    let mut pb = PathBuilder::fill();
    pb.move_to(point(px(cx), px(cy - r)));
    pb.cubic_bezier_to(point(px(cx + r), px(cy)), point(px(cx + k), px(cy - r)), point(px(cx + r), px(cy - k)));
    pb.cubic_bezier_to(point(px(cx), px(cy + r)), point(px(cx + r), px(cy + k)), point(px(cx + k), px(cy + r)));
    pb.cubic_bezier_to(point(px(cx - r), px(cy)), point(px(cx - k), px(cy + r)), point(px(cx - r), px(cy + k)));
    pb.cubic_bezier_to(point(px(cx), px(cy - r)), point(px(cx - r), px(cy - k)), point(px(cx - k), px(cy - r)));
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

fn rot_pt(cx: f32, cy: f32, lx: f32, ly: f32, cos_a: f32, sin_a: f32) -> gpui::Point<gpui::Pixels> {
    point(
        px(cx + lx * cos_a - ly * sin_a),
        px(cy + lx * sin_a + ly * cos_a),
    )
}

fn paint_snow(window: &mut Window, ox: f32, oy: f32, w: f32, h: f32, t: f32) {
    for i in 0..42_u32 {
        let seed_x = hash01(i, 1);
        let seed_y = hash01(i, 2);
        let speed = 18.0 + hash01(i, 3) * 28.0;
        let radius = 1.6 + hash01(i, 4) * 2.8;
        let sway_amp = 14.0 + hash01(i, 5) * 24.0;
        let sway_freq = 0.4 + hash01(i, 6) * 0.6;
        let y = (seed_y * h + t * speed) % (h + 20.0) - 10.0;
        let x = (seed_x * w + (t * sway_freq + i as f32).sin() * sway_amp).rem_euclid(w);
        let alpha = 0.16 + hash01(i, 7) * 0.34;
        paint_disc(window, ox + x, oy + y, radius, hsla(0.60, 0.25, 0.95, alpha));
    }
}

fn paint_sakura(window: &mut Window, ox: f32, oy: f32, w: f32, h: f32, t: f32) {
    for i in 0..30_u32 {
        let seed_x = hash01(i, 11);
        let seed_y = hash01(i, 12);
        let speed_y = 22.0 + hash01(i, 13) * 26.0;
        let drift_x = 12.0 + hash01(i, 14) * 16.0;
        let size = 6.5 + hash01(i, 15) * 5.0;
        let y = (seed_y * h + t * speed_y) % (h + 30.0) - 15.0;
        let x = (seed_x * w + t * drift_x + (t * 0.8 + i as f32).sin() * 26.0).rem_euclid(w);
        let ang = t * (0.9 + hash01(i, 16) * 1.1) + i as f32 * 1.7;
        let (ca, sa) = (ang.cos(), ang.sin());
        let cx = ox + x;
        let cy = oy + y;

        // Realistic notched sakura petal silhouette
        let mut pb = PathBuilder::fill();
        pb.move_to(rot_pt(cx, cy, 0.0, size * 0.9, ca, sa));
        pb.cubic_bezier_to(
            rot_pt(cx, cy, size * 0.22, -size * 0.85, ca, sa),
            rot_pt(cx, cy, size * 0.82, size * 0.35, ca, sa),
            rot_pt(cx, cy, size * 0.72, -size * 0.52, ca, sa),
        );
        // Characteristic sakura tip notch
        pb.line_to(rot_pt(cx, cy, 0.0, -size * 0.56, ca, sa));
        pb.line_to(rot_pt(cx, cy, -size * 0.22, -size * 0.85, ca, sa));
        pb.cubic_bezier_to(
            rot_pt(cx, cy, 0.0, size * 0.9, ca, sa),
            rot_pt(cx, cy, -size * 0.72, -size * 0.52, ca, sa),
            rot_pt(cx, cy, -size * 0.82, size * 0.35, ca, sa),
        );
        pb.close();
        if let Ok(path) = pb.build() {
            let hue = 338.0 / 360.0 + hash01(i, 17) * (14.0 / 360.0);
            let alpha = 0.26 + hash01(i, 18) * 0.30;
            window.paint_path(path, hsla(hue, 0.78, 0.82, alpha));
        }
    }
}

fn paint_leaves(window: &mut Window, ox: f32, oy: f32, w: f32, h: f32, t: f32) {
    // 5-lobed autumn maple leaf polygon
    const MAPLE: &[(f32, f32)] = &[
        (0.0, 1.0),
        (0.18, 0.55),
        (0.72, 0.62),
        (0.42, 0.20),
        (0.95, -0.08),
        (0.40, -0.26),
        (0.50, -0.78),
        (0.15, -0.48),
        (0.0, -1.0),
        (-0.15, -0.48),
        (-0.50, -0.78),
        (-0.40, -0.26),
        (-0.95, -0.08),
        (-0.42, 0.20),
        (-0.72, 0.62),
        (-0.18, 0.55),
    ];
    for i in 0..24_u32 {
        let seed_x = hash01(i, 21);
        let seed_y = hash01(i, 22);
        let speed_y = 24.0 + hash01(i, 23) * 28.0;
        let drift_x = 14.0 + hash01(i, 24) * 18.0;
        let size = 7.5 + hash01(i, 25) * 6.0;
        let y = (seed_y * h + t * speed_y) % (h + 36.0) - 18.0;
        let x = (seed_x * w + t * drift_x + (t * 0.7 + i as f32).sin() * 34.0).rem_euclid(w);
        let ang = t * (0.7 + hash01(i, 26) * 0.9) + i as f32 * 2.1;
        let (ca, sa) = (ang.cos(), ang.sin());
        let cx = ox + x;
        let cy = oy + y;

        let mut pb = PathBuilder::fill();
        for (idx, &(lx, ly)) in MAPLE.iter().enumerate() {
            let p = rot_pt(cx, cy, lx * size, ly * size, ca, sa);
            if idx == 0 {
                pb.move_to(p);
            } else {
                pb.line_to(p);
            }
        }
        pb.close();
        if let Ok(path) = pb.build() {
            // Amber, burnt orange, crimson, gold
            let hue = (8.0 + hash01(i, 27) * 34.0) / 360.0;
            let alpha = 0.25 + hash01(i, 28) * 0.28;
            window.paint_path(path, hsla(hue, 0.80, 0.55, alpha));
        }
    }
}

fn paint_fireflies(window: &mut Window, ox: f32, oy: f32, w: f32, h: f32, t: f32) {
    for i in 0..28_u32 {
        let seed_x = hash01(i, 31);
        let seed_y = hash01(i, 32);
        let x = (seed_x * w + (t * (0.25 + hash01(i, 33) * 0.3) + i as f32 * 1.9).sin() * 48.0)
            .rem_euclid(w);
        let y = (seed_y * h - t * (6.0 + hash01(i, 34) * 10.0)
            + (t * 0.5 + i as f32).cos() * 26.0)
            .rem_euclid(h);
        let pulse = 0.25 + 0.75 * ((t * (1.2 + hash01(i, 35) * 1.5) + i as f32 * 2.3).sin() * 0.5 + 0.5);
        let cx = ox + x;
        let cy = oy + y;
        let hue = (52.0 + hash01(i, 36) * 28.0) / 360.0;
        // Soft outer halo + crisp bright core
        paint_disc(window, cx, cy, 8.5 * pulse, hsla(hue, 0.90, 0.65, 0.10 * pulse));
        paint_disc(window, cx, cy, 2.4, hsla(hue, 0.95, 0.80, 0.55 * pulse));
    }
}

/// Smooth GPU Cubic Bezier PipeWire Music Wave (replaces blocky bars!)
pub fn render_bezier_audio_wave(bands: Vec<f32>, theme: &YoruTheme) -> impl IntoElement {
    let primary = theme.primary;
    let secondary = theme.secondary;
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .h(px(64.0))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let w: f32 = bounds.size.width.into();
                    let h: f32 = bounds.size.height.into();
                    if w <= 1.0 || h <= 1.0 || bands.len() < 4 {
                        return;
                    }
                    let ox: f32 = bounds.origin.x.into();
                    let oy: f32 = bounds.origin.y.into();
                    let bottom = oy + h;

                    let paint_ribbon = |window: &mut Window, scale: f32, shift: usize, color: Hsla| {
                        let n = bands.len();
                        let step = w / (n - 1) as f32;
                        let mut pts: Vec<(f32, f32)> = Vec::with_capacity(n);
                        for i in 0..n {
                            let val = bands[(i + shift) % n].clamp(0.0, 1.0);
                            let px_x = ox + i as f32 * step;
                            let px_y = bottom - (val * h * scale).max(3.0);
                            pts.push((px_x, px_y));
                        }
                        let mut pb = PathBuilder::fill();
                        pb.move_to(point(px(ox), px(bottom)));
                        pb.line_to(point(px(pts[0].0), px(pts[0].1)));
                        for i in 0..(n - 1) {
                            let (x0, y0) = pts[i];
                            let (x1, y1) = pts[i + 1];
                            let mx = (x0 + x1) * 0.5;
                            pb.cubic_bezier_to(
                                point(px(x1), px(y1)),
                                point(px(mx), px(y0)),
                                point(px(mx), px(y1)),
                            );
                        }
                        pb.line_to(point(px(ox + w), px(bottom)));
                        pb.close();
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, color);
                        }
                    };

                    paint_ribbon(window, 0.88, 2, Hsla { a: 0.18, ..secondary });
                    paint_ribbon(window, 0.72, 0, Hsla { a: 0.30, ..primary });
                },
            )
            .size_full(),
        )
}

#[derive(Debug, Clone)]
pub struct DvdScreensaverState {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub poster_idx: usize,
    pub covers: Vec<(String, Option<PathBuf>)>,
    pub corner_hits: u32,
    pub firework_at: Option<(f32, f32, f32)>, // (cx, cy, age_secs)
}

impl DvdScreensaverState {
    pub fn from_games(games: &[Game]) -> Self {
        let mut covers: Vec<(String, Option<PathBuf>)> = games
            .iter()
            .filter(|g| !g.is_hidden)
            .filter_map(|g| {
                let p = art_cache::resolve_local_cover(g);
                if p.is_some() {
                    Some((g.title.clone(), p))
                } else {
                    None
                }
            })
            .collect();
        if covers.is_empty() {
            covers.push(("Yoru".to_string(), None));
        }
        Self {
            x: 180.0,
            y: 140.0,
            vx: 210.0,
            vy: 155.0,
            poster_idx: 0,
            covers,
            corner_hits: 0,
            firework_at: None,
        }
    }

    pub fn step(&mut self, dt: f32, vw: f32, vh: f32) {
        const PW: f32 = 148.0;
        const PH: f32 = 222.0;
        let max_x = (vw - PW).max(1.0);
        let max_y = (vh - PH).max(1.0);

        self.x += self.vx * dt;
        self.y += self.vy * dt;

        let mut hit_x = false;
        let mut hit_y = false;
        if self.x <= 0.0 {
            self.x = 0.0;
            self.vx = self.vx.abs();
            hit_x = true;
        } else if self.x >= max_x {
            self.x = max_x;
            self.vx = -self.vx.abs();
            hit_x = true;
        }
        if self.y <= 0.0 {
            self.y = 0.0;
            self.vy = self.vy.abs();
            hit_y = true;
        } else if self.y >= max_y {
            self.y = max_y;
            self.vy = -self.vy.abs();
            hit_y = true;
        }

        if hit_x || hit_y {
            self.poster_idx = (self.poster_idx + 1) % self.covers.len().max(1);
            let near_corner = (hit_x && (self.y < 22.0 || (max_y - self.y) < 22.0))
                || (hit_y && (self.x < 22.0 || (max_x - self.x) < 22.0));
            if near_corner {
                self.corner_hits += 1;
                self.firework_at = Some((self.x + PW * 0.5, self.y + PH * 0.5, 0.0));
            }
        }

        if let Some((_, _, ref mut age)) = self.firework_at {
            *age += dt;
            if *age > 1.4 {
                self.firework_at = None;
            }
        }
    }
}

pub fn render_dvd_overlay(
    dvd: &DvdScreensaverState,
    theme: &YoruTheme,
    on_dismiss: impl Fn(&gpui::MouseDownEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let (title, cover) = dvd
        .covers
        .get(dvd.poster_idx % dvd.covers.len().max(1))
        .cloned()
        .unwrap_or_else(|| ("Yoru".to_string(), None));
    let fw = dvd.firework_at;

    let mut card = div()
        .absolute()
        .left(px(dvd.x))
        .top(px(dvd.y))
        .w(px(148.0))
        .h(px(222.0))
        .rounded_2xl()
        .overflow_hidden()
        .bg(rgb(0x181b28))
        .border_2()
        .border_color(theme.primary);

    if let Some(p) = cover {
        card = card.child(
            img(p)
                .w_full()
                .h_full()
                .rounded_2xl()
                .object_fit(gpui::ObjectFit::Cover),
        );
    } else {
        card = card.flex().items_center().justify_center().child(
            div()
                .text_base()
                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                .text_color(theme.text_primary)
                .child(title),
        );
    }

    div()
        .id("dvd-screensaver-overlay")
        .absolute()
        .inset_0()
        .bg(rgba(0x05060be6))
        .cursor_pointer()
        .on_mouse_down(gpui::MouseButton::Left, on_dismiss)
        .when_some(fw, |el, (fx, fy, age)| {
            el.child(
                div().absolute().inset_0().child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let ox: f32 = bounds.origin.x.into();
                            let oy: f32 = bounds.origin.y.into();
                            let fade = (1.0 - age / 1.4).clamp(0.0, 1.0);
                            for k in 0..24_u32 {
                                let a = (k as f32 / 24.0) * std::f32::consts::TAU;
                                let spd = 110.0 + hash01(k, 77) * 160.0;
                                let px_x = ox + fx + a.cos() * spd * age;
                                let px_y = oy + fy + a.sin() * spd * age + 90.0 * age * age;
                                let hue = (k as f32 / 24.0) % 1.0;
                                paint_disc(window, px_x, px_y, 3.8 * fade, hsla(hue, 0.9, 0.65, fade));
                            }
                        },
                    )
                    .size_full(),
                ),
            )
        })
        .child(card)
        .child(
            div()
                .absolute()
                .bottom_6()
                .left_8()
                .text_xs()
                .text_color(rgba(0xffffff66))
                .child(format!(
                    "DVD-заставка Yoru • Попаданий в угол: {} • Кликни или нажми любую клавишу",
                    dvd.corner_hits
                )),
        )
}
