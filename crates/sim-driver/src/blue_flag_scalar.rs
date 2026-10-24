//! Composed-scalar interval enclosure for blue-flag forward settling (test-only;
//! never compiled into a production Driver). Contract:
//! `docs/phase-4-blue-flag-scalar-enclosure.md`.
//!
//! The certified object is the value that the production code computes: every gate
//! quantity is enclosed by the natural interval extension of the same production
//! algorithm (same operation order and branches) with outward rounding per
//! operation (`interval`), and transcendental functions are widened by the
//! declared trust base TB1. `BODY_UNCERTIFIED` and `full_certificate=false` are
//! retained for every candidate; no epsilon applies to any gate.

//! # Implementation notes (interpretations the D1 audit should check)
//!
//! * `interval`: `+ - * / sqrt` take the endpoint extrema of the correctly rounded
//!   results and widen each inexact endpoint by one ulp (`up`/`down`); an endpoint
//!   whose error-free transform shows the result is exact is not widened (it already
//!   equals the production float and the exact value). NaN/unbounded input gives
//!   `ENTIRE`, which can never certify.
//! * TB1 (`sin cos tan atan powi`, ULPS = 4): each endpoint value is widened by 4 ulp
//!   and only monotone pieces are evaluated. `tan` is included because production
//!   computes `(h.tan() + dt1).atan()` from `h = atan(...)`. Note: a platform error
//!   of up to 4 ulp *from the exact value* would strictly require 8 ulp around the
//!   endpoint values; `tb1.rs` measures the actual platform error (< 1 ulp).
//! * `geometry`: every production index/`floor` is resolved per cell; an interval
//!   crossing cells or laps is the hull of the per-cell results, so the knot
//!   partition (`Geo::partition`) is a tightness device and soundness never depends
//!   on its exactness.
//! * `gates`: the leaf budget counts every interval evaluation of a gate (interior
//!   and leaf) and is shared across the segments prefix, settling, probe in that
//!   order; a node passes (fails) only if every wrap pair passes (fails).
//!
mod body;
mod body_observation;
#[cfg(test)]
mod body_tests;
mod envelope;
mod gates;
mod geometry;
mod interval;
mod observation;
mod offset;
#[cfg(test)]
mod tb1;
#[cfg(test)]
mod tests;
