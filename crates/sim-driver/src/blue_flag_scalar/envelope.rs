//! Interval extension of `PerformanceEnvelope::max_lat_accel` including
//! `axle_state`, `wheel_mu` and the four fixed load-transfer iterations.
//! Only the bank angle is an interval; speed, grip and sign are point values.

use super::interval::{abs, add, clamp_c, cos_tb1, div, max_c, min_iv, mul, pt, sin_tb1, sub};
use crate::blue_flag_r5b::Iv;
use sim_line::PerformanceEnvelope;
use sim_vehicle::{AIR_DENSITY, GRAVITY};

/// `speed.rs::AXLE_ITERS` (private there; a consistency test compares the
/// extension with production point evaluations).
const AXLE_ITERS: u32 = 4;

struct AxleIv {
    frac_f: Iv,
    frac_r: Iv,
    fy_f_max: Iv,
    fy_r_max: Iv,
}

/// `PerformanceEnvelope::wheel_mu`.
fn wheel_mu_iv(e: &PerformanceEnvelope, fz: Iv, grip: f64) -> Iv {
    let ratio = div(fz, pt(e.fz_nominal_n));
    let denom = add(pt(1.0), mul(pt(e.load_sensitivity), sub(ratio, pt(1.0))));
    let recip = div(pt(1.0), max_c(denom, 0.2));
    let sensitivity = clamp_c(recip, 0.2, 2.0);
    mul(pt(e.mu * grip), sensitivity)
}

/// `PerformanceEnvelope::axle_state` for an interval bank and interval `a_lat`.
fn axle_state_iv(
    e: &PerformanceEnvelope,
    v: f64,
    bank: Iv,
    grip: f64,
    a_lat: Iv,
    a_long: f64,
) -> AxleIv {
    let a_lat = abs(a_lat);
    let g_n = mul(pt(GRAVITY), cos_tb1(bank));
    let w_static = mul(pt(e.mass_kg), g_n);
    let q = 0.5 * AIR_DENSITY * v * v;
    let df_front = q * e.cl_a_front;
    let df_rear = q * e.cl_a_rear;
    let dfz_x = e.mass_kg * a_long * e.cg_height / e.wheelbase;

    let fz_front = max_c(
        add(
            add(mul(w_static, pt(e.distribution_front)), pt(df_front)),
            pt(dfz_x),
        ),
        0.0,
    );
    let fz_rear = max_c(
        sub(
            add(mul(w_static, pt(1.0 - e.distribution_front)), pt(df_rear)),
            pt(dfz_x),
        ),
        0.0,
    );
    let w_total = max_c(add(fz_front, fz_rear), 1.0);
    let frac_f = div(fz_front, w_total);
    let frac_r = div(fz_rear, w_total);

    let dfz_y_f = mul(
        div(
            mul(mul(pt(e.mass_kg), a_lat), pt(e.cg_height)),
            pt(e.track_front),
        ),
        frac_f,
    );
    let dfz_y_r = mul(
        div(
            mul(mul(pt(e.mass_kg), a_lat), pt(e.cg_height)),
            pt(e.track_rear),
        ),
        frac_r,
    );

    let half_f = mul(fz_front, pt(0.5));
    let half_r = mul(fz_rear, pt(0.5));
    let fz_f_out = max_c(add(half_f, dfz_y_f), 0.0);
    let fz_f_in = max_c(sub(half_f, dfz_y_f), 0.0);
    let fz_r_out = max_c(add(half_r, dfz_y_r), 0.0);
    let fz_r_in = max_c(sub(half_r, dfz_y_r), 0.0);

    let fy_f_max = add(
        mul(wheel_mu_iv(e, fz_f_out, grip), fz_f_out),
        mul(wheel_mu_iv(e, fz_f_in, grip), fz_f_in),
    );
    let fy_r_max = add(
        mul(wheel_mu_iv(e, fz_r_out, grip), fz_r_out),
        mul(wheel_mu_iv(e, fz_r_in, grip), fz_r_in),
    );
    AxleIv {
        frac_f,
        frac_r,
        fy_f_max,
        fy_r_max,
    }
}

/// `PerformanceEnvelope::max_lat_accel(v, bank, grip, kappa_sign)` for an interval
/// `bank` (no monotonicity in bank is assumed).
pub(crate) fn max_lat_accel_iv(
    e: &PerformanceEnvelope,
    v: f64,
    bank: Iv,
    grip: f64,
    kappa_sign: f64,
) -> Iv {
    let mut a_lat = pt(0.0);
    for _ in 0..AXLE_ITERS {
        let st = axle_state_iv(e, v, bank, grip, a_lat, 0.0);
        let a_f = div(st.fy_f_max, mul(pt(e.mass_kg), max_c(st.frac_f, 1e-6)));
        let a_r = div(st.fy_r_max, mul(pt(e.mass_kg), max_c(st.frac_r, 1e-6)));
        a_lat = min_iv(a_f, a_r);
    }
    let bank_assist = mul(mul(pt(-GRAVITY), sin_tb1(bank)), pt(kappa_sign));
    max_c(add(a_lat, bank_assist), 0.5)
}
