//! TASK-3-4 A 群受け入れテスト（`Grid` の純幾何・`sim-race` 単体で検証可能な部分）。
//!
//! トラックは実アセットに依存しない合成円周トラック（TASK-3-3 の `lap_timer.rs`
//! と同じパターン）。白線境界・基準線横位置は `sim-line` を知らないので
//! テスト側で単純な合成関数として与える。

use sim_math::DetMath;
use sim_math::Vec3;
use sim_race::{build_grid, build_grid_with_row_spacing, GridError, GridSpec};
use sim_track::{CrossSection, Track, TrackCoord, TrackDefinition};

const CAR_LENGTH: f64 = 4.72;
const CAR_WIDTH: f64 = 2.05;
/// TASK-3-1d §2 の `e_crit(v)` 最小値（`docs/phase-3-grid-spawn.md` §2）を
/// Phase 3 の恒久制約として使う（TASK-3-4 改訂・TASK-3-1f 裁定）。
const D_LAT: f64 = 2.117;

/// 既定の 24 台スペック。`n` / `d_lat` / `start_finish_s` だけを差し替えたいテストは
/// `..spec(24, D_LAT, 0.0)` で展開する。
fn spec(n: usize, d_lat: f64, start_finish_s: f64) -> GridSpec {
    GridSpec {
        n,
        car_length: CAR_LENGTH,
        car_width: CAR_WIDTH,
        d_lat,
        start_finish_s,
    }
}

/// 半径 `radius` の平坦な閉円周トラック。
fn circle_track(radius: f64) -> Track {
    const N: usize = 64;
    let centerline: Vec<Vec3> = (0..N)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / N as f64;
            Vec3::new(radius * a.dcos(), 0.0, radius * a.dsin())
        })
        .collect();
    let sections = vec![CrossSection::default(); N];
    let def = TrackDefinition {
        name: "synthetic grid circle".to_string(),
        centerline,
        sections,
        closed: true,
        sector_splits: vec![1.0 / 3.0, 2.0 / 3.0],
        start_finish: 0.0,
    };
    Track::build(&def).expect("synthetic circle builds")
}

/// 基準線はセンターライン（`t_ref(s) = 0`）。
fn t_ref_center(_s: f64) -> f64 {
    0.0
}

/// 一定幅 `half_width` の白線境界。
fn white_bounds_const(half_width: f64) -> impl Fn(f64) -> (f64, f64) {
    move |_s: f64| (-half_width, half_width)
}

fn diagonal(length: f64, width: f64) -> f64 {
    (length * length + width * width).sqrt()
}

/// センターライン基準トラック上の世界座標近似（平坦・バンクなしの合成トラックなので
/// `world_at` の代わりに極座標から直接計算してよい）。
fn world_xz(track: &Track, coord: TrackCoord) -> (f64, f64) {
    let frame = track.frame_at(coord.s);
    let p = frame.position + frame.lateral * coord.t;
    (p.x, p.z)
}

#[test]
fn t_race_grid_01_all_slots_within_white_bounds_with_half_width_margin() {
    let track = circle_track(200.0);
    let half_width = 6.0;
    let coords = build_grid(
        &track,
        spec(24, D_LAT, 0.0),
        t_ref_center,
        white_bounds_const(half_width),
    )
    .expect("24 cars fit in a generous half_width=6.0 corridor");

    assert_eq!(coords.len(), 24);
    for (i, c) in coords.iter().enumerate() {
        let lo = -half_width + 0.5 * CAR_WIDTH;
        let hi = half_width - 0.5 * CAR_WIDTH;
        assert!(
            c.t >= lo - 1e-9 && c.t <= hi + 1e-9,
            "slot {i}: t={} outside half-width-safe range [{lo}, {hi}]",
            c.t
        );
    }
}

#[test]
fn t_race_grid_02_no_two_slots_overlap() {
    let track = circle_track(200.0);
    let coords = build_grid(
        &track,
        spec(24, D_LAT, 0.0),
        t_ref_center,
        white_bounds_const(6.0),
    )
    .unwrap();

    let diag = diagonal(CAR_LENGTH, CAR_WIDTH);
    for i in 0..coords.len() {
        for j in (i + 1)..coords.len() {
            let (xi, zi) = world_xz(&track, coords[i]);
            let (xj, zj) = world_xz(&track, coords[j]);
            let dist = ((xi - xj).powi(2) + (zi - zj).powi(2)).sqrt();
            assert!(
                dist > diag,
                "slots {i} and {j} overlap: center distance {dist:.3} <= diagonal {diag:.3}"
            );
        }
    }
}

#[test]
fn t_race_grid_03_all_slots_strictly_behind_start_finish() {
    let track = circle_track(200.0);
    let sf = 37.0;
    let coords = build_grid(
        &track,
        spec(24, D_LAT, sf),
        t_ref_center,
        white_bounds_const(6.0),
    )
    .unwrap();

    for (i, c) in coords.iter().enumerate() {
        let d = track.signed_delta_s(sf, c.s);
        assert!(
            d < 0.0,
            "slot {i} at s={} is not behind start_finish (d={d})",
            c.s
        );
    }
}

#[test]
fn t_race_grid_04_deterministic_same_input_bit_identical() {
    let track = circle_track(200.0);
    let a = build_grid(
        &track,
        spec(24, D_LAT, 0.0),
        t_ref_center,
        white_bounds_const(6.0),
    )
    .unwrap();
    let b = build_grid(
        &track,
        spec(24, D_LAT, 0.0),
        t_ref_center,
        white_bounds_const(6.0),
    )
    .unwrap();

    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b.iter()) {
        assert_eq!(x.s.to_bits(), y.s.to_bits());
        assert_eq!(x.t.to_bits(), y.t.to_bits());
    }
}

#[test]
fn t_race_grid_05_insufficient_width_returns_err_not_silent_clamp() {
    let track = circle_track(200.0);
    // 半幅 1.0 m は車半幅（1.025 m）にすら満たない。
    let err = build_grid(
        &track,
        spec(2, D_LAT, 0.0),
        t_ref_center,
        white_bounds_const(1.0),
    )
    .unwrap_err();
    assert!(matches!(err, GridError::InsufficientWidth { .. }));
}

#[test]
fn t_race_grid_05b_intermediate_width_returns_err_not_silent_clamp() {
    let track = circle_track(200.0);
    // half_width=1.5 は車半幅（1.025 m）ぶんは確保できるが、d_lat の全振幅
    // （1.025 + 2.117 = 3.142 m）までは確保できない「中間」の幅。
    // クランプで中央へ押し込むと左右 2 列の分離が縮み不重複マージンが崩れるため、
    // `Ok` ではなく `Err` を返さなければならない（監査 B1/B2）。
    let err = build_grid(
        &track,
        spec(2, D_LAT, 0.0),
        t_ref_center,
        white_bounds_const(1.5),
    )
    .unwrap_err();
    assert!(matches!(err, GridError::InsufficientWidth { .. }));
}

#[test]
fn t_race_grid_06_d_lat_too_small_returns_err() {
    let track = circle_track(200.0);
    // d_lat=0.1 は車半幅 1.025 m より小さい。
    let err = build_grid(
        &track,
        spec(2, 0.1, 0.0),
        t_ref_center,
        white_bounds_const(6.0),
    )
    .unwrap_err();
    assert!(matches!(
        err,
        GridError::InsufficientLateralSeparation { .. }
    ));
}

#[test]
fn t_race_grid_07_empty_grid_is_err() {
    let track = circle_track(200.0);
    let err = build_grid(
        &track,
        spec(0, D_LAT, 0.0),
        t_ref_center,
        white_bounds_const(6.0),
    )
    .unwrap_err();
    assert!(matches!(err, GridError::EmptyGrid));
}

#[test]
fn t_race_grid_08_slot_zero_is_pole_closest_to_start_finish() {
    let track = circle_track(200.0);
    let sf = 0.0;
    let coords = build_grid(
        &track,
        spec(24, D_LAT, sf),
        t_ref_center,
        white_bounds_const(6.0),
    )
    .unwrap();

    // 各スロットの「S/F までの走行距離」（手前から前進した距離）は単調非減少。
    let mut prev = -track.signed_delta_s(sf, coords[0].s);
    for c in &coords[1..] {
        let dist = -track.signed_delta_s(sf, c.s);
        assert!(
            dist >= prev - 1e-9,
            "slots are not ordered pole-first: {dist} < {prev}"
        );
        prev = dist;
    }
}

#[test]
fn custom_grid_rejects_overflow_and_wraparound() {
    let track = circle_track(100.0);
    for spacing in [f64::INFINITY, track.length() / 16.0, 2.0 * track.length()] {
        let result = build_grid_with_row_spacing(
            &track,
            spec(24, D_LAT, 0.0),
            Some(spacing),
            |_| panic!("invalid spacing must fail before sampling the line"),
            |_| panic!("invalid spacing must fail before sampling the corridor"),
        );
        assert!(matches!(result, Err(GridError::InvalidDimensions { .. })));
    }
}

#[test]
fn custom_grid_rejects_a_station_rounded_onto_the_line() {
    let track = circle_track(100.0);
    let grid_spec = GridSpec {
        car_length: f64::EPSILON,
        ..spec(1, D_LAT, 20.0)
    };
    let result = build_grid_with_row_spacing(
        &track,
        grid_spec,
        Some(16.0),
        |_| panic!("invalid slot must fail before sampling the line"),
        |_| panic!("invalid slot must fail before sampling the corridor"),
    );
    assert!(matches!(
        result,
        Err(GridError::InvalidDimensions {
            field: "grid_slot_s",
            ..
        })
    ));
}
