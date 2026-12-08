use glam::{Mat4, Vec3};
use kairos_math::{Fix, Vec3Fix};
use kairos_sim::GameState;

/// Converts fixed-point `I48F16` to `f32` strictly on the render boundary.
#[inline]
pub fn fix_to_f32(v: Fix) -> f32 {
    (v.to_bits() as f32) / 65536.0
}

/// Converts a fixed-point [`Vec3Fix`] into a `glam::Vec3` for GPU rendering.
#[inline]
pub fn vec3_fix_to_glam(v: Vec3Fix) -> Vec3 {
    Vec3::new(fix_to_f32(v.x), fix_to_f32(v.y), fix_to_f32(v.z))
}

/// Visual-only sub-frame interpolation payload computed outside `kairos-sim` from
/// previous and current simulation frames (`alpha = accumulator / FIXED_DT`).
#[derive(Copy, Clone, Debug)]
pub struct RenderInterp {
    pub alpha: f32,
    pub fighter_pos: [Vec3; 2],
    pub fighter_yaw: [f32; 2],
}

impl RenderInterp {
    pub fn from_state(state: &GameState) -> Self {
        let yaw_of = |f: &kairos_sim::Fighter| {
            let fx = fix_to_f32(f.facing.x);
            let fz = fix_to_f32(f.facing.z);
            if fx * fx + fz * fz > 1e-6 {
                fz.atan2(fx)
            } else {
                0.0
            }
        };
        Self {
            alpha: 1.0,
            fighter_pos: [
                vec3_fix_to_glam(state.fighters[0].pos),
                vec3_fix_to_glam(state.fighters[1].pos),
            ],
            fighter_yaw: [yaw_of(&state.fighters[0]), yaw_of(&state.fighters[1])],
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum CameraMode {
    /// Local Behind-the-Shoulder 3D Arena Fighter camera (P1 sees behind P1; P2 sees behind P2).
    BehindShoulder { player_index: usize },
    /// Free orbit camera for Replay inspection.
    FreeOrbit {
        yaw_rad: f32,
        pitch_rad: f32,
        distance: f32,
    },
    /// Broadcast side-angle camera dynamically framing both fighters for Spectator mode.
    Broadcast,
}

impl Default for CameraMode {
    fn default() -> Self {
        Self::BehindShoulder { player_index: 0 }
    }
}

/// Stateful camera controller framing the local fighter behind the shoulder with smoothing
/// and world-space `eye` reporting for Bayer obstacle dithering.
#[derive(Clone, Debug)]
pub struct ArenaCamera {
    pub mode: CameraMode,
    pub user_yaw_offset_rad: f32,
    pub user_pitch_offset_rad: f32,
    pub world_yaw_rad: Option<f32>,
    pub world_pitch_rad: f32,
    pub lock_on_assist: bool,
    pub shake_trauma: f32,
    pub shake_scale: f32,
    pub dramatic_zoom_timer: f32,
    smoothed_eye: Option<Vec3>,
    smoothed_target: Option<Vec3>,
    smoothed_arm_dist: f32,
    smoothed_fov_deg: f32,
    shake_phase: f32,
}

impl Default for ArenaCamera {
    fn default() -> Self {
        Self::new()
    }
}

impl ArenaCamera {
    pub fn new() -> Self {
        Self {
            mode: CameraMode::BehindShoulder { player_index: 0 },
            user_yaw_offset_rad: 0.0,
            user_pitch_offset_rad: 0.0,
            world_yaw_rad: None,
            world_pitch_rad: 18.0_f32.to_radians(),
            lock_on_assist: true,
            shake_trauma: 0.0,
            shake_scale: 1.0,
            dramatic_zoom_timer: 0.0,
            smoothed_eye: None,
            smoothed_target: None,
            smoothed_arm_dist: 4.5,
            smoothed_fov_deg: 52.0,
            shake_phase: 0.0,
        }
    }

    pub fn snap(&mut self) {
        self.smoothed_eye = None;
        self.smoothed_target = None;
    }

    pub fn add_trauma(&mut self, amount: f32) {
        self.shake_trauma = (self.shake_trauma + amount).clamp(0.0, 1.0);
    }

    pub fn update_and_view_proj(&mut self, state: &GameState, aspect: f32) -> (Mat4, Vec3) {
        self.update_and_view_proj_dt(state, aspect, 1.0 / 60.0)
    }

    pub fn update_and_view_proj_dt(
        &mut self,
        state: &GameState,
        aspect: f32,
        dt: f32,
    ) -> (Mat4, Vec3) {
        self.update_and_view_proj_interpolated(
            state,
            RenderInterp::from_state(state),
            aspect,
            dt,
        )
    }

    pub fn update_and_view_proj_interpolated(
        &mut self,
        state: &GameState,
        interp: RenderInterp,
        aspect: f32,
        dt: f32,
    ) -> (Mat4, Vec3) {
        let dt = dt.clamp(1.0 / 240.0, 0.05);
        let (desired_eye, desired_target) = match self.mode {
            CameraMode::BehindShoulder { player_index } => {
                let idx = player_index.min(1);
                let me = interp.fighter_pos[idx];
                let opp = interp.fighter_pos[1 - idx];

                if let Some(world_yaw) = self.world_yaw_rad {
                    let (sy, cy) = world_yaw.sin_cos();
                    let cam_fwd = Vec3::new(cy, 0.0, sy).normalize_or(Vec3::X);
                    let cam_right = Vec3::new(-cam_fwd.z, 0.0, cam_fwd.x);
                    let duel_dist = Vec2_dist_xz(me, opp);
                    let dist_t = ((duel_dist - 1.2) / (7.5 - 1.2)).clamp(0.0, 1.0);

                    let desired_arm_dist = if self.lock_on_assist {
                        4.2 + dist_t * (6.2 - 4.2)
                    } else {
                        (3.6 + dist_t * 1.4).clamp(3.6, 5.0)
                    };
                    if self.smoothed_eye.is_none() {
                        self.smoothed_arm_dist = desired_arm_dist;
                    } else {
                        let dist_alpha = (1.0 - (-8.5 * dt).exp()).clamp(0.0, 1.0);
                        self.smoothed_arm_dist +=
                            (desired_arm_dist - self.smoothed_arm_dist) * dist_alpha;
                    }
                    let arm_dist = self.smoothed_arm_dist;

                    let pitch = if self.lock_on_assist {
                        let duel_base_deg = 22.0 - dist_t * 8.0; // +22° close melee -> +14° far range
                        let offset_deg = self.user_pitch_offset_rad.to_degrees().clamp(-12.0, 12.0);
                        (duel_base_deg + offset_deg)
                            .clamp(6.0, 38.0)
                            .to_radians()
                    } else {
                        self.world_pitch_rad
                            .clamp((-20.0_f32).to_radians(), 55.0_f32.to_radians())
                    };

                    let horiz_dist = arm_dist * pitch.cos();
                    let pivot = me + Vec3::new(0.0, 1.38, 0.0) + cam_right * 0.45;
                    let eye_y = (pivot.y + arm_dist * pitch.sin()).max(0.60);
                    let eye = Vec3::new(
                        pivot.x - cam_fwd.x * horiz_dist,
                        eye_y,
                        pivot.z - cam_fwd.z * horiz_dist,
                    );

                    let target = if self.lock_on_assist {
                        me.lerp(opp, 0.62) + Vec3::Y * 1.15
                    } else {
                        let look_dist = 4.8;
                        pivot
                            + Vec3::new(
                                cam_fwd.x * look_dist * pitch.cos(),
                                -look_dist * pitch.sin() * 0.55,
                                cam_fwd.z * look_dist * pitch.cos(),
                            )
                    };
                    (eye, target)
                } else {
                    let mut lock_dir = Vec3::new(opp.x - me.x, 0.0, opp.z - me.z);
                    if lock_dir.length_squared() < 1e-4 {
                        let yaw = interp.fighter_yaw[idx];
                        lock_dir = Vec3::new(yaw.cos(), 0.0, yaw.sin()).normalize_or(Vec3::X);
                    } else {
                        lock_dir = lock_dir.normalize();
                    }
                    let duel_dist = Vec2_dist_xz(me, opp);
                    let dist_t = ((duel_dist - 1.2) / (7.5 - 1.2)).clamp(0.0, 1.0);
                    let arm_dist = 4.2 + dist_t * (6.2 - 4.2);
                    let base_pitch = (22.0 - dist_t * 8.0).to_radians();
                    let shoulder_right = Vec3::new(-lock_dir.z, 0.0, lock_dir.x);
                    let (sy, cy) = self.user_yaw_offset_rad.sin_cos();
                    let cam_fwd = (lock_dir * cy + shoulder_right * sy).normalize_or(lock_dir);
                    let cam_right = Vec3::new(-cam_fwd.z, 0.0, cam_fwd.x);
                    let pitch = (base_pitch + self.user_pitch_offset_rad.clamp(-0.21, 0.21))
                        .clamp(0.10, 0.65);

                    let pivot = me + Vec3::new(0.0, 1.38, 0.0) + cam_right * 0.45;
                    let horiz_dist = arm_dist * pitch.cos();
                    let eye = Vec3::new(
                        pivot.x - cam_fwd.x * horiz_dist,
                        (pivot.y + arm_dist * pitch.sin()).max(0.60),
                        pivot.z - cam_fwd.z * horiz_dist,
                    );
                    let target = me.lerp(opp, 0.62) + Vec3::Y * 1.15;
                    (eye, target)
                }
            }
            CameraMode::FreeOrbit {
                yaw_rad,
                pitch_rad,
                distance,
            } => {
                let p1 = interp.fighter_pos[0];
                let p2 = interp.fighter_pos[1];
                let mid = (p1 + p2) * 0.5 + Vec3::new(0.0, 1.1, 0.0);
                let dist = distance.clamp(2.5, 16.0);
                let pitch = pitch_rad.clamp(-1.1, 1.1);
                let cos_p = pitch.cos();
                let eye = mid
                    + Vec3::new(
                        yaw_rad.cos() * cos_p * dist,
                        (pitch.sin() * dist + 1.2).max(0.60 - mid.y),
                        yaw_rad.sin() * cos_p * dist,
                    );
                (Vec3::new(eye.x, eye.y.max(0.60), eye.z), mid)
            }
            CameraMode::Broadcast => {
                let p1 = interp.fighter_pos[0];
                let p2 = interp.fighter_pos[1];
                let mid = (p1 + p2) * 0.5 + Vec3::Y * 1.15;
                let span = (p2 - p1) * Vec3::new(1.0, 0.0, 1.0);
                let duel_dist = span.length().max(0.5);
                let axis = (span / duel_dist).normalize_or(Vec3::X);
                let side = Vec3::new(-axis.z, 0.0, axis.x);
                let cam_dist = (duel_dist * 0.95 + 4.4).clamp(5.2, 10.5);
                let eye = mid + side * cam_dist + Vec3::Y * (1.85 + duel_dist * 0.14);
                (Vec3::new(eye.x, eye.y.max(1.6), eye.z), mid)
            }
        };

        let alpha_eye = (1.0 - (-14.0 * dt).exp()).clamp(0.0, 1.0);
        let alpha_tgt = (1.0 - (-16.5 * dt).exp()).clamp(0.0, 1.0);
        let (mut eye, mut target) = match (self.smoothed_eye, self.smoothed_target) {
            (Some(pe), Some(pt)) => (
                pe.lerp(desired_eye, alpha_eye),
                pt.lerp(desired_target, alpha_tgt),
            ),
            _ => (desired_eye, desired_target),
        };
        eye.y = eye.y.max(0.60);
        self.smoothed_eye = Some(eye);
        self.smoothed_target = Some(target);

        let is_dashing = match self.mode {
            CameraMode::BehindShoulder { player_index } => {
                matches!(
                    state.fighters[player_index.min(1)].state,
                    kairos_sim::FighterState::Dash { .. }
                )
            }
            CameraMode::FreeOrbit { .. } | CameraMode::Broadcast => false,
        };
        if self.dramatic_zoom_timer > 0.0 {
            self.dramatic_zoom_timer = (self.dramatic_zoom_timer - dt).max(0.0);
        }
        let target_fov = if self.dramatic_zoom_timer > 0.0 {
            43.0
        } else if is_dashing {
            59.0
        } else {
            52.0
        };
        let fov_alpha = (1.0 - (-10.0 * dt).exp()).clamp(0.0, 1.0);
        self.smoothed_fov_deg += (target_fov - self.smoothed_fov_deg) * fov_alpha;

        if self.shake_trauma > 0.001 && self.shake_scale > 0.001 {
            self.shake_phase += dt * 52.0;
            let mag = self.shake_trauma * self.shake_trauma * 0.16 * self.shake_scale;
            let offset = Vec3::new(
                (self.shake_phase * 1.17).sin() * mag,
                (self.shake_phase * 1.73).cos() * mag * 0.85,
                (self.shake_phase * 0.83).cos() * mag,
            );
            eye += offset;
            eye.y = eye.y.max(0.60);
            target += offset * 0.6;
            self.shake_trauma = (self.shake_trauma - dt * 2.8).max(0.0);
        }

        let proj = glam::camera::rh::proj::directx::perspective(
            self.smoothed_fov_deg.to_radians(),
            aspect.max(0.01),
            0.1,
            120.0,
        );
        let view = glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y);
        (proj * view, eye)
    }

    /// Stateless convenience helper computing the view-projection matrix without mutating smoothing.
    pub fn view_proj(state: &GameState, aspect: f32) -> Mat4 {
        let mut temp = Self::new();
        temp.update_and_view_proj(state, aspect).0
    }
}

#[inline]
#[allow(non_snake_case)]
fn Vec2_dist_xz(a: Vec3, b: Vec3) -> f32 {
    let dx = a.x - b.x;
    let dz = a.z - b.z;
    (dx * dx + dz * dz).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_yaw_orbits_smoothly_around_fighter_with_clamped_pitch() {
        let mod_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/base");
        let cfg = kairos_mod::BaseModPack::load_from_dir(&mod_dir)
            .expect("mods/base")
            .to_sim_config()
            .expect("valid cfg");
        let state = GameState::new(&cfg);
        let mut cam = ArenaCamera::new();
        let aspect = 16.0 / 9.0;

        cam.world_yaw_rad = Some(0.0);
        cam.world_pitch_rad = 12.0_f32.to_radians();
        cam.lock_on_assist = false;
        cam.snap();
        let (vp0, eye0) = cam.update_and_view_proj_dt(&state, aspect, 1.0 / 60.0);

        cam.world_yaw_rad = Some(std::f32::consts::FRAC_PI_2);
        cam.snap();
        let (vp90, eye90) = cam.update_and_view_proj_dt(&state, aspect, 1.0 / 60.0);
        assert_ne!(vp0, vp90);
        assert!((eye90 - eye0).length() > 1.0);

        // Extreme negative/positive pitch must remain safely clamped within floor clearance & overhead
        cam.world_pitch_rad = (-85.0_f32).to_radians();
        cam.snap();
        let (_, eye_low) = cam.update_and_view_proj_dt(&state, aspect, 1.0 / 60.0);
        assert!(eye_low.y >= 0.60);

        cam.world_pitch_rad = 89.0_f32.to_radians();
        cam.snap();
        let (_, eye_high) = cam.update_and_view_proj_dt(&state, aspect, 1.0 / 60.0);
        assert!(eye_high.y > eye_low.y + 2.0 && eye_high.y < 5.0);
    }

    #[test]
    fn hybrid_camera_scales_distance_and_frames_duel_with_lock_on() {
        let mod_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/base");
        let cfg = kairos_mod::BaseModPack::load_from_dir(&mod_dir)
            .expect("mods/base")
            .to_sim_config()
            .expect("valid cfg");
        let mut state = GameState::new(&cfg);
        let mut cam = ArenaCamera::new();
        let aspect = 16.0 / 9.0;

        // Close duel range vs wide duel range must scale smoothed_arm_dist dynamically
        state.fighters[0].pos.x = kairos_math::Fix::lit("-0.8");
        state.fighters[1].pos.x = kairos_math::Fix::lit("0.8");
        cam.world_yaw_rad = Some(0.0);
        cam.lock_on_assist = true;
        cam.snap();
        let (vp_close, eye_close) = cam.update_and_view_proj_dt(&state, aspect, 1.0 / 60.0);
        let arm_close = cam.smoothed_arm_dist;

        state.fighters[0].pos.x = kairos_math::Fix::lit("-4.0");
        state.fighters[1].pos.x = kairos_math::Fix::lit("4.0");
        cam.snap();
        let (vp_wide, eye_wide) = cam.update_and_view_proj_dt(&state, aspect, 1.0 / 60.0);
        let arm_wide = cam.smoothed_arm_dist;

        assert!(arm_wide > arm_close + 0.5);
        assert_ne!(vp_close, vp_wide);
        assert!((eye_wide - eye_close).length() > 1.0);

        // Toggle lock-on assist shifts target framing toward duel midpoint while keeping mouse orbit
        cam.lock_on_assist = false;
        cam.snap();
        let (vp_free, _) = cam.update_and_view_proj_dt(&state, aspect, 1.0 / 60.0);
        assert_ne!(vp_free, vp_wide);
    }

    #[test]
    fn broadcast_and_free_orbit_always_frame_fighters_above_floor() {
        let mod_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/base");
        let cfg = kairos_mod::BaseModPack::load_from_dir(&mod_dir)
            .expect("mods/base")
            .to_sim_config()
            .expect("valid cfg");
        let state = GameState::new(&cfg);
        let mut cam = ArenaCamera::new();

        cam.mode = CameraMode::Broadcast;
        cam.snap();
        let (vp_bcast, eye_bcast) = cam.update_and_view_proj_dt(&state, 16.0 / 9.0, 1.0 / 60.0);
        assert!(eye_bcast.y >= 0.60);
        assert!(vp_bcast.to_cols_array().iter().all(|v| v.is_finite()));

        cam.mode = CameraMode::FreeOrbit {
            yaw_rad: 0.75,
            pitch_rad: -0.95,
            distance: 5.5,
        };
        cam.snap();
        let (vp_orbit, eye_orbit) = cam.update_and_view_proj_dt(&state, 16.0 / 9.0, 1.0 / 60.0);
        assert!(eye_orbit.y >= 0.60);
        assert!(vp_orbit.to_cols_array().iter().all(|v| v.is_finite()));
    }
}
