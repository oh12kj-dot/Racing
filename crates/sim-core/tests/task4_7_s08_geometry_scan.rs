//! TASK-4-7b Q2 — S-08 行列の地点宣言のための幾何走査（診断専用・`#[ignore]`）。
//! `docs/phase-4-traffic-avoidance.md` §12 へ結果だけから宣言するための下調べ。
//! シミュレーション結果には依存しない（`SpeedProfile`/`Trajectory` の静的幾何のみ）。

use sim_core::{RacingLine, Track, World};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

fn track() -> Track {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("assets")
        .join("tracks")
        .join("aoyama_ring.track.json");
    load_track(path).expect("bundled circuit loads and validates")
}

fn params() -> VehicleParams {
    VehicleParams::from_json_str(SPEC_JSON).expect("gt_proto_a.spec.json loads and validates")
}

#[test]
#[ignore = "diagnostic: TASK-4-7b Q2 S-08 location-declaration geometry scan"]
fn t_diag_s08_geometry_scan() {
    let track = track();
    let mut world = World::new(track);
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    world.attach_racing_line(line);
    let line = world.racing_line().unwrap();
    let trajectory = line.trajectory();
    let speed_profile = line.speed_profile();
    let track = world.track();
    let length = track.length();

    eprintln!("track length = {length:.1} m");

    const STEP: f64 = 10.0;
    let n = (length / STEP) as usize;
    let mut samples: Vec<(f64, f64, f64)> = Vec::new(); // (s, v_profile, |curvature|)
    let mut s = 0.0;
    for _ in 0..n {
        let v = speed_profile.v_at(s);
        let k = trajectory.curvature_at(s).abs();
        samples.push((s, v, k));
        s += STEP;
    }

    // 直線候補: 曲率がほぼ 0 かつ v_profile が高い区間が STEP*20=200m 以上続く場所。
    eprintln!("--- straight candidates (|kappa| < 0.001 for >= 150m) ---");
    let mut run_start: Option<usize> = None;
    for i in 0..samples.len() {
        let (s_i, _v_i, k_i) = samples[i];
        if k_i.abs() < 0.001 {
            if run_start.is_none() {
                run_start = Some(i);
            }
        } else if let Some(rs) = run_start.take() {
            let run_len = (i - rs) as f64 * STEP;
            if run_len >= 150.0 {
                let mid = samples[(rs + i) / 2];
                eprintln!(
                    "  s=[{:.0}..{:.0}] len={:.0}m mid_s={:.0} v_mid={:.1}",
                    samples[rs].0, s_i, run_len, mid.0, mid.1
                );
            }
        }
    }

    // 制動区間候補: v_profile が短距離(<=150m)で大きく(>=15 m/s)下がる区間。
    eprintln!("--- braking-zone candidates (v_profile drop >= 15 m/s over <= 150 m) ---");
    for window in 5..=15usize {
        let span_m = window as f64 * STEP;
        if span_m > 150.0 {
            break;
        }
        for i in 0..samples.len().saturating_sub(window) {
            let (s0, v0, _) = samples[i];
            let (_s1, v1, _) = samples[i + window];
            if v0 - v1 >= 15.0 && v0 > 30.0 {
                eprintln!(
                    "  s=[{:.0}..{:.0}] span={:.0}m v {:.1}->{:.1} (drop {:.1})",
                    s0,
                    samples[i + window].0,
                    span_m,
                    v0,
                    v1,
                    v0 - v1
                );
            }
        }
    }

    // 中速コーナー候補: 窓平均 v_profile が 25-45 m/s で、K-7 (s in [3200,3450]) を除く。
    eprintln!("--- mid-speed corner candidates (windowed mean v_profile in [25,45], excluding K-7 s=[3200,3450]) ---");
    let window = 10usize; // 100m window
    for i in 0..samples.len().saturating_sub(window) {
        let s0 = samples[i].0;
        if (3200.0..3450.0).contains(&s0) {
            continue;
        }
        let mean_v: f64 = samples[i..i + window]
            .iter()
            .map(|(_, v, _)| v)
            .sum::<f64>()
            / window as f64;
        let mean_k: f64 = samples[i..i + window]
            .iter()
            .map(|(_, _, k)| k)
            .sum::<f64>()
            / window as f64;
        if (25.0..45.0).contains(&mean_v) && mean_k > 0.01 {
            eprintln!(
                "  s=[{:.0}..{:.0}] mean_v={:.1} mean_|k|={:.4}",
                s0,
                samples[i + window].0,
                mean_v,
                mean_k
            );
        }
    }

    // half_width / corridor limit_bounds sample at a few candidate s for 路肩 declaration.
    let corridor = line.corridor();
    let half_width = params().dimensions.width * 0.5;
    for s_check in [500.0, 1000.0, 2000.0, 3000.0, 610.0, 1420.0, 1900.0] {
        let (r, l) = corridor.limit_bounds(s_check);
        let t_ref = trajectory.t_at(s_check);
        let v_p = speed_profile.v_at(s_check);
        eprintln!(
            "  s={s_check:.0} t_ref={t_ref:.3} v_p={v_p:.2} limit_bounds=({r:.2},{l:.2}) shoulder_left={:.2} shoulder_right={:.2}",
            l - (half_width + 0.3),
            r + (half_width + 0.3)
        );
    }
    let _ = half_width;
}
