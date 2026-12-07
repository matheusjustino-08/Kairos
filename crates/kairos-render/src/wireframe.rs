use std::f32::consts::PI;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use kairos_math::Capsule3D;
use kairos_mod::EdgeProp;
use kairos_sim::{FighterState, GameState, SimConfig};

use crate::camera::{fix_to_f32, vec3_fix_to_glam};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct LineVertex {
    pub pos: [f32; 3],
    pub color: [f32; 4],
}

impl LineVertex {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: size_of::<Self>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3,
            1 => Float32x4,
        ],
    };
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DebugRenderFlags {
    pub hurtboxes: bool,
    pub hitboxes: bool,
    pub pushboxes: bool,
    pub projectiles: bool,
    pub velocity_and_facing: bool,
    pub arena_grid: bool,
}

impl Default for DebugRenderFlags {
    fn default() -> Self {
        Self::all()
    }
}

impl DebugRenderFlags {
    pub const fn all() -> Self {
        Self {
            hurtboxes: true,
            hitboxes: true,
            pushboxes: true,
            projectiles: true,
            velocity_and_facing: true,
            arena_grid: true,
        }
    }

    pub const fn off() -> Self {
        Self {
            hurtboxes: false,
            hitboxes: false,
            pushboxes: false,
            projectiles: true,
            velocity_and_facing: false,
            arena_grid: false,
        }
    }

    #[inline]
    pub const fn any_debug_enabled(self) -> bool {
        self.hurtboxes
            || self.hitboxes
            || self.pushboxes
            || self.velocity_and_facing
            || self.arena_grid
    }
}

/// Generates all 3D wireframe line segments for the ground grid, arena bounds,
/// and optionally P1/P2 capsules (pushbox, hurtbox, active/preview hitbox).
pub fn build_scene_lines(
    state: &GameState,
    cfg: &SimConfig,
    show_capsules: bool,
    preview_hitbox: Option<Capsule3D>,
) -> Vec<LineVertex> {
    let mut verts = Vec::with_capacity(2048);
    build_scene_lines_into(state, cfg, show_capsules, preview_hitbox, &mut verts);
    verts
}

/// Zero-allocation variant filling a caller-owned scratch buffer.
pub fn build_scene_lines_into(
    state: &GameState,
    cfg: &SimConfig,
    show_capsules: bool,
    preview_hitbox: Option<Capsule3D>,
    verts: &mut Vec<LineVertex>,
) {
    let flags = if show_capsules {
        DebugRenderFlags::all()
    } else {
        DebugRenderFlags::off()
    };
    build_scene_lines_with_flags_into(state, cfg, flags, preview_hitbox, verts);
}

/// Fine-grained zero-allocation wireframe builder driven by [`DebugRenderFlags`].
pub fn build_scene_lines_with_flags_into(
    state: &GameState,
    cfg: &SimConfig,
    flags: DebugRenderFlags,
    preview_hitbox: Option<Capsule3D>,
    verts: &mut Vec<LineVertex>,
) {
    verts.clear();

    if flags.arena_grid {
        push_ground_grid(verts, 8, 1.0);
        push_arena_bounds(verts, cfg);
    }

    for p in 0..2 {
        let active_moves = cfg.fighter_moves(p);
        let fighter = &state.fighters[p];
        let stats = &cfg.fighters[p];

        if flags.pushboxes {
            let pushbox_color = [0.98, 0.86, 0.16, 1.0];
            push_capsule(verts, fighter.pushbox_capsule(stats), pushbox_color, 16);
        }

        if flags.hurtboxes {
            let hurtbox_color = match fighter.state {
                FighterState::Hitstun { .. } => [1.00, 0.45, 0.15, 1.0],
                FighterState::GuardBreak { .. } | FighterState::Knockdown { .. } => {
                    [1.00, 0.15, 0.35, 1.0]
                }
                FighterState::Blockstun { .. } | FighterState::Guard => [1.00, 0.82, 0.15, 1.0],
                FighterState::Dodge { .. } => [0.55, 1.00, 1.00, 1.0],
                FighterState::Thrown { .. } => [0.95, 0.25, 0.90, 1.0],
                _ => [0.12, 0.92, 0.98, 1.0],
            };
            push_capsule(verts, fighter.hurtbox_capsule(stats), hurtbox_color, 16);
        }

        if flags.hitboxes
            && let Some(hitbox) = fighter.active_hitbox_capsule(active_moves)
        {
            push_capsule(verts, hitbox, [1.0, 0.14, 0.08, 1.0], 16);
        }

        if flags.velocity_and_facing {
            let pos = vec3_fix_to_glam(fighter.pos) + Vec3::new(0.0, 0.04, 0.0);
            let facing = vec3_fix_to_glam(fighter.facing);
            let tip = pos + facing * 0.78;
            let side = Vec3::new(-facing.z, 0.0, facing.x) * 0.15;
            let arrow_color = if fighter.tracking_locked {
                [1.0, 0.35, 0.25, 1.0]
            } else {
                [0.95, 0.95, 0.95, 1.0]
            };
            push_line(verts, pos, tip, arrow_color);
            push_line(verts, tip, tip - facing * 0.2 + side, arrow_color);
            push_line(verts, tip, tip - facing * 0.2 - side, arrow_color);

            // Live velocity vector arrow (scaled from per-frame fixed units so direction/speed pop clearly)
            let vel = vec3_fix_to_glam(fighter.vel) * 8.0;
            if vel.length_squared() > 0.0025 {
                let vpos = pos + Vec3::Y * 0.85;
                let vtip = vpos + vel;
                let vdir = vel.normalize_or(Vec3::X);
                let vside = Vec3::new(-vdir.z, 0.0, vdir.x) * 0.12;
                let vel_color = [0.18, 0.96, 0.56, 1.0];
                push_line(verts, vpos, vtip, vel_color);
                push_line(verts, vtip, vtip - vdir * 0.16 + vside, vel_color);
                push_line(verts, vtip, vtip - vdir * 0.16 - vside, vel_color);
            }
        }
    }

    // Active 3D projectiles render visibly even when debug hurtboxes are disabled.
    if flags.projectiles {
        for proj in state.projectiles.iter().filter(|p| p.active) {
            let color = if proj.owner == 0 {
                [0.30, 0.92, 1.00, 1.0]
            } else {
                [1.00, 0.45, 0.20, 1.0]
            };
            push_capsule(
                verts,
                Capsule3D::new(proj.pos, proj.pos, proj.radius),
                color,
                14,
            );
        }
    }

    if let Some(preview) = preview_hitbox {
        push_capsule(verts, preview, [1.0, 0.25, 0.75, 1.0], 16);
    }
}

#[inline]
fn push_line(verts: &mut Vec<LineVertex>, a: Vec3, b: Vec3, color: [f32; 4]) {
    verts.push(LineVertex {
        pos: a.to_array(),
        color,
    });
    verts.push(LineVertex {
        pos: b.to_array(),
        color,
    });
}

fn push_ground_grid(verts: &mut Vec<LineVertex>, half_extent: i32, step: f32) {
    let max = half_extent as f32 * step;
    for i in -half_extent..=half_extent {
        let offset = i as f32 * step;
        let color = if i == 0 {
            [0.34, 0.38, 0.46, 1.0]
        } else {
            [0.18, 0.21, 0.27, 1.0]
        };
        push_line(
            verts,
            Vec3::new(offset, 0.0, -max),
            Vec3::new(offset, 0.0, max),
            color,
        );
        push_line(
            verts,
            Vec3::new(-max, 0.0, offset),
            Vec3::new(max, 0.0, offset),
            color,
        );
    }
}

fn push_arena_bounds(verts: &mut Vec<LineVertex>, cfg: &SimConfig) {
    let n = cfg.arena.vertex_count;
    let wall_height = 2.0;
    for i in 0..n {
        let v0 = cfg.arena.vertices[i];
        let v1 = cfg.arena.vertices[(i + 1) % n];
        let a = Vec3::new(fix_to_f32(v0.x), 0.02, fix_to_f32(v0.z));
        let b = Vec3::new(fix_to_f32(v1.x), 0.02, fix_to_f32(v1.z));
        let a_top = a + Vec3::Y * wall_height;
        let b_top = b + Vec3::Y * wall_height;

        let color = match cfg.arena.edge_props[i] {
            EdgeProp::WallSplat => [0.25, 0.65, 0.95, 1.0],
            EdgeProp::RingOut => [0.95, 0.35, 0.20, 1.0],
            EdgeProp::WallBreak => [0.95, 0.80, 0.25, 1.0],
        };
        let top_color = [color[0] * 0.5, color[1] * 0.5, color[2] * 0.5, 1.0];

        push_line(verts, a, b, color);
        push_line(verts, a, a_top, top_color);
        push_line(verts, a_top, b_top, top_color);
    }
}

fn push_capsule(verts: &mut Vec<LineVertex>, cap: Capsule3D, color: [f32; 4], segments: usize) {
    let a = vec3_fix_to_glam(cap.a);
    let b = vec3_fix_to_glam(cap.b);
    let r = fix_to_f32(cap.radius).max(0.01);

    let delta = b - a;
    let len = delta.length();
    if len < 1e-4 {
        // Degenerate capsule -> draw 3 orthogonal circles as a wireframe sphere
        push_circle(verts, a, Vec3::X * r, Vec3::Z * r, color, segments);
        push_circle(verts, a, Vec3::X * r, Vec3::Y * r, color, segments);
        push_circle(verts, a, Vec3::Z * r, Vec3::Y * r, color, segments);
        return;
    }

    let axis = delta / len;
    let fallback = if axis.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    let u = axis.cross(fallback).normalize();
    let v = axis.cross(u).normalize();

    // Cylinder end rings
    push_circle(verts, a, u * r, v * r, color, segments);
    push_circle(verts, b, u * r, v * r, color, segments);

    // Longitudinal cylinder struts
    for dir in [u, -u, v, -v] {
        push_line(verts, a + dir * r, b + dir * r, color);
    }

    // Hemisphere arcs at each cap
    let half_segs = (segments / 2).max(4);
    push_hemisphere_arc(verts, a, u * r, -axis * r, color, half_segs);
    push_hemisphere_arc(verts, a, v * r, -axis * r, color, half_segs);
    push_hemisphere_arc(verts, b, u * r, axis * r, color, half_segs);
    push_hemisphere_arc(verts, b, v * r, axis * r, color, half_segs);
}

fn push_circle(
    verts: &mut Vec<LineVertex>,
    center: Vec3,
    right: Vec3,
    up: Vec3,
    color: [f32; 4],
    segments: usize,
) {
    let step = (2.0 * PI) / segments as f32;
    for i in 0..segments {
        let t0 = i as f32 * step;
        let t1 = (i + 1) as f32 * step;
        let p0 = center + right * t0.cos() + up * t0.sin();
        let p1 = center + right * t1.cos() + up * t1.sin();
        push_line(verts, p0, p1, color);
    }
}

fn push_hemisphere_arc(
    verts: &mut Vec<LineVertex>,
    center: Vec3,
    tangent: Vec3,
    pole: Vec3,
    color: [f32; 4],
    segments: usize,
) {
    let step = PI / segments as f32;
    for i in 0..segments {
        let t0 = i as f32 * step;
        let t1 = (i + 1) as f32 * step;
        let p0 = center + tangent * t0.cos() + pole * t0.sin();
        let p1 = center + tangent * t1.cos() + pole * t1.sin();
        push_line(verts, p0, p1, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::ArenaCamera;
    use kairos_mod::BaseModPack;
    use kairos_sim::RawInput;

    #[test]
    fn builds_wireframe_lines_for_grid_arena_and_active_hitbox() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid arena");
        let mut state = GameState::new(&cfg);

        let neutral_verts = build_scene_lines(&state, &cfg, true, None);
        assert!(!neutral_verts.is_empty());
        assert_eq!(neutral_verts.len() % 2, 0);

        // Trigger P1 jab and advance to active frame
        state.advance_frame(&cfg, [RawInput(RawInput::ATTACK_LIGHT), RawInput::NONE]);
        for _ in 0..7 {
            state.advance_frame(&cfg, [RawInput::NONE, RawInput::NONE]);
        }

        let active_verts = build_scene_lines(&state, &cfg, true, None);
        assert!(
            active_verts.len() > neutral_verts.len(),
            "active hitbox capsule should add extra wireframe vertices"
        );
        let vp = ArenaCamera::view_proj(&state, 16.0 / 9.0);
        assert!(vp.is_finite());
    }
}
