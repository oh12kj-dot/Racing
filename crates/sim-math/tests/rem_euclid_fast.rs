//! docs/sim-speedup.md O1: `rem_euclid_fast` / `rem_euclid_index` are bit for bit the std
//! `rem_euclid` (and `Stations::wrap_s`'s `s % L; if r < 0 { r += L }`) on every input.

use sim_math::util::{rem_euclid_fast, rem_euclid_index};
use sim_math::Rng;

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

fn rem_mod(s: f64, l: f64) -> f64 {
    let mut r = s % l;
    if r < 0.0 {
        r += l;
    }
    r
}

fn check(x: f64, m: f64) {
    let want = x.rem_euclid(m);
    let got = rem_euclid_fast(x, m);
    assert!(
        want.to_bits() == got.to_bits() || (want.is_nan() && got.is_nan()),
        "rem_euclid_fast({x:e}, {m:e}) = {got:e}, rem_euclid = {want:e}"
    );
    if m > 0.0 {
        let alt = rem_mod(x, m);
        assert!(
            alt.to_bits() == got.to_bits() || (alt.is_nan() && got.is_nan()),
            "rem_euclid_fast({x:e}, {m:e}) = {got:e}, % form = {alt:e}"
        );
    }
}

fn moduli() -> Vec<f64> {
    vec![
        1.0,
        std::f64::consts::TAU,
        5_807.123_456_789,
        3_000.0,
        1.0e-300,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        1.0e300,
        f64::MAX,
        0.0,
        -0.0,
        -3.5,
        f64::INFINITY,
        f64::NAN,
    ]
}

#[test]
fn fast_rem_euclid_matches_std_on_edges() {
    for m in moduli() {
        let mut xs = vec![
            0.0,
            -0.0,
            f64::from_bits(1),
            -f64::from_bits(1),
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
            f64::MAX,
            f64::MIN,
            1.0e-310,
            -1.0e-310,
        ];
        for base in [
            m,
            2.0 * m,
            -m,
            -2.0 * m,
            0.5 * m,
            1.5 * m,
            -0.5 * m,
            3.0 * m,
            -3.0 * m,
        ] {
            xs.extend([base, next_up(base), next_down(base)]);
        }
        for &x in &xs {
            check(x, m);
        }
    }
}

#[test]
fn fast_rem_euclid_matches_std_on_random_values() {
    let mut rng = Rng::from_seed(0x5EED_0001);
    for m in [1.0, std::f64::consts::TAU, 5_807.123_456_789, 3_000.0] {
        for _ in 0..200_000 {
            let x = rng.range_f64(-4.0 * m, 4.0 * m);
            check(x, m);
            // Near the sub-domain bounds, where the shortcuts change branch.
            let k = rng.range_i64(-3, 3) as f64;
            let e = rng.range_f64(-1.0e-9, 1.0e-9) * m;
            check(k * m + e, m);
        }
        for _ in 0..20_000 {
            let x = f64::from_bits(rng.next_u64());
            check(x, m);
        }
    }
}

#[test]
fn fast_rem_euclid_index_matches_std() {
    for n in [1isize, 2, 7, 1000, 2903] {
        for i in -3 * n - 2..=3 * n + 2 {
            assert_eq!(rem_euclid_index(i, n), i.rem_euclid(n), "i {i} n {n}");
            // Stations::wrap_index's form.
            assert_eq!(rem_euclid_index(i, n), ((i % n) + n) % n, "i {i} n {n}");
        }
        for i in [isize::MIN + 1, isize::MAX, isize::MIN / 2, isize::MAX / 2] {
            assert_eq!(rem_euclid_index(i, n), i.rem_euclid(n));
        }
    }
}
