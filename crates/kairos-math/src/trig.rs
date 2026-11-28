use crate::Fix;

/// Number of LUT steps per quadrant (`[0, 90°]`).
/// `720 = 90 * 8` (1/8th of a degree per step), giving exact grid alignment at
/// `0°`, `30°`, `45°`, `60°`, and `90°`, and `step_size = 8192 = 2^13` in `I48F16` bits.
const QUADRANT_STEPS: usize = 720;

/// Bits in `I48F16` for 90 degrees (`90 * 65536 = 5_898_240`).
const DEG_90_BITS: i64 = 90 * 65536;
/// Bits in `I48F16` for 180 degrees.
const DEG_180_BITS: i64 = 180 * 65536;
/// Bits in `I48F16` for 270 degrees.
const DEG_270_BITS: i64 = 270 * 65536;
/// Bits in `I48F16` for 360 degrees.
const DEG_360_BITS: i64 = 360 * 65536;
/// `DEG_90_BITS / QUADRANT_STEPS == 8192 == 1 << 13`.
const STEP_SHIFT: u32 = 13;
const STEP_MASK: i64 = (1 << STEP_SHIFT) - 1;
const STEP_HALF: i64 = 1 << (STEP_SHIFT - 1);

/// Fixed-point π (`I48F16`).
pub const PI: Fix = Fix::PI;
/// Fixed-point τ = 2π (`I48F16`).
pub const TAU: Fix = Fix::TAU;

/// `π / 2` in `Q48` (`1.57079632679489661923132169163975 * 2^48`).
const PI_HALF_Q48: i128 = 442_140_077_974_590;
/// `τ = 2π` in `Q48` (`6.283185307179586476925286766559 * 2^48`).
const TAU_Q48: i128 = 1_768_560_311_898_361;

/// Compile-time deterministic sine table for `[0, 90°]` stored in `I48F16` raw bits (`Q16`).
const SIN_QUADRANT_LUT: [i64; QUADRANT_STEPS + 1] = build_sin_quadrant_lut();

const fn build_sin_quadrant_lut() -> [i64; QUADRANT_STEPS + 1] {
    let mut table = [0i64; QUADRANT_STEPS + 1];
    let mut i = 0usize;
    while i <= QUADRANT_STEPS {
        if i == 0 {
            table[i] = 0;
        } else if i == 240 {
            // sin(30°) = 0.5 exactly
            table[i] = 1 << 15;
        } else if i == QUADRANT_STEPS {
            // sin(90°) = 1.0 exactly
            table[i] = 1 << 16;
        } else {
            // x = (i / 720) * (pi / 2) in Q48
            let x = (i as i128 * PI_HALF_Q48 + (QUADRANT_STEPS as i128 / 2))
                / (QUADRANT_STEPS as i128);
            let x2 = (x * x) >> 48;

            // Taylor series up to x^11 / 11! in Q48:
            // sin(x) = x - x^3/6 + x^5/120 - x^7/5040 + x^9/362880 - x^11/39916800
            let t3 = ((x * x2) >> 48) / 6;
            let t5 = ((t3 * x2) >> 48) / 20;
            let t7 = ((t5 * x2) >> 48) / 42;
            let t9 = ((t7 * x2) >> 48) / 72;
            let t11 = ((t9 * x2) >> 48) / 110;

            let sin_q48 = x - t3 + t5 - t7 + t9 - t11;
            let rounded_q16 = ((sin_q48 + (1i128 << 31)) >> 32) as i64;
            table[i] = if rounded_q16 > (1 << 16) {
                1 << 16
            } else {
                rounded_q16
            };
        }
        i += 1;
    }
    table
}

#[inline]
fn lut_quadrant_sample(m_bits: i64) -> i64 {
    let idx = (m_bits >> STEP_SHIFT) as usize;
    let frac = m_bits & STEP_MASK;
    if frac == 0 || idx >= QUADRANT_STEPS {
        return SIN_QUADRANT_LUT[idx.min(QUADRANT_STEPS)];
    }
    let a = SIN_QUADRANT_LUT[idx];
    let b = SIN_QUADRANT_LUT[idx + 1];
    a + (((b - a) * frac + STEP_HALF) >> STEP_SHIFT)
}

/// Deterministic `sin(deg)` using the compile-time fixed-point LUT.
pub fn sin_deg(deg: Fix) -> Fix {
    let m = deg.to_bits().rem_euclid(DEG_360_BITS);
    let bits = if m < DEG_90_BITS {
        lut_quadrant_sample(m)
    } else if m < DEG_180_BITS {
        lut_quadrant_sample(DEG_180_BITS - m)
    } else if m < DEG_270_BITS {
        -lut_quadrant_sample(m - DEG_180_BITS)
    } else {
        -lut_quadrant_sample(DEG_360_BITS - m)
    };
    Fix::from_bits(bits)
}

/// Deterministic `cos(deg)` using the compile-time fixed-point LUT.
#[inline]
pub fn cos_deg(deg: Fix) -> Fix {
    sin_deg(deg + Fix::from_num(90))
}

/// Deterministic `sin(rad)` using the compile-time fixed-point LUT.
pub fn sin_rad(rad: Fix) -> Fix {
    // Convert Q16 radians -> Q48, wrap modulo TAU_Q48 into [0, TAU), then map to degree bits.
    let rad_q48 = (rad.to_bits() as i128) << 32;
    let wrapped_q48 = rad_q48.rem_euclid(TAU_Q48);
    let deg_bits = ((wrapped_q48 * (DEG_360_BITS as i128) + (TAU_Q48 >> 1)) / TAU_Q48) as i64;
    sin_deg(Fix::from_bits(deg_bits))
}

/// Deterministic `cos(rad)` using the compile-time fixed-point LUT.
#[inline]
pub fn cos_rad(rad: Fix) -> Fix {
    sin_rad(rad + Fix::FRAC_PI_2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trig_cardinal_angles_deg() {
        assert_eq!(sin_deg(Fix::from_num(0)), Fix::ZERO);
        assert_eq!(cos_deg(Fix::from_num(0)), Fix::ONE);

        assert_eq!(sin_deg(Fix::from_num(30)), Fix::lit("0.5"));
        assert_eq!(cos_deg(Fix::from_num(60)), Fix::lit("0.5"));

        assert_eq!(sin_deg(Fix::from_num(90)), Fix::ONE);
        assert_eq!(cos_deg(Fix::from_num(90)), Fix::ZERO);

        assert_eq!(sin_deg(Fix::from_num(180)), Fix::ZERO);
        assert_eq!(cos_deg(Fix::from_num(180)), Fix::NEG_ONE);

        assert_eq!(sin_deg(Fix::from_num(270)), Fix::NEG_ONE);
        assert_eq!(cos_deg(Fix::from_num(270)), Fix::ZERO);

        assert_eq!(sin_deg(Fix::from_num(360)), Fix::ZERO);
        assert_eq!(cos_deg(Fix::from_num(360)), Fix::ONE);

        // Negative angles
        assert_eq!(sin_deg(Fix::from_num(-90)), Fix::NEG_ONE);
        assert_eq!(cos_deg(Fix::from_num(-180)), Fix::NEG_ONE);
    }

    #[test]
    fn trig_symmetry_and_pythagorean_identity() {
        assert_eq!(sin_deg(Fix::from_num(45)), cos_deg(Fix::from_num(45)));
        assert!((sin_deg(Fix::from_num(45)) - Fix::FRAC_1_SQRT_2).abs() <= Fix::from_bits(2));

        let tol = Fix::lit("0.001");
        let mut deg = -720;
        while deg <= 720 {
            let angle = Fix::from_num(deg);
            let s = sin_deg(angle);
            let c = cos_deg(angle);
            let norm_sq = s * s + c * c;
            assert!(
                (norm_sq - Fix::ONE).abs() <= tol,
                "deg={deg}, s={s}, c={c}, norm_sq={norm_sq}"
            );
            deg += 7;
        }
    }

    #[test]
    fn trig_radians_accuracy() {
        assert_eq!(sin_rad(Fix::ZERO), Fix::ZERO);
        assert_eq!(cos_rad(Fix::ZERO), Fix::ONE);
        assert_eq!(sin_rad(Fix::FRAC_PI_2), Fix::ONE);
        assert!((cos_rad(Fix::FRAC_PI_2)).abs() <= Fix::from_bits(2));
        assert!((sin_rad(PI)).abs() <= Fix::from_bits(2));
        assert!((cos_rad(PI) - Fix::NEG_ONE).abs() <= Fix::from_bits(2));

        // Check identity across steps in radians
        let tol = Fix::lit("0.001");
        let step = Fix::lit("0.15");
        let mut r = -TAU;
        while r <= TAU {
            let s = sin_rad(r);
            let c = cos_rad(r);
            assert!(((s * s + c * c) - Fix::ONE).abs() <= tol);
            r += step;
        }
    }
}
