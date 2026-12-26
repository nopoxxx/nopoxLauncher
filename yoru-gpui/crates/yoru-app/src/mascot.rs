use gpui::{
    canvas, div, point, prelude::*, px, rgb, rgba, Bounds, Hsla, PathBuilder, Pixels, Point,
    SharedString, Window,
};

/// Context fed from YoruApp every 240 Hz frame so the cat reacts to everything in the launcher.
#[derive(Clone)]
pub struct CatFrameContext {
    pub dt: f32,
    pub time_sec: f32,
    pub vp_w: f32,
    pub vp_h: f32,
    pub mouse_x: f32,
    pub mouse_y: f32,
    pub music_energy: f32,
    pub in_library: bool,
    pub in_downloads_active: bool,
    pub in_roulette: bool,
    pub dvd_pos: Option<(f32, f32, bool)>, // (x, y, corner_hit_flash)
    pub has_toast: bool,
    pub has_particles: bool,
    pub idle_secs: f32,
    pub accent: Hsla,
    /// Real visible game card perches: (game_id, title, card_center_x, card_top_y)
    pub card_perches: Vec<(String, String, f32, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CatAction {
    Sit,
    Walk {
        target_x: f32,
        target_y: f32,
        speed: f32,
        after: PostWalk,
    },
    Jump {
        start_x: f32,
        start_y: f32,
        target_x: f32,
        target_y: f32,
        prep: f32,
        progress: f32,
        perched: bool,
    },
    Peek {
        t: f32,
        duration: f32,
    },
    Stalk {
        pounce_t: f32,
    },
    Grabbed,
    Falling,
    Sleep,
    Stretch {
        t: f32,
        duration: f32,
    },
    Groom {
        t: f32,
        duration: f32,
    },
    Yawn {
        t: f32,
        duration: f32,
    },
    ChaseTail {
        t: f32,
        duration: f32,
    },
    BatParticle {
        t: f32,
        duration: f32,
    },
    NudgeDownload {
        t: f32,
    },
    Celebrate {
        t: f32,
        duration: f32,
    },
    Panic {
        t: f32,
        duration: f32,
    },
    PickGame {
        game_id: String,
        game_title: String,
        start_x: f32,
        start_y: f32,
        target_x: f32,
        target_y: f32,
        prep: f32,
        progress: f32,
        arrived: bool,
        tap_t: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostWalk {
    Sit,
    Groom,
    Stretch,
    Yawn,
    Peek,
    NudgeDownload,
}

#[derive(Clone, Debug)]
pub struct CatHeart {
    pub dx: f32,
    pub dy: f32,
    pub life: f32,
}

pub struct CatWorldState {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub facing: f32, // 1.0 = right, -1.0 = left
    pub perched: bool,
    pub action: CatAction,
    pub state_timer: f32,
    pub walk_cycle: f32,
    pub squash_x: f32,
    pub squash_y: f32,
    pub pet_t: f32,
    pub pet_rub_secs: f32,
    pub last_rub_at: f32,
    pub heart_cd: f32,
    pub press_origin: Option<(f32, f32)>,
    pub grabbed: bool,
    pub grab_dx: f32,
    pub grab_dy: f32,
    pub click_streak: u8,
    pub last_click_t: f32,
    pub last_mx: f32,
    pub last_my: f32,
    pub mouse_speed_ema: f32,
    pub slow_mouse_t: f32,
    pub stalk_cd: f32,
    pub rng: u32,
    pub hearts: Vec<CatHeart>,
    pub bubble: Option<(SharedString, f32)>, // (text, remaining_secs)
    pub pending_pick_open: Option<String>,   // game_id to open when cat taps it!
    initialized: bool,
}

impl Default for CatWorldState {
    fn default() -> Self {
        Self {
            x: 118.0,
            y: 860.0,
            vx: 0.0,
            vy: 0.0,
            facing: 1.0,
            perched: false,
            action: CatAction::Sit,
            state_timer: 2.5,
            walk_cycle: 0.0,
            squash_x: 1.0,
            squash_y: 1.0,
            pet_t: 0.0,
            pet_rub_secs: 0.0,
            last_rub_at: -10.0,
            heart_cd: 0.0,
            press_origin: None,
            grabbed: false,
            grab_dx: 0.0,
            grab_dy: 0.0,
            click_streak: 0,
            last_click_t: -10.0,
            last_mx: 0.0,
            last_my: 0.0,
            mouse_speed_ema: 0.0,
            slow_mouse_t: 0.0,
            stalk_cd: 0.0,
            rng: 0x5EED_CAFE,
            hearts: Vec::new(),
            bubble: None,
            pending_pick_open: None,
            initialized: false,
        }
    }
}

fn action_priority(a: &CatAction) -> u8 {
    match a {
        CatAction::Grabbed | CatAction::Falling => 10,
        CatAction::Panic { .. } => 9,
        CatAction::PickGame { .. } => 8,
        CatAction::Celebrate { .. } | CatAction::Jump { .. } => 7,
        CatAction::Stalk { .. } | CatAction::NudgeDownload { .. } => 5,
        CatAction::Walk { .. }
        | CatAction::Peek { .. }
        | CatAction::Stretch { .. }
        | CatAction::Groom { .. }
        | CatAction::Yawn { .. }
        | CatAction::ChaseTail { .. }
        | CatAction::BatParticle { .. } => 3,
        CatAction::Sit | CatAction::Sleep => 1,
    }
}

impl CatWorldState {
    fn rand01(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x & 0xffff) as f32 / 65535.0
    }

    pub fn say(&mut self, msg: impl Into<SharedString>, secs: f32) {
        self.bubble = Some((msg.into(), secs));
    }

    pub fn trigger_panic(&mut self) {
        self.grabbed = false;
        self.press_origin = None;
        self.perched = false;
        self.squash_x = 0.82;
        self.squash_y = 1.24;
        self.action = CatAction::Panic {
            t: 0.0,
            duration: 2.2,
        };
        self.say("Фррр!!", 2.4);
    }

    pub fn trigger_celebrate(&mut self, msg: impl Into<SharedString>) {
        if action_priority(&self.action) >= 8 {
            return;
        }
        self.squash_x = 0.86;
        self.squash_y = 1.18;
        self.action = CatAction::Celebrate {
            t: 0.0,
            duration: 2.0,
        };
        self.say(msg, 2.5);
    }

    pub fn trigger_pick_game(
        &mut self,
        game_id: String,
        game_title: String,
        target_x: f32,
        target_y: f32,
    ) {
        self.grabbed = false;
        self.press_origin = None;
        self.perched = false;
        self.say(format!("Тык -> {game_title}!"), 3.5);
        self.action = CatAction::PickGame {
            game_id,
            game_title,
            start_x: self.x,
            start_y: self.y,
            target_x,
            target_y,
            prep: 0.0,
            progress: 0.0,
            arrived: false,
            tap_t: 0.0,
        };
    }

    /// Starts a press without immediately grabbing — only enters Grabbed once dragged > 8px!
    pub fn start_press(&mut self, mx: f32, my: f32) {
        self.press_origin = Some((mx, my));
        self.grab_dx = self.x - mx;
        self.grab_dy = self.y - my;
    }

    /// Returns true if this release was a clean click (NOT a drag).
    pub fn end_press(&mut self, vp_h: f32) -> bool {
        let was_grabbed = self.grabbed;
        self.press_origin = None;
        if was_grabbed {
            self.grabbed = false;
            let floor_y = (vp_h - 14.0).max(160.0);
            if self.y < floor_y - 12.0 {
                self.action = CatAction::Falling;
                self.vy = 20.0;
            } else {
                self.y = floor_y;
                self.action = CatAction::Sit;
                self.state_timer = 2.5;
            }
            return false;
        }
        true
    }

    pub fn on_pet_rub(&mut self, time_sec: f32, dist_moved: f32) {
        if self.grabbed || action_priority(&self.action) >= 7 {
            return;
        }
        if dist_moved < 1.5 {
            return;
        }
        // Accumulate continuous rubbing time only when cursor actively moves across the cat
        let gap = (time_sec - self.last_rub_at).clamp(0.0, 0.25);
        if gap < 0.22 {
            self.pet_rub_secs = (self.pet_rub_secs + gap).min(3.0);
        } else {
            self.pet_rub_secs = 0.05;
        }
        self.last_rub_at = time_sec;

        // Require >= 1.15s of intentional rubbing before purring ^ ^ and spawning staggered hearts!
        if self.pet_rub_secs >= 1.15 && self.heart_cd <= 0.0 && self.hearts.len() < 5 {
            self.heart_cd = 0.38;
            let rx = (self.rand01() - 0.5) * 32.0;
            let ry = -54.0 - self.rand01() * 14.0;
            self.hearts.push(CatHeart {
                dx: rx,
                dy: ry,
                life: 1.0,
            });
            if matches!(self.action, CatAction::Sleep) {
                self.action = CatAction::Sit;
                self.state_timer = 3.0;
            }
        }
    }

    pub fn step(&mut self, ctx: CatFrameContext) {
        let dt = ctx.dt.clamp(0.001, 0.05);
        let floor_y = (ctx.vp_h - 14.0).max(160.0);
        let min_x = 56.0;
        let max_x = (ctx.vp_w - 64.0).max(200.0);

        if !self.initialized {
            self.initialized = true;
            self.x = 116.0;
            self.y = floor_y;
        }

        // Keep cat inside resized window
        self.x = self.x.clamp(min_x, max_x);
        if !self.grabbed && !self.perched && !matches!(self.action, CatAction::Jump { .. } | CatAction::Falling | CatAction::PickGame { .. }) {
            self.y += (floor_y - self.y) * (1.0 - (-dt * 10.0).exp());
        }

        // Recover squash & stretch smoothly
        let sq_a = 1.0 - (-dt * 12.0).exp();
        self.squash_x += (1.0 - self.squash_x) * sq_a;
        self.squash_y += (1.0 - self.squash_y) * sq_a;

        // Upgrade press -> Grabbed once mouse drags > 8px while held!
        if let Some((px0, py0)) = self.press_origin {
            if !self.grabbed {
                let d_drag = ((ctx.mouse_x - px0).powi(2) + (ctx.mouse_y - py0).powi(2)).sqrt();
                if d_drag > 8.0 {
                    self.grabbed = true;
                    self.perched = false;
                    self.vx = 0.0;
                    self.vy = 0.0;
                    self.action = CatAction::Grabbed;
                }
            }
        }

        // Pet rub timer decay (requires >= 1.15s continuous rubbing!)
        self.heart_cd = (self.heart_cd - dt).max(0.0);
        self.stalk_cd = (self.stalk_cd - dt).max(0.0);
        if ctx.time_sec - self.last_rub_at > 0.35 {
            self.pet_rub_secs = (self.pet_rub_secs - dt * 1.8).max(0.0);
        }
        let want_pet = if self.pet_rub_secs >= 1.15 { 1.0 } else { 0.0 };
        self.pet_t += (want_pet - self.pet_t) * (1.0 - (-dt * 9.0).exp());

        // Floating hearts physics
        for h in &mut self.hearts {
            h.dy -= dt * 32.0;
            h.dx += (ctx.time_sec * 3.5 + h.dy * 0.08).sin() * dt * 12.0;
            h.life -= dt * 0.78;
        }
        self.hearts.retain(|h| h.life > 0.0);

        // Bubble timer
        if let Some((_, ref mut rem)) = self.bubble {
            *rem -= dt;
            if *rem <= 0.0 {
                self.bubble = None;
            }
        }

        // Smooth 240Hz EMA mouse speed for reliable stalking (#5)
        let mdx = ctx.mouse_x - self.last_mx;
        let mdy = ctx.mouse_y - self.last_my;
        let inst_spd = (mdx * mdx + mdy * mdy).sqrt() / dt;
        self.mouse_speed_ema += (inst_spd - self.mouse_speed_ema) * (1.0 - (-dt * 6.0).exp());
        self.last_mx = ctx.mouse_x;
        self.last_my = ctx.mouse_y;
        let dist_to_mouse =
            ((ctx.mouse_x - self.x).powi(2) + (ctx.mouse_y - (self.y - 36.0)).powi(2)).sqrt();
        if self.stalk_cd <= 0.0
            && self.mouse_speed_ema > 15.0
            && self.mouse_speed_ema < 520.0
            && dist_to_mouse > 65.0
            && dist_to_mouse < 290.0
        {
            self.slow_mouse_t += dt;
        } else {
            self.slow_mouse_t = (self.slow_mouse_t - dt * 1.2).max(0.0);
        }

        // If perched in Library and user navigated away from Library, softly drop back to floor!
        if self.perched && !ctx.in_library && action_priority(&self.action) <= 5 {
            self.perched = false;
            self.action = CatAction::Falling;
            self.vy = 10.0;
            return;
        }

        // Grabbed dragging (#6)
        if self.grabbed {
            let nx = (ctx.mouse_x + self.grab_dx).clamp(min_x, max_x);
            let ny = (ctx.mouse_y + self.grab_dy).clamp(70.0, floor_y);
            self.vx = (nx - self.x) / dt;
            self.vy = (ny - self.y) / dt;
            self.x = nx;
            self.y = ny;
            return;
        }

        // DVD Screensaver interaction (#13): chase bouncing poster along bottom & celebrate corner hits!
        if let Some((dx_pos, _dy_pos, corner_hit)) = ctx.dvd_pos {
            self.perched = false;
            self.y += (floor_y - self.y) * (1.0 - (-dt * 10.0).exp());
            if corner_hit && !matches!(self.action, CatAction::Celebrate { .. }) {
                self.trigger_celebrate("УГОЛ!! ✨");
                return;
            }
            if !matches!(self.action, CatAction::Celebrate { .. }) {
                let target_x = dx_pos.clamp(min_x, max_x);
                let diff = target_x - self.x;
                if diff.abs() > 16.0 {
                    self.facing = diff.signum();
                    let step = diff.signum() * (190.0 * dt).min(diff.abs());
                    self.x += step;
                    self.walk_cycle += dt * 11.0;
                    self.action = CatAction::Walk {
                        target_x,
                        target_y: floor_y,
                        speed: 190.0,
                        after: PostWalk::Sit,
                    };
                } else {
                    self.action = CatAction::Sit;
                }
                return;
            }
        }

        // Active sleep trigger after 120s idle (#14)
        if ctx.idle_secs > 110.0 && !matches!(self.action, CatAction::Sleep | CatAction::Panic { .. } | CatAction::Celebrate { .. }) {
            self.action = CatAction::Sleep;
            return;
        }
        if matches!(self.action, CatAction::Sleep) && ctx.idle_secs < 2.0 {
            self.action = CatAction::Stretch { t: 0.0, duration: 1.8 };
            return;
        }

        // Toast curiosity (#21): turn to look toward toast area (bottom-right)
        if ctx.has_toast && matches!(self.action, CatAction::Sit) {
            self.facing = if self.x < ctx.vp_w - 220.0 { 1.0 } else { -1.0 };
        }

        // Step active state machine
        match self.action.clone() {
            CatAction::Falling => {
                self.vy += 1250.0 * dt;
                self.y += self.vy * dt;
                self.x = (self.x + self.vx * 0.25 * dt).clamp(min_x, max_x);
                self.vx *= 1.0 - (dt * 3.0).min(0.5);
                // Land on a real visible game card if dropped right above it!
                let landed_card = if ctx.in_library && self.vy > 0.0 {
                    ctx.card_perches
                        .iter()
                        .find(|(_, _, cx_c, cy_c)| (self.x - *cx_c).abs() < 70.0 && (self.y - *cy_c).abs() < 18.0)
                        .map(|(_, _, _, cy_c)| *cy_c)
                } else {
                    None
                };
                if let Some(card_y) = landed_card {
                    self.y = card_y;
                    self.vy = 0.0;
                    self.perched = true;
                    self.squash_x = 1.20;
                    self.squash_y = 0.82;
                    self.action = CatAction::Sit;
                    self.state_timer = 4.5;
                } else if self.y >= floor_y {
                    self.y = floor_y;
                    self.vy = 0.0;
                    self.perched = false;
                    self.squash_x = 1.24;
                    self.squash_y = 0.78;
                    self.action = CatAction::Sit;
                    self.state_timer = 2.5;
                }
            }

            CatAction::Walk { target_x, target_y, speed, after } => {
                let dx = target_x - self.x;
                let dy = target_y - self.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= 6.0 {
                    self.x = target_x;
                    self.y = target_y;
                    self.action = match after {
                        PostWalk::Sit => CatAction::Sit,
                        PostWalk::Groom => CatAction::Groom { t: 0.0, duration: 2.8 },
                        PostWalk::Stretch => CatAction::Stretch { t: 0.0, duration: 2.2 },
                        PostWalk::Yawn => CatAction::Yawn { t: 0.0, duration: 1.7 },
                        PostWalk::Peek => CatAction::Peek { t: 0.0, duration: 3.4 },
                        PostWalk::NudgeDownload => CatAction::NudgeDownload { t: 0.0 },
                    };
                    self.state_timer = 2.8 + self.rand01() * 3.5;
                } else {
                    self.facing = if dx.abs() > 1.0 { dx.signum() } else { self.facing };
                    let step = (speed * dt).min(dist);
                    self.x += (dx / dist) * step;
                    self.y += (dy / dist) * step;
                    self.walk_cycle += dt * (speed * 0.09);
                }
            }

            CatAction::Jump {
                start_x,
                start_y,
                target_x,
                target_y,
                mut prep,
                mut progress,
                perched,
            } => {
                self.facing = if (target_x - start_x).abs() > 2.0 {
                    (target_x - start_x).signum()
                } else {
                    self.facing
                };
                if prep < 0.65 {
                    prep += dt;
                    self.squash_x = 1.18;
                    self.squash_y = 0.80;
                    self.action = CatAction::Jump {
                        start_x,
                        start_y,
                        target_x,
                        target_y,
                        prep,
                        progress,
                        perched,
                    };
                } else {
                    progress += dt * 1.85;
                    if progress >= 1.0 {
                        self.x = target_x;
                        self.y = target_y;
                        self.perched = perched;
                        self.squash_x = 1.22;
                        self.squash_y = 0.80;
                        self.action = CatAction::Sit;
                        self.state_timer = 7.0 + self.rand01() * 6.0;
                    } else {
                        let u = progress;
                        let arc = (u * std::f32::consts::PI).sin() * 92.0;
                        self.x = lerp(start_x, target_x, u);
                        self.y = lerp(start_y, target_y, u) - arc;
                        self.squash_x = 0.90;
                        self.squash_y = 1.12;
                        self.action = CatAction::Jump {
                            start_x,
                            start_y,
                            target_x,
                            target_y,
                            prep,
                            progress,
                            perched,
                        };
                    }
                }
            }

            CatAction::Peek { mut t, duration } => {
                t += dt;
                if t >= duration {
                    self.action = CatAction::Sit;
                    self.state_timer = 2.0;
                } else {
                    self.action = CatAction::Peek { t, duration };
                }
            }

            CatAction::Stalk { mut pounce_t } => {
                let dx = ctx.mouse_x - self.x;
                self.facing = if dx.abs() > 2.0 { dx.signum() } else { self.facing };
                pounce_t += dt;
                if pounce_t < 1.1 {
                    let step = dx.signum() * (52.0 * dt).min(dx.abs());
                    self.x = (self.x + step).clamp(min_x, max_x);
                    self.walk_cycle += dt * 5.0;
                    self.action = CatAction::Stalk { pounce_t };
                } else if pounce_t < 1.55 {
                    // Playful mini-pounce!
                    let u = (pounce_t - 1.1) / 0.45;
                    self.x = (self.x + self.facing * 120.0 * dt).clamp(min_x, max_x);
                    self.y = floor_y - (u * std::f32::consts::PI).sin() * 28.0;
                    self.action = CatAction::Stalk { pounce_t };
                } else {
                    self.y = floor_y;
                    self.squash_x = 1.18;
                    self.squash_y = 0.84;
                    self.stalk_cd = 6.0;
                    self.action = CatAction::Sit;
                    self.state_timer = 2.5;
                }
            }

            CatAction::Stretch { mut t, duration } => {
                t += dt;
                if t >= duration {
                    self.action = CatAction::Sit;
                    self.state_timer = 2.4 + self.rand01() * 2.5;
                } else {
                    self.action = CatAction::Stretch { t, duration };
                }
            }

            CatAction::Groom { mut t, duration } => {
                t += dt;
                if t >= duration {
                    self.action = CatAction::Sit;
                    self.state_timer = 2.2 + self.rand01() * 3.0;
                } else {
                    self.action = CatAction::Groom { t, duration };
                }
            }

            CatAction::Yawn { mut t, duration } => {
                t += dt;
                if t >= duration {
                    self.action = CatAction::Sit;
                    self.state_timer = 2.5 + self.rand01() * 3.0;
                } else {
                    self.action = CatAction::Yawn { t, duration };
                }
            }

            CatAction::ChaseTail { mut t, duration } => {
                t += dt;
                self.facing = if ((t * 5.5) as i32) % 2 == 0 { 1.0 } else { -1.0 };
                if t >= duration {
                    self.action = CatAction::Sit;
                    self.state_timer = 2.5;
                } else {
                    self.action = CatAction::ChaseTail { t, duration };
                }
            }

            CatAction::BatParticle { mut t, duration } => {
                t += dt;
                let base_y = if self.perched { self.y } else { floor_y };
                let hop = (t / duration * std::f32::consts::PI).sin() * 26.0;
                if !self.perched {
                    self.y = base_y - hop;
                }
                if t >= duration {
                    if !self.perched {
                        self.y = floor_y;
                    }
                    self.action = CatAction::Sit;
                    self.state_timer = 2.2 + self.rand01() * 2.5;
                } else {
                    self.action = CatAction::BatParticle { t, duration };
                }
            }

            CatAction::NudgeDownload { mut t } => {
                t += dt;
                if !ctx.in_downloads_active || t > 5.0 {
                    self.action = CatAction::Sit;
                    self.state_timer = 2.2;
                } else {
                    self.action = CatAction::NudgeDownload { t };
                }
            }

            CatAction::Celebrate { mut t, duration } => {
                t += dt;
                if !self.perched {
                    let hop = (t * 8.0).sin().abs() * 22.0;
                    self.y = floor_y - hop;
                }
                if t >= duration {
                    if !self.perched {
                        self.y = floor_y;
                    }
                    self.action = CatAction::Sit;
                    self.state_timer = 2.5;
                } else {
                    self.action = CatAction::Celebrate { t, duration };
                }
            }

            CatAction::Panic { mut t, duration } => {
                t += dt;
                let hop = if t < 0.35 {
                    (t / 0.35 * std::f32::consts::PI).sin() * 34.0
                } else {
                    0.0
                };
                self.y = floor_y - hop;
                if t >= duration {
                    self.y = floor_y;
                    self.action = CatAction::Groom { t: 0.0, duration: 2.0 };
                } else {
                    self.action = CatAction::Panic { t, duration };
                }
            }

            CatAction::PickGame {
                game_id,
                game_title,
                start_x,
                start_y,
                target_x,
                target_y,
                mut prep,
                mut progress,
                mut arrived,
                mut tap_t,
            } => {
                self.facing = if (target_x - start_x).abs() > 2.0 {
                    (target_x - start_x).signum()
                } else {
                    self.facing
                };
                if !arrived {
                    if prep < 0.30 {
                        prep += dt;
                        self.squash_x = 1.18;
                        self.squash_y = 0.82;
                    } else {
                        progress += dt * 2.35; // Fast athletic ~0.42s leap!
                        if progress >= 1.0 {
                            self.x = target_x;
                            self.y = target_y;
                            self.perched = true;
                            self.squash_x = 1.22;
                            self.squash_y = 0.80;
                            arrived = true;
                        } else {
                            let u = 1.0 - (1.0 - progress).powi(2); // snappy ease-out
                            let arc = (progress * std::f32::consts::PI).sin() * 110.0;
                            self.x = lerp(start_x, target_x, u);
                            self.y = lerp(start_y, target_y, u) - arc;
                            self.squash_x = 0.92;
                            self.squash_y = 1.10;
                        }
                    }
                    self.action = CatAction::PickGame {
                        game_id,
                        game_title,
                        start_x,
                        start_y,
                        target_x,
                        target_y,
                        prep,
                        progress,
                        arrived,
                        tap_t,
                    };
                } else {
                    tap_t += dt;
                    if tap_t >= 0.65 {
                        self.pending_pick_open = Some(game_id);
                        self.action = CatAction::Celebrate { t: 0.0, duration: 1.2 };
                    } else {
                        self.action = CatAction::PickGame {
                            game_id,
                            game_title,
                            start_x,
                            start_y,
                            target_x,
                            target_y,
                            prep,
                            progress,
                            arrived,
                            tap_t,
                        };
                    }
                }
            }

            CatAction::Sleep => {}
            CatAction::Grabbed => {}

            CatAction::Sit => {
                // If user moves mouse slowly nearby on floor, start stalking (#5)!
                if !self.perched && self.slow_mouse_t > 0.45 && self.pet_t < 0.2 {
                    self.slow_mouse_t = 0.0;
                    self.action = CatAction::Stalk { pounce_t: 0.0 };
                    return;
                }

                // If in Downloads with active download, walk near progress bar & nudge it (#10)!
                if ctx.in_downloads_active && self.state_timer <= 0.5 && self.rand01() < 0.55 {
                    self.perched = false;
                    let tx = (360.0 + self.rand01() * 240.0).clamp(min_x, max_x);
                    self.action = CatAction::Walk {
                        target_x: tx,
                        target_y: floor_y,
                        speed: 115.0,
                        after: PostWalk::NudgeDownload,
                    };
                    return;
                }

                self.state_timer -= dt;
                if self.state_timer <= 0.0 && self.pet_t < 0.2 {
                    self.pick_next_behavior(ctx, min_x, max_x, floor_y);
                }
            }
        }
    }

    fn pick_next_behavior(&mut self, ctx: CatFrameContext, min_x: f32, max_x: f32, floor_y: f32) {
        // Calm natural cooldown between behaviors (5.5..9.5s)
        self.state_timer = 5.5 + self.rand01() * 4.0;

        // If currently perched high (on a card or topbar), 38% chance to jump smoothly back down
        if self.perched && self.rand01() < 0.38 {
            let tx = (self.x + (self.rand01() - 0.5) * 260.0).clamp(min_x, max_x);
            self.action = CatAction::Jump {
                start_x: self.x,
                start_y: self.y,
                target_x: tx,
                target_y: floor_y,
                prep: 0.0,
                progress: 0.0,
                perched: false,
            };
            return;
        }

        let r = self.rand01();
        if r < 0.32 {
            // #1 Free walk along bottom edge
            let tx = (min_x + self.rand01() * (max_x - min_x)).clamp(min_x, max_x);
            let after = match (self.rand01() * 5.0) as u32 {
                0 => PostWalk::Groom,
                1 => PostWalk::Stretch,
                2 => PostWalk::Yawn,
                _ => PostWalk::Sit,
            };
            self.action = CatAction::Walk {
                target_x: tx,
                target_y: floor_y,
                speed: 86.0 + self.rand01() * 38.0,
                after,
            };
        } else if r < 0.44 && ctx.in_library && !ctx.card_perches.is_empty() {
            // #2 Occasional jump onto an ACTUAL visible game card top edge
            let idx = (self.rand01() * ctx.card_perches.len() as f32) as usize % ctx.card_perches.len();
            let (_, _, tx, ty) = ctx.card_perches[idx];
            self.action = CatAction::Jump {
                start_x: self.x,
                start_y: self.y,
                target_x: tx.clamp(min_x, max_x),
                target_y: ty.clamp(90.0, floor_y - 60.0),
                prep: 0.0,
                progress: 0.0,
                perched: true,
            };
        } else if r < 0.49 && ctx.in_library && ctx.vp_w > 600.0 {
            // #3 Rare climb onto top search bar
            let tx = (310.0 + self.rand01() * 340.0).clamp(300.0, max_x - 100.0);
            self.action = CatAction::Jump {
                start_x: self.x,
                start_y: self.y,
                target_x: tx,
                target_y: 66.0,
                prep: 0.0,
                progress: 0.0,
                perched: true,
            };
        } else if r < 0.60 {
            // #4 Walk to sidebar edge and peek!
            self.action = CatAction::Walk {
                target_x: 244.0,
                target_y: floor_y,
                speed: 92.0,
                after: PostWalk::Peek,
            };
        } else if r < 0.72 {
            // #15 Graceful cat stretch!
            self.action = CatAction::Stretch {
                t: 0.0,
                duration: 2.5,
            };
        } else if r < 0.84 {
            // #16 Groom face with paw!
            self.action = CatAction::Groom {
                t: 0.0,
                duration: 3.0,
            };
        } else if r < 0.90 && ctx.has_particles {
            // #17 Jump and bat at seasonal snowflake / petal / firefly / leaf!
            self.action = CatAction::BatParticle {
                t: 0.0,
                duration: 0.85,
            };
        } else if r < 0.96 {
            // #19 Cute yawn!
            self.action = CatAction::Yawn {
                t: 0.0,
                duration: 1.8,
            };
        } else {
            // #18 Chase own tail!
            self.action = CatAction::ChaseTail {
                t: 0.0,
                duration: 2.0,
            };
        }
    }
}

/// Snapshot passed to the pure GPU canvas painter each frame.
#[derive(Clone)]
pub struct CatRenderSnap {
    pub time_sec: f32,
    pub facing: f32,
    pub walk_cycle: f32,
    pub squash_x: f32,
    pub squash_y: f32,
    pub pet_t: f32,
    pub music_energy: f32,
    pub in_roulette: bool,
    pub action: CatAction,
    pub hearts: Vec<CatHeart>,
    pub accent: Hsla,
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn pt(origin: Point<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(origin.x + px(x), origin.y + px(y))
}

fn rpt(
    origin: Point<Pixels>,
    cx: f32,
    cy: f32,
    lx: f32,
    ly: f32,
    ca: f32,
    sa: f32,
) -> Point<Pixels> {
    pt(origin, cx + lx * ca - ly * sa, cy + lx * sa + ly * ca)
}

fn fill_ellipse_rot(
    window: &mut Window,
    origin: Point<Pixels>,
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
    pb.move_to(rpt(origin, cx, cy, 0.0, -ry, ca, sa));
    pb.cubic_bezier_to(
        rpt(origin, cx, cy, rx, 0.0, ca, sa),
        rpt(origin, cx, cy, rx * k, -ry, ca, sa),
        rpt(origin, cx, cy, rx, -ry * k, ca, sa),
    );
    pb.cubic_bezier_to(
        rpt(origin, cx, cy, 0.0, ry, ca, sa),
        rpt(origin, cx, cy, rx, ry * k, ca, sa),
        rpt(origin, cx, cy, rx * k, ry, ca, sa),
    );
    pb.cubic_bezier_to(
        rpt(origin, cx, cy, -rx, 0.0, ca, sa),
        rpt(origin, cx, cy, -rx * k, ry, ca, sa),
        rpt(origin, cx, cy, -rx, ry * k, ca, sa),
    );
    pb.cubic_bezier_to(
        rpt(origin, cx, cy, 0.0, -ry, ca, sa),
        rpt(origin, cx, cy, -rx, -ry * k, ca, sa),
        rpt(origin, cx, cy, -rx * k, -ry, ca, sa),
    );
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Smooth, pinch-free single-stroke Bezier tail with rounded tip cap!
fn paint_smooth_tail(
    window: &mut Window,
    origin: Point<Pixels>,
    p0: (f32, f32),
    c1: (f32, f32),
    c2: (f32, f32),
    p3: (f32, f32),
    thick: f32,
    color: Hsla,
) {
    let mut sb = PathBuilder::stroke(px(thick));
    sb.move_to(pt(origin, p0.0, p0.1));
    sb.cubic_bezier_to(
        pt(origin, p3.0, p3.1),
        pt(origin, c1.0, c1.1),
        pt(origin, c2.0, c2.1),
    );
    if let Ok(path) = sb.build() {
        window.paint_path(path, color);
    }
    // Rounded tail tip cap
    fill_ellipse_rot(window, origin, p3.0, p3.1, thick * 0.5, thick * 0.5, 1.0, 0.0, color);
}

fn paint_head_and_eyes(
    window: &mut Window,
    origin: Point<Pixels>,
    hx: f32,
    hy: f32,
    ca: f32,
    sa: f32,
    t: f32,
    pet: f32,
    panic: f32,
    music: f32,
    yawn: f32,
    sleeping: bool,
    in_roulette: bool,
    cat_black: Hsla,
) {
    // Asynchronous independent ear flicks
    let l_ep = t % 4.9;
    let l_flick = if l_ep > 4.70 {
        ((l_ep - 4.70) / 0.20 * std::f32::consts::PI).sin() * 4.5
    } else {
        0.0
    };
    let r_ep = t % 3.3;
    let r_flick = if r_ep > 3.12 {
        ((r_ep - 3.12) / 0.18 * std::f32::consts::PI).sin() * 4.8
    } else {
        0.0
    };
    let ear_flat = pet * 3.2 + panic * 2.5 + if sleeping { 3.5 } else { 0.0 };

    // Sleek cat head + tall pointed ears (pure black lineless silhouette)
    let mut pb = PathBuilder::fill();
    pb.move_to(rpt(origin, hx, hy, -15.5, 1.5, ca, sa));
    pb.cubic_bezier_to(
        rpt(origin, hx, hy, -14.8 - ear_flat * 0.4 - l_flick * 0.3, -25.0 + ear_flat + l_flick, ca, sa),
        rpt(origin, hx, hy, -17.5, -9.0, ca, sa),
        rpt(origin, hx, hy, -17.0, -18.0, ca, sa),
    );
    pb.line_to(rpt(origin, hx, hy, -5.8, -12.0, ca, sa));
    pb.curve_to(
        rpt(origin, hx, hy, 5.8, -12.0, ca, sa),
        rpt(origin, hx, hy, 0.0, -14.0, ca, sa),
    );
    pb.line_to(rpt(origin, hx, hy, 14.8 + ear_flat * 0.4 + r_flick * 0.3, -25.0 + ear_flat + r_flick, ca, sa));
    pb.cubic_bezier_to(
        rpt(origin, hx, hy, 15.5, 1.5, ca, sa),
        rpt(origin, hx, hy, 17.0, -18.0, ca, sa),
        rpt(origin, hx, hy, 17.5, -9.0, ca, sa),
    );
    pb.cubic_bezier_to(
        rpt(origin, hx, hy, 0.0, 14.8, ca, sa),
        rpt(origin, hx, hy, 14.5, 11.0, ca, sa),
        rpt(origin, hx, hy, 8.0, 14.8, ca, sa),
    );
    pb.cubic_bezier_to(
        rpt(origin, hx, hy, -15.5, 1.5, ca, sa),
        rpt(origin, hx, hy, -8.0, 14.8, ca, sa),
        rpt(origin, hx, hy, -14.5, 11.0, ca, sa),
    );
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, cat_black);
    }

    // Eyes
    let eye_lx = 7.2;
    let eye_ly = 1.4;
    let bp = t % 3.6;
    let blink = if bp > 3.44 {
        ((bp - 3.44) / 0.16 * std::f32::consts::PI).sin()
    } else {
        0.0
    };

    if sleeping {
        // Peaceful closed curved U-eyes
        let sc: Hsla = rgba(0xc8cde0cc).into();
        for side in [-1.0_f32, 1.0_f32] {
            let ex = side * eye_lx;
            let mut sb = PathBuilder::stroke(px(1.6));
            sb.move_to(rpt(origin, hx, hy, ex - 3.5, eye_ly, ca, sa));
            sb.curve_to(
                rpt(origin, hx, hy, ex + 3.5, eye_ly, ca, sa),
                rpt(origin, hx, hy, ex, eye_ly + 3.2, ca, sa),
            );
            if let Ok(path) = sb.build() {
                window.paint_path(path, sc);
            }
        }
    } else if (pet > 0.45 || yawn > 0.35) && panic < 0.2 {
        // Happy ^ ^ curved squint eyes
        let sc: Hsla = rgb(0xf0f2fa).into();
        for side in [-1.0_f32, 1.0_f32] {
            let ex = side * eye_lx;
            let mut sb = PathBuilder::stroke(px(1.9));
            sb.move_to(rpt(origin, hx, hy, ex - 4.0, eye_ly + 1.4, ca, sa));
            sb.curve_to(
                rpt(origin, hx, hy, ex + 4.0, eye_ly + 1.4, ca, sa),
                rpt(origin, hx, hy, ex, eye_ly - 3.8, ca, sa),
            );
            if let Ok(path) = sb.build() {
                window.paint_path(path, sc);
            }
        }
    } else {
        let mouse = window.mouse_position();
        let eye_center = pt(origin, hx, hy + eye_ly);
        let dx = f32::from(mouse.x - eye_center.x);
        let dy = f32::from(mouse.y - eye_center.y);
        let dist = (dx * dx + dy * dy).sqrt().max(1.0);
        let (look_x, look_y) = if in_roulette {
            ((t * 14.0).sin() * 2.4, -1.0)
        } else {
            (
                (dx / dist) * 2.1 * (dist / 85.0).min(1.0),
                (dy / dist) * 1.5 * (dist / 85.0).min(1.0),
            )
        };
        let eye_color: Hsla = if panic > 0.2 {
            rgb(0xfde047).into()
        } else {
            rgb(0xf0f2fa).into()
        };
        let eye_rx = lerp(4.8, 5.5, panic);
        let eye_ry = lerp(5.2, 6.0, panic) * (1.0 - blink * 0.92).max(0.08);
        let pupil_rx = lerp(2.2 + music * 0.45, 1.4, panic);
        let pupil_ry = (eye_ry * 0.70).max(0.4);

        for side in [-1.0_f32, 1.0_f32] {
            let ex_w = hx + (side * eye_lx) * ca - eye_ly * sa;
            let ey_w = hy + (side * eye_lx) * sa + eye_ly * ca;
            fill_ellipse_rot(window, origin, ex_w, ey_w, eye_rx, eye_ry, ca, sa, eye_color);
            if eye_ry > 1.7 {
                let px_w = ex_w + look_x;
                let py_w = ey_w + look_y;
                fill_ellipse_rot(window, origin, px_w, py_w, pupil_rx, pupil_ry, ca, sa, cat_black);
                fill_ellipse_rot(
                    window,
                    origin,
                    px_w - 0.85,
                    py_w - 1.0,
                    0.75,
                    0.75,
                    1.0,
                    0.0,
                    rgba(0xffffffe8).into(),
                );
            }
        }
    }

    // Yawn pink mouth or tiny subtle nose
    if yawn > 0.15 {
        let mx = hx - 8.5 * sa;
        let my = hy + 8.5 * ca;
        fill_ellipse_rot(
            window,
            origin,
            mx,
            my,
            2.6 * yawn,
            3.6 * yawn,
            ca,
            sa,
            rgba(0xf472b6dd).into(),
        );
    } else {
        let nx = hx - 7.0 * sa;
        let ny = hy + 7.0 * ca;
        fill_ellipse_rot(window, origin, nx, ny, 1.4, 0.9, ca, sa, rgba(0x98a0c2a8).into());
    }
}

/// Renders the living cat silhouette inside its floating `124×104` overlay box.
pub fn render_world_cat(snap: CatRenderSnap) -> impl gpui::IntoElement {
    let is_sleeping = matches!(snap.action, CatAction::Sleep);
    let t_z = snap.time_sec;
    let hearts = snap.hearts.clone();
    let accent = snap.accent;

    div()
        .relative()
        .w(px(124.0))
        .h(px(104.0))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                    let origin = bounds.origin;
                    let t = snap.time_sec;
                    let f = snap.facing; // 1.0 right, -1.0 left
                    let cx = 62.0;
                    let foot_y = 96.0;
                    let cat_black: Hsla = rgb(0x050609).into();
                    let music = snap.music_energy.clamp(0.0, 1.0);
                    let pet = snap.pet_t.clamp(0.0, 1.0);
                    let panic = if matches!(snap.action, CatAction::Panic { .. }) {
                        1.0
                    } else {
                        0.0
                    };
                    let yawn = match snap.action {
                        CatAction::Yawn { t: yt, duration } => {
                            (yt / duration * std::f32::consts::PI).sin()
                        }
                        _ => 0.0,
                    };

                    let music_bob = music * (t * 10.5).sin() * 2.8;
                    let breath = (t * 2.2).sin() * 1.2 + music_bob;

                    match snap.action {
                        // ── SLEEPING LOAF (#14) ──
                        CatAction::Sleep => {
                            let s_breath = (t * 1.4).sin() * 1.1;
                            // Curled tail tucked neatly in front
                            paint_smooth_tail(
                                window,
                                origin,
                                (cx - f * 18.0, foot_y - 6.0),
                                (cx - f * 24.0, foot_y + 2.0),
                                (cx + f * 6.0, foot_y + 4.0),
                                (cx + f * 18.0, foot_y - 2.0),
                                4.5,
                                cat_black,
                            );
                            // Cozy curled oval body
                            fill_ellipse_rot(
                                window,
                                origin,
                                cx,
                                foot_y - 13.0 + s_breath * 0.4,
                                24.0,
                                13.5 - s_breath * 0.3,
                                1.0,
                                0.0,
                                cat_black,
                            );
                            paint_head_and_eyes(
                                window,
                                origin,
                                cx + f * 11.0,
                                foot_y - 19.0 + s_breath * 0.5,
                                0.99,
                                f * 0.14,
                                t,
                                0.0,
                                0.0,
                                0.0,
                                0.0,
                                true,
                                false,
                                cat_black,
                            );
                        }

                        // ── PEEKING OUT (#4) ──
                        CatAction::Peek { t: pt_t, duration } => {
                            let u = (pt_t / duration * std::f32::consts::PI).sin().min(1.0);
                            let rise = u * 26.0;
                            let hy = foot_y - rise;
                            paint_head_and_eyes(
                                window, origin, cx, hy, 1.0, 0.0, t, pet, 0.0, music, 0.0, false,
                                false, cat_black,
                            );
                            // Two tiny gripping paws
                            fill_ellipse_rot(window, origin, cx - 12.0, foot_y - 3.0, 4.0, 2.8, 1.0, 0.0, cat_black);
                            fill_ellipse_rot(window, origin, cx + 12.0, foot_y - 3.0, 4.0, 2.8, 1.0, 0.0, cat_black);
                        }

                        // ── PRE-JUMP CROUCH & BUTT-WIGGLE PREPARATION! ──
                        CatAction::Jump { prep, progress, .. }
                        | CatAction::PickGame { prep, progress, arrived: false, .. }
                            if progress <= 0.001 =>
                        {
                            let wiggle = (prep * 28.0).sin() * 3.8;
                            let rump_y = foot_y - 16.0;
                            // Low twitching tail behind crouched cat
                            paint_smooth_tail(
                                window,
                                origin,
                                (cx - f * 16.0 + wiggle * 0.5, rump_y + 2.0),
                                (cx - f * 28.0 + wiggle, rump_y + 6.0),
                                (cx - f * 34.0 - wiggle, rump_y - 4.0),
                                (cx - f * 32.0 + wiggle * 1.4, rump_y - 14.0),
                                4.3,
                                cat_black,
                            );
                            // Crouched hind haunch (wiggling!) + low chest
                            fill_ellipse_rot(
                                window,
                                origin,
                                cx - f * 8.0 + wiggle * 0.4,
                                rump_y,
                                13.5,
                                10.5,
                                1.0,
                                0.0,
                                cat_black,
                            );
                            fill_ellipse_rot(
                                window,
                                origin,
                                cx + f * 6.0,
                                foot_y - 12.0,
                                12.5,
                                8.5,
                                1.0,
                                0.0,
                                cat_black,
                            );
                            // Tucked ready front paws
                            fill_ellipse_rot(window, origin, cx + f * 15.0, foot_y - 3.0, 5.0, 3.0, 1.0, 0.0, cat_black);
                            paint_head_and_eyes(
                                window,
                                origin,
                                cx + f * 14.0,
                                foot_y - 24.0,
                                0.99,
                                -f * 0.10, // looking slightly up at jump target!
                                t,
                                0.0,
                                0.0,
                                music,
                                0.0,
                                false,
                                false,
                                cat_black,
                            );
                        }

                        // ── MID-AIR ATHLETIC LEAP (Jump & PickGame) ──
                        CatAction::Jump { progress, .. }
                        | CatAction::PickGame { progress, arrived: false, .. }
                            if progress > 0.001 && progress < 1.0 =>
                        {
                            let pitch = f * ((0.5 - progress) * -0.55); // noses up on ascent, down on descent
                            let (pc, ps) = (pitch.cos(), pitch.sin());
                            let cy_air = foot_y - 26.0;
                            // Streaming tail behind leap
                            paint_smooth_tail(
                                window,
                                origin,
                                (cx - f * 18.0, cy_air + 4.0),
                                (cx - f * 32.0, cy_air + 10.0),
                                (cx - f * 40.0, cy_air + 4.0),
                                (cx - f * 44.0, cy_air - 4.0),
                                4.2,
                                cat_black,
                            );
                            // Reaching front paws & trailing hind paws
                            for (bx, by, tx, ty) in [
                                (12.0, 2.0, 26.0, -4.0),
                                (10.0, 5.0, 23.0, 2.0),
                                (-12.0, 3.0, -25.0, 12.0),
                                (-10.0, 6.0, -21.0, 15.0),
                            ] {
                                let mut leg = PathBuilder::stroke(px(4.0));
                                leg.move_to(rpt(origin, cx, cy_air, f * bx, by, pc, ps));
                                leg.line_to(rpt(origin, cx, cy_air, f * tx, ty, pc, ps));
                                if let Ok(p) = leg.build() {
                                    window.paint_path(p, cat_black);
                                }
                            }
                            fill_ellipse_rot(window, origin, cx, cy_air, 20.0, 8.2, pc, ps, cat_black);
                            paint_head_and_eyes(
                                window,
                                origin,
                                cx + f * 18.0 * pc,
                                cy_air - 9.0 + f * 18.0 * ps,
                                pc,
                                ps,
                                t,
                                0.0,
                                0.0,
                                music,
                                0.0,
                                false,
                                false,
                                cat_black,
                            );
                        }

                        // ── WALKING / STALKING (#1, #5) ──
                        CatAction::Walk { .. } | CatAction::Stalk { .. } => {
                            let stalk = matches!(snap.action, CatAction::Stalk { .. });
                            let body_y = if stalk {
                                foot_y - 19.0
                            } else {
                                foot_y - 25.0 + (snap.walk_cycle * 2.0).sin().abs() * 2.2
                            };

                            // Smooth high tail behind body
                            let twag = (t * 4.5).sin() * 6.5;
                            paint_smooth_tail(
                                window,
                                origin,
                                (cx - f * 17.0, body_y - 2.0),
                                (cx - f * 29.0, body_y - 14.0),
                                (cx - f * 26.0 + twag, body_y - 30.0),
                                (cx - f * 20.0 + twag, body_y - 38.0),
                                4.3,
                                cat_black,
                            );

                            // 4 graceful stepping legs
                            for (lx, phase) in [(-12.0_f32, 0.0_f32), (-7.0, 3.14), (8.0, 1.57), (13.0, 4.71)] {
                                let swing = (snap.walk_cycle + phase).sin() * 7.0;
                                let lift = (snap.walk_cycle + phase).cos().max(0.0) * 4.0;
                                let mut leg = PathBuilder::stroke(px(4.2));
                                leg.move_to(pt(origin, cx + f * lx, body_y + 4.0));
                                leg.line_to(pt(origin, cx + f * lx + swing, foot_y - lift));
                                if let Ok(p) = leg.build() {
                                    window.paint_path(p, cat_black);
                                }
                            }

                            // Sleek horizontal feline torso + neck bridge
                            fill_ellipse_rot(
                                window,
                                origin,
                                cx,
                                body_y,
                                19.5 * snap.squash_x,
                                (if stalk { 8.0 } else { 9.5 }) * snap.squash_y,
                                1.0,
                                0.0,
                                cat_black,
                            );
                            // Slender neck connecting torso to head
                            let mut neck = PathBuilder::stroke(px(10.0));
                            neck.move_to(pt(origin, cx + f * 13.0, body_y - 2.0));
                            neck.line_to(pt(origin, cx + f * 18.0, body_y - if stalk { 8.0 } else { 14.0 }));
                            if let Ok(p) = neck.build() {
                                window.paint_path(p, cat_black);
                            }

                            let tilt = f * if stalk { 0.12 } else { 0.04 };
                            paint_head_and_eyes(
                                window,
                                origin,
                                cx + f * 19.0,
                                body_y - if stalk { 9.5 } else { 15.5 },
                                tilt.cos(),
                                tilt.sin(),
                                t,
                                pet,
                                0.0,
                                music,
                                0.0,
                                false,
                                false,
                                cat_black,
                            );
                        }

                        // ── GRACEFUL FELINE BOW-STRETCH (#15) ──
                        CatAction::Stretch { t: st, duration } => {
                            let u = (st / duration * std::f32::consts::PI).sin();
                            let hip_x = cx - f * 14.0;
                            let hip_y = foot_y - 24.0 - u * 4.0;
                            let chest_x = cx + f * (6.0 + u * 4.0);
                            let chest_y = foot_y - 13.0 + u * 2.0;

                            // Tall joyful tail straight up!
                            paint_smooth_tail(
                                window,
                                origin,
                                (hip_x - f * 3.0, hip_y - 2.0),
                                (hip_x - f * 12.0, hip_y - 18.0 - u * 6.0),
                                (hip_x - f * 6.0, hip_y - 34.0 - u * 6.0),
                                (hip_x - f * 2.0, hip_y - 40.0 - u * 4.0),
                                4.3,
                                cat_black,
                            );
                            // Hind legs planted firmly on floor
                            let mut hind = PathBuilder::stroke(px(4.8));
                            hind.move_to(pt(origin, hip_x, hip_y + 2.0));
                            hind.line_to(pt(origin, hip_x - f * 2.0, foot_y - 1.0));
                            if let Ok(p) = hind.build() {
                                window.paint_path(p, cat_black);
                            }
                            // Long extended front paws reaching forward
                            let mut front = PathBuilder::stroke(px(4.2));
                            front.move_to(pt(origin, chest_x, chest_y + 2.0));
                            front.line_to(pt(origin, chest_x + f * (18.0 + u * 8.0), foot_y - 2.0));
                            if let Ok(p) = front.build() {
                                window.paint_path(p, cat_black);
                            }
                            // Smooth curved S-spine silhouette from high hips down to stretched chest
                            let mut spine = PathBuilder::stroke(px(14.0));
                            spine.move_to(pt(origin, hip_x, hip_y));
                            spine.cubic_bezier_to(
                                pt(origin, chest_x, chest_y),
                                pt(origin, lerp(hip_x, chest_x, 0.4), hip_y + 6.0),
                                pt(origin, lerp(hip_x, chest_x, 0.7), chest_y + 3.0),
                            );
                            if let Ok(p) = spine.build() {
                                window.paint_path(p, cat_black);
                            }
                            // Rounded hip cap
                            fill_ellipse_rot(window, origin, hip_x, hip_y, 8.5, 8.5, 1.0, 0.0, cat_black);
                            // Head lifted comfortably above stretched front paws with happy squint!
                            paint_head_and_eyes(
                                window,
                                origin,
                                chest_x + f * 9.0,
                                chest_y - 11.0,
                                0.99,
                                -f * 0.08,
                                t,
                                0.75 * u,
                                0.0,
                                music,
                                0.0,
                                false,
                                false,
                                cat_black,
                            );
                        }

                        // ── GRABBED / DANGLING (#6) ──
                        CatAction::Grabbed | CatAction::Falling => {
                            let swing = (t * 8.0).sin() * 6.0;
                            paint_smooth_tail(
                                window,
                                origin,
                                (cx - f * 6.0, foot_y - 24.0),
                                (cx - f * 14.0 + swing, foot_y - 10.0),
                                (cx - f * 8.0 - swing, foot_y + 2.0),
                                (cx - f * 12.0 + swing, foot_y + 6.0),
                                4.4,
                                cat_black,
                            );
                            // Elongated dangling body
                            fill_ellipse_rot(window, origin, cx, foot_y - 38.0, 11.5, 22.0, 1.0, 0.0, cat_black);
                            // Dangling hind legs
                            for lx in [-6.0_f32, 6.0] {
                                let mut leg = PathBuilder::stroke(px(4.0));
                                leg.move_to(pt(origin, cx + lx, foot_y - 20.0));
                                leg.line_to(pt(origin, cx + lx + swing * 0.6, foot_y - 6.0));
                                if let Ok(p) = leg.build() {
                                    window.paint_path(p, cat_black);
                                }
                            }
                            paint_head_and_eyes(
                                window,
                                origin,
                                cx,
                                foot_y - 64.0,
                                1.0,
                                0.0,
                                t,
                                0.0,
                                0.25,
                                0.0,
                                0.0,
                                false,
                                false,
                                cat_black,
                            );
                        }

                        // ── SITTING / GROOM / YAWN / BAT / NUDGE / CELEBRATE / PANIC / JUMP ──
                        _ => {
                            let tail_freq = 2.6 + music * 2.5 + pet * 1.5;
                            let twag = (t * tail_freq).sin();
                            let tcurl = (t * tail_freq * 0.5 + 0.6).cos();
                            let tail_thick = lerp(4.4, 8.8, panic);
                            let tx0 = cx - f * 10.0;
                            let ty0 = foot_y - 5.0;
                            let (c1, c2, p3) = if panic > 0.2 {
                                (
                                    (cx - f * 24.0, foot_y - 26.0),
                                    (cx - f * 26.0 + (t * 20.0).sin() * 2.0, foot_y - 56.0),
                                    (cx - f * 20.0 + (t * 20.0).sin() * 2.5, foot_y - 74.0),
                                )
                            } else {
                                (
                                    (cx - f * (26.0 + twag * 6.0), foot_y - 4.0 + tcurl * 5.0),
                                    (cx - f * (34.0 + twag * 10.0), foot_y - 20.0 - pet * 8.0 + tcurl * 6.0),
                                    (cx - f * (28.0 + twag * 12.0), foot_y - 34.0 - pet * 10.0 - music * 8.0 + (t * tail_freq).cos() * 8.0),
                                )
                            };
                            paint_smooth_tail(window, origin, (tx0, ty0), c1, c2, p3, tail_thick, cat_black);

                            // Slender sitting body with squash & stretch
                            let arch_lift = panic * 15.0;
                            let bw = 15.5 * snap.squash_x;
                            let bh = 44.0 * snap.squash_y;
                            let neck_y = foot_y - bh + breath * 0.5;
                            {
                                let mut pb = PathBuilder::fill();
                                pb.move_to(pt(origin, cx - 8.0, neck_y));
                                pb.cubic_bezier_to(
                                    pt(origin, cx - bw, foot_y),
                                    pt(origin, cx - 12.0, neck_y + 18.0),
                                    pt(origin, cx - bw - 1.5, foot_y - 12.0),
                                );
                                pb.cubic_bezier_to(
                                    pt(origin, cx + bw, foot_y),
                                    pt(origin, cx - 6.0, foot_y + 3.0 - arch_lift),
                                    pt(origin, cx + 6.0, foot_y + 3.0 - arch_lift),
                                );
                                pb.cubic_bezier_to(
                                    pt(origin, cx + 8.0, neck_y),
                                    pt(origin, cx + bw + 2.0, foot_y - 14.0 - arch_lift * 0.6),
                                    pt(origin, cx + 12.0, neck_y + 16.0 - arch_lift * 0.4),
                                );
                                pb.close();
                                if let Ok(path) = pb.build() {
                                    window.paint_path(path, cat_black);
                                }
                            }

                            // Active paw gestures: Groom (#16), NudgeDownload (#10), BatParticle (#17), PickGame tap (#24)
                            let raised_paw = match snap.action {
                                CatAction::Groom { t: gt, .. } => Some((
                                    cx + f * (10.0 + (gt * 9.0).sin() * 3.0),
                                    neck_y - 6.0 + (gt * 9.0).cos() * 4.5,
                                )),
                                CatAction::NudgeDownload { t: nt } => Some((
                                    cx + f * (20.0 + (nt * 10.0).sin().abs() * 10.0),
                                    foot_y - 16.0 + (nt * 10.0).cos() * 4.0,
                                )),
                                CatAction::BatParticle { t: bt, .. } => Some((
                                    cx + f * (18.0 + (bt * 16.0).sin() * 6.0),
                                    neck_y - 18.0 + (bt * 16.0).cos() * 6.0,
                                )),
                                CatAction::PickGame { arrived: true, tap_t, .. } => Some((
                                    cx + f * 18.0,
                                    foot_y - 4.0 - (tap_t * 14.0).sin().abs() * 10.0,
                                )),
                                _ => None,
                            };
                            if let Some((px_p, py_p)) = raised_paw {
                                let mut paw = PathBuilder::stroke(px(4.2));
                                paw.move_to(pt(origin, cx + f * 7.0, neck_y + 12.0));
                                paw.line_to(pt(origin, px_p, py_p));
                                if let Ok(p) = paw.build() {
                                    window.paint_path(p, cat_black);
                                }
                                fill_ellipse_rot(window, origin, px_p, py_p, 3.0, 2.5, 1.0, 0.0, cat_black);
                            }

                            // Head tilt (curious + music + pet)
                            let curious_tilt = (t * 0.72).sin() * 0.11 + (t * 0.31 + 1.1).cos() * 0.05;
                            let music_tilt = music * (t * 5.25).sin() * 0.14;
                            let pet_tilt = pet * (t * 5.0).sin() * 0.16;
                            let tilt = (curious_tilt + music_tilt + pet_tilt) * (1.0 - panic * 0.7);
                            paint_head_and_eyes(
                                window,
                                origin,
                                cx + f * 1.5,
                                neck_y - 10.0 + breath * 0.4 + panic * 4.0,
                                tilt.cos(),
                                tilt.sin(),
                                t,
                                pet,
                                panic,
                                music,
                                yawn,
                                false,
                                snap.in_roulette,
                                cat_black,
                            );
                        }
                    }
                },
            )
            .size_full(),
        )
        // Floating sleep z Z z (#14)
        .when(is_sleeping, |el| {
            let z1 = (t_z * 1.1) % 1.0;
            let z2 = (t_z * 1.1 + 0.5) % 1.0;
            el.child(
                div()
                    .absolute()
                    .left(px(76.0 + z1 * 12.0))
                    .top(px(48.0 - z1 * 34.0))
                    .opacity((1.0 - z1) * 0.75)
                    .text_xs()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(accent)
                    .child("z"),
            )
            .child(
                div()
                    .absolute()
                    .left(px(84.0 + z2 * 14.0))
                    .top(px(42.0 - z2 * 38.0))
                    .opacity((1.0 - z2) * 0.85)
                    .text_sm()
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(accent)
                    .child("Z"),
            )
        })
        // Floating petting sparkles/hearts (#22)
        .children(hearts.into_iter().map(|h| {
            div()
                .absolute()
                .left(px(62.0 + h.dx))
                .top(px(96.0 + h.dy))
                .opacity(h.life.clamp(0.0, 1.0))
                .text_xs()
                .text_color(accent)
                .child("♥")
        }))
}
