use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

use fixed::types::U96F32;
use serde::{Deserialize, Serialize};

use crate::Fix;

/// 2D fixed-point vector on the horizontal XZ plane.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct Vec2Fix {
    pub x: Fix,
    pub z: Fix,
}

impl Vec2Fix {
    pub const ZERO: Self = Self {
        x: Fix::ZERO,
        z: Fix::ZERO,
    };
    pub const UNIT_X: Self = Self {
        x: Fix::ONE,
        z: Fix::ZERO,
    };
    pub const UNIT_Z: Self = Self {
        x: Fix::ZERO,
        z: Fix::ONE,
    };

    #[inline]
    pub const fn new(x: Fix, z: Fix) -> Self {
        Self { x, z }
    }

    #[inline]
    pub fn from_ints(x: i32, z: i32) -> Self {
        Self {
            x: Fix::from_num(x),
            z: Fix::from_num(z),
        }
    }

    #[inline]
    pub fn dot(self, other: Self) -> Fix {
        self.x * other.x + self.z * other.z
    }

    /// 2D cross product on the XZ plane (`self.x * other.z - self.z * other.x`).
    /// Positive when `other` is counter-clockwise from `self` in standard (X-right, Z-up) 2D coordinates.
    #[inline]
    pub fn cross_2d(self, other: Self) -> Fix {
        self.x * other.z - self.z * other.x
    }

    /// Perpendicular right vector `(-z, x)` on the XZ plane.
    #[inline]
    pub fn perp_right(self) -> Self {
        Self {
            x: -self.z,
            z: self.x,
        }
    }

    #[inline]
    pub fn length_sq(self) -> Fix {
        self.x * self.x + self.z * self.z
    }

    /// Deterministic Euclidean length using `U96F32::sqrt` to avoid small-vector underflow.
    pub fn length(self) -> Fix {
        let len_q16 = length_q16_from_bits(&[self.x.to_bits(), self.z.to_bits()]);
        Fix::from_bits(len_q16)
    }

    /// Normalizes this vector deterministically, returning `fallback` when zero-length.
    pub fn normalize_or(self, fallback: Self) -> Self {
        let mut comps = [self.x.to_bits(), self.z.to_bits()];
        if normalize_bits_in_place(&mut comps) {
            Self {
                x: Fix::from_bits(comps[0]),
                z: Fix::from_bits(comps[1]),
            }
        } else {
            fallback
        }
    }
}

impl Add for Vec2Fix {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.z + rhs.z)
    }
}

impl Sub for Vec2Fix {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.z - rhs.z)
    }
}

impl Neg for Vec2Fix {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.z)
    }
}

impl AddAssign for Vec2Fix {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.z += rhs.z;
    }
}

impl SubAssign for Vec2Fix {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.z -= rhs.z;
    }
}

impl Mul<Fix> for Vec2Fix {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Fix) -> Self {
        Self::new(self.x * rhs, self.z * rhs)
    }
}

impl Div<Fix> for Vec2Fix {
    type Output = Self;
    #[inline]
    fn div(self, rhs: Fix) -> Self {
        Self::new(self.x / rhs, self.z / rhs)
    }
}

/// 3D fixed-point vector (`I48F16` per component).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct Vec3Fix {
    pub x: Fix,
    pub y: Fix,
    pub z: Fix,
}

impl Vec3Fix {
    pub const ZERO: Self = Self {
        x: Fix::ZERO,
        y: Fix::ZERO,
        z: Fix::ZERO,
    };
    pub const UP: Self = Self {
        x: Fix::ZERO,
        y: Fix::ONE,
        z: Fix::ZERO,
    };
    pub const RIGHT_X: Self = Self {
        x: Fix::ONE,
        y: Fix::ZERO,
        z: Fix::ZERO,
    };

    #[inline]
    pub const fn new(x: Fix, y: Fix, z: Fix) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub fn from_ints(x: i32, y: i32, z: i32) -> Self {
        Self {
            x: Fix::from_num(x),
            y: Fix::from_num(y),
            z: Fix::from_num(z),
        }
    }

    #[inline]
    pub const fn xz(self) -> Vec2Fix {
        Vec2Fix {
            x: self.x,
            z: self.z,
        }
    }

    #[inline]
    pub fn from_xz(v: Vec2Fix, y: Fix) -> Self {
        Self {
            x: v.x,
            y,
            z: v.z,
        }
    }

    /// Returns the sidestep right vector `(-forward.z, 0, forward.x)`.
    #[inline]
    pub fn perp_right_xz(self) -> Self {
        Self {
            x: -self.z,
            y: Fix::ZERO,
            z: self.x,
        }
    }

    #[inline]
    pub fn dot(self, other: Self) -> Fix {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    #[inline]
    pub fn cross(self, other: Self) -> Self {
        Self {
            x: self.y * other.z - self.z * other.y,
            y: self.z * other.x - self.x * other.z,
            z: self.x * other.y - self.y * other.x,
        }
    }

    #[inline]
    pub fn length_sq(self) -> Fix {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    /// Deterministic Euclidean length using `U96F32::sqrt` to prevent underflow on small vectors.
    pub fn length(self) -> Fix {
        let len_q16 = length_q16_from_bits(&[self.x.to_bits(), self.y.to_bits(), self.z.to_bits()]);
        Fix::from_bits(len_q16)
    }

    /// Normalizes this vector deterministically, returning `fallback` if all components are zero.
    pub fn normalize_or(self, fallback: Self) -> Self {
        let mut comps = [self.x.to_bits(), self.y.to_bits(), self.z.to_bits()];
        if normalize_bits_in_place(&mut comps) {
            Self {
                x: Fix::from_bits(comps[0]),
                y: Fix::from_bits(comps[1]),
                z: Fix::from_bits(comps[2]),
            }
        } else {
            fallback
        }
    }
}

impl Add for Vec3Fix {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Sub for Vec3Fix {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Neg for Vec3Fix {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

impl AddAssign for Vec3Fix {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
        self.z += rhs.z;
    }
}

impl SubAssign for Vec3Fix {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.y -= rhs.y;
        self.z -= rhs.z;
    }
}

impl Mul<Fix> for Vec3Fix {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: Fix) -> Self {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

impl Div<Fix> for Vec3Fix {
    type Output = Self;
    #[inline]
    fn div(self, rhs: Fix) -> Self {
        Self::new(self.x / rhs, self.y / rhs, self.z / rhs)
    }
}

fn length_q16_from_bits(comps: &[i64]) -> i64 {
    let max_abs = comps.iter().map(|c| c.unsigned_abs()).max().unwrap_or(0);
    if max_abs == 0 {
        return 0;
    }
    let used_bits = 64 - max_abs.leading_zeros();
    let shift = used_bits.saturating_sub(42);
    let mut sum_sq: u128 = 0;
    for &c in comps {
        let scaled = c.unsigned_abs() >> shift;
        let sq = (scaled as u128) * (scaled as u128);
        sum_sq += sq;
    }
    let len_q32 = U96F32::from_bits(sum_sq).sqrt().to_bits();
    let len_q16 = (len_q32 + (1u128 << 15)) >> 16;
    let unshifted = len_q16 << shift;
    unshifted.min(i64::MAX as u128) as i64
}

fn normalize_bits_in_place(comps: &mut [i64]) -> bool {
    let max_abs = comps.iter().map(|c| c.unsigned_abs()).max().unwrap_or(0);
    if max_abs == 0 {
        return false;
    }
    // Scale down huge magnitudes before squaring/shifting so `sum_sq` and `(c << 32)` cannot overflow.
    let used_bits = 64 - max_abs.leading_zeros();
    let shift = used_bits.saturating_sub(42);

    let mut sum_sq: u128 = 0;
    for &c in comps.iter() {
        let abs_scaled = (c.unsigned_abs() >> shift) as u128;
        sum_sq += abs_scaled * abs_scaled;
    }
    let len_q32 = U96F32::from_bits(sum_sq).sqrt().to_bits() as i128;
    if len_q32 == 0 {
        return false;
    }

    for c in comps.iter_mut() {
        let scaled = (*c >> shift) as i128;
        let num = scaled << 32;
        let half = len_q32 >> 1;
        let q = if num >= 0 {
            (num + half) / len_q32
        } else {
            -((-num + half) / len_q32)
        };
        *c = q as i64;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vec3_ops_and_normalize() {
        let a = Vec3Fix::from_ints(3, 0, 4);
        assert_eq!(a.length(), Fix::from_num(5));

        let n = a.normalize_or(Vec3Fix::ZERO);
        assert!((n.x - Fix::lit("0.6")).abs() <= Fix::from_bits(2));
        assert!((n.z - Fix::lit("0.8")).abs() <= Fix::from_bits(2));

        // Very small vector should not underflow to zero
        let tiny = Vec3Fix::new(Fix::DELTA, Fix::ZERO, Fix::ZERO);
        let n_tiny = tiny.normalize_or(Vec3Fix::ZERO);
        assert_eq!(n_tiny, Vec3Fix::RIGHT_X);

        // Zero vector returns fallback
        assert_eq!(
            Vec3Fix::ZERO.normalize_or(Vec3Fix::UP),
            Vec3Fix::UP
        );
    }

    #[test]
    fn vec3_perp_right_xz() {
        let fwd = Vec3Fix::new(Fix::ZERO, Fix::ZERO, Fix::ONE);
        let right = fwd.perp_right_xz();
        assert_eq!(right, Vec3Fix::new(Fix::NEG_ONE, Fix::ZERO, Fix::ZERO));
        assert_eq!(fwd.dot(right), Fix::ZERO);
    }
}
