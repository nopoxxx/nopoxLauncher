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
    NudgeDownload,
}

/// Unified continuous 240 Hz skeleton pose — EVERY action morphs smoothly into this rig
/// so there are ZERO abrupt frame snaps between sitting, walking, stretching, leaping, or sleeping!
#[derive(Clone, Copy, Debug)]
pub struct CatRig {
    pub torso_x: f32,
    pub torso_y: f32,
    pub torso_rx: f32,
    pub torso_ry: f32,
    pub torso_ang: f32,
    pub hip_x: f32,
    pub hip_y: f32,
    pub head_x: f32,
    pub head_y: f32,
    pub head_ang: f32,
    pub neck_thick: f32,
    pub sit_weight: f32,   // 1.0 = classic tall sitting teardrop, 0.0 = articulated torso+legs
    pub legs_weight: f32,  // 0.0..1.0 visibility/extension of 4 walking/leaping legs
    pub leg_stride: f32,   // current leg swing
    pub paw_weight: f32,   // 0.0..1.0 raised gesture paw (groom/nudge/bat/tap/stretch)
    pub paw_x: f32,
    pub paw_y: f32,
    pub tail_x0: f32,
    pub tail_y0: f32,
    pub tail_c1x: f32,
    pub tail_c1y: f32,
    pub tail_c2x: f32,
    pub tail_c2y: f32,
    pub tail_tx: f32,
    pub tail_ty: f32,
    pub tail_thick: f32,
    pub sleep_t: f32,
    pub yawn_t: f32,
    pub panic_t: f32,
    pub squint_t: f32,
}

impl Default for CatRig {
    fn default() -> Self {
        Self::target_for_sit(1.0, 0.0, 0.0, 0.0, 1.0, 1.0)
    }
}

impl CatRig {
    fn target_for_sit(f: f32, t: f32, music: f32, pet: f32, sq_x: f32, sq_y: f32) -> Self {
        let cx = 62.0;
        let fy = 96.0;
        let breath = (t * 2.1).sin() * 1.1 + music * (t * 10.0).sin() * 2.2;
        let neck_y = fy - 43.0 * sq_y + breath * 0.5;
        let tf = 2.4 + music * 2.2 + pet * 1.4;
        let tw = (t * tf).sin();
        let tc = (t * tf * 0.5 + 0.6).cos();
        let tilt = (t * 0.68).sin() * 0.09 + music * (t * 5.0).sin() * 0.12 + pet * (t * 4.5).sin() * 0.14;
        Self {
            torso_x: cx,
            torso_y: fy - 22.0 * sq_y,
            torso_rx: 15.0 * sq_x,
            torso_ry: 22.0 * sq_y,
            torso_ang: 0.0,
            hip_x: cx - f * 4.0,
            hip_y: fy - 12.0,
            head_x: cx + f * 1.5,
            head_y: neck_y - 10.0 + breath * 0.3,
            head_ang: tilt,
            neck_thick: 11.0,
            sit_weight: 1.0,
            legs_weight: 0.0,
            leg_stride: 0.0,
            paw_weight: 0.0,
            paw_x: cx + f * 10.0,
            paw_y: fy - 8.0,
            tail_x0: cx - f * 10.0,
            tail_y0: fy - 5.0,
            tail_c1x: cx - f * (25.0 + tw * 5.0),
            tail_c1y: fy - 4.0 + tc * 4.0,
            tail_c2x: cx - f * (33.0 + tw * 9.0),
            tail_c2y: fy - 20.0 - pet * 8.0 + tc * 5.0,
            tail_tx: cx - f * (27.0 + tw * 11.0),
            tail_ty: fy - 33.0 - pet * 10.0 - music * 7.0 + (t * tf).cos() * 7.0,
            tail_thick: 4.3,
            sleep_t: 0.0,
            yawn_t: 0.0,
            panic_t: 0.0,
            squint_t: pet,
        }
    }

    fn lerp_toward(&mut self, tgt: &Self, a: f32) {
        self.torso_x += (tgt.torso_x - self.torso_x) * a;
        self.torso_y += (tgt.torso_y - self.torso_y) * a;
        self.torso_rx += (tgt.torso_rx - self.torso_rx) * a;
        self.torso_ry += (tgt.torso_ry - self.torso_ry) * a;
        self.torso_ang += (tgt.torso_ang - self.torso_ang) * a;
        self.hip_x += (tgt.hip_x - self.hip_x) * a;
        self.hip_y += (tgt.hip_y - self.hip_y) * a;
        self.head_x += (tgt.head_x - self.head_x) * a;
        self.head_y += (tgt.head_y - self.head_y) * a;
        self.head_ang += (tgt.head_ang - self.head_ang) * a;
        self.neck_thick += (tgt.neck_thick - self.neck_thick) * a;
        self.sit_weight += (tgt.sit_weight - self.sit_weight) * a;
        self.legs_weight += (tgt.legs_weight - self.legs_weight) * a;
        self.leg_stride += (tgt.leg_stride - self.leg_stride) * a;
        self.paw_weight += (tgt.paw_weight - self.paw_weight) * a;
        self.paw_x += (tgt.paw_x - self.paw_x) * a;
        self.paw_y += (tgt.paw_y - self.paw_y) * a;
        self.tail_x0 += (tgt.tail_x0 - self.tail_x0) * a;
        self.tail_y0 += (tgt.tail_y0 - self.tail_y0) * a;
        self.tail_c1x += (tgt.tail_c1x - self.tail_c1x) * a;
        self.tail_c1y += (tgt.tail_c1y - self.tail_c1y) * a;
        self.tail_c2x += (tgt.tail_c2x - self.tail_c2x) * a;
        self.tail_c2y += (tgt.tail_c2y - self.tail_c2y) * a;
        self.tail_tx += (tgt.tail_tx - self.tail_tx) * a;
        self.tail_ty += (tgt.tail_ty - self.tail_ty) * a;
        self.tail_thick += (tgt.tail_thick - self.tail_thick) * a;
        self.sleep_t += (tgt.sleep_t - self.sleep_t) * a;
        self.yawn_t += (tgt.yawn_t - self.yawn_t) * a;
        self.panic_t += (tgt.panic_t - self.panic_t) * a;
        self.squint_t += (tgt.squint_t - self.squint_t) * a;
    }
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
    pub rig: CatRig,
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
            rig: CatRig::default(),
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
        self.step_logic(&ctx);
        self.update_rig(&ctx);
    }

    fn update_rig(&mut self, ctx: &CatFrameContext) {
        let dt = ctx.dt.clamp(0.001, 0.05);
        let t = ctx.time_sec;
        let f = self.facing;
        let cx = 62.0;
        let fy = 96.0;
        let music = ctx.music_energy.clamp(0.0, 1.0);
        let pet = self.pet_t.clamp(0.0, 1.0);
        let mut tgt = CatRig::target_for_sit(f, t, music, pet, self.squash_x, self.squash_y);

        match self.action {
            CatAction::Sleep => {
                let sb = (t * 1.3).sin() * 1.0;
                tgt.sit_weight = 0.0;
                tgt.legs_weight = 0.0;
                tgt.torso_x = cx;
                tgt.torso_y = fy - 12.5 + sb * 0.4;
                tgt.torso_rx = 23.0;
                tgt.torso_ry = 12.5 - sb * 0.3;
                tgt.hip_x = cx - f * 12.0;
                tgt.hip_y = fy - 11.0;
                tgt.head_x = cx + f * 11.0;
                tgt.head_y = fy - 18.0 + sb * 0.5;
                tgt.head_ang = f * 0.14;
                tgt.tail_x0 = cx - f * 17.0;
                tgt.tail_y0 = fy - 6.0;
                tgt.tail_c1x = cx - f * 23.0;
                tgt.tail_c1y = fy + 2.0;
                tgt.tail_c2x = cx + f * 6.0;
                tgt.tail_c2y = fy + 4.0;
                tgt.tail_tx = cx + f * 17.0;
                tgt.tail_ty = fy - 2.0;
                tgt.sleep_t = 1.0;
                tgt.squint_t = 0.0;
            }
            CatAction::Walk { .. } | CatAction::Stalk { .. } => {
                let stalk = matches!(self.action, CatAction::Stalk { .. });
                let by = if stalk {
                    fy - 19.0
                } else {
                    fy - 25.0 + (self.walk_cycle * 2.0).sin().abs() * 2.0
                };
                let tw = (t * 4.2).sin() * 6.0;
                tgt.sit_weight = 0.0;
                tgt.legs_weight = 1.0;
                tgt.leg_stride = self.walk_cycle;
                tgt.torso_x = cx;
                tgt.torso_y = by;
                tgt.torso_rx = 19.0 * self.squash_x;
                tgt.torso_ry = (if stalk { 7.8 } else { 9.2 }) * self.squash_y;
                tgt.hip_x = cx - f * 12.0;
                tgt.hip_y = by;
                tgt.head_x = cx + f * 19.0;
                tgt.head_y = by - if stalk { 9.5 } else { 15.0 };
                tgt.head_ang = f * if stalk { 0.12 } else { 0.04 };
                tgt.tail_x0 = cx - f * 16.0;
                tgt.tail_y0 = by - 2.0;
                tgt.tail_c1x = cx - f * 28.0;
                tgt.tail_c1y = by - 14.0;
                tgt.tail_c2x = cx - f * 25.0 + tw;
                tgt.tail_c2y = by - 29.0;
                tgt.tail_tx = cx - f * 19.0 + tw;
                tgt.tail_ty = by - 37.0;
            }
            CatAction::Jump { prep, progress, .. }
            | CatAction::PickGame { prep, progress, arrived: false, .. } => {
                if progress <= 0.001 {
                    // Pre-jump crouch & butt-wiggle!
                    let wig = (prep * 26.0).sin() * 3.8;
                    tgt.sit_weight = 0.0;
                    tgt.legs_weight = 0.35;
                    tgt.torso_x = cx + f * 3.0;
                    tgt.torso_y = fy - 14.0;
                    tgt.torso_rx = 17.5;
                    tgt.torso_ry = 9.0;
                    tgt.hip_x = cx - f * 10.0 + wig * 0.5;
                    tgt.hip_y = fy - 16.0;
                    tgt.head_x = cx + f * 14.0;
                    tgt.head_y = fy - 24.0;
                    tgt.head_ang = -f * 0.10;
                    tgt.tail_x0 = cx - f * 16.0 + wig * 0.5;
                    tgt.tail_y0 = fy - 14.0;
                    tgt.tail_c1x = cx - f * 27.0 + wig;
                    tgt.tail_c1y = fy - 10.0;
                    tgt.tail_c2x = cx - f * 33.0 - wig;
                    tgt.tail_c2y = fy - 20.0;
                    tgt.tail_tx = cx - f * 30.0 + wig * 1.4;
                    tgt.tail_ty = fy - 28.0;
                } else {
                    // Athletic mid-air leap!
                    let pitch = f * ((0.5 - progress) * -0.50);
                    let cy_a = fy - 26.0;
                    tgt.sit_weight = 0.0;
                    tgt.legs_weight = 1.0;
                    tgt.leg_stride = 1.2;
                    tgt.torso_x = cx;
                    tgt.torso_y = cy_a;
                    tgt.torso_rx = 20.0;
                    tgt.torso_ry = 8.0;
                    tgt.torso_ang = pitch;
                    tgt.hip_x = cx - f * 13.0;
                    tgt.hip_y = cy_a + 2.0;
                    tgt.head_x = cx + f * 18.0;
                    tgt.head_y = cy_a - 9.0;
                    tgt.head_ang = pitch;
                    tgt.tail_x0 = cx - f * 17.0;
                    tgt.tail_y0 = cy_a + 3.0;
                    tgt.tail_c1x = cx - f * 31.0;
                    tgt.tail_c1y = cy_a + 9.0;
                    tgt.tail_c2x = cx - f * 39.0;
                    tgt.tail_c2y = cy_a + 3.0;
                    tgt.tail_tx = cx - f * 43.0;
                    tgt.tail_ty = cy_a - 4.0;
                }
            }
            CatAction::Stretch { t: st, duration } => {
                let u = (st / duration * std::f32::consts::PI).sin();
                let hip_x = cx - f * 14.0;
                let hip_y = fy - 24.0 - u * 4.0;
                let chest_x = cx + f * (7.0 + u * 4.0);
                let chest_y = fy - 13.0 + u * 2.0;
                tgt.sit_weight = 0.0;
                tgt.legs_weight = 0.65;
                tgt.torso_x = lerp(hip_x, chest_x, 0.5);
                tgt.torso_y = lerp(hip_y, chest_y, 0.5);
                tgt.torso_rx = 18.0 + u * 3.0;
                tgt.torso_ry = 7.8;
                tgt.torso_ang = f * (0.28 * u);
                tgt.hip_x = hip_x;
                tgt.hip_y = hip_y;
                tgt.head_x = chest_x + f * 9.0;
                tgt.head_y = chest_y - 11.0;
                tgt.head_ang = -f * 0.08;
                tgt.paw_weight = 1.0;
                tgt.paw_x = chest_x + f * (18.0 + u * 7.0);
                tgt.paw_y = fy - 2.0;
                tgt.tail_x0 = hip_x - f * 3.0;
                tgt.tail_y0 = hip_y - 2.0;
                tgt.tail_c1x = hip_x - f * 12.0;
                tgt.tail_c1y = hip_y - 18.0 - u * 6.0;
                tgt.tail_c2x = hip_x - f * 6.0;
                tgt.tail_c2y = hip_y - 34.0 - u * 6.0;
                tgt.tail_tx = hip_x - f * 2.0;
                tgt.tail_ty = hip_y - 40.0 - u * 4.0;
                tgt.squint_t = 0.75 * u;
            }
            CatAction::Grabbed | CatAction::Falling => {
                let sw = (t * 7.5).sin() * 5.0;
                tgt.sit_weight = 0.0;
                tgt.legs_weight = 0.85;
                tgt.torso_x = cx;
                tgt.torso_y = fy - 38.0;
                tgt.torso_rx = 11.0;
                tgt.torso_ry = 21.0;
                tgt.hip_x = cx;
                tgt.hip_y = fy - 22.0;
                tgt.head_x = cx;
                tgt.head_y = fy - 64.0;
                tgt.head_ang = 0.0;
                tgt.tail_x0 = cx - f * 5.0;
                tgt.tail_y0 = fy - 22.0;
                tgt.tail_c1x = cx - f * 13.0 + sw;
                tgt.tail_c1y = fy - 9.0;
                tgt.tail_c2x = cx - f * 7.0 - sw;
                tgt.tail_c2y = fy + 2.0;
                tgt.tail_tx = cx - f * 11.0 + sw;
                tgt.tail_ty = fy + 6.0;
            }
            CatAction::Groom { t: gt, .. } => {
                tgt.paw_weight = 1.0;
                tgt.paw_x = cx + f * (9.0 + (gt * 8.5).sin() * 3.0);
                tgt.paw_y = fy - 50.0 + (gt * 8.5).cos() * 4.5;
                tgt.head_ang = f * 0.14;
            }
            CatAction::NudgeDownload { t: nt } => {
                tgt.paw_weight = 1.0;
                tgt.paw_x = cx + f * (19.0 + (nt * 9.0).sin().abs() * 10.0);
                tgt.paw_y = fy - 16.0 + (nt * 9.0).cos() * 4.0;
            }
            CatAction::BatParticle { t: bt, .. } => {
                tgt.paw_weight = 1.0;
                tgt.paw_x = cx + f * (17.0 + (bt * 14.0).sin() * 5.0);
                tgt.paw_y = fy - 62.0 + (bt * 14.0).cos() * 5.0;
            }
            CatAction::PickGame { arrived: true, tap_t, .. } => {
                tgt.paw_weight = 1.0;
                tgt.paw_x = cx + f * 17.0;
                tgt.paw_y = fy - 5.0 - (tap_t * 14.0).sin().abs() * 10.0;
            }
            CatAction::Yawn { t: yt, duration } => {
                tgt.yawn_t = (yt / duration * std::f32::consts::PI).sin();
            }
            CatAction::Panic { .. } => {
                tgt.panic_t = 1.0;
                tgt.tail_thick = 8.6;
                tgt.tail_c1x = cx - f * 23.0;
                tgt.tail_c1y = fy - 26.0;
                tgt.tail_c2x = cx - f * 25.0 + (t * 20.0).sin() * 2.0;
                tgt.tail_c2y = fy - 56.0;
                tgt.tail_tx = cx - f * 19.0 + (t * 20.0).sin() * 2.5;
                tgt.tail_ty = fy - 73.0;
            }
            _ => {}
        }

        // Silky 240 Hz exponential pose morphing (~160ms blend — ZERO abrupt jumps!)
        let blend = 1.0 - (-dt * 11.5).exp();
        self.rig.lerp_toward(&tgt, blend);
    }

    fn step_logic(&mut self, ctx: &CatFrameContext) {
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

    fn pick_next_behavior(&mut self, ctx: &CatFrameContext, min_x: f32, max_x: f32, floor_y: f32) {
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
    pub music_energy: f32,
    pub in_roulette: bool,
    pub rig: CatRig,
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

/// Renders the living cat silhouette using ONE continuous 240 Hz morphed `CatRig`
/// (zero discrete pose switches, silky smooth transitions between every single state!).
pub fn render_world_cat(snap: CatRenderSnap) -> impl gpui::IntoElement {
    let is_sleeping = snap.rig.sleep_t > 0.55;
    let sleep_op = snap.rig.sleep_t.clamp(0.0, 1.0);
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
                    let r = snap.rig;
                    let t = snap.time_sec;
                    let f = snap.facing;
                    let foot_y = 96.0;
                    let cat_black: Hsla = rgb(0x050609).into();
                    let music = snap.music_energy.clamp(0.0, 1.0);

                    // 1. Continuous smooth pinch-free Bezier tail
                    paint_smooth_tail(
                        window,
                        origin,
                        (r.tail_x0, r.tail_y0),
                        (r.tail_c1x, r.tail_c1y),
                        (r.tail_c2x, r.tail_c2y),
                        (r.tail_tx, r.tail_ty),
                        r.tail_thick,
                        cat_black,
                    );

                    // 2. Smoothly extending/tucking legs (scaled by r.legs_weight 0..1)
                    if r.legs_weight > 0.04 {
                        let lw = r.legs_weight.clamp(0.0, 1.0);
                        let (tc, ts) = (r.torso_ang.cos(), r.torso_ang.sin());
                        for (lx, phase) in [(-12.0_f32, 0.0_f32), (-7.0, 3.14), (8.0, 1.57), (13.0, 4.71)] {
                            let swing = (snap.walk_cycle + phase).sin() * 6.5 * lw;
                            let lift = (snap.walk_cycle + phase).cos().max(0.0) * 3.8 * lw;
                            let top_x = r.torso_x + (f * lx) * tc - 4.0 * ts;
                            let top_y = r.torso_y + (f * lx) * ts + 4.0 * tc;
                            let bot_x = lerp(top_x, top_x + swing, lw);
                            let bot_y = lerp(top_y, foot_y - lift, lw);
                            let mut leg = PathBuilder::stroke(px(4.2 * (0.5 + 0.5 * lw)));
                            leg.move_to(pt(origin, top_x, top_y));
                            leg.line_to(pt(origin, bot_x, bot_y));
                            if let Ok(p) = leg.build() {
                                window.paint_path(p, cat_black);
                            }
                        }
                    }

                    // 3. Continuous unified torso (morphs smoothly between tall sitting teardrop,
                    // horizontal walking torso, arched stretch, crouch, and curled sleeping loaf!)
                    let (tc, ts) = (r.torso_ang.cos(), r.torso_ang.sin());
                    fill_ellipse_rot(
                        window,
                        origin,
                        r.torso_x,
                        r.torso_y,
                        r.torso_rx,
                        r.torso_ry,
                        tc,
                        ts,
                        cat_black,
                    );
                    // Rounded hip cap for graceful curve during stretch/crouch/sit
                    fill_ellipse_rot(
                        window,
                        origin,
                        r.hip_x,
                        r.hip_y,
                        8.5 + r.sit_weight * 5.0,
                        8.5 + r.sit_weight * 3.0,
                        1.0,
                        0.0,
                        cat_black,
                    );
                    // Sitting base flat-bottom blend when sitting
                    if r.sit_weight > 0.05 {
                        let sw = r.sit_weight.clamp(0.0, 1.0);
                        let arch = r.panic_t * 14.0;
                        let bw = 15.0 * sw;
                        let mut base = PathBuilder::fill();
                        base.move_to(pt(origin, r.torso_x - bw, foot_y));
                        base.cubic_bezier_to(
                            pt(origin, r.torso_x + bw, foot_y),
                            pt(origin, r.torso_x - 6.0, foot_y + 3.0 - arch),
                            pt(origin, r.torso_x + 6.0, foot_y + 3.0 - arch),
                        );
                        base.line_to(pt(origin, r.torso_x + bw * 0.75, r.torso_y));
                        base.line_to(pt(origin, r.torso_x - bw * 0.75, r.torso_y));
                        base.close();
                        if let Ok(p) = base.build() {
                            window.paint_path(p, cat_black);
                        }
                    }

                    // Smooth neck bridge connecting torso to head (zero gaps at any angle!)
                    let mut neck = PathBuilder::stroke(px(r.neck_thick));
                    neck.move_to(pt(origin, r.torso_x + f * 4.0 * (1.0 - r.sit_weight), r.torso_y - 4.0));
                    neck.line_to(pt(origin, r.head_x, r.head_y + 6.0));
                    if let Ok(p) = neck.build() {
                        window.paint_path(p, cat_black);
                    }

                    // 4. Smoothly extending gesture paw (groom, nudge download, bat particle, tap game, stretch)
                    if r.paw_weight > 0.04 {
                        let pw = r.paw_weight.clamp(0.0, 1.0);
                        let sh_x = r.torso_x + f * 6.0;
                        let sh_y = r.torso_y - 4.0;
                        let ex = lerp(sh_x, r.paw_x, pw);
                        let ey = lerp(sh_y, r.paw_y, pw);
                        let mut paw = PathBuilder::stroke(px(4.2));
                        paw.move_to(pt(origin, sh_x, sh_y));
                        paw.line_to(pt(origin, ex, ey));
                        if let Ok(p) = paw.build() {
                            window.paint_path(p, cat_black);
                        }
                        fill_ellipse_rot(window, origin, ex, ey, 3.0 * pw, 2.4 * pw, 1.0, 0.0, cat_black);
                    }

                    // 5. Head, pointed ears, and expressive eyes
                    let (hc, hs) = (r.head_ang.cos(), r.head_ang.sin());
                    paint_head_and_eyes(
                        window,
                        origin,
                        r.head_x,
                        r.head_y,
                        hc,
                        hs,
                        t,
                        r.squint_t,
                        r.panic_t,
                        music,
                        r.yawn_t,
                        is_sleeping,
                        snap.in_roulette,
                        cat_black,
                    );
                },
            )
            .size_full(),
        )
        // Floating sleep z Z z (#14)
        .when(sleep_op > 0.05, |el| {
            let z1 = (t_z * 1.1) % 1.0;
            let z2 = (t_z * 1.1 + 0.5) % 1.0;
            el.child(
                div()
                    .absolute()
                    .left(px(76.0 + z1 * 12.0))
                    .top(px(48.0 - z1 * 34.0))
                    .opacity((1.0 - z1) * 0.75 * sleep_op)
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
                    .opacity((1.0 - z2) * 0.85 * sleep_op)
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
