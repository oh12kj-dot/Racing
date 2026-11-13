//! Transcendental functions with the same bits on every platform (plan B,
//! `docs/phase-6d-native-wasm-bits.md`).
//!
//! `f64::sin` and friends call the platform's C runtime on native targets (on Windows the UCRT,
//! whose results also depend on the CPU's FMA3 path) and the `libm` crate on wasm32. The two
//! often differ in the last bit, so one race was a different race on each machine. Every call
//! in the workspace goes through [`DetMath`] instead, which calls `libm` (pinned) everywhere.
//! `sqrt` (correctly rounded by IEEE 754), `abs`, `powi`, `mul_add` and the like are not
//! wrapped. The `f64` methods are denied by the workspace `clippy.toml` (`disallowed-methods`).

/// Deterministic transcendental methods on `f64` (`x.dsin()` for `x.sin()`, and so on).
pub trait DetMath: Sized {
    /// `sin(self)`.
    fn dsin(self) -> Self;
    /// `cos(self)`.
    fn dcos(self) -> Self;
    /// `(sin(self), cos(self))`.
    fn dsin_cos(self) -> (Self, Self);
    /// `tan(self)`.
    fn dtan(self) -> Self;
    /// `atan(self)`.
    fn datan(self) -> Self;
    /// `atan2(self, x)`: `self` is `y`, as in `f64::atan2`.
    fn datan2(self, x: Self) -> Self;
    /// `asin(self)`.
    fn dasin(self) -> Self;
    /// `acos(self)`.
    fn dacos(self) -> Self;
    /// `exp(self)`.
    fn dexp(self) -> Self;
    /// Natural logarithm.
    fn dln(self) -> Self;
    /// `self^y` for a real `y`.
    fn dpowf(self, y: Self) -> Self;
    /// `sqrt(self^2 + y^2)`.
    fn dhypot(self, y: Self) -> Self;
    /// Cube root.
    fn dcbrt(self) -> Self;
}

impl DetMath for f64 {
    #[inline]
    fn dsin(self) -> f64 {
        libm::sin(self)
    }
    #[inline]
    fn dcos(self) -> f64 {
        libm::cos(self)
    }
    #[inline]
    fn dsin_cos(self) -> (f64, f64) {
        libm::sincos(self)
    }
    #[inline]
    fn dtan(self) -> f64 {
        libm::tan(self)
    }
    #[inline]
    fn datan(self) -> f64 {
        libm::atan(self)
    }
    #[inline]
    fn datan2(self, x: f64) -> f64 {
        libm::atan2(self, x)
    }
    #[inline]
    fn dasin(self) -> f64 {
        libm::asin(self)
    }
    #[inline]
    fn dacos(self) -> f64 {
        libm::acos(self)
    }
    #[inline]
    fn dexp(self) -> f64 {
        libm::exp(self)
    }
    #[inline]
    fn dln(self) -> f64 {
        libm::log(self)
    }
    #[inline]
    fn dpowf(self, y: f64) -> f64 {
        libm::pow(self, y)
    }
    #[inline]
    fn dhypot(self, y: f64) -> f64 {
        libm::hypot(self, y)
    }
    #[inline]
    fn dcbrt(self) -> f64 {
        libm::cbrt(self)
    }
}

impl DetMath for f32 {
    #[inline]
    fn dsin(self) -> f32 {
        libm::sinf(self)
    }
    #[inline]
    fn dcos(self) -> f32 {
        libm::cosf(self)
    }
    #[inline]
    fn dsin_cos(self) -> (f32, f32) {
        libm::sincosf(self)
    }
    #[inline]
    fn dtan(self) -> f32 {
        libm::tanf(self)
    }
    #[inline]
    fn datan(self) -> f32 {
        libm::atanf(self)
    }
    #[inline]
    fn datan2(self, x: f32) -> f32 {
        libm::atan2f(self, x)
    }
    #[inline]
    fn dasin(self) -> f32 {
        libm::asinf(self)
    }
    #[inline]
    fn dacos(self) -> f32 {
        libm::acosf(self)
    }
    #[inline]
    fn dexp(self) -> f32 {
        libm::expf(self)
    }
    #[inline]
    fn dln(self) -> f32 {
        libm::logf(self)
    }
    #[inline]
    fn dpowf(self, y: f32) -> f32 {
        libm::powf(self, y)
    }
    #[inline]
    fn dhypot(self, y: f32) -> f32 {
        libm::hypotf(self, y)
    }
    #[inline]
    fn dcbrt(self) -> f32 {
        libm::cbrtf(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 6D-4 case: car 0's spawn heading, where UCRT and libm part by 1 ULP. The libm bits
    /// are the ones WASM computes (`docs/phase-6d-native-wasm-bits.md`).
    #[test]
    fn wrappers_are_libm() {
        for &x in &[0.1_f64, 1.0, -2.5, 3.0e-3, 10.0] {
            assert_eq!(x.dsin().to_bits(), libm::sin(x).to_bits());
            assert_eq!(x.dcos().to_bits(), libm::cos(x).to_bits());
            assert_eq!(x.datan2(0.7).to_bits(), libm::atan2(x, 0.7).to_bits());
        }
    }
}
