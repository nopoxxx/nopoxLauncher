use gpui::{canvas, point, px, rgb, rgba, Bounds, Hsla, PathBuilder, Pixels, Point, Styled, Window};

/// Pure mathematical GPU-painted black silhouette cat mascot (ZERO sprites, ZERO outline, ZERO backdrop).
/// Sleek slender proportions with lively 240 Hz autonomous choreography:
/// curious head tilts, independent ear flicks, sweeping S-curve tail, stretches, music groove,
/// real-time cursor tracking + curious glances, double-blinks, purring & panic reactions.
#[derive(Clone, Copy)]
pub struct CatAnimState {
    pub time_sec: f32,
    pub pet_t: f32,   // 0.0 -> 1.0 happy squint, bounce & purr
    pub panic_t: f32, // 0.0 -> 1.0 arched back, puffy tail, wide yellow eyes
    pub music_energy: f32,
    pub accent: Hsla,
}

fn pt(origin: Point<Pixels>, sx: f32, sy: f32, x: f32, y: f32) -> Point<Pixels> {
    point(origin.x + px(x * sx), origin.y + px(y * sy))
}

fn rpt(
    origin: Point<Pixels>,
    sx: f32,
    sy: f32,
    cx: f32,
    cy: f32,
    lx: f32,
    ly: f32,
    ca: f32,
    sa: f32,
) -> Point<Pixels> {
    let x = cx + lx * ca - ly * sa;
    let y = cy + lx * sa + ly * ca;
    pt(origin, sx, sy, x, y)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let u = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn fill_ellipse_rot(
    window: &mut Window,
    origin: Point<Pixels>,
    sx: f32,
    sy: f32,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    ca: f32,
    sa: f32,
    color: Hsla,
) {
    if rx <= 0.1 || ry <= 0.1 {
        return;
    }
    let k = 0.55228475;
    let mut pb = PathBuilder::fill();
    pb.move_to(rpt(origin, sx, sy, cx, cy, 0.0, -ry, ca, sa));
    pb.cubic_bezier_to(
        rpt(origin, sx, sy, cx, cy, rx, 0.0, ca, sa),
        rpt(origin, sx, sy, cx, cy, rx * k, -ry, ca, sa),
        rpt(origin, sx, sy, cx, cy, rx, -ry * k, ca, sa),
    );
    pb.cubic_bezier_to(
        rpt(origin, sx, sy, cx, cy, 0.0, ry, ca, sa),
        rpt(origin, sx, sy, cx, cy, rx, ry * k, ca, sa),
        rpt(origin, sx, sy, cx, cy, rx * k, ry, ca, sa),
    );
    pb.cubic_bezier_to(
        rpt(origin, sx, sy, cx, cy, -rx, 0.0, ca, sa),
        rpt(origin, sx, sy, cx, cy, -rx * k, ry, ca, sa),
        rpt(origin, sx, sy, cx, cy, -rx, ry * k, ca, sa),
    );
    pb.cubic_bezier_to(
        rpt(origin, sx, sy, cx, cy, 0.0, -ry, ca, sa),
        rpt(origin, sx, sy, cx, cy, -rx, -ry * k, ca, sa),
        rpt(origin, sx, sy, cx, cy, -rx * k, -ry, ca, sa),
    );
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

pub fn render_math_cat(state: CatAnimState) -> impl gpui::IntoElement {
    let _ = state.accent; // Pure black silhouette with zero background aura
    canvas(
        move |_bounds, _window, _cx| {},
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx| {
            let origin = bounds.origin;
            let sx = f32::from(bounds.size.width) / 180.0;
            let sy = f32::from(bounds.size.height) / 140.0;

            let t = state.time_sec;
            let panic = state.panic_t.clamp(0.0, 1.0);
            let pet = state.pet_t.clamp(0.0, 1.0);
            let music = state.music_energy.clamp(0.0, 1.0);

            // Lively autonomous behaviors:
            // 1. Periodic curious perch/stretch upward (~every 8.4s for ~1.8s)
            let stretch_p = t % 8.4;
            let stretch = if stretch_p > 6.6 {
                let u = (stretch_p - 6.6) / 1.8;
                (u * std::f32::consts::PI).sin() * 5.2
            } else {
                0.0
            };

            // 2. Rhythmic breathing + music head-bob + playful pet bounce
            let music_bob = music * (t * 10.5).sin() * 3.8;
            let pet_bounce = pet * (t * 7.5).sin().abs() * 3.2;
            let breath = (t * 2.2).sin() * 1.8 + music_bob - stretch - pet_bounce;

            // 3. Expressive rotational head tilt (curious glances + music groove + pet nuzzle)
            let curious_tilt = (t * 0.72).sin() * 0.11 + (t * 0.31 + 1.3).cos() * 0.06;
            let music_tilt = music * (t * 5.25).sin() * 0.13;
            let pet_tilt = pet * (t * 4.8).sin() * 0.16;
            let tilt_rad = (curious_tilt + music_tilt + pet_tilt) * (1.0 - panic * 0.7);
            let (ca, sa) = (tilt_rad.cos(), tilt_rad.sin());

            // 4. Natural single + occasional double blink (~every 3.6s)
            let bp = t % 3.6;
            let blink1 = if bp > 3.44 {
                ((bp - 3.44) / 0.16 * std::f32::consts::PI).sin()
            } else {
                0.0
            };
            let dp = t % 11.2;
            let blink2 = if dp > 10.65 && dp < 10.81 {
                ((dp - 10.65) / 0.16 * std::f32::consts::PI).sin()
            } else {
                0.0
            };
            let blink = blink1.max(blink2);

            // 5. Asynchronous independent ear flicks (left every 4.9s, right every 3.3s)
            let l_ep = t % 4.9;
            let left_ear_flick = if l_ep > 4.70 {
                ((l_ep - 4.70) / 0.20 * std::f32::consts::PI).sin() * 6.0
            } else {
                0.0
            };
            let r_ep = t % 3.3;
            let right_ear_flick = if r_ep > 3.12 {
                ((r_ep - 3.12) / 0.18 * std::f32::consts::PI).sin() * 6.5
            } else {
                0.0
            };

            let cat_black: Hsla = rgb(0x050609).into();

            // ── 1. Sleek, active sweeping S-curve Bezier tail ──
            let tail_freq = 2.6 + music * 2.4 + pet * 1.6;
            let tail_wag = (t * tail_freq).sin();
            let tail_curl = (t * tail_freq * 0.5 + 0.8).cos();
            let base_x = 104.0;
            let base_y = 123.0;
            let mid_x = lerp(128.0 + tail_wag * 9.0, 126.0, panic);
            let mid_y = lerp(112.0 - stretch * 0.5 + tail_curl * 8.0, 78.0, panic);
            let tip_x = lerp(
                145.0 + tail_wag * 15.0 + tail_curl * 6.0,
                136.0 + (t * 18.0).sin() * 2.5,
                panic,
            );
            let tip_y = lerp(
                84.0 - pet * 14.0 - music * 10.0 + (t * tail_freq).cos() * 14.0,
                28.0,
                panic,
            );
            let thick = lerp(4.2, 9.5, panic);

            {
                let mut pb = PathBuilder::fill();
                pb.move_to(pt(origin, sx, sy, base_x, base_y - 3.0));
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, tip_x, tip_y),
                    pt(origin, sx, sy, mid_x + 4.0, mid_y + 6.0),
                    pt(origin, sx, sy, tip_x + 6.0, tip_y + 16.0),
                );
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, base_x - 2.0, base_y + 4.0),
                    pt(origin, sx, sy, tip_x - thick, tip_y + 12.0),
                    pt(origin, sx, sy, mid_x - thick, mid_y + 12.0),
                );
                pb.close();
                if let Ok(path) = pb.build() {
                    window.paint_path(path, cat_black);
                }
            }

            // ── 2. Slender, graceful sitting cat silhouette body ──
            let arch_lift = panic * 22.0;
            let body_sway = (t * 0.95).sin() * 1.4 + music * (t * 5.25).sin() * 1.6;
            let neck_y = 66.0 + breath * 0.55;
            {
                let mut pb = PathBuilder::fill();
                // Sleek left shoulder -> slim front chest -> delicate front paw
                pb.move_to(pt(origin, sx, sy, 75.0 + body_sway * 0.6, neck_y));
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, 67.0, 128.0),
                    pt(origin, sx, sy, 70.0 + body_sway * 0.4, 88.0),
                    pt(origin, sx, sy, 65.0, 112.0),
                );
                // Neat base + subtle paws (arches up dramatically on Panic!)
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, 107.0, 128.0),
                    pt(origin, sx, sy, 78.0, 132.0 - arch_lift),
                    pt(origin, sx, sy, 97.0, 132.0 - arch_lift),
                );
                // Graceful haunch curve back up to slender right neck
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, 95.0 + body_sway * 0.6, neck_y),
                    pt(origin, sx, sy, 114.0, 104.0 - arch_lift * 0.7),
                    pt(origin, sx, sy, 102.0 + body_sway * 0.5, 80.0 - arch_lift * 0.5),
                );
                pb.close();
                if let Ok(path) = pb.build() {
                    window.paint_path(path, cat_black);
                }
            }

            // ── 3. Sleek rotated head + tall alert pointed ears ──
            let hx = 85.0 + body_sway - panic * 8.0;
            let hy = 52.0 + breath * 0.85 + panic * 6.0;
            let ear_flat = pet * 4.5 + panic * 3.0;
            {
                let mut pb = PathBuilder::fill();
                // Left cheek -> tall sharp left ear -> crown -> tall sharp right ear -> right cheek -> chin
                pb.move_to(rpt(origin, sx, sy, hx, hy, -20.5, 2.0, ca, sa));
                pb.cubic_bezier_to(
                    rpt(
                        origin,
                        sx,
                        sy,
                        hx,
                        hy,
                        -19.5 - ear_flat * 0.5 - left_ear_flick * 0.4,
                        -33.0 + ear_flat + left_ear_flick,
                        ca,
                        sa,
                    ),
                    rpt(origin, sx, sy, hx, hy, -23.0, -12.0, ca, sa),
                    rpt(origin, sx, sy, hx, hy, -22.5, -24.0, ca, sa),
                );
                pb.line_to(rpt(origin, sx, sy, hx, hy, -7.5, -16.0, ca, sa));
                pb.curve_to(
                    rpt(origin, sx, sy, hx, hy, 7.5, -16.0, ca, sa),
                    rpt(origin, sx, sy, hx, hy, 0.0, -18.5, ca, sa),
                );
                pb.line_to(rpt(
                    origin,
                    sx,
                    sy,
                    hx,
                    hy,
                    19.5 + ear_flat * 0.5 + right_ear_flick * 0.4,
                    -33.0 + ear_flat + right_ear_flick,
                    ca,
                    sa,
                ));
                pb.cubic_bezier_to(
                    rpt(origin, sx, sy, hx, hy, 20.5, 2.0, ca, sa),
                    rpt(origin, sx, sy, hx, hy, 22.5, -24.0, ca, sa),
                    rpt(origin, sx, sy, hx, hy, 23.0, -12.0, ca, sa),
                );
                pb.cubic_bezier_to(
                    rpt(origin, sx, sy, hx, hy, 0.0, 19.5, ca, sa),
                    rpt(origin, sx, sy, hx, hy, 19.0, 14.5, ca, sa),
                    rpt(origin, sx, sy, hx, hy, 10.5, 19.5, ca, sa),
                );
                pb.cubic_bezier_to(
                    rpt(origin, sx, sy, hx, hy, -20.5, 2.0, ca, sa),
                    rpt(origin, sx, sy, hx, hy, -10.5, 19.5, ca, sa),
                    rpt(origin, sx, sy, hx, hy, -19.0, 14.5, ca, sa),
                );
                pb.close();
                if let Ok(path) = pb.build() {
                    window.paint_path(path, cat_black);
                }
            }

            // ── 4. Expressive glowing eyes (cursor tracking + curious glances + catchlights) ──
            let eye_lx = 9.5;
            let eye_ly = 2.0;

            if pet > 0.45 && panic < 0.2 {
                // Happy ^ ^ curved purring eyes!
                let stroke_c: Hsla = rgb(0xf0f2fa).into();
                for side in [-1.0_f32, 1.0_f32] {
                    let ex = side * eye_lx;
                    let mut pb = PathBuilder::stroke(px(2.1 * sx));
                    pb.move_to(rpt(origin, sx, sy, hx, hy, ex - 5.2, eye_ly + 1.8, ca, sa));
                    pb.curve_to(
                        rpt(origin, sx, sy, hx, hy, ex + 5.2, eye_ly + 1.8, ca, sa),
                        rpt(origin, sx, sy, hx, hy, ex, eye_ly - 5.2, ca, sa),
                    );
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, stroke_c);
                    }
                }
            } else {
                // Blend real-time mouse tracking with lively autonomous curious glances
                let mouse = window.mouse_position();
                let eye_center = pt(origin, sx, sy, hx, hy + eye_ly);
                let dx = f32::from(mouse.x - eye_center.x);
                let dy = f32::from(mouse.y - eye_center.y);
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                let mouse_weight = smoothstep(420.0, 140.0, dist);
                let m_look_x = (dx / dist) * 2.6 * (dist / 90.0).min(1.0);
                let m_look_y = (dy / dist) * 1.9 * (dist / 90.0).min(1.0);

                // Autonomous curious glance pattern (glances right at library, up at nav, back center)
                let idle_look_x = (t * 0.65).sin() * 2.2 + (t * 1.35).cos() * 0.6;
                let idle_look_y = (t * 0.48 + 0.7).sin() * 1.4 - stretch * 0.2;

                let look_x = lerp(idle_look_x, m_look_x, mouse_weight);
                let look_y = lerp(idle_look_y, m_look_y, mouse_weight);

                let eye_color: Hsla = if panic > 0.2 {
                    rgb(0xfde047).into()
                } else {
                    rgb(0xf0f2fa).into()
                };
                let eye_rx = lerp(6.2, 7.2, panic);
                let eye_ry = lerp(6.8, 7.8, panic) * (1.0 - blink * 0.92).max(0.08);
                let pupil_rx = lerp(2.8 + music * 0.6, 1.9, panic);
                let pupil_ry = (eye_ry * 0.70).max(0.4);

                for side in [-1.0_f32, 1.0_f32] {
                    let ex_local = side * eye_lx;
                    let ex_world = hx + ex_local * ca - eye_ly * sa;
                    let ey_world = hy + ex_local * sa + eye_ly * ca;
                    fill_ellipse_rot(
                        window, origin, sx, sy, ex_world, ey_world, eye_rx, eye_ry, ca, sa,
                        eye_color,
                    );
                    if eye_ry > 2.0 {
                        let px_w = ex_world + look_x;
                        let py_w = ey_world + look_y;
                        fill_ellipse_rot(
                            window, origin, sx, sy, px_w, py_w, pupil_rx, pupil_ry, ca, sa,
                            cat_black,
                        );
                        // Tiny lively white sparkle catchlight
                        fill_ellipse_rot(
                            window,
                            origin,
                            sx,
                            sy,
                            px_w - 1.1,
                            py_w - 1.3,
                            0.95,
                            0.95,
                            1.0,
                            0.0,
                            rgba(0xffffffe8).into(),
                        );
                    }
                }
            }

            // Tiny delicate nose
            let nx = hx - 9.5 * sa;
            let ny = hy + 9.5 * ca;
            fill_ellipse_rot(
                window,
                origin,
                sx,
                sy,
                nx,
                ny,
                1.7,
                1.1,
                ca,
                sa,
                rgba(0x98a0c2a8).into(),
            );
        },
    )
    .w(px(180.0))
    .h(px(140.0))
}
