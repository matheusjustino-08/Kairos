use std::fmt;

use kairos_math::{Fix, Vec2Fix};
use kairos_mod::{ArenaDef, EdgeProp};

/// Maximum vertices supported in a static convex 2D fighting arena.
pub const MAX_ARENA_VERTS: usize = 16;

/// Errors returned when validating an [`ArenaDef`] into [`Arena2D`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArenaError {
    InvalidVertexCount(usize),
    DegenerateEdge(usize),
    NonConvexPolygon(usize),
}

impl fmt::Display for ArenaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVertexCount(n) => write!(
                f,
                "arena must have between 3 and {MAX_ARENA_VERTS} vertices, got {n}"
            ),
            Self::DegenerateEdge(i) => write!(f, "arena edge {i} has zero length"),
            Self::NonConvexPolygon(i) => {
                write!(f, "arena polygon is not strictly convex CCW at vertex {i}")
            }
        }
    }
}

impl std::error::Error for ArenaError {}

/// Result of constraining a fighter pushbox against the 2D arena boundary.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct ArenaContact {
    pub constrained_pos: Vec2Fix,
    pub wall_correction: Vec2Fix,
    pub touched_edge: Option<(usize, EdgeProp)>,
    pub ring_out: bool,
}

/// Deterministic convex 2D polygon arena in fixed-point XZ coordinates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arena2D {
    pub vertices: [Vec2Fix; MAX_ARENA_VERTS],
    pub inward_normals: [Vec2Fix; MAX_ARENA_VERTS],
    pub edge_props: [EdgeProp; MAX_ARENA_VERTS],
    pub vertex_count: usize,
    pub p1_spawn: Vec2Fix,
    pub p2_spawn: Vec2Fix,
}

impl Arena2D {
    /// Builds and validates a strictly convex counter-clockwise [`Arena2D`] from mod data.
    pub fn from_def(def: &ArenaDef) -> Result<Self, ArenaError> {
        let n = def.vertices.len();
        if !(3..=MAX_ARENA_VERTS).contains(&n) {
            return Err(ArenaError::InvalidVertexCount(n));
        }

        let mut vertices = [Vec2Fix::ZERO; MAX_ARENA_VERTS];
        let mut inward_normals = [Vec2Fix::ZERO; MAX_ARENA_VERTS];
        let mut edge_props = [EdgeProp::WallSplat; MAX_ARENA_VERTS];

        for (i, v) in def.vertices.iter().enumerate() {
            vertices[i] = Vec2Fix::new(v.x, v.z);
            edge_props[i] = v.edge_prop;
        }

        for i in 0..n {
            let v_curr = vertices[i];
            let v_next = vertices[(i + 1) % n];
            let v_after = vertices[(i + 2) % n];

            let edge = v_next - v_curr;
            if edge.x == Fix::ZERO && edge.z == Fix::ZERO {
                return Err(ArenaError::DegenerateEdge(i));
            }
            let next_edge = v_after - v_next;
            if edge.cross_2d(next_edge) <= Fix::ZERO {
                return Err(ArenaError::NonConvexPolygon(i));
            }

            // For CCW winding in XZ (X-right, Z-up), `(-edge.z, edge.x)` points inward.
            inward_normals[i] = Vec2Fix::new(-edge.z, edge.x).normalize_or(Vec2Fix::ZERO);
        }

        Ok(Self {
            vertices,
            inward_normals,
            edge_props,
            vertex_count: n,
            p1_spawn: Vec2Fix::new(def.p1_spawn_x, def.p1_spawn_z),
            p2_spawn: Vec2Fix::new(def.p2_spawn_x, def.p2_spawn_z),
        })
    }

    /// Constrains a circle of radius `radius` at `pos_xz` inside the convex polygon.
    pub fn constrain_circle(&self, pos_xz: Vec2Fix, radius: Fix) -> ArenaContact {
        let mut pos = pos_xz;
        let mut deepest_pen = Fix::ZERO;
        let mut touched_edge = None;
        let mut ring_out = false;

        // Two passes settle corner contacts against adjacent edges deterministically.
        for _pass in 0..2 {
            for i in 0..self.vertex_count {
                let n = self.inward_normals[i];
                let d = (pos - self.vertices[i]).dot(n);
                let prop = self.edge_props[i];
                if prop == EdgeProp::RingOut {
                    if d < Fix::ZERO {
                        ring_out = true;
                        touched_edge = Some((i, prop));
                    }
                    continue;
                }
                if d < radius {
                    let pen = radius - d;
                    pos += n * pen;
                    if pen >= deepest_pen {
                        deepest_pen = pen;
                        touched_edge = Some((i, prop));
                    }
                }
            }
        }

        ArenaContact {
            constrained_pos: pos,
            wall_correction: pos - pos_xz,
            touched_edge,
            ring_out,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kairos_mod::BaseModPack;

    #[test]
    fn octagon_mod_arena_validates_and_constrains_circle() {
        let pack = BaseModPack::load_default().expect("base mod pack");
        let arena = Arena2D::from_def(&pack.arena).expect("valid octagon arena");
        assert_eq!(arena.vertex_count, 8);

        // Inside arena: unchanged
        let center = arena.constrain_circle(Vec2Fix::ZERO, Fix::lit("0.35"));
        assert_eq!(center.constrained_pos, Vec2Fix::ZERO);
        assert!(center.touched_edge.is_none());

        // Past +X wall (x = 6.0): pushed back inside to 6.0 - 0.35 = 5.65
        let wall = arena.constrain_circle(Vec2Fix::new(Fix::lit("6.5"), Fix::ZERO), Fix::lit("0.35"));
        assert!((wall.constrained_pos.x - Fix::lit("5.65")).abs() <= Fix::from_bits(2));
        assert!(wall.touched_edge.is_some());
    }
}
