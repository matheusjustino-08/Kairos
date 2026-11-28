#![forbid(unsafe_code)]
//! Deterministic fixed-point math (`I48F16`) for the KAIROS 3D fighting engine.
//!
//! Strictly forbids floating-point types (`f32`/`f64`), non-deterministic containers,
//! and system time APIs.

pub mod capsule;
pub mod trig;
pub mod vec;

pub use capsule::{Capsule3D, CapsuleCollision};
pub use fixed::types::I48F16;
pub use trig::{PI, TAU, cos_deg, cos_rad, sin_deg, sin_rad};
pub use vec::{Vec2Fix, Vec3Fix};

/// Primary fixed-point scalar used throughout simulation and math (`I48F16`).
pub type Fix = I48F16;

/// Fixed-point zero (`0.0`).
pub const ZERO: Fix = Fix::ZERO;
/// Fixed-point one (`1.0`).
pub const ONE: Fix = Fix::ONE;
/// Fixed-point half (`0.5`).
pub const HALF: Fix = Fix::lit("0.5");
/// Fixed-point two (`2.0`).
pub const TWO: Fix = Fix::lit("2");

/// Converts a signed 32-bit integer into `Fix` (`I48F16`).
#[inline]
pub fn fix_int(v: i32) -> Fix {
    Fix::from_num(v)
}

/// Clamps `v` into `[min, max]`.
#[inline]
pub fn clamp_fix(v: Fix, min: Fix, max: Fix) -> Fix {
    v.clamp(min, max)
}

/// Absolute value of a `Fix` scalar.
#[inline]
pub fn abs_fix(v: Fix) -> Fix {
    v.abs()
}
