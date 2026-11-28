use fixed::types::U96F32;
use serde::{Deserialize, Serialize};

use crate::{Fix, Vec3Fix};

const ONE_Q32: i128 = 1i128 << 32;

/// Deterministic 3D capsule defined by segment endpoints `a`, `b` and `radius`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct Capsule3D {
    pub a: Vec3Fix,
    pub b: Vec3Fix,
    pub radius: Fix,
}

/// Contact details returned when two [`Capsule3D`]s overlap or touch.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CapsuleCollision {
    /// Closest point on the first capsule's central segment.
    pub point_a: Vec3Fix,
    /// Closest point on the second capsule's central segment.
    pub point_b: Vec3Fix,
    /// Contact midpoint between `point_a` and `point_b`.
    pub contact_point: Vec3Fix,
    /// Unit separation normal pointing from capsule A toward capsule B (if distinct).
    pub normal: Vec3Fix,
    /// Penetration depth (`radius_a + radius_b - distance >= 0`).
    pub penetration: Fix,
}

impl Capsule3D {
    #[inline]
    pub const fn new(a: Vec3Fix, b: Vec3Fix, radius: Fix) -> Self {
        Self { a, b, radius }
    }

    /// Computes closest points `(point_a, point_b)` on the two central segments using
    /// Ericson's deterministic algorithm (*Real-Time Collision Detection*, Section 5.1.9)
    /// evaluated in integer `i128` fixed-point arithmetic.
    pub fn closest_points(&self, other: &Self) -> (Vec3Fix, Vec3Fix) {
        let d1 = self.b - self.a;
        let d2 = other.b - other.a;
        let r = self.a - other.a;

        let a = dot_q32(d1, d1);
        let e = dot_q32(d2, d2);
        let f = dot_q32(d2, r);

        let (s_q32, t_q32) = if a == 0 && e == 0 {
            (0, 0)
        } else if a == 0 {
            (0, fraction_q32(f, e))
        } else {
            let c = dot_q32(d1, r);
            if e == 0 {
                (fraction_q32(-c, a), 0)
            } else {
                let b = dot_q32(d1, d2);
                let denom = a.checked_mul(e).and_then(|ae| b.checked_mul(b).map(|bb| ae - bb));

                let mut s = match denom {
                    Some(d) if d > 0 => {
                        let num = b * f - c * e;
                        fraction_q32(num, d)
                    }
                    _ => 0,
                };

                let t_num = mul_q32_round(b, s) + f;
                let t = if t_num < 0 {
                    s = fraction_q32(-c, a);
                    0
                } else if t_num > e {
                    s = fraction_q32(b - c, a);
                    ONE_Q32
                } else {
                    fraction_q32(t_num, e)
                };
                (s, t)
            }
        };

        let c1 = self.a + scale_vec3_q32(d1, s_q32);
        let c2 = other.a + scale_vec3_q32(d2, t_q32);
        (c1, c2)
    }

    /// Returns `true` if the two capsules overlap or touch on the boundary.
    pub fn intersects(&self, other: &Self) -> bool {
        let (c1, c2) = self.closest_points(other);
        let delta = c2 - c1;
        let dist_sq_u128 = dist_sq_u128(delta);
        let r_sum = self.radius + other.radius;
        if r_sum < Fix::ZERO {
            return false;
        }
        let r_sum_u128 = r_sum.to_bits() as u128;
        let r_sum_sq = r_sum_u128 * r_sum_u128;
        dist_sq_u128 <= r_sum_sq
    }

    /// Computes collision details if the two capsules overlap or touch.
    pub fn collide(&self, other: &Self) -> Option<CapsuleCollision> {
        let (c1, c2) = self.closest_points(other);
        let delta = c2 - c1;
        let dist_sq = dist_sq_u128(delta);
        let r_sum = self.radius + other.radius;
        if r_sum < Fix::ZERO {
            return None;
        }
        let r_sum_u128 = r_sum.to_bits() as u128;
        let r_sum_sq = r_sum_u128 * r_sum_u128;

        if dist_sq > r_sum_sq {
            return None;
        }

        let len_q32 = U96F32::from_bits(dist_sq).sqrt().to_bits();
        let dist_q16 = ((len_q32 + (1u128 << 15)) >> 16) as i64;
        let dist = Fix::from_bits(dist_q16);
        let penetration = (r_sum - dist).max(Fix::ZERO);
        let normal = delta.normalize_or(Vec3Fix::RIGHT_X);
        let contact_point = Vec3Fix::new(
            Fix::from_bits((c1.x.to_bits() + c2.x.to_bits()) >> 1),
            Fix::from_bits((c1.y.to_bits() + c2.y.to_bits()) >> 1),
            Fix::from_bits((c1.z.to_bits() + c2.z.to_bits()) >> 1),
        );

        Some(CapsuleCollision {
            point_a: c1,
            point_b: c2,
            contact_point,
            normal,
            penetration,
        })
    }
}

#[inline]
fn dot_q32(u: Vec3Fix, v: Vec3Fix) -> i128 {
    (u.x.to_bits() as i128) * (v.x.to_bits() as i128)
        + (u.y.to_bits() as i128) * (v.y.to_bits() as i128)
        + (u.z.to_bits() as i128) * (v.z.to_bits() as i128)
}

#[inline]
fn dist_sq_u128(delta: Vec3Fix) -> u128 {
    let dx = delta.x.to_bits().unsigned_abs() as u128;
    let dy = delta.y.to_bits().unsigned_abs() as u128;
    let dz = delta.z.to_bits().unsigned_abs() as u128;
    dx * dx + dy * dy + dz * dz
}

/// Computes `clamp(round(num * 2^32 / den), 0, 2^32)` without overflowing `i128`.
fn fraction_q32(mut num: i128, mut den: i128) -> i128 {
    if den <= 0 || num <= 0 {
        return 0;
    }
    if num >= den {
        return ONE_Q32;
    }
    while num > (i128::MAX >> 33) {
        num >>= 1;
        den >>= 1;
        if den == 0 {
            return ONE_Q32;
        }
    }
    ((num << 32) + (den >> 1)) / den
}

#[inline]
fn mul_q32_round(val: i128, frac_q32: i128) -> i128 {
    let prod = val * frac_q32;
    let half = 1i128 << 31;
    if prod >= 0 {
        (prod + half) >> 32
    } else {
        -(((-prod) + half) >> 32)
    }
}

#[inline]
fn scale_vec3_q32(v: Vec3Fix, s_q32: i128) -> Vec3Fix {
    Vec3Fix::new(
        Fix::from_bits(mul_q32_round(v.x.to_bits() as i128, s_q32) as i64),
        Fix::from_bits(mul_q32_round(v.y.to_bits() as i128, s_q32) as i64),
        Fix::from_bits(mul_q32_round(v.z.to_bits() as i128, s_q32) as i64),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separated_capsules_do_not_collide() {
        let a = Capsule3D::new(
            Vec3Fix::from_ints(0, 0, 0),
            Vec3Fix::from_ints(0, 2, 0),
            Fix::lit("0.3"),
        );
        let b = Capsule3D::new(
            Vec3Fix::from_ints(1, 0, 0),
            Vec3Fix::from_ints(1, 2, 0),
            Fix::lit("0.3"),
        );
        assert!(!a.intersects(&b));
        assert!(a.collide(&b).is_none());
    }

    #[test]
    fn crossed_orthogonal_capsules_collide() {
        // Horizontal along X at y=1, z=0
        let a = Capsule3D::new(
            Vec3Fix::from_ints(-1, 1, 0),
            Vec3Fix::from_ints(1, 1, 0),
            Fix::lit("0.25"),
        );
        // Horizontal along Z at y=1.3, x=0
        let b = Capsule3D::new(
            Vec3Fix::new(Fix::ZERO, Fix::lit("1.3"), Fix::NEG_ONE),
            Vec3Fix::new(Fix::ZERO, Fix::lit("1.3"), Fix::ONE),
            Fix::lit("0.25"),
        );
        let hit = a.collide(&b).expect("capsules should overlap");
        assert_eq!(hit.point_a, Vec3Fix::from_ints(0, 1, 0));
        assert_eq!(hit.point_b, Vec3Fix::new(Fix::ZERO, Fix::lit("1.3"), Fix::ZERO));
        assert!((hit.penetration - Fix::lit("0.2")).abs() <= Fix::from_bits(2));
    }

    #[test]
    fn parallel_shifted_capsules_closest_points() {
        let a = Capsule3D::new(
            Vec3Fix::from_ints(0, 0, 0),
            Vec3Fix::from_ints(0, 2, 0),
            Fix::lit("0.6"),
        );
        let b = Capsule3D::new(
            Vec3Fix::from_ints(1, 1, 0),
            Vec3Fix::from_ints(1, 3, 0),
            Fix::lit("0.6"),
        );
        let hit = a.collide(&b).expect("parallel overlap");
        assert_eq!(hit.point_a, Vec3Fix::from_ints(0, 1, 0));
        assert_eq!(hit.point_b, Vec3Fix::from_ints(1, 1, 0));
        assert!((hit.penetration - Fix::lit("0.2")).abs() <= Fix::from_bits(2));
    }

    #[test]
    fn degenerate_sphere_capsules_and_tangent_boundary() {
        let s1 = Capsule3D::new(
            Vec3Fix::from_ints(0, 0, 0),
            Vec3Fix::from_ints(0, 0, 0),
            Fix::lit("0.5"),
        );
        let s2 = Capsule3D::new(
            Vec3Fix::from_ints(1, 0, 0),
            Vec3Fix::from_ints(1, 0, 0),
            Fix::lit("0.5"),
        );
        // Exact tangent contact at distance 1.0 == 0.5 + 0.5
        assert!(s1.intersects(&s2));
        let hit = s1.collide(&s2).expect("tangent contact should register");
        assert_eq!(hit.penetration, Fix::ZERO);

        // Just outside tangent
        let s3 = Capsule3D::new(
            Vec3Fix::new(Fix::lit("1.01"), Fix::ZERO, Fix::ZERO),
            Vec3Fix::new(Fix::lit("1.01"), Fix::ZERO, Fix::ZERO),
            Fix::lit("0.5"),
        );
        assert!(!s1.intersects(&s3));
    }
}
