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

/// Orbital camera perpendicular to the dynamic P1–P2 combat axis.
pub struct OrbitalCamera;

impl OrbitalCamera {
    pub fn view_proj(state: &GameState, aspect: f32) -> Mat4 {
        let p1 = vec3_fix_to_glam(state.fighters[0].pos);
        let p2 = vec3_fix_to_glam(state.fighters[1].pos);

        let mid = (p1 + p2) * 0.5 + Vec3::new(0.0, 0.95, 0.0);
        let mut axis = Vec3::new(p2.x - p1.x, 0.0, p2.z - p1.z);
        let sep = axis.length();
        if sep > 1e-4 {
            axis /= sep;
        } else {
            let f1 = vec3_fix_to_glam(state.fighters[0].facing);
            axis = Vec3::new(f1.x, 0.0, f1.z).normalize_or(Vec3::X);
        }

        // Perpendicular right vector (-axis.z, 0, axis.x) places P1 on the left and P2 on the right.
        let side = Vec3::new(-axis.z, 0.0, axis.x);
        let dist = (sep * 1.1 + 3.2).clamp(4.4, 9.0);
        let eye = mid + side * dist + Vec3::new(0.0, 1.45, 0.0);

        let proj = glam::camera::rh::proj::directx::perspective(
            45f32.to_radians(),
            aspect.max(0.01),
            0.1,
            100.0,
        );
        let view = glam::camera::rh::view::look_at_mat4(eye, mid, Vec3::Y);
        proj * view
    }
}
