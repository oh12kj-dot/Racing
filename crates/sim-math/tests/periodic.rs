//! Audit A1-1-24: `wrap_periodic` / `signed_delta_periodic` are the one lap wrap and lap delta.
//! They replace hand-written forms in sim-track (pit lane, venue), sim-race (blue flags, pit
//! control) and sim-line (`Stations::wrap_s`), and the closed branch of
//! `ArcLengthSpline::wrap_s` / `signed_delta_s`. Every replaced form must give the same bits on
//! every input; this test compares them on random and edge inputs.

use sim_math::util::rem_euclid_fast;
use sim_math::DetMath;
use sim_math::{signed_delta_periodic, wrap_periodic, ArcLengthSpline, CubicSpline, Rng, Vec3};

/// `(x).rem_euclid(l)` (pit.rs `ahead`, venue.rs, blue_flag.rs gaps, sim-race pit gates).
fn old_wrap_std(x: f64, l: f64) -> f64 {
    x.rem_euclid(l)
}

/// `rem_euclid_fast(x, l)` (the spline's wrap and sim-line `Stations::wrap_s` before).
fn old_wrap_fast(x: f64, l: f64) -> f64 {
    rem_euclid_fast(x, l)
}

/// sim-track `box_class` and sim-race pit `d_box` / `lane_clear` before.
fn old_signed_half_mul(from: f64, to: f64, l: f64) -> f64 {
    let d = (to - from).rem_euclid(l);
    if d > 0.5 * l {
        d - l
    } else {
        d
    }
}

/// sim-race `BlueFlagAuthority::signed` before.
fn old_signed_half_div(from: f64, to: f64, l: f64) -> f64 {
    let mut d = (to - from).rem_euclid(l);
    if d > l / 2.0 {
        d -= l;
    }
    d
}

/// The closed branch of `ArcLengthSpline::signed_delta_s` before.
fn old_signed_fast(from: f64, to: f64, l: f64) -> f64 {
    let d = rem_euclid_fast(to - from, l);
    if d > l * 0.5 {
        d - l
    } else {
        d
    }
}

fn same(a: f64, b: f64) -> bool {
    a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
}

fn check(from: f64, to: f64, l: f64) {
    let x = to - from;
    let w = wrap_periodic(x, l);
    assert!(
        same(w, old_wrap_std(x, l)),
        "wrap({x:e}, {l:e}) = {w:e} vs rem_euclid"
    );
    assert!(
        same(w, old_wrap_fast(x, l)),
        "wrap({x:e}, {l:e}) = {w:e} vs rem_euclid_fast"
    );
    let d = signed_delta_periodic(from, to, l);
    for (name, old) in [
        ("0.5 * l", old_signed_half_mul(from, to, l)),
        ("l / 2.0", old_signed_half_div(from, to, l)),
        ("fast", old_signed_fast(from, to, l)),
    ] {
        assert!(
            same(d, old),
            "signed({from:e}, {to:e}, {l:e}) = {d:e} vs the {name} form {old:e}"
        );
    }
}

fn lengths(rng: &mut Rng) -> Vec<f64> {
    let mut ls = vec![
        1.0,
        100.0,
        std::f64::consts::TAU * 100.0,
        4138.0,
        4138.123,
        5189.346442180567,
        5807.123_456_789,
        1.0e-300,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        1.0e300,
        f64::MAX,
        f64::INFINITY,
        0.0,
        -0.0,
        -3.5,
        f64::NAN,
    ];
    for _ in 0..40 {
        ls.push(rng.range_f64(1.0, 20_000.0));
    }
    ls
}

fn next_up(x: f64) -> f64 {
    if x.is_nan() || x == f64::INFINITY {
        return x;
    }
    if x == 0.0 {
        return f64::from_bits(1);
    }
    let b = x.to_bits();
    f64::from_bits(if x > 0.0 { b + 1 } else { b - 1 })
}

fn next_down(x: f64) -> f64 {
    -next_up(-x)
}

#[test]
fn the_shared_wrap_and_delta_are_bitwise_every_replaced_form() {
    let mut rng = Rng::from_seed(0xA1_1_24);
    for l in lengths(&mut rng) {
        let finite_l = l.is_finite() && l > 0.0;
        let span = if finite_l { l } else { 1.0e4 };
        // Edges around 0, +-L/2, +-L, +-2L, each with its neighbours.
        let mut xs = vec![
            0.0,
            -0.0,
            f64::from_bits(1),
            -f64::from_bits(1),
            -1.0e-13,
            1.0e-13,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
            f64::MAX,
            f64::MIN,
        ];
        for k in [-4.0, -2.0, -1.0, -0.5, 0.5, 1.0, 2.0, 4.0] {
            let c = k * span;
            xs.extend([
                next_down(next_down(c)),
                next_down(c),
                c,
                next_up(c),
                next_up(next_up(c)),
            ]);
        }
        for &x in &xs {
            check(0.0, x, l);
            check(x, 0.0, l);
        }
        // Random positions on and around the lap, both arguments.
        for _ in 0..4_000 {
            let from = rng.range_f64(-3.0 * span, 3.0 * span);
            let to = rng.range_f64(-3.0 * span, 3.0 * span);
            check(from, to, l);
            let to_near = from + rng.range_f64(-1.0, 1.0) * span * 0.5;
            check(from, to_near, l);
            check(from, from + span * 0.5, l);
            check(from, from - span * 0.5, l);
        }
    }
}

/// The closed spline's `wrap_s` / `signed_delta_s` are the shared functions bit for bit.
#[test]
fn the_closed_spline_wrap_and_delta_are_the_shared_functions() {
    let points: Vec<Vec3> = (0..48)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / 48.0;
            Vec3::new(250.0 * a.dcos(), 0.0, 180.0 * a.dsin())
        })
        .collect();
    let sp = ArcLengthSpline::with_default_samples(CubicSpline::new(&points, true).expect("valid"));
    let l = sp.total_length();
    let mut rng = Rng::from_seed(0xA1_1_24_5);
    for _ in 0..20_000 {
        let a = rng.range_f64(-3.0 * l, 3.0 * l);
        let b = rng.range_f64(-3.0 * l, 3.0 * l);
        assert!(same(sp.wrap_s(a), wrap_periodic(a, l)), "wrap_s({a})");
        assert!(
            same(sp.signed_delta_s(a, b), signed_delta_periodic(a, b, l)),
            "signed_delta_s({a}, {b})"
        );
        assert!(same(sp.signed_delta_s(a, b), old_signed_fast(a, b, l)));
    }
}
