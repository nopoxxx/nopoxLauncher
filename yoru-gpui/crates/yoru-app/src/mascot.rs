use gpui::{canvas, hsla, point, px, rgb, rgba, Bounds, Hsla, PathBuilder, Pixels, Point, Styled, Window};

/// Pure mathematical GPU-painted black silhouette cat mascot (ZERO sprites, ZERO outline!).
/// All curves are parametric Beziers evaluated every frame at native refresh rate (165-240 Hz).
#[derive(Clone, Copy)]
pub struct CatAnimState {
    pub time_sec: f32,
    pub pet_t: f32,   // 0.0 -> 1.0 happy squint & purr
    pub panic_t: f32, // 0.0 -> 1.0 arched back, puffy tail, wide yellow eyes
    pub music_energy: f32,
    pub accent: Hsla,
}

fn pt(origin: Point<Pixels>, sx: f32, sy: f32, x: f32, y: f32) -> Point<Pixels> {
    point(origin.x + px(x * sx), origin.y + px(y * sy))
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn fill_ellipse(
    window: &mut Window,
    origin: Point<Pixels>,
    sx: f32,
    sy: f32,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    color: Hsla,
) {
    if rx <= 0.1 || ry <= 0.1 {
        return;
    }
    let k = 0.55228475;
    let mut pb = PathBuilder::fill();
    pb.move_to(pt(origin, sx, sy, cx, cy - ry));
    pb.cubic_bezier_to(
        pt(origin, sx, sy, cx + rx, cy),
        pt(origin, sx, sy, cx + rx * k, cy - ry),
        pt(origin, sx, sy, cx + rx, cy - ry * k),
    );
    pb.cubic_bezier_to(
        pt(origin, sx, sy, cx, cy + ry),
        pt(origin, sx, sy, cx + rx, cy + ry * k),
        pt(origin, sx, sy, cx + rx * k, cy + ry),
    );
    pb.cubic_bezier_to(
        pt(origin, sx, sy, cx - rx, cy),
        pt(origin, sx, sy, cx - rx * k, cy + ry),
        pt(origin, sx, sy, cx - rx, cy + ry * k),
    );
    pb.cubic_bezier_to(
        pt(origin, sx, sy, cx, cy - ry),
        pt(origin, sx, sy, cx - rx, cy - ry * k),
        pt(origin, sx, sy, cx - rx * k, cy - ry),
    );
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

pub fn render_math_cat(state: CatAnimState) -> impl gpui::IntoElement {
    canvas(
        move |_bounds, _window, _cx| {},
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx| {
            let origin = bounds.origin;
            let sx = f32::from(bounds.size.width) / 180.0;
            let sy = f32::from(bounds.size.height) / 140.0;

            let t = state.time_sec;
            let panic = state.panic_t.clamp(0.0, 1.0);
            let pet = state.pet_t.clamp(0.0, 1.0);
            let music_bob = state.music_energy * (t * 9.0).sin() * 2.5;
            let breath = (t * 1.75).sin() * 1.6 + music_bob;
            let head_tilt = (t * 0.9).sin() * 1.4 + pet * (t * 5.0).sin() * 1.8;

            // Natural blink cycle (~every 4.3s for 150ms)
            let blink_phase = t % 4.3;
            let blink = if blink_phase > 4.15 {
                let u = (blink_phase - 4.15) / 0.15;
                (u * std::f32::consts::PI).sin()
            } else {
                0.0
            };

            // Occasional subtle right-ear twitch (~every 6.5s)
            let ear_phase = t % 6.5;
            let ear_twitch = if ear_phase > 6.32 {
                let u = (ear_phase - 6.32) / 0.18;
                (u * std::f32::consts::PI).sin() * 4.5
            } else {
                0.0
            };

            // Soft ambient aura behind the lineless black silhouette (NO box, NO stroke!)
            let aura_color = if panic > 0.2 {
                hsla(352.0 / 360.0, 0.85, 0.62, 0.16 * panic)
            } else {
                Hsla {
                    a: 0.14 + pet * 0.08,
                    ..state.accent
                }
            };
            fill_ellipse(window, origin, sx, sy, 86.0, 82.0, 56.0, 44.0, aura_color);

            let cat_black: Hsla = rgb(0x050609).into();

            // 1. Live parametric Bezier tail (sways gently in idle, shoots straight up on Panic!)
            let tail_sway = (t * 2.1).sin() * 10.0 * (1.0 - panic * 0.6);
            let tail_tip_x = lerp(146.0 + tail_sway * 0.6, 148.0 + (t * 14.0).sin() * 2.0, panic);
            let tail_tip_y = lerp(116.0 + (t * 2.1).cos() * 4.5, 34.0, panic);
            let tail_thick = lerp(6.0, 11.5, panic);

            {
                let mut pb = PathBuilder::fill();
                pb.move_to(pt(origin, sx, sy, 114.0, 120.0));
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, tail_tip_x, tail_tip_y),
                    pt(origin, sx, sy, lerp(142.0, 136.0, panic), lerp(118.0, 92.0, panic)),
                    pt(origin, sx, sy, tail_tip_x + 12.0, tail_tip_y + 12.0),
                );
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, 112.0, 128.0),
                    pt(origin, sx, sy, tail_tip_x - tail_thick, tail_tip_y + 6.0),
                    pt(origin, sx, sy, lerp(136.0, 126.0, panic), lerp(130.0, 102.0, panic)),
                );
                pb.close();
                if let Ok(path) = pb.build() {
                    window.paint_path(path, cat_black);
                }
            }

            // 2. Pure lineless silhouette body (smoothly arches upward when panic > 0)
            let arch_lift = panic * 24.0;
            {
                let mut pb = PathBuilder::fill();
                pb.move_to(pt(origin, sx, sy, 60.0, 68.0 + breath * 0.4));
                // Left side down to front paws
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, 58.0, 128.0),
                    pt(origin, sx, sy, 56.0, 94.0),
                    pt(origin, sx, sy, 56.0, 114.0),
                );
                // Bottom paws curve (lifts belly into arch on panic!)
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, 118.0, 128.0),
                    pt(origin, sx, sy, 74.0, 134.0 - arch_lift),
                    pt(origin, sx, sy, 102.0, 134.0 - arch_lift),
                );
                // Back curve up to neck
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, 102.0, 66.0 + breath * 0.4),
                    pt(origin, sx, sy, 126.0, 98.0 - arch_lift * 0.7),
                    pt(origin, sx, sy, 114.0, 74.0 - arch_lift * 0.6),
                );
                pb.close();
                if let Ok(path) = pb.build() {
                    window.paint_path(path, cat_black);
                }
            }

            // 3. Pure lineless head + pointed ears (smoothly breathes & tilts)
            let hx = 82.0 + head_tilt * 0.4 - panic * 10.0;
            let hy = 56.0 + breath * 0.8 + panic * 6.0;
            let ear_flat = pet * 4.5;
            {
                let mut pb = PathBuilder::fill();
                // Left cheek -> left ear tip -> crown -> right ear tip -> right cheek -> chin
                pb.move_to(pt(origin, sx, sy, hx - 28.0, hy + 2.0));
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, hx - 26.0 - ear_flat * 0.5, hy - 34.0 + ear_flat),
                    pt(origin, sx, sy, hx - 31.0, hy - 14.0),
                    pt(origin, sx, sy, hx - 30.0, hy - 26.0),
                );
                pb.line_to(pt(origin, sx, sy, hx - 10.0, hy - 18.0));
                pb.curve_to(
                    pt(origin, sx, sy, hx + 10.0, hy - 18.0),
                    pt(origin, sx, sy, hx, hy - 21.0),
                );
                pb.line_to(pt(
                    origin,
                    sx,
                    sy,
                    hx + 26.0 + ear_flat * 0.5 + ear_twitch * 0.4,
                    hy - 34.0 + ear_flat + ear_twitch,
                ));
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, hx + 28.0, hy + 2.0),
                    pt(origin, sx, sy, hx + 30.0, hy - 26.0),
                    pt(origin, sx, sy, hx + 31.0, hy - 14.0),
                );
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, hx, hy + 24.0),
                    pt(origin, sx, sy, hx + 26.0, hy + 18.0),
                    pt(origin, sx, sy, hx + 14.0, hy + 24.0),
                );
                pb.cubic_bezier_to(
                    pt(origin, sx, sy, hx - 28.0, hy + 2.0),
                    pt(origin, sx, sy, hx - 14.0, hy + 24.0),
                    pt(origin, sx, sy, hx - 26.0, hy + 18.0),
                );
                pb.close();
                if let Ok(path) = pb.build() {
                    window.paint_path(path, cat_black);
                }
            }

            // 4. Expressive Eyes (track cursor in real time, blink naturally, squint on pet, glow yellow on panic!)
            let left_eye_x = hx - 12.5;
            let right_eye_x = hx + 12.5;
            let eye_y = hy + 3.0;

            if pet > 0.45 && panic < 0.2 {
                // Happy ^ ^ curved eyes when petted!
                let stroke_c: Hsla = rgb(0xeceef7).into();
                for ex in [left_eye_x, right_eye_x] {
                    let mut pb = PathBuilder::stroke(px(2.4 * sx));
                    pb.move_to(pt(origin, sx, sy, ex - 6.5, eye_y + 2.0));
                    pb.curve_to(
                        pt(origin, sx, sy, ex + 6.5, eye_y + 2.0),
                        pt(origin, sx, sy, ex, eye_y - 6.5),
                    );
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, stroke_c);
                    }
                }
            } else {
                // Real-time pupil tracking toward mouse cursor
                let mouse = window.mouse_position();
                let eye_center_screen = pt(origin, sx, sy, hx, eye_y);
                let dx = f32::from(mouse.x - eye_center_screen.x);
                let dy = f32::from(mouse.y - eye_center_screen.y);
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                let look_x = (dx / dist) * 3.0 * (dist / 120.0).min(1.0);
                let look_y = (dy / dist) * 2.2 * (dist / 120.0).min(1.0);

                let eye_color: Hsla = if panic > 0.2 {
                    rgb(0xfde047).into()
                } else {
                    rgb(0xeceef7).into()
                };
                let eye_rx = lerp(7.8, 8.8, panic);
                let eye_ry = lerp(8.5, 9.6, panic) * (1.0 - blink * 0.92).max(0.08);
                let pupil_rx = lerp(3.4, 2.5, panic);
                let pupil_ry = (eye_ry * 0.68).max(0.4);

                for ex in [left_eye_x, right_eye_x] {
                    fill_ellipse(window, origin, sx, sy, ex, eye_y, eye_rx, eye_ry, eye_color);
                    if eye_ry > 2.2 {
                        fill_ellipse(
                            window,
                            origin,
                            sx,
                            sy,
                            ex + look_x,
                            eye_y + look_y,
                            pupil_rx,
                            pupil_ry,
                            cat_black,
                        );
                    }
                }
            }

            // Tiny subtle nose
            fill_ellipse(
                window,
                origin,
                sx,
                sy,
                hx,
                hy + 12.0,
                2.2,
                1.4,
                rgba(0x8890b2a8).into(),
            );
        },
    )
    .w(px(180.0))
    .h(px(140.0))
}
