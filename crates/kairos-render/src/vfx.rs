use std::f32::consts::PI;

use glam::Vec3;
use kairos_mod::{VfxBurstStyle, VfxConfig, VfxShape};
use kairos_sim::{FighterState, GameState, KairosCancelKind, SimEvent, SimEventKind};

use crate::camera::{fix_to_f32, vec3_fix_to_glam};
use crate::wireframe::LineVertex;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum BurstKind {
    WhiffArc,
    CleanHit,
    HeavyHit,
    Blocked,
    PerfectParry,
    GuardBreak,
    KairosCancel(KairosCancelKind),
    SuperFlash,
    ProjClash,
}

impl BurstKind {
    fn style_key(self) -> &'static str {
        match self {
            Self::WhiffArc => "whiff",
            Self::CleanHit => "clean_hit",
            Self::HeavyHit => "heavy_hit",
            Self::Blocked => "blocked",
            Self::PerfectParry => "perfect_parry",
            Self::GuardBreak => "guard_break",
            Self::KairosCancel(_) => "kairos_cancel",
            Self::SuperFlash => "super_flash",
            Self::ProjClash => "proj_clash",
        }
    }
}

#[derive(Clone, Debug)]
struct ImpactBurst {
    pos: Vec3,
    kind: BurstKind,
    age: f32,
    lifetime: f32,
    seed: u32,
}

#[derive(Clone, Debug)]
struct DashStreak {
    a: Vec3,
    b: Vec3,
    age: f32,
    lifetime: f32,
    color: [f32; 4],
}

/// Purely visual 3D geometric combat VFX system fed by deduplicated [`SimEvent`]s.
#[derive(Clone, Debug)]
pub struct VfxSystem {
    bursts: Vec<ImpactBurst>,
    streaks: Vec<DashStreak>,
    pub density: f32,
    pub config: VfxConfig,
}

impl Default for VfxSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl VfxSystem {
    pub fn new() -> Self {
        Self {
            bursts: Vec::new(),
            streaks: Vec::new(),
            density: 1.0,
            config: VfxConfig::default(),
        }
    }

    fn style_for(&self, kind: BurstKind) -> Option<&VfxBurstStyle> {
        self.config.style_for(kind.style_key())
    }

    fn push_burst(&mut self, pos: Vec3, kind: BurstKind, base_lifetime: f32, seed: u32) {
        let dur_scale = self
            .style_for(kind)
            .map(|s| s.duration_scale)
            .unwrap_or(1.0)
            .clamp(0.25, 3.0);
        self.bursts.push(ImpactBurst {
            pos,
            kind,
            age: 0.0,
            lifetime: base_lifetime * dur_scale,
            seed,
        });
    }

    pub fn ingest_events(&mut self, events: &[SimEvent]) {
        if self.density <= 0.05 {
            return;
        }
        for evt in events {
            let pos = vec3_fix_to_glam(evt.pos);
            match evt.kind {
                SimEventKind::AttackStarted { .. } => {
                    self.push_burst(pos + Vec3::new(0.0, 1.05, 0.0), BurstKind::WhiffArc, 0.12, evt.seq);
                }
                SimEventKind::AttackHit { damage, .. } => {
                    let heavy = damage >= 110;
                    self.push_burst(
                        pos,
                        if heavy {
                            BurstKind::HeavyHit
                        } else {
                            BurstKind::CleanHit
                        },
                        if heavy { 0.34 } else { 0.26 },
                        evt.seq,
                    );
                }
                SimEventKind::AttackBlocked { .. } => {
                    self.push_burst(pos, BurstKind::Blocked, 0.22, evt.seq);
                }
                SimEventKind::PerfectParry { .. } | SimEventKind::ThrowTech { .. } => {
                    self.push_burst(pos + Vec3::new(0.0, 1.05, 0.0), BurstKind::PerfectParry, 0.34, evt.seq);
                }
                SimEventKind::GuardBroken { .. } => {
                    self.push_burst(pos + Vec3::new(0.0, 1.0, 0.0), BurstKind::GuardBreak, 0.45, evt.seq);
                }
                SimEventKind::KairosCancel { kind, .. } => {
                    self.push_burst(pos + Vec3::new(0.0, 0.95, 0.0), BurstKind::KairosCancel(kind), 0.38, evt.seq);
                }
                SimEventKind::ExActivated { .. } => {
                    self.push_burst(
                        pos + Vec3::new(0.0, 0.95, 0.0),
                        BurstKind::KairosCancel(KairosCancelKind::Offensive),
                        0.32,
                        evt.seq,
                    );
                }
                SimEventKind::SuperActivated { .. } => {
                    self.push_burst(pos + Vec3::new(0.0, 1.05, 0.0), BurstKind::SuperFlash, 0.55, evt.seq);
                }
                SimEventKind::ThrowCompleted { .. }
                | SimEventKind::GroundBounce { .. }
                | SimEventKind::Trade { .. } => {
                    self.push_burst(pos + Vec3::new(0.0, 0.85, 0.0), BurstKind::HeavyHit, 0.34, evt.seq);
                }
                SimEventKind::ProjectileClash { .. } => {
                    self.push_burst(pos, BurstKind::ProjClash, 0.26, evt.seq);
                }
                _ => {}
            }
        }
    }

    pub fn update(&mut self, dt: f32, state: &GameState) {
        let dt = dt.clamp(0.0, 0.05);
        for b in &mut self.bursts {
            b.age += dt;
        }
        self.bursts.retain(|b| b.age < b.lifetime);

        for s in &mut self.streaks {
            s.age += dt;
        }
        self.streaks.retain(|s| s.age < s.lifetime);

        if self.density >= 0.4 && self.streaks.len() < 48 {
            for p in 0..2 {
                if let FighterState::Dash { dir, elapsed, .. } = state.fighters[p].state {
                    let center = vec3_fix_to_glam(state.fighters[p].pos) + Vec3::new(0.0, 0.9, 0.0);
                    let fwd = Vec3::new(fix_to_f32(dir.x), 0.0, fix_to_f32(dir.z))
                        .normalize_or(Vec3::X);
                    let side = Vec3::new(-fwd.z, 0.0, fwd.x);
                    let lat = (((elapsed as i32 % 3) - 1) as f32) * 0.26;
                    let vert = ((elapsed % 2) as f32 - 0.5) * 0.35;
                    let start = center + side * lat + Vec3::Y * vert;
                    let end = start - fwd * (0.45 + 0.35 * self.density);
                    let color = if p == 0 {
                        [0.0, 0.85, 0.72, 0.90]
                    } else {
                        [0.95, 0.30, 0.36, 0.90]
                    };
                    self.streaks.push(DashStreak {
                        a: start,
                        b: end,
                        age: 0.0,
                        lifetime: 0.14,
                        color,
                    });
                }
            }
        }
    }

    pub fn build_lines(&self, out: &mut Vec<LineVertex>) {
        if self.density <= 0.05 {
            return;
        }
        for b in &self.bursts {
            let t = (b.age / b.lifetime).clamp(0.0, 1.0);
            let alpha = 1.0 - t;
            if let Some(style) = self.style_for(b.kind) {
                let scale = style.scale.clamp(0.25, 3.0);
                let p = style.primary_rgb_f32();
                let s = style.secondary_rgb_f32();
                let col1 = [p[0], p[1], p[2], alpha];
                let col2 = [s[0], s[1], s[2], alpha];
                let base_r = match b.kind {
                    BurstKind::WhiffArc => (0.28 + t * 0.42) * scale,
                    BurstKind::CleanHit => (0.22 + t * 0.95) * scale,
                    BurstKind::HeavyHit => (0.28 + t * 1.35) * scale,
                    BurstKind::Blocked => (0.25 + t * 0.65) * scale,
                    BurstKind::PerfectParry => (0.28 + t * 1.15) * scale,
                    BurstKind::GuardBreak => (0.30 + t * 1.65) * scale,
                    BurstKind::KairosCancel(_) => (0.32 + t * 1.55) * scale,
                    BurstKind::SuperFlash => (0.45 + t * 2.15) * scale,
                    BurstKind::ProjClash => (0.20 + t * 0.85) * scale,
                };
                push_styled_burst(
                    out,
                    b.pos,
                    base_r,
                    style.shape,
                    col1,
                    col2,
                    self.density,
                    b.seed,
                );
                continue;
            }
            match b.kind {
                BurstKind::WhiffArc => {
                    let r = 0.28 + t * 0.42;
                    let col = [0.86, 0.90, 0.96, alpha * 0.55];
                    push_ring(out, b.pos, r, 6, col);
                }
                BurstKind::CleanHit => {
                    let r = 0.22 + t * 0.95;
                    let col = [1.0, 0.82 - t * 0.45, 0.20, alpha];
                    push_ring(out, b.pos, r, 10, col);
                    let rays = ((8.0 * self.density).round() as usize).max(4);
                    push_radial_sparks(out, b.pos, 0.15, 0.35 + t * 0.95, rays, b.seed, col);
                }
                BurstKind::HeavyHit => {
                    let r = 0.28 + t * 1.35;
                    let col1 = [1.0, 0.26, 0.18, alpha];
                    let col2 = [1.0, 0.86, 0.32, alpha];
                    push_ring(out, b.pos, r, 12, col1);
                    push_ring(out, b.pos + Vec3::Y * 0.06, r * 0.68, 8, col2);
                    let rays = ((12.0 * self.density).round() as usize).max(6);
                    push_radial_sparks(out, b.pos, 0.18, 0.45 + t * 1.25, rays, b.seed, col2);
                }
                BurstKind::Blocked => {
                    let r = 0.25 + t * 0.65;
                    let col = [0.35, 0.85, 1.0, alpha];
                    push_ring(out, b.pos, r, 6, col);
                    push_ring(out, b.pos + Vec3::Y * 0.04, r * 0.72, 6, [0.98, 0.72, 0.20, alpha]);
                }
                BurstKind::PerfectParry => {
                    let r = 0.28 + t * 1.15;
                    let slash_len = 0.55 + t * 0.85;
                    let col_white = [1.0, 1.0, 1.0, alpha];
                    let col_cyan = [0.0, 0.94, 0.88, alpha];
                    push_ring(out, b.pos, r, 4, col_white);
                    push_ring(out, b.pos, r * 0.72, 8, col_cyan);
                    for (ax, az) in [(1.0_f32, 0.35_f32), (-1.0_f32, -0.35_f32)] {
                        let d = Vec3::new(ax * 0.7, 0.7, az).normalize() * slash_len;
                        out.push(LineVertex { pos: (b.pos - d).to_array(), color: col_white });
                        out.push(LineVertex { pos: (b.pos + d).to_array(), color: col_white });
                    }
                    let rays = ((10.0 * self.density).round() as usize).max(6);
                    push_radial_sparks(out, b.pos, 0.12, 0.45 + t * 1.15, rays, b.seed, col_cyan);
                }
                BurstKind::GuardBreak => {
                    let r1 = 0.30 + t * 1.65;
                    let r2 = 0.18 + t * 1.10;
                    let col1 = [1.0, 0.18, 0.38, alpha];
                    let col2 = [1.0, 0.78, 0.22, alpha];
                    push_ring(out, b.pos, r1, 12, col1);
                    push_ring(out, b.pos, r2, 8, col2);
                    let rays = ((12.0 * self.density).round() as usize).max(6);
                    push_radial_sparks(out, b.pos, 0.25, 0.55 + t * 1.35, rays, b.seed, col1);
                }
                BurstKind::KairosCancel(kind) => {
                    let primary = match kind {
                        KairosCancelKind::Offensive => [1.0, 0.26, 0.38, alpha],
                        KairosCancelKind::Defensive => [1.0, 0.80, 0.24, alpha],
                        KairosCancelKind::Neutral => [0.0, 0.92, 0.84, alpha],
                    };
                    let ring_r = 0.32 + t * 1.55;
                    push_ring(out, b.pos, ring_r, 8, primary);
                    push_ring(out, b.pos + Vec3::Y * (t * 0.35), ring_r * 0.65, 8, [0.96, 0.98, 1.0, alpha]);
                    let rays = ((10.0 * self.density).round() as usize).max(6);
                    push_radial_sparks(out, b.pos, 0.18, 0.50 + t * 1.25, rays, b.seed, primary);
                }
                BurstKind::SuperFlash => {
                    let gold = [1.0, 0.86, 0.28, alpha];
                    let crimson = [1.0, 0.22, 0.36, alpha];
                    let ring_r = 0.45 + t * 2.15;
                    push_ring(out, b.pos, ring_r, 12, gold);
                    push_ring(out, b.pos + Vec3::Y * (t * 0.45), ring_r * 0.68, 10, crimson);
                    let rays = ((14.0 * self.density).round() as usize).max(8);
                    push_radial_sparks(out, b.pos, 0.22, 0.65 + t * 1.65, rays, b.seed, gold);
                }
                BurstKind::ProjClash => {
                    let r = 0.20 + t * 0.85;
                    let col = [0.45, 0.95, 1.0, alpha];
                    push_ring(out, b.pos, r, 8, col);
                    push_radial_sparks(out, b.pos, 0.10, 0.40 + t * 0.75, 6, b.seed, col);
                }
            }
        }

        for s in &self.streaks {
            let alpha = (1.0 - (s.age / s.lifetime)).clamp(0.0, 1.0) * s.color[3];
            let col = [s.color[0], s.color[1], s.color[2], alpha];
            out.push(LineVertex {
                pos: s.a.to_array(),
                color: col,
            });
            out.push(LineVertex {
                pos: s.b.to_array(),
                color: col,
            });
        }
    }
}

fn push_styled_burst(
    out: &mut Vec<LineVertex>,
    center: Vec3,
    radius: f32,
    shape: VfxShape,
    col1: [f32; 4],
    col2: [f32; 4],
    density: f32,
    seed: u32,
) {
    match shape {
        VfxShape::Ring => {
            push_ring(out, center, radius, 12, col1);
            push_ring(out, center + Vec3::Y * 0.05, radius * 0.68, 8, col2);
            let rays = ((8.0 * density).round() as usize).max(4);
            push_radial_sparks(out, center, radius * 0.25, radius * 1.05, rays, seed, col2);
        }
        VfxShape::Diamond => {
            push_ring(out, center, radius, 4, col1);
            push_ring(out, center + Vec3::Y * 0.08, radius * 0.62, 4, col2);
            let rays = ((6.0 * density).round() as usize).max(4);
            push_radial_sparks(out, center, radius * 0.18, radius * 0.95, rays, seed, col2);
        }
        VfxShape::Cross => {
            push_ring(out, center, radius * 0.65, 4, col2);
            for (ax, az) in [(1.0_f32, 0.35_f32), (-1.0_f32, -0.35_f32)] {
                let d = Vec3::new(ax * 0.72, 0.68, az).normalize() * radius;
                out.push(LineVertex {
                    pos: (center - d).to_array(),
                    color: col1,
                });
                out.push(LineVertex {
                    pos: (center + d).to_array(),
                    color: col1,
                });
            }
            let rays = ((6.0 * density).round() as usize).max(4);
            push_radial_sparks(out, center, radius * 0.2, radius * 0.9, rays, seed, col2);
        }
        VfxShape::Starburst => {
            push_ring(out, center, radius, 10, col1);
            push_ring(out, center + Vec3::Y * 0.04, radius * 0.52, 5, col2);
            let rays = ((14.0 * density).round() as usize).max(8);
            push_radial_sparks(out, center, radius * 0.12, radius * 1.30, rays, seed, col1);
        }
    }
}

fn push_ring(out: &mut Vec<LineVertex>, center: Vec3, radius: f32, segments: usize, color: [f32; 4]) {
    let step = (2.0 * PI) / (segments.max(3) as f32);
    for i in 0..segments {
        let a0 = (i as f32) * step;
        let a1 = ((i + 1) as f32) * step;
        let p0 = center + Vec3::new(a0.cos() * radius, a0.sin() * radius * 0.4, a0.sin() * radius);
        let p1 = center + Vec3::new(a1.cos() * radius, a1.sin() * radius * 0.4, a1.sin() * radius);
        out.push(LineVertex {
            pos: p0.to_array(),
            color,
        });
        out.push(LineVertex {
            pos: p1.to_array(),
            color,
        });
    }
}

fn push_radial_sparks(
    out: &mut Vec<LineVertex>,
    center: Vec3,
    inner_r: f32,
    outer_r: f32,
    count: usize,
    seed: u32,
    color: [f32; 4],
) {
    for i in 0..count {
        let phi = ((i as f32) / (count.max(1) as f32)) * 2.0 * PI + ((seed as f32) * 0.37);
        let elev = (((i + seed as usize) % 3) as f32 - 1.0) * 0.55;
        let dir = Vec3::new(phi.cos(), elev, phi.sin()).normalize_or(Vec3::Y);
        out.push(LineVertex {
            pos: (center + dir * inner_r).to_array(),
            color,
        });
        out.push(LineVertex {
            pos: (center + dir * outer_r).to_array(),
            color,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_math::{Fix, Vec3Fix};
    use kairos_mod::BaseModPack;

    #[test]
    fn vfx_bursts_spawn_geometry_for_combat_events_and_expire_cleanly() {
        let pack = BaseModPack::load_default().expect("mods/base");
        let cfg = pack.to_sim_config().expect("cfg");
        let state = GameState::new(&cfg);

        let mut vfx = VfxSystem::new();
        vfx.ingest_events(&[
            SimEvent {
                frame: 10,
                seq: 1,
                kind: SimEventKind::AttackHit {
                    attacker: 0,
                    defender: 1,
                    move_id: 0,
                    damage: 80,
                },
                pos: Vec3Fix::new(Fix::ZERO, Fix::ONE, Fix::ZERO),
            },
            SimEvent {
                frame: 11,
                seq: 2,
                kind: SimEventKind::GuardBroken { player: 1 },
                pos: Vec3Fix::ZERO,
            },
            SimEvent {
                frame: 12,
                seq: 3,
                kind: SimEventKind::PerfectParry {
                    defender: 0,
                    attacker: 1,
                    move_id: 0,
                },
                pos: Vec3Fix::new(Fix::ZERO, Fix::ONE, Fix::ZERO),
            },
            SimEvent {
                frame: 13,
                seq: 4,
                kind: SimEventKind::KairosCancel {
                    player: 0,
                    kind: KairosCancelKind::Offensive,
                },
                pos: Vec3Fix::ZERO,
            },
        ]);
        vfx.update(1.0 / 60.0, &state);
        let mut lines = Vec::new();
        vfx.build_lines(&mut lines);
        assert!(!lines.is_empty());

        for _ in 0..40 {
            vfx.update(1.0 / 60.0, &state);
        }
        lines.clear();
        vfx.build_lines(&mut lines);
        assert!(lines.is_empty(), "all VFX bursts must expire after lifetime");
    }

    #[test]
    fn vfx_config_overrides_colors_shape_and_duration() {
        let mut vfx = VfxSystem::new();
        vfx.config.styles.insert(
            "kairos_cancel".to_owned(),
            VfxBurstStyle {
                primary_color: "#FF4F17".to_owned(),
                secondary_color: "#F4F5F6".to_owned(),
                shape: VfxShape::Starburst,
                scale: 1.5,
                duration_scale: 1.5,
                impact_frame_intensity: 1.4,
            },
        );
        vfx.ingest_events(&[SimEvent {
            frame: 5,
            seq: 9,
            kind: SimEventKind::KairosCancel {
                player: 0,
                kind: KairosCancelKind::Offensive,
            },
            pos: Vec3Fix::ZERO,
        }]);
        let mut lines = Vec::new();
        vfx.build_lines(&mut lines);
        assert!(lines.len() >= 30, "starburst style should emit multi-ring + rays");
        assert!((lines[0].color[0] - 1.0).abs() < 0.02);
    }
}
