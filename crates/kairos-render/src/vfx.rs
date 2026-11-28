use std::f32::consts::PI;

use glam::Vec3;
use kairos_sim::{FighterState, GameState, SimEvent, SimEventKind};

use crate::camera::{fix_to_f32, vec3_fix_to_glam};
use crate::wireframe::LineVertex;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum BurstKind {
    CleanHit,
    Blocked,
    GuardBreak,
    ProjClash,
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
        }
    }

    pub fn ingest_events(&mut self, events: &[SimEvent]) {
        if self.density <= 0.05 {
            return;
        }
        for evt in events {
            let pos = vec3_fix_to_glam(evt.pos);
            match evt.kind {
                SimEventKind::AttackHit { .. } => self.bursts.push(ImpactBurst {
                    pos,
                    kind: BurstKind::CleanHit,
                    age: 0.0,
                    lifetime: 0.28,
                    seed: evt.seq,
                }),
                SimEventKind::AttackBlocked { .. } => self.bursts.push(ImpactBurst {
                    pos,
                    kind: BurstKind::Blocked,
                    age: 0.0,
                    lifetime: 0.22,
                    seed: evt.seq,
                }),
                SimEventKind::GuardBroken { .. } => self.bursts.push(ImpactBurst {
                    pos: pos + Vec3::new(0.0, 1.0, 0.0),
                    kind: BurstKind::GuardBreak,
                    age: 0.0,
                    lifetime: 0.45,
                    seed: evt.seq,
                }),
                SimEventKind::ProjectileClash { .. } => self.bursts.push(ImpactBurst {
                    pos,
                    kind: BurstKind::ProjClash,
                    age: 0.0,
                    lifetime: 0.26,
                    seed: evt.seq,
                }),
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
            match b.kind {
                BurstKind::CleanHit => {
                    let r = 0.22 + t * 0.95;
                    let col = [1.0, 0.82 - t * 0.45, 0.20, alpha];
                    push_ring(out, b.pos, r, 10, col);
                    let rays = ((8.0 * self.density).round() as usize).max(4);
                    push_radial_sparks(out, b.pos, 0.15, 0.35 + t * 0.95, rays, b.seed, col);
                }
                BurstKind::Blocked => {
                    let r = 0.25 + t * 0.65;
                    let col = [0.35, 0.85, 1.0, alpha];
                    push_ring(out, b.pos, r, 6, col);
                    push_ring(out, b.pos + Vec3::Y * 0.04, r * 0.72, 6, [0.98, 0.72, 0.20, alpha]);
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
}
