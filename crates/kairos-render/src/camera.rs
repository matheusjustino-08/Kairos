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
    smoothed_eye: Option<Vec3>,
    smoothed_target: Option<Vec3>,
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
            smoothed_eye: None,
            smoothed_target: None,
        }
    }

    pub fn snap(&mut self) {
        self.smoothed_eye = None;
        self.smoothed_target = None;
    }

    pub fn update_and_view_proj(&mut self, state: &GameState, aspect: f32) -> (Mat4, Vec3) {
        let (desired_eye, desired_target) = match self.mode {
            CameraMode::BehindShoulder { player_index } => {
                let idx = player_index.min(1);
                let me = vec3_fix_to_glam(state.fighters[idx].pos);
                let opp = vec3_fix_to_glam(state.fighters[1 - idx].pos);

                let mut lock_dir = Vec3::new(opp.x - me.x, 0.0, opp.z - me.z);
                if lock_dir.length_squared() < 1e-4 {
                    let f = vec3_fix_to_glam(state.fighters[idx].facing);
                    lock_dir = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::X);
                } else {
                    lock_dir = lock_dir.normalize();
                }
                let shoulder_right = Vec3::new(-lock_dir.z, 0.0, lock_dir.x);

                // Behind local fighter's right shoulder, looking ahead toward opponent.
                let eye = me - lock_dir * 3.45 + shoulder_right * 0.72 + Vec3::new(0.0, 2.05, 0.0);
                let opp_focus = opp + Vec3::new(0.0, 1.15, 0.0);
                let me_focus = me + Vec3::new(0.0, 1.35, 0.0);
                let target = me_focus.lerp(opp_focus, 0.62);
                (eye, target)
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

        let (eye, target) = match (self.smoothed_eye, self.smoothed_target) {
            (Some(pe), Some(pt)) => (pe.lerp(desired_eye, 0.22), pt.lerp(desired_target, 0.25)),
            _ => (desired_eye, desired_target),
        };
        self.smoothed_eye = Some(eye);
        self.smoothed_target = Some(target);

        let proj = glam::camera::rh::proj::directx::perspective(
            52f32.to_radians(),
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
