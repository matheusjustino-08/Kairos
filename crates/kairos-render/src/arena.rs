use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};
use kairos_mod::EdgeProp;
use kairos_sim::{GameState, SimConfig};

use crate::camera::fix_to_f32;

const CONTACT_SHADOW_Y: f32 = 0.012;
const KIND_FLOOR: f32 = 0.0;
const KIND_STRUCTURE: f32 = 1.0;
const KIND_SHADOW: f32 = 2.0;

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct ArenaVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    pub kind_dist: [f32; 2],
}

impl ArenaVertex {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: size_of::<Self>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3,
            1 => Float32x3,
            2 => Float32x4,
            3 => Float32x2,
        ],
    };
}

fn edge_prop_color(prop: EdgeProp) -> [f32; 4] {
    match prop {
        EdgeProp::WallSplat => [0.25, 0.65, 0.95, 1.0],
        EdgeProp::RingOut => [0.90, 0.22, 0.28, 1.0],
        EdgeProp::WallBreak => [0.92, 0.68, 0.20, 1.0],
    }
}

fn point_to_segment_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq <= 1e-8 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn min_dist_to_polygon_edges(p: Vec2, verts: &[Vec2]) -> f32 {
    let n = verts.len();
    if n < 2 {
        return 0.0;
    }
    let mut best = f32::MAX;
    for i in 0..n {
        let a = verts[i];
        let b = verts[(i + 1) % n];
        best = best.min(point_to_segment_dist(p, a, b));
    }
    best
}

fn push_quad(
    vertices: &mut Vec<ArenaVertex>,
    indices: &mut Vec<u32>,
    p0: Vec3,
    p1: Vec3,
    p2: Vec3,
    p3: Vec3,
    normal: Vec3,
    color: [f32; 4],
    kind_dist: [f32; 2],
) {
    let base = vertices.len() as u32;
    for p in [p0, p1, p2, p3] {
        vertices.push(ArenaVertex {
            pos: p.to_array(),
            normal: normal.to_array(),
            color,
            kind_dist,
        });
    }
    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn push_box_oriented(
    vertices: &mut Vec<ArenaVertex>,
    indices: &mut Vec<u32>,
    center_base: Vec3,
    right: Vec3,
    forward: Vec3,
    half_w: f32,
    half_len: f32,
    height: f32,
    top_color: [f32; 4],
    side_color: [f32; 4],
) {
    let up = Vec3::Y * height;
    let b0 = center_base - right * half_w - forward * half_len;
    let b1 = center_base + right * half_w - forward * half_len;
    let b2 = center_base + right * half_w + forward * half_len;
    let b3 = center_base - right * half_w + forward * half_len;

    let t0 = b0 + up;
    let t1 = b1 + up;
    let t2 = b2 + up;
    let t3 = b3 + up;

    // Top face
    push_quad(vertices, indices, t0, t1, t2, t3, Vec3::Y, top_color, [KIND_STRUCTURE, 0.0]);
    // 4 vertical walls
    push_quad(vertices, indices, b0, b1, t1, t0, -forward, side_color, [KIND_STRUCTURE, 0.0]);
    push_quad(vertices, indices, b1, b2, t2, t1, right, side_color, [KIND_STRUCTURE, 0.0]);
    push_quad(vertices, indices, b2, b3, t3, t2, forward, side_color, [KIND_STRUCTURE, 0.0]);
    push_quad(vertices, indices, b3, b0, t0, t3, -right, side_color, [KIND_STRUCTURE, 0.0]);
}

/// Procedurally constructs the Swiss-Brutalist 3D arena floor, architectural outer apron,
/// `EdgeProp`-tinted perimeter curbs, and corner pylons from `cfg.arena`.
pub fn build_arena_mesh(cfg: &SimConfig) -> (Vec<ArenaVertex>, Vec<u32>) {
    let mut vertices = Vec::with_capacity(512);
    let mut indices = Vec::with_capacity(1024);

    let poly: Vec<Vec2> = cfg
        .arena
        .vertices
        .iter()
        .take(cfg.arena.vertex_count)
        .map(|v| Vec2::new(fix_to_f32(v.x), fix_to_f32(v.z)))
        .collect();
    let n = poly.len();
    if n < 3 {
        return (vertices, indices);
    }

    let centroid = poly.iter().copied().sum::<Vec2>() / (n as f32);
    let centroid_edge_dist = min_dist_to_polygon_edges(centroid, &poly);

    // 1. Subdivided convex floor sectors (smooth edge-distance interpolation per sector)
    const RADIAL_STEPS: usize = 6;
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let prop = cfg
            .arena
            .edge_props
            .get(i)
            .copied()
            .unwrap_or(EdgeProp::WallSplat);
        let warn_col = edge_prop_color(prop);

        for s in 0..RADIAL_STEPS {
            let t0 = (s as f32) / (RADIAL_STEPS as f32);
            let t1 = ((s + 1) as f32) / (RADIAL_STEPS as f32);
            let a0 = centroid.lerp(a, t0);
            let b0 = centroid.lerp(b, t0);
            let a1 = centroid.lerp(a, t1);
            let b1 = centroid.lerp(b, t1);

            let d0 = centroid_edge_dist * (1.0 - t0);
            let d1 = centroid_edge_dist * (1.0 - t1);

            if s == 0 {
                let base = vertices.len() as u32;
                vertices.push(ArenaVertex {
                    pos: [centroid.x, 0.0, centroid.y],
                    normal: [0.0, 1.0, 0.0],
                    color: warn_col,
                    kind_dist: [KIND_FLOOR, centroid_edge_dist],
                });
                vertices.push(ArenaVertex {
                    pos: [a1.x, 0.0, a1.y],
                    normal: [0.0, 1.0, 0.0],
                    color: warn_col,
                    kind_dist: [KIND_FLOOR, d1],
                });
                vertices.push(ArenaVertex {
                    pos: [b1.x, 0.0, b1.y],
                    normal: [0.0, 1.0, 0.0],
                    color: warn_col,
                    kind_dist: [KIND_FLOOR, d1],
                });
                indices.extend_from_slice(&[base, base + 1, base + 2]);
            } else {
                let base = vertices.len() as u32;
                let pts = [(a0, d0), (b0, d0), (b1, d1), (a1, d1)];
                for (pt, d) in pts {
                    vertices.push(ArenaVertex {
                        pos: [pt.x, 0.0, pt.y],
                        normal: [0.0, 1.0, 0.0],
                        color: warn_col,
                        kind_dist: [KIND_FLOOR, d],
                    });
                }
                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
    }

    // 2. Wide outer architectural horizon apron at y = -0.05m
    let apron_y = -0.05;
    let apron_r = 28.0_f32;
    let apron_base = vertices.len() as u32;
    let apron_pts = [
        [-apron_r, apron_y, -apron_r],
        [apron_r, apron_y, -apron_r],
        [apron_r, apron_y, apron_r],
        [-apron_r, apron_y, apron_r],
    ];
    for pos in apron_pts {
        vertices.push(ArenaVertex {
            pos,
            normal: [0.0, 1.0, 0.0],
            color: [0.03, 0.04, 0.05, 1.0],
            kind_dist: [KIND_FLOOR, -1.0],
        });
    }
    indices.extend_from_slice(&[
        apron_base,
        apron_base + 1,
        apron_base + 2,
        apron_base,
        apron_base + 2,
        apron_base + 3,
    ]);

    // 3. Low perimeter curbs tinted by EdgeProp + corner architectural pylons
    for i in 0..n {
        let a = poly[i];
        let b = poly[(i + 1) % n];
        let prop = cfg
            .arena
            .edge_props
            .get(i)
            .copied()
            .unwrap_or(EdgeProp::WallSplat);
        let accent = edge_prop_color(prop);
        let dark_curb = [0.16, 0.19, 0.24, 1.0];

        let edge_vec = b - a;
        let edge_len = edge_vec.length();
        if edge_len > 0.05 {
            let dir = edge_vec / edge_len;
            let mut outward = Vec2::new(dir.y, -dir.x);
            let mid = (a + b) * 0.5;
            if outward.dot(mid - centroid) < 0.0 {
                outward = -outward;
            }
            let curb_height = if prop == EdgeProp::RingOut { 0.06 } else { 0.22 };
            let curb_half_w = 0.11;
            let curb_center = mid + outward * curb_half_w;
            push_box_oriented(
                &mut vertices,
                &mut indices,
                Vec3::new(curb_center.x, 0.0, curb_center.y),
                Vec3::new(outward.x, 0.0, outward.y),
                Vec3::new(dir.x, 0.0, dir.y),
                curb_half_w,
                (edge_len * 0.5 - 0.14).max(0.1),
                curb_height,
                accent,
                dark_curb,
            );
        }

        // Corner architectural pylon outside the combat perimeter
        let dir_out = (a - centroid).normalize_or(Vec2::X);
        let dir_perp = Vec2::new(-dir_out.y, dir_out.x);
        let pylon_center = a + dir_out * 0.22;
        push_box_oriented(
            &mut vertices,
            &mut indices,
            Vec3::new(pylon_center.x, 0.0, pylon_center.y),
            Vec3::new(dir_out.x, 0.0, dir_out.y),
            Vec3::new(dir_perp.x, 0.0, dir_perp.y),
            0.16,
            0.16,
            0.78,
            accent,
            [0.14, 0.17, 0.22, 1.0],
        );
    }

    (vertices, indices)
}

/// Builds radial-gradient ground contact shadows at `y = 0.012` that shrink and fade with height.
pub fn build_contact_shadows(state: &GameState, cfg: &SimConfig) -> Vec<ArenaVertex> {
    let mut out = [ArenaVertex {
        pos: [0.0; 3],
        normal: [0.0; 3],
        color: [0.0; 4],
        kind_dist: [0.0; 2],
    }; 12];
    let pos = [
        crate::camera::vec3_fix_to_glam(state.fighters[0].pos),
        crate::camera::vec3_fix_to_glam(state.fighters[1].pos),
    ];
    build_contact_shadows_into(pos, cfg, &mut out);
    out.to_vec()
}

/// Zero-allocation contact shadow builder using interpolated visual fighter positions.
pub fn build_contact_shadows_into(
    fighter_pos: [Vec3; 2],
    cfg: &SimConfig,
    out: &mut [ArenaVertex; 12],
) {
    let mut write_idx = 0usize;
    for (p, &f_pos) in fighter_pos.iter().enumerate() {
        let base_radius = fix_to_f32(cfg.fighters[p].pushbox_radius).max(0.25) * 1.48;
        let height_y = f_pos.y.max(0.0);
        let radius = base_radius / (1.0 + height_y * 0.35);
        let alpha = (0.68 / (1.0 + height_y * 0.95)).clamp(0.08, 0.68);
        let cx = f_pos.x;
        let cz = f_pos.z;

        let corners = [
            ([cx - radius, CONTACT_SHADOW_Y, cz - radius], [-1.0_f32, 0.0, -1.0]),
            ([cx + radius, CONTACT_SHADOW_Y, cz - radius], [1.0, 0.0, -1.0]),
            ([cx + radius, CONTACT_SHADOW_Y, cz + radius], [1.0, 0.0, 1.0]),
            ([cx - radius, CONTACT_SHADOW_Y, cz + radius], [-1.0, 0.0, 1.0]),
        ];
        let color = [0.02, 0.025, 0.035, alpha];
        for idx in [0usize, 1, 2, 0, 2, 3] {
            let (pos, uv_nrm) = corners[idx];
            out[write_idx] = ArenaVertex {
                pos,
                normal: uv_nrm,
                color,
                kind_dist: [KIND_SHADOW, 0.0],
            };
            write_idx += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_math::Fix;
    use kairos_mod::BaseModPack;

    #[test]
    fn procedural_arena_mesh_builds_valid_indexed_geometry_for_octagon_dojo() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid arena");
        let (verts, indices) = build_arena_mesh(&cfg);

        assert!(!verts.is_empty(), "arena must emit floor and perimeter vertices");
        assert!(!indices.is_empty());
        assert_eq!(indices.len() % 3, 0);
        for &idx in &indices {
            assert!((idx as usize) < verts.len(), "arena index out of bounds");
        }
        for v in &verts {
            assert!(v.pos.iter().all(|c| c.is_finite()));
            assert!(v.color.iter().all(|c| c.is_finite()));
        }
    }

    #[test]
    fn contact_shadows_shrink_and_fade_when_fighter_jumps() {
        let pack = BaseModPack::load_default().expect("mods/base must load");
        let cfg = pack.to_sim_config().expect("valid cfg");
        let mut state = GameState::new(&cfg);

        let ground_verts = build_contact_shadows(&state, &cfg);
        assert_eq!(ground_verts.len(), 12);
        assert!((ground_verts[0].pos[1] - CONTACT_SHADOW_Y).abs() < 1e-6);
        let ground_alpha = ground_verts[0].color[3];
        let ground_span = (ground_verts[1].pos[0] - ground_verts[0].pos[0]).abs();

        state.fighters[0].pos.y = Fix::lit("2.0");
        let air_verts = build_contact_shadows(&state, &cfg);
        let air_alpha = air_verts[0].color[3];
        let air_span = (air_verts[1].pos[0] - air_verts[0].pos[0]).abs();

        assert!(
            air_alpha < ground_alpha,
            "airborne shadow alpha ({air_alpha}) must fade below grounded ({ground_alpha})"
        );
        assert!(
            air_span < ground_span,
            "airborne shadow radius ({air_span}) must shrink below grounded ({ground_span})"
        );
    }
}
