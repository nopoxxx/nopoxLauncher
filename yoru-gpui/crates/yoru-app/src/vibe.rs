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
    // Simple, calm, slow-drifting summer night fireflies
    for i in 0..16_u32 {
        let seed_x = hash01(i, 31);
        let seed_y = hash01(i, 32);
        let x = (seed_x * w + (t * (0.10 + hash01(i, 33) * 0.12) + i as f32 * 2.1).sin() * 22.0)
            .rem_euclid(w);
        let y = (seed_y * h - t * (2.5 + hash01(i, 34) * 3.5)
            + (t * 0.16 + i as f32).cos() * 14.0)
            .rem_euclid(h);
        let pulse = 0.20
            + 0.80 * ((t * (0.45 + hash01(i, 35) * 0.45) + i as f32 * 2.7).sin() * 0.5 + 0.5);
        let cx = ox + x;
        let cy = oy + y;
        let hue = (54.0 + hash01(i, 36) * 18.0) / 360.0;
        let r = 1.6 + hash01(i, 37) * 1.1;
        paint_disc(window, cx, cy, r * 2.1, hsla(hue, 0.85, 0.72, 0.09 * pulse));
        paint_disc(window, cx, cy, r, hsla(hue, 0.90, 0.82, 0.48 * pulse));
    }
}

/// Stylized 240Hz Nocturnal Aurora Audio Wave:
/// Center-mirrored spectrum + 3 harmonic silk Bezier ribbons + glowing neon crest ridge + musical sparks
pub fn render_bezier_audio_wave(
    bands: Vec<f32>,
    time_sec: f32,
    theme: &YoruTheme,
) -> impl IntoElement {
    let primary = theme.primary;
    let secondary = theme.secondary;
    let tertiary = theme.tertiary;
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .h(px(76.0))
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

                    // Mirror spectrum symmetrically from center outward so bass blooms in the middle
                    let raw_n = bands.len();
                    let n = 28usize;
                    let mut sym = vec![0.0_f32; n];
                    for i in 0..n {
                        let u = (i as f32 / (n - 1) as f32) * 2.0 - 1.0; // -1..1
                        let dist = u.abs(); // 0 at center, 1 at edges
                        let src_idx = ((dist * (raw_n - 1) as f32).round() as usize).min(raw_n - 1);
                        // Gentle Hann-like edge taper so wave melts cleanly into window corners
                        let edge_env = (1.0 - dist * dist * 0.65).clamp(0.22, 1.0);
                        sym[i] = (bands[src_idx] * edge_env).clamp(0.0, 1.0);
                    }

                    // 2-pass spatial smoothing for ultra-liquid silk curves
                    let mut smooth = sym;
                    for _ in 0..2 {
                        let prev_buf = smooth.clone();
                        for i in 0..n {
                            let a = prev_buf[i.saturating_sub(1)];
                            let b = prev_buf[i];
                            let c = prev_buf[(i + 1).min(n - 1)];
                            smooth[i] = (a * 0.25 + b * 0.50 + c * 0.25).clamp(0.0, 1.0);
                        }
                    }

                    let build_pts = |scale: f32, phase: f32, freq: f32, lift: f32| -> Vec<(f32, f32)> {
                        let step = w / (n - 1) as f32;
                        (0..n)
                            .map(|i| {
                                let u = i as f32 / (n - 1) as f32;
                                let breath =
                                    ((u * freq + time_sec * phase).sin() * 0.5 + 0.5) * lift;
                                let amp = (smooth[i] * scale + breath).min(0.95);
                                let px_x = ox + i as f32 * step;
                                let px_y = bottom - (amp * h).max(3.0);
                                (px_x, px_y)
                            })
                            .collect()
                    };

                    let paint_fill_wave = |window: &mut Window, pts: &[(f32, f32)], color: Hsla| {
                        let mut pb = PathBuilder::fill();
                        pb.move_to(point(px(ox), px(bottom)));
                        pb.line_to(point(px(pts[0].0), px(pts[0].1)));
                        for i in 0..(pts.len() - 1) {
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

                    let paint_ridge_stroke =
                        |window: &mut Window, pts: &[(f32, f32)], width_px: f32, color: Hsla| {
                            let mut pb = PathBuilder::stroke(px(width_px));
                            pb.move_to(point(px(pts[0].0), px(pts[0].1)));
                            for i in 0..(pts.len() - 1) {
                                let (x0, y0) = pts[i];
                                let (x1, y1) = pts[i + 1];
                                let mx = (x0 + x1) * 0.5;
                                pb.cubic_bezier_to(
                                    point(px(x1), px(y1)),
                                    point(px(mx), px(y0)),
                                    point(px(mx), px(y1)),
                                );
                            }
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, color);
                            }
                        };

                    let pts_back = build_pts(0.92, -1.1, 7.5, 0.06);
                    let pts_mid = build_pts(0.78, 1.5, 9.0, 0.05);
                    let pts_front = build_pts(0.64, -2.0, 11.0, 0.04);

                    // 3 layered nocturnal aurora ribbons
                    paint_fill_wave(window, &pts_back, Hsla { a: 0.11, ..tertiary });
                    paint_fill_wave(window, &pts_mid, Hsla { a: 0.18, ..secondary });
                    paint_fill_wave(window, &pts_front, Hsla { a: 0.25, ..primary });

                    // Soft outer glow + crisp luminous silk crest ridge
                    paint_ridge_stroke(window, &pts_mid, 3.0, Hsla { a: 0.22, ..secondary });
                    paint_ridge_stroke(window, &pts_front, 5.5, Hsla { a: 0.18, ..primary });
                    paint_ridge_stroke(window, &pts_front, 1.8, Hsla { a: 0.78, ..primary });

                    // Delicate starlight sparks rising off energetic wave crests
                    for i in (2..n - 2).step_by(3) {
                        let e = smooth[i];
                        if e > 0.22 {
                            let (px_x, px_y) = pts_front[i];
                            let float_y = ((time_sec * 1.8 + i as f32 * 0.9).sin() * 0.5 + 0.5)
                                * 14.0
                                * e;
                            let spark_a = ((e - 0.18) * 1.1).clamp(0.0, 0.75);
                            paint_disc(
                                window,
                                px_x,
                                px_y - 5.0 - float_y,
                                1.7 + e * 1.4,
                                Hsla { a: spark_a, ..primary },
                            );
                        }
                    }
                },
            )
            .size_full(),
        )
}

const DVD_NEON_COLORS: [u32; 7] = [
    0xb497ff, 0x8ab4f8, 0x34d399, 0xfb7185, 0xfbbf24, 0x38bdf8, 0xe879f9,
];
const DVD_CARD_W: f32 = 204.0;
const DVD_CARD_H: f32 = 306.0;

#[derive(Debug, Clone)]
pub struct DvdSpark {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: u32,
    pub size: f32,
}

#[derive(Debug, Clone)]
pub struct DvdScreensaverState {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub color_idx: usize,
    pub poster_idx: usize,
    pub covers: Vec<(String, Option<PathBuf>)>,
    pub corner_hits: u32,
    pub corner_banner_secs: f32,
    pub sparks: Vec<DvdSpark>,
    pub rng_seed: u64,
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
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9);
        let poster_idx = (seed as usize) % covers.len();
        Self {
            x: 160.0,
            y: 120.0,
            vx: 195.0,
            vy: 155.0,
            color_idx: 0,
            poster_idx,
            covers,
            corner_hits: 0,
            corner_banner_secs: 0.0,
            sparks: Vec::new(),
            rng_seed: seed,
        }
    }

    fn next_rand(&mut self) -> f32 {
        self.rng_seed = self
            .rng_seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.rng_seed >> 40) as f32) / ((1u64 << 24) as f32)
    }

    pub fn pick_next_poster(&mut self) {
        if self.covers.len() <= 1 {
            return;
        }
        let mut next = (self.next_rand() * self.covers.len() as f32) as usize % self.covers.len();
        if next == self.poster_idx {
            next = (next + 1) % self.covers.len();
        }
        self.poster_idx = next;
    }

    fn spawn_corner_fireworks(&mut self, cx: f32, cy: f32) {
        for _ in 0..65 {
            let ang = self.next_rand() * std::f32::consts::TAU;
            let spd = 90.0 + self.next_rand() * 340.0;
            let col = DVD_NEON_COLORS[(self.next_rand() * DVD_NEON_COLORS.len() as f32) as usize
                % DVD_NEON_COLORS.len()];
            let max_life = 0.9 + self.next_rand() * 0.7;
            let size = 2.5 + self.next_rand() * 3.5;
            self.sparks.push(DvdSpark {
                x: cx,
                y: cy,
                vx: ang.cos() * spd,
                vy: ang.sin() * spd,
                life: 0.0,
                max_life,
                color: col,
                size,
            });
        }
        self.corner_banner_secs = 2.4;
    }

    pub fn step(&mut self, dt: f32, vw: f32, vh: f32) {
        let max_x = (vw - DVD_CARD_W).max(1.0);
        let max_y = (vh - DVD_CARD_H).max(1.0);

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
            self.color_idx = (self.color_idx + 1) % DVD_NEON_COLORS.len();
            let near_x = self.x <= 10.0 || (max_x - self.x) <= 10.0;
            let near_y = self.y <= 10.0 || (max_y - self.y) <= 10.0;
            if near_x && near_y {
                self.corner_hits += 1;
                let fx = if self.x <= 10.0 { 16.0 } else { vw - 16.0 };
                let fy = if self.y <= 10.0 { 16.0 } else { vh - 16.0 };
                self.spawn_corner_fireworks(fx, fy);
            }
        }

        if self.corner_banner_secs > 0.0 {
            self.corner_banner_secs = (self.corner_banner_secs - dt).max(0.0);
        }

        self.sparks.retain_mut(|s| {
            s.life += dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.vy += 260.0 * dt;
            s.life < s.max_life
        });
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
    let rim_hex = DVD_NEON_COLORS[dvd.color_idx % DVD_NEON_COLORS.len()];
    let rim_color = rgb(rim_hex);
    let sparks = dvd.sparks.clone();
    let show_banner = dvd.corner_banner_secs > 0.0;

    let mut card = div()
        .absolute()
        .left(px(dvd.x))
        .top(px(dvd.y))
        .w(px(DVD_CARD_W))
        .h(px(DVD_CARD_H))
        .rounded_2xl()
        .overflow_hidden()
        .bg(rgb(0x141622))
        .border_2()
        .border_color(rim_color);

    if let Some(p) = cover {
        card = card.child(
            img(p)
                .w_full()
                .h_full()
                .rounded_2xl()
                .object_fit(gpui::ObjectFit::Cover),
        );
    } else {
        card = card.flex().items_center().justify_center().p_4().child(
            div()
                .text_lg()
                .font_weight(gpui::FontWeight::EXTRA_BOLD)
                .text_color(theme.text_primary)
                .child(title),
        );
    }

    div()
        .id("dvd-screensaver-overlay")
        .absolute()
        .inset_0()
        .bg(rgba(0x05060be0))
        .cursor_pointer()
        .on_mouse_down(gpui::MouseButton::Left, on_dismiss)
        .when(!sparks.is_empty(), |el| {
            el.child(
                div().absolute().inset_0().child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let ox: f32 = bounds.origin.x.into();
                            let oy: f32 = bounds.origin.y.into();
                            for s in &sparks {
                                let a = (1.0 - s.life / s.max_life).clamp(0.0, 1.0);
                                let c: Hsla = rgb(s.color).into();
                                paint_disc(window, ox + s.x, oy + s.y, s.size, Hsla { a, ..c });
                            }
                        },
                    )
                    .size_full(),
                ),
            )
        })
        .child(card)
        .when(show_banner, |el| {
            el.child(
                div()
                    .absolute()
                    .top_8()
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .px_5()
                            .py_2()
                            .rounded_full()
                            .bg(rgba(0x141724e6))
                            .border_1()
                            .border_color(rim_color)
                            .text_sm()
                            .font_weight(gpui::FontWeight::EXTRA_BOLD)
                            .text_color(rim_color)
                            .child("✨ CORNER HIT! ✨"),
                    ),
            )
        })
        .child(
            div()
                .absolute()
                .bottom_6()
                .left_8()
                .text_xs()
                .text_color(rgba(0xffffff73))
                .child(format!(
                    "DVD-заставка • Space — сменить постер • Попаданий в угол: {} • Клик или клавиша — выйти",
                    dvd.corner_hits
                )),
        )
}
