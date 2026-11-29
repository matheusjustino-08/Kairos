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
    smoothed_eye: Option<Vec3>,
    smoothed_target: Option<Vec3>,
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
            world_pitch_rad: 12.0_f32.to_radians(),
            lock_on_assist: false,
            shake_trauma: 0.0,
            shake_scale: 1.0,
            smoothed_eye: None,
            smoothed_target: None,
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
        let dt = dt.clamp(1.0 / 240.0, 0.05);
        let (desired_eye, desired_target) = match self.mode {
            CameraMode::BehindShoulder { player_index } => {
                let idx = player_index.min(1);
                let me = vec3_fix_to_glam(state.fighters[idx].pos);
                let opp = vec3_fix_to_glam(state.fighters[1 - idx].pos);

                if let Some(world_yaw) = self.world_yaw_rad {
                    let (sy, cy) = world_yaw.sin_cos();
                    let cam_fwd = Vec3::new(cy, 0.0, sy).normalize_or(Vec3::X);
                    let cam_right = Vec3::new(-cam_fwd.z, 0.0, cam_fwd.x);
                    let pitch = self
                        .world_pitch_rad
                        .clamp((-20.0_f32).to_radians(), 55.0_f32.to_radians());
                    let arm_dist = 3.65;
                    let horiz_dist = arm_dist * pitch.cos();
                    let pivot = me + Vec3::new(0.0, 1.38, 0.0) + cam_right * 0.55;
                    let eye_y = (pivot.y + arm_dist * pitch.sin()).max(0.35);
                    let eye = Vec3::new(
                        pivot.x - cam_fwd.x * horiz_dist,
                        eye_y,
                        pivot.z - cam_fwd.z * horiz_dist,
                    );
                    let look_dist = 4.5;
                    let free_target = pivot
                        + Vec3::new(
                            cam_fwd.x * look_dist * pitch.cos(),
                            -look_dist * pitch.sin() * 0.55,
                            cam_fwd.z * look_dist * pitch.cos(),
                        );
                    let target = if self.lock_on_assist {
                        let opp_focus = opp + Vec3::new(0.0, 1.15, 0.0);
                        free_target.lerp(opp_focus, 0.30)
                    } else {
                        free_target
                    };
                    (eye, target)
                } else {
                    let mut lock_dir = Vec3::new(opp.x - me.x, 0.0, opp.z - me.z);
                    if lock_dir.length_squared() < 1e-4 {
                        let f = vec3_fix_to_glam(state.fighters[idx].facing);
                        lock_dir = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::X);
                    } else {
                        lock_dir = lock_dir.normalize();
                    }
                    let shoulder_right = Vec3::new(-lock_dir.z, 0.0, lock_dir.x);
                    let (sy, cy) = self.user_yaw_offset_rad.sin_cos();
                    let cam_fwd = (lock_dir * cy + shoulder_right * sy).normalize_or(lock_dir);
                    let cam_right = Vec3::new(-cam_fwd.z, 0.0, cam_fwd.x);
                    let pitch_y = self.user_pitch_offset_rad.sin() * 2.1;

                    // Behind local fighter's right shoulder, orbited cleanly by mouse look offsets.
                    let eye = me - cam_fwd * 3.45
                        + cam_right * 0.72
                        + Vec3::new(0.0, (2.05 + pitch_y).clamp(0.85, 3.6), 0.0);
                    let opp_focus = opp + Vec3::new(0.0, 1.15, 0.0);
                    let free_focus =
                        me + cam_fwd * 3.4 + Vec3::new(0.0, 1.25 - pitch_y * 0.35, 0.0);
                    let free_weight = (self.user_yaw_offset_rad.abs() / 0.85).clamp(0.0, 1.0);
                    let me_focus = me + Vec3::new(0.0, 1.35, 0.0);
                    let locked_target = me_focus.lerp(opp_focus, 0.62);
                    let target = locked_target.lerp(free_focus, free_weight * 0.65);
                    (eye, target)
                }
            }
            CameraMode::FreeOrbit {
                yaw_rad,
                pitch_rad,
                distance,
            } => {
                let p1 = vec3_fix_to_glam(state.fighters[0].pos);
                let p2 = vec3_fix_to_glam(state.fighters[1].pos);
                let mid = (p1 + p2) * 0.5 + Vec3::new(0.0, 1.1, 0.0);
                let dist = distance.clamp(2.5, 16.0);
                let pitch = pitch_rad.clamp(-1.1, 1.1);
                let cos_p = pitch.cos();
                let eye = mid
                    + Vec3::new(
                        yaw_rad.cos() * cos_p * dist,
                        pitch.sin() * dist + 1.2,
                        yaw_rad.sin() * cos_p * dist,
                    );
                (eye, mid)
            }
        };

        let alpha_eye = (1.0 - (-13.5 * dt).exp()).clamp(0.0, 1.0);
        let alpha_tgt = (1.0 - (-16.0 * dt).exp()).clamp(0.0, 1.0);
        let (mut eye, mut target) = match (self.smoothed_eye, self.smoothed_target) {
            (Some(pe), Some(pt)) => (
                pe.lerp(desired_eye, alpha_eye),
                pt.lerp(desired_target, alpha_tgt),
            ),
            _ => (desired_eye, desired_target),
        };
        self.smoothed_eye = Some(eye);
        self.smoothed_target = Some(target);

        let is_dashing = match self.mode {
            CameraMode::BehindShoulder { player_index } => {
                matches!(
                    state.fighters[player_index.min(1)].state,
                    kairos_sim::FighterState::Dash { .. }
                )
            }
            CameraMode::FreeOrbit { .. } => false,
        };
        let target_fov = if is_dashing { 59.0 } else { 52.0 };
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
        assert!(eye_low.y >= 0.35);

        cam.world_pitch_rad = 89.0_f32.to_radians();
        cam.snap();
        let (_, eye_high) = cam.update_and_view_proj_dt(&state, aspect, 1.0 / 60.0);
        assert!(eye_high.y > eye_low.y + 2.0 && eye_high.y < 5.0);
    }
}
