//! TASK-2-1 受け入れテスト（T-LINE-01 〜 10）。
//!
//! トラック（`assets/tracks/aoyama_ring.track.json`）と車両
//! （`assets/vehicles/gt_proto_a.spec.json`）は実アセットを読む。

use sim_math::DetMath;
use std::path::PathBuf;
use std::time::Instant;

use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory, TrajectoryKind};
use sim_math::Vec3;
use sim_track::{load_track, CrossSection, Track, TrackCoord, TrackDefinition};
use sim_vehicle::{VehicleParams, AIR_DENSITY, GRAVITY};

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const STEP_M: f64 = 2.0;
const CAR_HALF_WIDTH: f64 = 1.03; // gt_proto_a: width 2.05 / 2
const SAFETY: f64 = 0.15;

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

/// 合成バンク・スキッドパッド（定半径 `radius` の閉円・全周一様 `banking`）。
///
/// 実サーキット + 本物のレーシングラインではバンクコーナー（T7）が out-in-out で
/// 直線化され、`κ_traj` が小さくなって `v_at` がコーナリング限界に達しない。
/// バンク項（`speed.rs` の `bank_assist = -g·sin(bank)·sign(κ)`）の符号は、
/// 全域がコーナリング限界に張り付くこのスキッドパッドで検証する（Architect MEDIUM-1）。
fn banked_skidpad(radius: f64, banking: f64) -> Track {
    const N: usize = 24;
    let centerline: Vec<Vec3> = (0..N)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / N as f64;
            Vec3::new(radius * a.dcos(), 0.0, radius * a.dsin())
        })
        .collect();
    let sections = vec![
        CrossSection {
            banking,
            ..Default::default()
        };
        N
    ];
    let def = TrackDefinition {
        name: "synthetic banked skidpad".to_string(),
        centerline,
        sections,
        closed: true,
        sector_splits: vec![],
        start_finish: 0.0,
    };
    Track::build(&def).expect("synthetic skidpad builds")
}

fn corridor(t: &Track) -> Corridor {
    Corridor::from_track(t, STEP_M, CAR_HALF_WIDTH, SAFETY)
}

/// 水平面（XZ）へ射影した 3 点の Menger 曲率（符号なし）。
/// 3 点が同一円上なら間隔によらず 1/R を厳密に返す。
fn menger_xz(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    menger_signed_xz(a, b, c).abs()
}

/// XZ 射影の符号付き Menger 曲率。符号は三角形 `a→b→c` の向き（XZ 外積 z 成分）。
/// トラック曲率の符号規約との対応は呼び出し側でセンターラインを使って較正する
/// （右手系 +Y 上で XZ を見ると回り方の符号がトラック規約と一致するとは限らないため）。
fn menger_signed_xz(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let ab = ((b.x - a.x).powi(2) + (b.z - a.z).powi(2)).sqrt();
    let bc = ((c.x - b.x).powi(2) + (c.z - b.z).powi(2)).sqrt();
    let ca = ((a.x - c.x).powi(2) + (a.z - c.z).powi(2)).sqrt();
    let cross = (b.x - a.x) * (c.z - a.z) - (b.z - a.z) * (c.x - a.x);
    let denom = ab * bc * ca;
    if denom < 1.0e-9 {
        0.0
    } else {
        2.0 * cross / denom
    }
}

// ------------------------------------------------------------------------------------
// T-LINE-01 — Corridor 白線境界
// ------------------------------------------------------------------------------------
#[test]
fn t_line_01_white_bounds_match_track_width() {
    let tr = track();
    let c = corridor(&tr);
    let margin = CAR_HALF_WIDTH + SAFETY;
    let mut s = 0.0;
    let mut sum_abs = 0.0;
    let mut count = 0.0;
    while s < tr.length() {
        let (r, l) = c.white_bounds(s);
        assert!(r <= l, "s={s}: t_right {r} > t_left {l}");
        let frame = tr.frame_at(s);
        let expected_width = (frame.width_left - margin) + (frame.width_right - margin);
        if expected_width > 0.0 {
            let err = (l - r - expected_width).abs();
            // white_bounds は ~2 m ステーションの線形補間。幅プロファイルの折れ点
            // （コーナー進入で 12→16 m へ変化する区間）で frame_at の 0.5 m テーブル
            // 補間と最大数 cm ずれる。デバッグ計器の走行計画としては無害。
            assert!(
                err < 0.06,
                "s={s}: white width {} vs expected {expected_width}",
                l - r
            );
            sum_abs += err;
            count += 1.0;
        }
        s += 1.0;
    }
    // 全周平均では track 幅にぴったり追従している（折れ点だけが外れ値）。
    assert!(
        sum_abs / count < 0.01,
        "mean |white width - track width| = {}",
        sum_abs / count
    );
}

// ------------------------------------------------------------------------------------
// T-LINE-02 — limits 境界は白線以上に広い
// ------------------------------------------------------------------------------------
#[test]
fn t_line_02_limit_bounds_contain_white() {
    let tr = track();
    let c = corridor(&tr);
    let mut s = 0.0;
    while s < tr.length() {
        let (wr, wl) = c.white_bounds(s);
        let (lr, ll) = c.limit_bounds(s);
        let white_w = wl - wr;
        let limit_w = ll - lr;
        assert!(
            limit_w >= white_w - 1e-6,
            "s={s}: limit width {limit_w} < white width {white_w}"
        );
        // limits はコース内側では白線とほぼ一致、縁石区間で広がる。
        assert!(
            limit_w <= white_w + 12.0,
            "s={s}: limit width absurdly wide"
        );
        s += 1.0;
    }
}

// ------------------------------------------------------------------------------------
// T-LINE-03 — clamp_* が境界内に収める
// ------------------------------------------------------------------------------------
#[test]
fn t_line_03_clamp_stays_inside() {
    let tr = track();
    let c = corridor(&tr);
    let mut s = 0.0;
    while s < tr.length() {
        for k in -20..=20 {
            let t = k as f64 * 0.8;
            let cw = c.clamp_white(s, t);
            let (wr, wl) = c.white_bounds(s);
            assert!(
                cw >= wr - 1e-9 && cw <= wl + 1e-9,
                "white clamp out of range"
            );
            let cl = c.clamp_limits(s, t);
            let (lr, ll) = c.limit_bounds(s);
            assert!(
                cl >= lr - 1e-9 && cl <= ll + 1e-9,
                "limits clamp out of range"
            );
        }
        s += 3.0;
    }
}

// ------------------------------------------------------------------------------------
// T-LINE-04 — reference がコリドー内
// ------------------------------------------------------------------------------------
#[test]
fn t_line_04_reference_inside_corridor() {
    let tr = track();
    let c = corridor(&tr);
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    assert_eq!(traj.kind(), TrajectoryKind::Reference);
    let mut s = 0.0;
    while s < tr.length() {
        let t = traj.t_at(s);
        let (r, l) = c.limit_bounds(s);
        assert!(
            t >= r - 1e-6 && t <= l + 1e-6,
            "s={s}: reference t={t} outside limits [{r}, {l}]"
        );
        s += 0.5;
    }
}

// ------------------------------------------------------------------------------------
// T-LINE-05 — reference が C1 連続（1 階差分が連続）
// ------------------------------------------------------------------------------------
#[test]
fn t_line_05_reference_is_c1() {
    let tr = track();
    let c = corridor(&tr);
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    let ds = 0.25;
    let mut prev_slope: Option<f64> = None;
    let mut s = 0.0;
    while s < tr.length() {
        let slope = (traj.t_at(s + ds) - traj.t_at(s - ds)) / (2.0 * ds);
        if let Some(p) = prev_slope {
            assert!(
                (slope - p).abs() < 0.05,
                "s={s}: d(t)/ds jumped {p} -> {slope}"
            );
        }
        prev_slope = Some(slope);
        s += ds;
    }
}

// ------------------------------------------------------------------------------------
// T-LINE-06 — reference の曲率二乗和がセンターラインより小さい
// ------------------------------------------------------------------------------------
#[test]
fn t_line_06_reference_smooths_curvature() {
    let tr = track();
    let c = corridor(&tr);
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    let ds = 1.0;
    let mut sum_traj = 0.0;
    let mut sum_center = 0.0;
    let mut s = 0.0;
    while s < tr.length() {
        let kt = traj.curvature_at(s);
        let kc = tr.frame_at(s).curvature;
        sum_traj += kt * kt * ds;
        sum_center += kc * kc * ds;
        s += ds;
    }
    assert!(
        sum_traj < sum_center,
        "racing line curvature^2 sum {sum_traj} not < centerline {sum_center}"
    );
}

// ------------------------------------------------------------------------------------
// T-LINE-07 — reference 曲率の独立検証（Menger）
// ------------------------------------------------------------------------------------
#[test]
fn t_line_07_curvature_matches_menger() {
    let tr = track();
    let c = corridor(&tr);
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    // Tier 1（全周積分）: ∫k² ds を解析曲率と Menger 曲率でそれぞれ積分し 25% 以内。
    // 点ごとの比較は進入/脱出ランプで点値 vs 弦平均が本質的にずれる（TASK-1A-5）ため、
    // 位相ずれに強い全周積分で式の誤り（2 倍ずれ・符号誤り）を捕捉する。
    let d = 2.0;
    let ds = 2.0;
    let mut sum_analytic = 0.0;
    let mut sum_menger = 0.0;
    let mut s = 0.0;
    while s < tr.length() {
        let ka = traj.curvature_at(s).abs();
        let a = traj.world_at(s - d, &tr);
        let b = traj.world_at(s, &tr);
        let cc = traj.world_at(s + d, &tr);
        let km = menger_xz(a, b, cc);
        sum_analytic += ka * ka * ds;
        sum_menger += km * km * ds;
        s += ds;
    }
    let rel = (sum_analytic - sum_menger).abs() / sum_menger;
    assert!(
        rel < 0.25,
        "lap-integrated k^2: analytic {sum_analytic} vs Menger {sum_menger} (rel {rel})"
    );

    // Tier 2（ヘアピン本体・厳しい）: s∈[3320, 3340] の平均曲率を、本体を張る
    // 3 点の Menger 円と 12% 以内で突き合わせる（TASK-1A-5 の円フィットと同じ発想）。
    let mut sum_analytic = 0.0;
    let mut nn = 0.0;
    let mut hs = 3320.0;
    while hs <= 3340.0 {
        sum_analytic += traj.curvature_at(hs).abs();
        nn += 1.0;
        hs += 1.0;
    }
    let mean_analytic = sum_analytic / nn;
    let hp_menger = menger_xz(
        traj.world_at(3322.0, &tr),
        traj.world_at(3330.0, &tr),
        traj.world_at(3338.0, &tr),
    );
    assert!(
        (mean_analytic - hp_menger).abs() / mean_analytic < 0.12,
        "hairpin mean analytic |k| {mean_analytic} vs Menger {hp_menger}"
    );

    // Tier 3（符号）: Tier 1/2 は絶対値しか見ていない。トラジェクトリ曲率の符号は
    // SpeedProfile の bank_assist（-g·sin(bank)·sign(κ)）を左右するので、符号反転を
    // 捕捉する回帰ガードが要る（Opus 監査 R4）。
    // まずセンターラインで「符号付き Menger」と `frame_at().curvature` の対応（orient）を
    // 較正し、同じ規則をトラジェクトリへ適用して `curvature_at` の符号と突き合わせる。
    let d = 3.0;
    let kappa_gate = 0.004; // ランプ部の微小曲率は符号が数値ノイズなので除外
    let mut vote = 0.0_f64;
    let mut s = 0.0;
    while s < tr.length() {
        let kc = tr.frame_at(s).curvature;
        if kc.abs() > kappa_gate {
            let m = menger_signed_xz(
                tr.frame_at(s - d).position,
                tr.frame_at(s).position,
                tr.frame_at(s + d).position,
            );
            vote += (kc.signum() * m.signum()).signum();
        }
        s += 2.0;
    }
    assert!(
        vote.abs() > 0.0,
        "could not calibrate Menger sign against centerline"
    );
    let orient = vote.signum(); // menger_signed * orient が track 曲率符号

    let mut checked = 0u32;
    let mut disagree = 0u32;
    let mut s = 0.0;
    while s < tr.length() {
        let ka = traj.curvature_at(s);
        if ka.abs() > kappa_gate {
            let m = menger_signed_xz(
                traj.world_at(s - d, &tr),
                traj.world_at(s, &tr),
                traj.world_at(s + d, &tr),
            );
            checked += 1;
            if ka.signum() != orient * m.signum() {
                disagree += 1;
            }
        }
        s += 2.0;
    }
    assert!(
        checked > 100,
        "sign check covered too few stations ({checked})"
    );
    assert_eq!(
        disagree, 0,
        "trajectory curvature sign disagrees with signed Menger at {disagree}/{checked} stations"
    );
}

// ------------------------------------------------------------------------------------
// T-LINE-08 — PerformanceEnvelope
// ------------------------------------------------------------------------------------
#[test]
fn t_line_08_performance_envelope() {
    let p = params();
    let e = PerformanceEnvelope::from_params(&p);
    assert!((e.mu - 1.50).abs() < 1e-9, "mu {}", e.mu);
    // v_max: gt_proto_a は class "gt3"。実測 77.1 m/s (277 km/h) は GT3 の最高速として
    // 妥当。契約起票時の 80〜110 m/s (288〜396 km/h) は LMP 寄りの誤った帯で、
    // 実装が正しい（Dev 8。TODO.md 参照）。帯は実測値を意味のある幅で挟む 70〜85 に締める
    // ——2 倍のパワー誤りでも v_max は 2^(1/3)=1.26 倍しか動かないため、広い帯は
    // 回帰ガードにならない（Opus 監査 R1）。
    assert!(
        (70.0..=85.0).contains(&e.v_max),
        "v_max {} m/s outside expected band 70..=85",
        e.v_max
    );
    // max_brake_decel は「4 輪ブレーキトルク上限による減速度」のみを保持する
    // （タイヤ限界との min は SpeedProfile::brake_decel が速度依存ダウンフォース込みで
    // 後段適用する。struct の doc も新意味で書かれている）。26.2 m/s^2 は
    // タイヤをロックさせうるブレーキ上限であって到達可能な減速度ではない。
    // 契約起票時の 12〜22 m/s^2（到達可能減速度の帯）はこの意味変更で適用外になった
    // （Dev 9。Opus 監査 R2）。ブレーキ上限セマンティクスに合わせて 22〜30 に締める。
    assert!(
        (22.0..=30.0).contains(&e.max_brake_decel),
        "max_brake_decel {} m/s^2 outside expected band 22..=30",
        e.max_brake_decel
    );
    assert!(e.mass_kg > 0.0 && e.cd_a > 0.0 && e.cl_a_total > 0.0 && e.max_power_w > 0.0);
}

// ------------------------------------------------------------------------------------
// T-LINE-09 — SpeedProfile の物理的妥当性
// ------------------------------------------------------------------------------------
#[test]
fn t_line_09_speed_profile_physics() {
    let tr = track();
    let p = params();
    let c = corridor(&tr);
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    let env = PerformanceEnvelope::from_params(&p);
    let sp = SpeedProfile::generate(&traj, &tr, &env, STEP_M);

    // 全 s で 0 < v <= v_max（T-AI-04 の土台）。
    let mut s = 0.0;
    while s < tr.length() {
        let v = sp.v_at(s);
        assert!(v > 0.0 && v <= env.v_max + 1e-6, "s={s}: v={v}");
        s += 1.0;
    }

    // ヘアピン（R≈19 m、s≈3316..3343）で v がコーナリング物理と整合。
    let mut hp_min = f64::INFINITY;
    let mut hs = 3316.0;
    while hs < 3343.0 {
        hp_min = hp_min.min(sp.v_at(hs));
        hs += 1.0;
    }
    let v_ref = (env.mu * GRAVITY * 19.0).sqrt(); // ≈ 16.7 m/s
                                                  // 契約どおり ±15%。実測は 1.06%（v_min 16.90 vs 16.72）なので余裕は 14 倍。
                                                  // 起票時に ±20% へ緩めた変更は不要だった（Opus 監査 R3・Dev 10）。
    assert!(
        (hp_min - v_ref).abs() / v_ref < 0.15,
        "hairpin v_min {hp_min} vs sqrt(mu g R) {v_ref}"
    );

    // 最長ストレート（742 m）で終端速度近くまで伸びる。v_max の最後の数 % は
    // 抗力と駆動力が拮抗して漸近的にしか埋まらないので 0.90 を基準にする。
    let mut straight_max = 0.0_f64;
    let mut ss = 300.0;
    while ss < 1200.0 {
        straight_max = straight_max.max(sp.v_at(ss));
        ss += 5.0;
    }
    assert!(
        straight_max >= 0.90 * env.v_max,
        "straight max {straight_max} < 0.90 * v_max {}",
        env.v_max
    );

    // バンク項の符号が正しいことを **実 `SpeedProfile::generate` の出力**で確認する。
    //
    // TASK-2-4 Phase 1（Architect 監査 Q3 + MEDIUM-1）: 旧アサート `v_at >= μ·g·cos(bank)/√|κ_traj|`
    // は **偽の不変量**だった（v_at は前後パスの出力で局所限界を下回るのが正常。floor ∝ 1/√|κ_traj|
    // はラインが直線化するほど発散）。だが最初の差し替え版も `generate` を呼ばず downforce 反復を
    // テスト内へ再実装していたため `speed.rs` の符号を反転しても落ちなかった。実サーキットでは
    // 本物のラインがバンクコーナー（T7）を out-in-out で直線化して `v_at` がコーナリング限界に
    // 届かないので、全域がコーナリング限界に張り付く **合成バンク・スキッドパッド**（R=60 m・
    // 一様バンク 0.15 rad）で検証する。実バンク版と `banking = 0` 版を `generate` し、
    // 有利ペアリング側が速いことを要求する。`speed.rs` の
    // `bank_assist = -g·sin(bank)·sign(κ)` を反転すれば不等号が反転して落ちる。
    let sk_bank = banked_skidpad(60.0, 0.15);
    let sk_flat = banked_skidpad(60.0, 0.0);
    let c_bank = Corridor::from_track(&sk_bank, STEP_M, CAR_HALF_WIDTH, SAFETY);
    let traj_bank = Trajectory::reference(&c_bank, &sk_bank, STEP_M);
    let sp_bank = SpeedProfile::generate(&traj_bank, &sk_bank, &env, STEP_M);
    let sp_noban = SpeedProfile::generate(&traj_bank, &sk_flat, &env, STEP_M);

    let s_probe = sk_bank.length() * 0.5;
    let bank = sk_bank.frame_at(s_probe).banking;
    let ksign = traj_bank.curvature_at(s_probe).signum();
    let favourable = -bank.dsin() * ksign > 0.0;
    let v_bank = sp_bank.v_at(s_probe);
    let v_noban = sp_noban.v_at(s_probe);
    assert!(
        v_bank < 0.90 * env.v_max && v_noban < 0.90 * env.v_max,
        "skidpad must be corner-limited, not v_max-clamped (v_bank {v_bank}, v_noban {v_noban})"
    );
    if favourable {
        assert!(
            v_bank > v_noban + 0.05,
            "favourable bank ({bank:.3} rad, κ sign {ksign}) must raise the corner speed: \
             banked {v_bank} <= flat {v_noban} — bank_assist sign is likely inverted"
        );
    } else {
        assert!(
            v_bank < v_noban - 0.05,
            "adverse bank ({bank:.3} rad, κ sign {ksign}) must lower the corner speed: \
             banked {v_bank} >= flat {v_noban} — bank_assist sign is likely inverted"
        );
    }
}

// ------------------------------------------------------------------------------------
// T-LINE-10 — 決定性
// ------------------------------------------------------------------------------------
#[test]
fn t_line_10_determinism() {
    let tr = track();
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);

    let build = || {
        let c = Corridor::from_track(&tr, STEP_M, CAR_HALF_WIDTH, SAFETY);
        let traj = Trajectory::reference(&c, &tr, STEP_M);
        let sp = SpeedProfile::generate(&traj, &tr, &env, STEP_M);
        let mut out = Vec::new();
        let mut s = 0.0;
        while s < tr.length() {
            let (wr, wl) = c.white_bounds(s);
            let (lr, ll) = c.limit_bounds(s);
            out.push(wr.to_bits());
            out.push(wl.to_bits());
            out.push(lr.to_bits());
            out.push(ll.to_bits());
            out.push(traj.t_at(s).to_bits());
            out.push(traj.curvature_at(s).to_bits());
            out.push(sp.v_at(s).to_bits());
            s += 1.0;
        }
        out
    };

    assert_eq!(build(), build(), "sim-line output is not deterministic");
}

// ------------------------------------------------------------------------------------
// TASK-2-4 Phase 1 — 基準線の直接解法（Architect 起票・監査で基準訂正）
//
// 目的関数は t について厳密に二次で、系は周期 5 重対角 SPD。反復緩和（SOR / cascadic
// multigrid）は biharmonic の条件数で長波長モードが収束せず、直線区間で κ_traj が波長 ~70 m で
// 振動していた。直接帯行列解法 + アクティブセットへ差し替え。求解領域は white_bounds を
// REF_MARGIN_M（0.30 m）内側へ寄せた箱（λ 正則化は「高速コーナーからラインを壊す」ため却下）。
// 番号は既存 T-LINE-10（決定性）との衝突を避けて 11 から。
// ------------------------------------------------------------------------------------

/// センターラインが直線（|κ_c| < STRAIGHT_KAPPA）の連続ランを弧長列として返す。
fn straight_runs(tr: &Track) -> Vec<Vec<f64>> {
    const STRAIGHT_KAPPA: f64 = 1.0e-4;
    const SAMPLE_STEP_M: f64 = 2.0;
    let l = tr.length();
    let n = (l / SAMPLE_STEP_M) as usize;
    let straight = |s: f64| tr.frame_at(s.rem_euclid(l)).curvature.abs() < STRAIGHT_KAPPA;
    let mut runs: Vec<Vec<f64>> = Vec::new();
    let mut cur: Vec<f64> = Vec::new();
    for i in 0..n {
        let s = i as f64 * SAMPLE_STEP_M;
        if straight(s) {
            cur.push(s);
        } else if !cur.is_empty() {
            runs.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        runs.push(cur);
    }
    runs.retain(|r| r.len() as f64 * SAMPLE_STEP_M >= 120.0);
    runs
}

/// T-LINE-11 — 直線区間の `κ_traj` に未収束リップルが無い。**大きさではなく振動**で判定。
#[test]
fn t_line_11_reference_no_ripple_on_straights() {
    let tr = track();
    let c = corridor(&tr);
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    let runs = straight_runs(&tr);
    assert!(
        runs.len() >= 3,
        "expected several straight runs, got {}",
        runs.len()
    );

    let mut worst_rev_per_km = 0.0_f64;
    let mut worst_tv_ratio = 0.0_f64;
    let mut worst_mag = 0.0_f64;
    for run in &runs {
        let k: Vec<f64> = run.iter().map(|&s| traj.curvature_at(s)).collect();
        let len_m = (run.len() - 1) as f64 * 2.0;
        let max_mag = k.iter().fold(0.0_f64, |a, &v| a.max(v.abs()));
        worst_mag = worst_mag.max(max_mag);
        // 相対フロア: ゼロ近傍の数値チャタリングを反転に数えない。
        let floor = (0.2 * max_mag).max(2.0e-4);
        let mut reversals = 0;
        let mut last_sign = 0.0_f64;
        for &v in &k {
            if v.abs() > floor {
                let sgn = v.signum();
                if last_sign != 0.0 && sgn != last_sign {
                    reversals += 1;
                }
                last_sign = sgn;
            }
        }
        worst_rev_per_km = worst_rev_per_km.max(reversals as f64 / (len_m / 1000.0).max(1e-9));
        let tv: f64 = k.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        if max_mag > 1.0e-4 {
            worst_tv_ratio = worst_tv_ratio.max(tv / max_mag);
        }
    }
    eprintln!(
        "T-LINE-11: {} runs. worst sign-reversals/km={:.2}, worst TV/max={:.2}, worst |kappa|={:.2e}",
        runs.len(), worst_rev_per_km, worst_tv_ratio, worst_mag
    );
    assert!(
        worst_rev_per_km <= 5.0,
        "kappa_traj reverses {worst_rev_per_km:.2}/km (>5 = ripple)"
    );
    assert!(
        worst_tv_ratio <= 2.5,
        "kappa_traj TV is {worst_tv_ratio:.2}x max (>2.5 = ripple)"
    );
    // 粗い網（gross failure 検出のみ・Architect 承認済み 2e-2）。厳密最小化子でも R19 ヘアピン
    // 脱出は κ_traj ≈ 1.2e-2 で単調減衰する（振動ではない・反転回数と TV 比が本質）。
    assert!(
        worst_mag <= 2.0e-2,
        "straight |kappa_traj| = {worst_mag:.2e} /m (>2e-2 = gross)"
    );
}

/// T-LINE-12 — 厳密最小化子であることの直接証明（KKT 残差）。
#[test]
fn t_line_12_reference_kkt_exact_minimizer() {
    let tr = track();
    let c = corridor(&tr);
    let (max_free_grad, worst_inward, iters, n_clamped) =
        Trajectory::reference_kkt_for_test(&c, &tr, STEP_M);
    eprintln!(
        "T-LINE-12: iters={iters}, clamped={n_clamped}, \
         max|free grad|={max_free_grad:.2e}, worst inward-clamp={worst_inward:.2e}"
    );
    assert!(
        max_free_grad <= 1.0e-9,
        "free-station gradient max = {max_free_grad:.2e} (>1e-9)"
    );
    assert!(
        worst_inward <= 1.0e-7,
        "clamped-station gradient inward by {worst_inward:.2e}"
    );
}

/// T-LINE-13 — ステーション間隔非依存: step_m 1/2/4 m で「シャープコーナーから遠い」直線区間の
/// κ_traj RMS が一致（`max` は離散化誤差 O(h²) の局所ピークを拾うので不可）。
#[test]
fn t_line_13_reference_step_independence() {
    let tr = track();
    let c = corridor(&tr);
    let l = tr.length();
    // 幅を使うラインはコーナー脱出後 ~150 m かけて直線値へ戻る。その O(h²) 誤差を避けるため
    // シャープコーナー（R < 200 = |κ_c| > 0.005）から ±150 m を除外。
    let clean_s: Vec<f64> = straight_runs(&tr)
        .into_iter()
        .flatten()
        .filter(|&s| {
            let mut d = -150.0;
            while d <= 150.0 {
                if tr.frame_at((s + d).rem_euclid(l)).curvature.abs() > 0.005 {
                    return false;
                }
                d += 4.0;
            }
            true
        })
        .collect();
    assert!(
        clean_s.len() > 50,
        "clean straight stations: {}",
        clean_s.len()
    );
    let rms = |step: f64| {
        let traj = Trajectory::reference(&c, &tr, step);
        let sum: f64 = clean_s.iter().map(|&s| traj.curvature_at(s).powi(2)).sum();
        (sum / clean_s.len() as f64).sqrt()
    };
    let (r1, r2, r4) = (rms(1.0), rms(2.0), rms(4.0));
    eprintln!(
        "T-LINE-13: clean-straight kappa RMS  step1={r1:.2e}  step2={r2:.2e}  step4={r4:.2e}"
    );
    let spread = r1.max(r2).max(r4) - r1.min(r2).min(r4);
    assert!(
        spread <= 5.0e-4,
        "clean-straight kappa RMS spans {spread:.2e} across step_m 1/2/4 (>5e-4)"
    );
    // 位置は補助チェック（本命は κ RMS）。コーナー遷移の O(h²) が直線区間へ伝播する。
    let t1 = Trajectory::reference(&c, &tr, 1.0);
    let t2 = Trajectory::reference(&c, &tr, 2.0);
    let t4 = Trajectory::reference(&c, &tr, 4.0);
    let mut worst_dt = 0.0_f64;
    for &s in &clean_s {
        let a = t1.t_at(s);
        worst_dt = worst_dt
            .max((t2.t_at(s) - a).abs())
            .max((t4.t_at(s) - a).abs());
    }
    eprintln!("T-LINE-13: worst |t_at(step) - t_at(1m)| on clean straights = {worst_dt:.4} m");
    assert!(
        worst_dt <= 0.25,
        "line shape grid-dependent: t_at differs by {worst_dt:.4} m"
    );
}

/// T-LINE-14 — 基準線は白線から REF_MARGIN_M 以上内側（Corridor クランプの権限を残す）。
/// **箱制約で構成上成立する。`REF_MARGIN_M = 0` では白線に触れて落ちる**（実質性）。
#[test]
fn t_line_14_reference_keeps_white_margin() {
    let ref_margin = Trajectory::REF_MARGIN_M;
    let tr = track();
    let c = corridor(&tr);
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    let mut worst = f64::INFINITY;
    let mut worst_s = 0.0;
    let mut s = 0.0;
    while s < tr.length() {
        let (wr, wl) = c.white_bounds(s);
        let t = traj.t_at(s);
        let m = (wl - t).min(t - wr);
        if m < worst {
            worst = m;
            worst_s = s;
        }
        s += 1.0;
    }
    eprintln!("T-LINE-14: worst white margin = {worst:.3} m at s={worst_s:.0}");
    // 箱制約は station 値で white−REF_MARGIN。station 間の Catmull-Rom がタイトコーナーで
    // 数 mm オーバーシュートしうるので 2 cm の許容。
    assert!(
        worst >= ref_margin - 0.02,
        "reference line is {worst:.3} m from the white line at s={worst_s:.0} (< {ref_margin} m)"
    );
}

// ------------------------------------------------------------------------------------
// TASK-2-6（Architect 裁定 (b′)）— 基準ラインの目的関数に速度重みを入れる
// ------------------------------------------------------------------------------------

/// T-LINE-18 — 退化検証: 全 station 重み 1.0 で解いた `reference_weighted_for_test` は
/// `Trajectory::reference`（w≡1 専用の旧経路）と**ビット一致**する。重み付き組み立てが
/// 既存の組み立てと厳密に同値であることの証明（`assemble_reference_system_weighted` の
/// doc 参照）。
#[test]
fn t_line_18_weighted_degenerate_matches_reference() {
    let tr = track();
    let c = corridor(&tr);
    let n = Trajectory::station_count_for_test(&tr, STEP_M);
    let weights = vec![1.0_f64; n];

    let baseline = Trajectory::reference(&c, &tr, STEP_M);
    let weighted = Trajectory::reference_weighted_for_test(&c, &tr, STEP_M, &weights);

    let l = tr.length();
    let mut s = 0.0;
    let mut checked = 0usize;
    while s < l {
        let (a_t, b_t) = (baseline.t_at(s), weighted.t_at(s));
        assert_eq!(
            a_t.to_bits(),
            b_t.to_bits(),
            "t_at({s}) differs: {a_t:e} vs {b_t:e}"
        );
        let (a_k, b_k) = (baseline.curvature_at(s), weighted.curvature_at(s));
        assert_eq!(
            a_k.to_bits(),
            b_k.to_bits(),
            "curvature_at({s}) differs: {a_k:e} vs {b_k:e}"
        );
        checked += 1;
        s += 1.0;
    }
    eprintln!("T-LINE-18: {checked} stations bit-identical (weights=1.0 vs reference())");
}

/// T-LINE-19 — 決定性: `reference_speed_weighted` を同一入力で 2 回呼びビット一致。
#[test]
fn t_line_19_speed_weighted_determinism() {
    let tr = track();
    let c = corridor(&tr);
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);

    let a = Trajectory::reference_speed_weighted(&c, &tr, STEP_M, &env);
    let b = Trajectory::reference_speed_weighted(&c, &tr, STEP_M, &env);

    let l = tr.length();
    let mut s = 0.0;
    let mut checked = 0usize;
    while s < l {
        assert_eq!(
            a.t_at(s).to_bits(),
            b.t_at(s).to_bits(),
            "t_at({s}) not deterministic"
        );
        assert_eq!(
            a.curvature_at(s).to_bits(),
            b.curvature_at(s).to_bits(),
            "curvature_at({s}) not deterministic"
        );
        checked += 1;
        s += 1.0;
    }
    eprintln!("T-LINE-19: {checked} stations bit-identical across 2 runs");
}

/// T-LINE-21 — 制約と最適性の保存: 現実的な非一様重み（`reference_speed_weighted` と同じ式で
/// 実際の `SpeedProfile` から作った重み）でも、白線マージンは T-LINE-14 と同じ帯を保ち、
/// KKT 残差は `reference`（T-LINE-12）と同水準の機械精度であること。
#[test]
fn t_line_21_weighted_preserves_constraints_and_optimality() {
    let tr = track();
    let c = corridor(&tr);
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let n = Trajectory::station_count_for_test(&tr, STEP_M);
    let step = tr.length() / n as f64;

    let t0 = Trajectory::reference(&c, &tr, STEP_M);
    let speed0 = SpeedProfile::generate(&t0, &tr, &env, STEP_M);
    let weights: Vec<f64> = (0..n)
        .map(|i| {
            let s = i as f64 * step;
            let v = speed0.v_at(s);
            (v / env.v_max).powi(4).max(0.02)
        })
        .collect();

    let traj = Trajectory::reference_weighted_for_test(&c, &tr, STEP_M, &weights);

    // 制約: 白線マージンは T-LINE-14 と同じ帯（重みは目的関数だけを変える。箱制約は不変）。
    let ref_margin = Trajectory::REF_MARGIN_M;
    let mut worst = f64::INFINITY;
    let mut worst_s = 0.0;
    let mut s = 0.0;
    while s < tr.length() {
        let (wr, wl) = c.white_bounds(s);
        let t = traj.t_at(s);
        let m = (wl - t).min(t - wr);
        if m < worst {
            worst = m;
            worst_s = s;
        }
        s += 1.0;
    }
    eprintln!("T-LINE-21: worst white margin (weighted) = {worst:.3} m at s={worst_s:.0}");
    assert!(
        worst >= ref_margin - 0.02,
        "weighted reference line is {worst:.3} m from the white line at s={worst_s:.0} (< {ref_margin} m)"
    );

    // 最適性: KKT 残差が reference()（T-LINE-12）と同水準の機械精度。
    let (max_free_grad, worst_inward, iters, n_clamped) =
        Trajectory::reference_weighted_kkt_for_test(&c, &tr, STEP_M, &weights);
    eprintln!(
        "T-LINE-21: iters={iters}, clamped={n_clamped}, \
         max|free grad|={max_free_grad:.2e}, worst inward-clamp={worst_inward:.2e}"
    );
    assert!(
        max_free_grad <= 1.0e-9,
        "weighted free-station gradient max = {max_free_grad:.2e} (>1e-9)"
    );
    assert!(
        worst_inward <= 1.0e-7,
        "weighted clamped-station gradient inward by {worst_inward:.2e}"
    );
}

/// T-LINE-22 — 本タスクの核（GATE）: `|κ_track| < 0.002`（R > 500 m = 実質ストレート）の
/// 全 station で `|dt_ref/ds| <= 0.05`（トラックへのヘディング偏差 2.9° 以下）。
///
/// 併せて**旧 `Trajectory::reference`（w≡1・幾何のみ最小化）ではこのゲートが落ちること**
/// を同一テスト内で実証する（Round 4 実測: s≈3250-3305 で `dt/ds` が 7m/55m ≈ 0.127 まで
/// 暴れる。K-7/K-11 の根因。`HANDOFF.md`「Architect 裁定（Round 4 結果を受けて）」参照）。
///
/// TASK-2-6′（Architect 裁定・重み入力の再設計・第 6〜7 便）: 当初案（`SpeedProfile` ベースの
/// 外側不動点）は自己参照フィードバックで `worst |dt/ds|` が旧 `reference()` からほぼ
/// 動かなかった（0.3472→0.3473）。`geometric_weights`（トラック形状のみに依存する
/// `v_geo`）へ差し替えた結果 `worst |dt/ds| = 0.1125`（旧比 3.09 倍改善）まで縮んだが、
/// `DT_DS_LIMIT=0.05` には届かず、さらに `racing_line.rs` へ差し替えて T-CORE-AI-11 sweep
/// を回すと K-7 以外の全コーナーへ破綻が拡散する規模の regress が判明した。
///
/// **TASK-2-6 / 2-6′ は REJECTED**（第 7 便）。原因は `w = (v_geo/v_max)^4` が
/// `v_geo=sqrt(a_lat/κ_track)` を通じて `w ∝ 1/κ_track²` へ退化すること——「トラック曲率の
/// 逆二乗」という無次元量を最小化してしまい、K-7 に限らずあらゆるコーナーで曲率ペナルティが
/// 桁落ちする構造的な不適合。速度重み付き目的関数というアプローチ自体を棄却し、
/// `racing_line.rs` は旧 `Trajectory::reference` へ revert 済み（詳細は `HANDOFF.md`
/// 「TASK-2-6 / 2-6′ 総括」節）。このテストは棄却の証拠として `#[ignore]` のまま残す。
#[test]
#[ignore = "REJECTED (TASK-2-6/2-6'): geometric (line-independent) weights cut worst |dt/ds| from 0.3472 to 0.1125 (3.09x improvement) but still missed the 0.05 gate, and wiring reference_speed_weighted into racing_line.rs caused the T-CORE-AI-11 sweep to regress from 1 concentrated hairpin failure to breaches spread across every corner on the track. Root cause: w=(v_geo/v_max)^4 degenerates to w ~ 1/kappa_track^2 (a dimensionless line-curvature/track-curvature ratio), so the curvature penalty underflows at every corner apex, not just K-7. The whole speed-weighted-objective approach is rejected; racing_line.rs reverted to Trajectory::reference. See HANDOFF.md 'TASK-2-6 / 2-6-prime sokatsu' section for the full analysis. Kept as a record of a disproved approach — do not re-enable without first disproving the 1/kappa^2 degeneracy."]
fn t_line_22_straight_heading_deviation_gate() {
    const KAPPA_STRAIGHT: f64 = 0.002; // R > 500 m
    const DT_DS_LIMIT: f64 = 0.05; // 2.9 deg
    const H: f64 = 1.0;

    let tr = track();
    let c = corridor(&tr);
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);

    let old = Trajectory::reference(&c, &tr, STEP_M);
    let new = Trajectory::reference_speed_weighted(&c, &tr, STEP_M, &env);

    let l = tr.length();
    let (mut worst_old, mut worst_old_s) = (0.0_f64, 0.0);
    let (mut worst_new, mut worst_new_s) = (0.0_f64, 0.0);
    let mut checked = 0usize;
    let mut s = 0.0;
    while s < l {
        if tr.frame_at(s).curvature.abs() < KAPPA_STRAIGHT {
            checked += 1;
            let dt_old = ((old.t_at(s + H) - old.t_at(s - H)) / (2.0 * H)).abs();
            let dt_new = ((new.t_at(s + H) - new.t_at(s - H)) / (2.0 * H)).abs();
            if dt_old > worst_old {
                worst_old = dt_old;
                worst_old_s = s;
            }
            if dt_new > worst_new {
                worst_new = dt_new;
                worst_new_s = s;
            }
        }
        s += 1.0;
    }
    assert!(
        checked > 100,
        "too few near-straight stations sampled: {checked}"
    );
    eprintln!(
        "T-LINE-22: checked {checked} near-straight stations (|kappa_track|<{KAPPA_STRAIGHT})\n\
         old reference():                worst |dt/ds| = {worst_old:.4} at s={worst_old_s:.0}\n\
         new reference_speed_weighted(): worst |dt/ds| = {worst_new:.4} at s={worst_new_s:.0}"
    );
    assert!(
        worst_old > DT_DS_LIMIT,
        "expected old reference() to FAIL this gate (worst {worst_old:.4} <= {DT_DS_LIMIT}) — \
         if this holds, report to Architect: the K-7/K-11 regression this test was written to \
         demonstrate may no longer be reproducible on this track"
    );
    assert!(
        worst_new <= DT_DS_LIMIT,
        "reference_speed_weighted() straight-section heading deviation = {worst_new:.4} (> {DT_DS_LIMIT}) at s={worst_new_s:.0}"
    );
}

/// T-LINE-23 — 重みのライン非依存性の構造証明（TASK-2-6′・Architect 裁定・第 6 便）。
/// `geometric_weights_for_test` は `(Track, PerformanceEnvelope, step_m)` のみに
/// 依存する純関数であり、当初案（`SpeedProfile` ベース）で起きた自己参照
/// フィードバックが構造的に起こり得ないことを検証する。
#[test]
#[allow(clippy::needless_range_loop)]
fn t_line_23_geometric_weights_are_line_independent() {
    let tr = track();
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    const KAPPA_STRAIGHT: f64 = 0.002;

    let w = Trajectory::geometric_weights_for_test(&tr, STEP_M, &env);
    let n = Trajectory::station_count_for_test(&tr, STEP_M);
    assert_eq!(w.len(), n);

    // (b) 全 station で w > 0（SPD 保存）。
    assert!(
        w.iter().all(|&wi| wi > 0.0),
        "found a non-positive weight (would break SPD of the band system)"
    );

    // (a) ほぼ直線（|kappa_track| < 0.002）の全 station で w >= 0.99。
    let step = tr.length() / n as f64;
    let mut min_straight_w = f64::INFINITY;
    let mut checked_straight = 0usize;
    // (c) K-7 頂点域（|kappa_track| 最大の station）で w == W_FLOOR。
    let mut max_kappa = 0.0_f64;
    let mut w_at_max_kappa = 0.0_f64;
    for i in 0..n {
        let s = i as f64 * step;
        let kappa = tr.frame_at(s).curvature.abs();
        if kappa < KAPPA_STRAIGHT {
            checked_straight += 1;
            min_straight_w = min_straight_w.min(w[i]);
        }
        if kappa > max_kappa {
            max_kappa = kappa;
            w_at_max_kappa = w[i];
        }
    }
    assert!(
        checked_straight > 100,
        "too few near-straight stations sampled: {checked_straight}"
    );
    assert!(
        min_straight_w >= 0.99,
        "geometric weight on a near-straight station = {min_straight_w:.4} (< 0.99); \
         v_geo should equal v_max where kappa_track ~ 0"
    );
    eprintln!(
        "T-LINE-23: max kappa_track = {max_kappa:.5} (R={:.1} m), w there = {w_at_max_kappa:.4}",
        1.0 / max_kappa
    );
    assert_eq!(
        w_at_max_kappa, 0.02,
        "weight at the tightest corner should sit at W_FLOOR (0.02), got {w_at_max_kappa:.4}"
    );

    // (d) 同一入力 2 回でビット一致。
    let w2 = Trajectory::geometric_weights_for_test(&tr, STEP_M, &env);
    for (i, (a, b)) in w.iter().zip(w2.iter()).enumerate() {
        assert_eq!(
            a.to_bits(),
            b.to_bits(),
            "geometric_weights not deterministic at station {i}"
        );
    }
}

/// **診断**（TASK-2-6′-A・Architect 裁定 第 7 便）。T-LINE-22 の残存 `worst |dt/ds| = 0.1125`
/// が、コーナー境界のごく近傍（`|κ_track|>=KAPPA_STRAIGHT` の station から弧長 20 m 未満）に
/// 閉じたアーティファクトなのか、ストレート全域に残る実害なのかを切り分ける。
#[test]
#[ignore = "diagnostic: TASK-2-6' round A — is the residual T-LINE-22 excess a corner-boundary artifact or a straight-wide problem"]
fn t_line_diag_boundary_isolated_dt_ds() {
    const KAPPA_STRAIGHT: f64 = 0.002;
    const EXCLUDE_M: f64 = 20.0;
    const H: f64 = 1.0;

    let tr = track();
    let c = corridor(&tr);
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let old = Trajectory::reference(&c, &tr, STEP_M);
    let new = Trajectory::reference_speed_weighted(&c, &tr, STEP_M, &env);
    let l = tr.length();

    // コーナー station（|kappa_track| >= KAPPA_STRAIGHT）の弧長位置を先に集める。
    let mut corner_s: Vec<f64> = Vec::new();
    let mut s = 0.0;
    while s < l {
        if tr.frame_at(s).curvature.abs() >= KAPPA_STRAIGHT {
            corner_s.push(s);
        }
        s += 1.0;
    }
    let near_corner = |s: f64| -> bool {
        corner_s.iter().any(|&cs| {
            let d = (s - cs).abs();
            d.min(l - d) < EXCLUDE_M
        })
    };

    let (mut wo, mut wos) = (0.0_f64, 0.0);
    let (mut wn, mut wns) = (0.0_f64, 0.0);
    let mut s = 0.0;
    while s < l {
        if tr.frame_at(s).curvature.abs() < KAPPA_STRAIGHT && !near_corner(s) {
            let dto = ((old.t_at(s + H) - old.t_at(s - H)) / (2.0 * H)).abs();
            let dtn = ((new.t_at(s + H) - new.t_at(s - H)) / (2.0 * H)).abs();
            if dto > wo {
                wo = dto;
                wos = s;
            }
            if dtn > wn {
                wn = dtn;
                wns = s;
            }
        }
        s += 1.0;
    }
    eprintln!(
        "T-LINE-diag-boundary: excluding stations within {EXCLUDE_M} m of a corner \
         (|kappa_track|>={KAPPA_STRAIGHT})\n\
         old reference():                worst |dt/ds| = {wo:.4} at s={wos:.0}\n\
         new reference_speed_weighted(): worst |dt/ds| = {wn:.4} at s={wns:.0}"
    );
}

/// **診断**（TASK-2-6′-A）。s=3200〜3310 の `dt/ds`（新のみ）を 1 m 刻みで出す。
/// T-LINE-22 の破綻点 s=3302 周辺の遷移形状を見る。
#[test]
#[ignore = "diagnostic: TASK-2-6' round A — dt/ds(s) table around the T-LINE-22 trip point"]
fn t_line_diag_dt_ds_table_s3200_3310() {
    const H: f64 = 1.0;
    let tr = track();
    let c = corridor(&tr);
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);
    let new = Trajectory::reference_speed_weighted(&c, &tr, STEP_M, &env);

    eprintln!("\n# s / kappa_track / dt_new/ds");
    let mut s = 3200.0_f64;
    while s <= 3310.0 {
        let dtn = (new.t_at(s + H) - new.t_at(s - H)) / (2.0 * H);
        eprintln!(
            "s={s:.0} k_track={:+.5} dt/ds={dtn:+.4}",
            tr.frame_at(s).curvature
        );
        s += 1.0;
    }
}

// ------------------------------------------------------------------------------------
// 性能（参考値・環境依存なので緩め）
// ------------------------------------------------------------------------------------
#[test]
fn perf_build_and_accessors() {
    let tr = track();
    let p = params();
    let env = PerformanceEnvelope::from_params(&p);

    let t0 = Instant::now();
    let c = Corridor::from_track(&tr, STEP_M, CAR_HALF_WIDTH, SAFETY);
    let t_corridor = t0.elapsed();

    let t1 = Instant::now();
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    let t_traj = t1.elapsed();

    let t2 = Instant::now();
    let sp = SpeedProfile::generate(&traj, &tr, &env, STEP_M);
    let t_speed = t2.elapsed();

    // アクセサ 100k 回。
    let t3 = Instant::now();
    let mut acc = 0.0;
    for k in 0..100_000 {
        let s = (k as f64 * 0.037) % tr.length();
        acc += traj.t_at(s) + sp.v_at(s);
    }
    let per_call = t3.elapsed().as_nanos() as f64 / 200_000.0;
    assert!(acc.is_finite());

    eprintln!(
        "sim-line perf: corridor {:?}, reference {:?}, speed {:?}, accessor {:.1} ns/call",
        t_corridor, t_traj, t_speed, per_call
    );
    // 生成は起動時 1 回。緩い上限だけ課す（CI 環境差を吸収）。
    assert!(t_corridor.as_millis() < 200);
    // TASK-2-4 Phase 1: 直接帯行列解法 + アクティブセット。実測 ~40 ms（旧 SOR ~600 ms）。
    assert!(
        t_traj.as_millis() < 500,
        "reference build {t_traj:?} > 500 ms"
    );
    assert!(t_speed.as_millis() < 200);
}

// ------------------------------------------------------------------------------------
// T-LINE-24〜28 — 車軸荷重移動モデル単体テスト（TASK-2-7）。
//
// 由来は `TODO.md`「## TASK-2-5」契約の Required Tests（旧称 T-LINE-13〜17）。
// `t_line_13_reference_step_independence` / `t_line_14_reference_keeps_white_margin`
// と ID が衝突するため、`TODO.md`「## TASK-2-7」現状の事実確認（訂正 A）に従い
// T-LINE-24〜28 へ採番し直した。`PerformanceEnvelope`（`speed.rs`）本体は
// TASK-2-5 Round 1 で実装・承認済みで、本タスクはこれへ単体テストを与えるだけ
// （`speed.rs` は 1 行も変更しない）。
// ------------------------------------------------------------------------------------

/// `PerformanceEnvelope::max_lat_accel` の点質量版を独立に再現する。
/// `load_sensitivity = 0` かつ `cg_height = 0` のとき軸モデルはこれと厳密に一致する
/// はず（荷重移動・荷重感度の寄与がゼロになるため）。本体コードは呼ばない。
fn point_mass_a_lat(
    env: &PerformanceEnvelope,
    v: f64,
    bank: f64,
    grip: f64,
    kappa_sign: f64,
) -> f64 {
    let df_total = 0.5 * AIR_DENSITY * v * v * env.cl_a_total;
    let g_eff = GRAVITY * bank.dcos() + df_total / env.mass_kg;
    let bank_assist = -GRAVITY * bank.dsin() * kappa_sign;
    (env.mu * grip * g_eff + bank_assist).max(0.5)
}

#[test]
fn t_line_24_axle_model_degenerates_to_point_mass() {
    let p = params();
    let mut env = PerformanceEnvelope::from_params(&p);
    env.load_sensitivity = 0.0;
    env.cg_height = 0.0;

    for &v in &[15.0_f64, 30.0, 55.0] {
        for &bank in &[0.0_f64, 0.10, -0.15] {
            for &grip in &[1.0_f64, 0.7] {
                for &sign in &[1.0_f64, -1.0] {
                    let got = env.max_lat_accel(v, bank, grip, sign);
                    let want = point_mass_a_lat(&env, v, bank, grip, sign);
                    assert!(
                        (got - want).abs() < 1e-9,
                        "v={v} bank={bank} grip={grip} sign={sign}: \
                         axle model {got} != point mass {want}"
                    );
                }
            }
        }
    }
}

#[test]
fn t_line_25_axle_model_monotonicity() {
    let p = params();
    let base = PerformanceEnvelope::from_params(&p);
    let (v, bank, grip, sign) = (30.0_f64, 0.0_f64, 1.0_f64, 1.0_f64);

    // cg_height を増やすと単調非増加（横荷重移動が増え、実車の荷重感度で軸容量が減る）。
    let mut prev = f64::INFINITY;
    for &cg in &[0.0_f64, 0.3, 0.6, 0.9] {
        let mut e = base;
        e.cg_height = cg;
        let a = e.max_lat_accel(v, bank, grip, sign);
        assert!(a <= prev + 1e-9, "cg_height {cg}: a_lat {a} > prev {prev}");
        prev = a;
    }

    // track_front / track_rear を増やすと単調非減少（同じ横加速度に対し荷重移動が減る）。
    let mut prev = f64::NEG_INFINITY;
    for &scale in &[0.7_f64, 1.0, 1.3] {
        let mut e = base;
        e.track_front = base.track_front * scale;
        e.track_rear = base.track_rear * scale;
        let a = e.max_lat_accel(v, bank, grip, sign);
        assert!(
            a >= prev - 1e-9,
            "track scale {scale}: a_lat {a} < prev {prev}"
        );
        prev = a;
    }

    // load_sensitivity を増やすと単調非増加（荷重が偏るほどタイヤ効率が落ちる）。
    let mut prev = f64::INFINITY;
    for &ls in &[0.0_f64, 0.4, 0.8] {
        let mut e = base;
        e.load_sensitivity = ls;
        let a = e.max_lat_accel(v, bank, grip, sign);
        assert!(
            a <= prev + 1e-9,
            "load_sensitivity {ls}: a_lat {a} > prev {prev}"
        );
        prev = a;
    }
}

/// T3 station（s≈1470 付近・`|kappa_traj|` が極大）を狭い探索窓の中で見つける。
/// T-LINE-26 / T-LINE-28 で共用する。
fn find_t3_station(traj: &Trajectory) -> f64 {
    let mut s_t3 = 1470.0_f64;
    let mut best_k = 0.0_f64;
    let mut s = 1400.0_f64;
    while s < 1550.0 {
        let k = traj.curvature_at(s).abs();
        if k > best_k {
            best_k = k;
            s_t3 = s;
        }
        s += 0.5;
    }
    s_t3
}

/// T-LINE-26（実車帯との一致・軸モデル検証の核。**2026-09-11 Architect 改訂**）:
/// 旧帯 10.8〜13.8 m/s² は撤回された（`TODO.md`「## TASK-2-7」T-LINE-26「帯の改訂」参照）。
/// 実測は `max_lat_accel(v, bank=0, grip=1.0)` が v=20〜45 m/s の全域で 13.8〜17.0 m/s²
/// であり、Architect が独立に軸モデルを再現計算して一致を確認した（バグではなく、
/// `wheel_mu` の荷重感度が狭義凹関数であることによる正しい荷重移動デレート）。
/// 新帯は「T3 の `SpeedProfile` 解 v=36.76 で 15.70。v が 28.5〜41 m/s に振れても
/// 14.5〜16.5 に収まる」という Architect の再導出に基づく。
#[test]
fn t_line_26_max_lat_accel_matches_measured_band() {
    let tr = track();
    let p = params();
    let c = corridor(&tr);
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    let env = PerformanceEnvelope::from_params(&p);
    let sp = SpeedProfile::generate(&traj, &tr, &env, STEP_M);

    // T3 station: |kappa_traj| が極大の station を探索窓 1400..1550 で見つける
    // （既存 world_ai.rs::diag_corner の「T3 apex」窓 (1460, 1520) と整合）。
    let s_t3 = find_t3_station(&traj);
    // v は SpeedProfile の解（bank=0・grip=1.0 の非バンク区間）。
    let v = sp.v_at(s_t3);
    let bank = tr.frame_at(s_t3).banking;
    let t_traj = traj.t_at(s_t3);
    let grip = tr
        .surface_at(sim_track::TrackCoord::new(s_t3, t_traj))
        .properties()
        .grip_multiplier;
    let sign = traj.curvature_at(s_t3).signum();
    let a_lat = env.max_lat_accel(v, bank, grip, sign);

    // (a) 帯: 14.5〜16.5 m/s²。
    eprintln!("T-LINE-26: T3 station s={s_t3:.1} v={v:.2} m/s a_lat={a_lat:.3} m/s^2");
    assert!(
        (14.5..=16.5).contains(&a_lat),
        "T3 max_lat_accel {a_lat:.3} m/s^2 outside revised band 14.5..=16.5 \
         (s={s_t3:.1}, v={v:.2})"
    );

    // (b) 構造: 同じ station・同じ v での素の点質量上限
    // `env.mu * (GRAVITY + q*cl_a_total/mass)`（q = 0.5*rho*v^2、bank=0・grip=1.0 前提）
    // に対し max_lat_accel <= 0.85 倍であること。荷重移動は軸容量を「減らす」方向
    // にしか効かないという構造を固定する（実測比 0.794。`wheel_mu` の荷重感度が
    // 凸に反転する退行——荷重移動でグリップが「増える」バグ——を直接捕まえる）。
    let q = 0.5 * AIR_DENSITY * v * v;
    let point_mass_upper = env.mu * (GRAVITY + q * env.cl_a_total / env.mass_kg);
    eprintln!(
        "T-LINE-26: point-mass upper bound = {point_mass_upper:.3} m/s^2, \
         ratio = {:.4}",
        a_lat / point_mass_upper
    );
    assert!(
        a_lat <= 0.85 * point_mass_upper,
        "max_lat_accel {a_lat:.3} exceeds 0.85 * point-mass upper bound {point_mass_upper:.3} \
         (ratio {:.4}) — load transfer must only ever reduce axle capacity",
        a_lat / point_mass_upper
    );

    // 軸モデル導入前（点質量・`mu_eff=1.316`。旧 `racing_line.rs::LOAD_RATIO_REF` 由来）
    // ではこの station が 17 m/s^2 以上になり、(a) は落ちていたはずという再構成。
    // `speed.rs` は呼ばない（削除済みの旧コードを再現した独立計算）。
    const OLD_MU_EFF: f64 = 1.316;
    let df_total = 0.5 * AIR_DENSITY * v * v * env.cl_a_total;
    let g_eff = GRAVITY * bank.dcos() + df_total / env.mass_kg;
    let old_a_lat = OLD_MU_EFF * grip * g_eff;
    eprintln!("T-LINE-26: reconstructed pre-axle-model point-mass a_lat = {old_a_lat:.3} m/s^2");
    assert!(
        old_a_lat >= 17.0,
        "expected the reconstructed pre-axle-model value to reproduce the historical \
         >=17 m/s^2 overshoot and fall outside the revised band (HANDOFF.md K-12), \
         got {old_a_lat:.3}"
    );
}

#[test]
fn t_line_27_speed_profile_bitwise_determinism() {
    let tr = track();
    let p = params();
    let c = corridor(&tr);
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    let env = PerformanceEnvelope::from_params(&p);

    let sp1 = SpeedProfile::generate(&traj, &tr, &env, STEP_M);
    let sp2 = SpeedProfile::generate(&traj, &tr, &env, STEP_M);

    let mut s = 0.0;
    while s < tr.length() {
        assert_eq!(
            sp1.v_at(s).to_bits(),
            sp2.v_at(s).to_bits(),
            "v_at({s}) not bit-identical across two generate() calls"
        );
        s += 3.0;
    }
}

/// 軸モデル導入前の点質量コーナー速度（`mu_eff=1.316`）を、`speed.rs` のコーナー速度
/// 反復構造（`DF_ITERS` 相当・6 回）と同じ形でテスト側に再現する。`speed.rs` は
/// 呼ばない・変更しない。
fn old_point_mass_v_corner(env: &PerformanceEnvelope, kappa: f64, bank: f64, grip: f64) -> f64 {
    const OLD_MU_EFF: f64 = 1.316;
    let k = kappa.abs().max(1.0e-5);
    let sign = kappa.signum();
    let mut vi = env.v_max;
    for _ in 0..6 {
        let df_total = 0.5 * AIR_DENSITY * vi * vi * env.cl_a_total;
        let g_eff = GRAVITY * bank.dcos() + df_total / env.mass_kg;
        let bank_assist = -GRAVITY * bank.dsin() * sign;
        let a_lat = (OLD_MU_EFF * grip * g_eff + bank_assist).max(0.5);
        vi = (a_lat / k).sqrt().min(env.v_max);
    }
    vi
}

#[test]
fn t_line_28_speed_profile_sanity() {
    let tr = track();
    let p = params();
    let c = corridor(&tr);
    let traj = Trajectory::reference(&c, &tr, STEP_M);
    let env = PerformanceEnvelope::from_params(&p);
    let sp = SpeedProfile::generate(&traj, &tr, &env, STEP_M);

    // 全 station で有限・帯内・NaN ゼロ。
    let mut s = 0.0;
    while s < tr.length() {
        let v = sp.v_at(s);
        assert!(v.is_finite(), "v_at({s}) is not finite");
        assert!(v >= 1.0 - 1e-9, "v_at({s}) = {v} below V_MIN");
        assert!(v <= env.v_max + 1e-6, "v_at({s}) = {v} above v_max");
        s += 1.0;
    }

    // K-7 ヘアピン（s≈3311）で新 v_cap <= 旧 v_cap（点質量再構成との比較）。
    let s_hp = 3311.0_f64;
    let kappa_hp = traj.curvature_at(s_hp);
    let bank_hp = tr.frame_at(s_hp).banking;
    let t_hp = traj.t_at(s_hp);
    let grip_hp = tr
        .surface_at(sim_track::TrackCoord::new(s_hp, t_hp))
        .properties()
        .grip_multiplier;
    let old_v_hp = old_point_mass_v_corner(&env, kappa_hp, bank_hp, grip_hp);
    let new_v_hp = sp.v_at(s_hp);
    eprintln!(
        "T-LINE-28: hairpin s={s_hp} old_v_cap={old_v_hp:.3} m/s new_v_cap={new_v_hp:.3} m/s \
         (kappa={kappa_hp:.5} bank={bank_hp:.4} grip={grip_hp:.3})"
    );
    assert!(
        new_v_hp <= old_v_hp + 1e-6,
        "hairpin new v_cap {new_v_hp:.3} > old point-mass v_cap {old_v_hp:.3}"
    );

    // T3 でも同様。
    let s_t3 = find_t3_station(&traj);
    let kappa_t3 = traj.curvature_at(s_t3);
    let bank_t3 = tr.frame_at(s_t3).banking;
    let t_t3 = traj.t_at(s_t3);
    let grip_t3 = tr
        .surface_at(sim_track::TrackCoord::new(s_t3, t_t3))
        .properties()
        .grip_multiplier;
    let old_v_t3 = old_point_mass_v_corner(&env, kappa_t3, bank_t3, grip_t3);
    let new_v_t3 = sp.v_at(s_t3);
    eprintln!(
        "T-LINE-28: T3 s={s_t3:.1} old_v_cap={old_v_t3:.3} m/s new_v_cap={new_v_t3:.3} m/s \
         (kappa={kappa_t3:.5} bank={bank_t3:.4} grip={grip_t3:.3})"
    );
    assert!(
        new_v_t3 <= old_v_t3 + 1e-6,
        "T3 new v_cap {new_v_t3:.3} > old point-mass v_cap {old_v_t3:.3}"
    );
}

// =================================================================================================
// TASK-2-30 — K-7 基準線の曲率不連続と SpeedProfile 整合性の同定（§2.1/§2.2・sim-line 側の純関数評価）
// 契約: `TODO.md`「## TASK-2-30」。プロダクションコード（crates/**/src/**）差分ゼロ。
// H-2-30: s∈[3280,3360] の内側に a_lat_req(s) > a_lat_max(s) の連続区間が存在する。
//
// §2.0-(1) 点検（本テストが読む量はすべて同一フレーム＝真値の関数評価。走行ログは混ぜない）:
//   - kappa_traj/t_ref/kappa_track/v_plan/a_lat_req/a_lat_max は全て s の純関数として同一の
//     Trajectory/Track/SpeedProfile/PerformanceEnvelope インスタンスから読む。知覚値は登場しない。
//
// 注記: 契約 §2.3（実走行との突き合わせ）は `run_task229_cell` に依存するが、それは
// sim-core クレートのテスト専用関数であり、sim-line はsim-coreに依存しない
// （依存方向は sim-core → sim-line。ARCHITECTURE.md/lib.rs の規約）。そのため §2.3 は
// crates/sim-core/tests/world_ai.rs 側に `t_core_ai_diag_task230_speed_match` として
// 別途実装する（本ファイルの diag は §2.1/§2.2 のみ）。
// =================================================================================================

/// [`RacingLine::generate`]（`sim-core/src/racing_line.rs`）の生成順序を本クレート内で
/// 逐語再現する（`sim-line` は `sim-core` に依存できないため）。
/// Corridor::from_track → Trajectory::reference → PerformanceEnvelope::from_params →
/// SpeedProfile::generate。`step_m`/`safety_m` は `RacingLine::DEFAULT_STEP_M`/
/// `DEFAULT_SAFETY_M` と同値（2.0 / 0.15）を使う。
fn build_production_line(
    track: &Track,
    params: &VehicleParams,
) -> (Corridor, Trajectory, PerformanceEnvelope, SpeedProfile) {
    const STEP_M: f64 = 2.0; // RacingLine::DEFAULT_STEP_M
    const SAFETY_M: f64 = 0.15; // RacingLine::DEFAULT_SAFETY_M
    let car_half_width = 0.5 * params.dimensions.width;
    let corridor = Corridor::from_track(track, STEP_M, car_half_width, SAFETY_M);
    let trajectory = Trajectory::reference(&corridor, track, STEP_M);
    let envelope = PerformanceEnvelope::from_params(params);
    let speed = SpeedProfile::generate(&trajectory, track, &envelope, STEP_M);
    (corridor, trajectory, envelope, speed)
}

/// `Stations::new`（`sim-line/src/lib.rs`、非公開）の規約を逐語再現する
/// （`count = ceil(length/step_m).max(4)`・`step = length/count`・`s_i = i*step`）。
fn station_positions(length: f64, step_m: f64) -> Vec<f64> {
    let count = (length / step_m).ceil().max(4.0) as usize;
    let step = length / count as f64;
    (0..count).map(|i| i as f64 * step).collect()
}

#[test]
#[ignore = "diagnostic: TASK-2-30 Phase 0 - K-7 curvature step vs. SpeedProfile self-consistency (H-2-30)"]
fn t_line_diag_task230_k7_curvature() {
    const STEP_M: f64 = 2.0;
    let track = track();
    let params = params();
    let (_corridor, trajectory, envelope, speed) = build_production_line(&track, &params);

    let stations_in_window: Vec<f64> = station_positions(track.length(), STEP_M)
        .into_iter()
        .filter(|&s| (3150.0..=3400.0).contains(&s))
        .collect();
    eprintln!(
        "\n# TASK-2-30 station positions in [3150,3400] (step_m={STEP_M}, total stations in window={})",
        stations_in_window.len()
    );
    for s in &stations_in_window {
        eprintln!("  station s={s:.4}");
    }

    // §2.1: 0.1 m 刻みで走査。
    struct Row {
        s: f64,
        kappa_traj: f64,
        kappa_track: f64,
        t_ref: f64,
        bank: f64,
        grip: f64,
        v_plan: f64,
        a_lat_req: f64,
        a_lat_max: f64,
    }
    let mut rows = Vec::new();
    let mut s = 3150.0_f64;
    while s <= 3400.0 {
        let kappa_traj = trajectory.curvature_at(s);
        let t_ref = trajectory.t_at(s);
        let frame = track.frame_at(s);
        let kappa_track = frame.curvature;
        let bank = frame.banking;
        let grip = track
            .surface_at(TrackCoord::new(s, t_ref))
            .properties()
            .grip_multiplier;
        let v_plan = speed.v_at(s);
        let a_lat_req = v_plan * v_plan * kappa_traj.abs();
        let sign = kappa_traj.signum();
        let a_lat_max = envelope.max_lat_accel(v_plan, bank, grip, sign);
        rows.push(Row {
            s,
            kappa_traj,
            kappa_track,
            t_ref,
            bank,
            grip,
            v_plan,
            a_lat_req,
            a_lat_max,
        });
        s += 0.1;
    }

    eprintln!(
        "\n# TASK-2-30 §2.1/§2.2 scan (0.1m steps)\n{:>8} {:>9} {:>9} {:>7} {:>9} {:>6} {:>6} {:>9} {:>9} {:>7}",
        "s", "kappa_tj", "kappa_trk", "t_ref", "bank", "grip", "v_plan", "a_lat_req", "a_lat_max", "req/max"
    );
    for r in &rows {
        eprintln!(
            "{:8.1} {:9.5} {:9.5} {:7.3} {:9.5} {:6.3} {:6.2} {:9.3} {:9.3} {:7.3}",
            r.s,
            r.kappa_traj,
            r.kappa_track,
            r.t_ref,
            r.bank,
            r.grip,
            r.v_plan,
            r.a_lat_req,
            r.a_lat_max,
            r.a_lat_req / r.a_lat_max.max(1e-6),
        );
    }

    // d(kappa)/ds の前進差分・最大値とその s。
    let mut max_dkds = 0.0_f64;
    let mut max_dkds_s = 0.0_f64;
    for w in rows.windows(2) {
        let dk = (w[1].kappa_traj - w[0].kappa_traj) / (w[1].s - w[0].s);
        if dk.abs() > max_dkds.abs() {
            max_dkds = dk;
            max_dkds_s = w[0].s;
        }
    }
    eprintln!("\nTASK-2-30 §2.1: max|d(kappa_traj)/ds| = {max_dkds:.5} at s={max_dkds_s:.1}");

    // 階段の位置がステーション境界と一致するか（許容 = step_m/2 = 1.0m）。
    let nearest_station_dist = stations_in_window
        .iter()
        .map(|&st| (st - max_dkds_s).abs())
        .fold(f64::INFINITY, f64::min);
    let at_station_boundary = nearest_station_dist <= STEP_M / 2.0;
    eprintln!(
        "TASK-2-30 §2.1: 最も近いステーションとの距離 = {nearest_station_dist:.3}m \
         (<= {}? {at_station_boundary})",
        STEP_M / 2.0
    );

    // kappa_track（トラック中心線曲率）に同じ位置・同程度の跳躍があるか。
    let window_before = rows
        .iter()
        .rfind(|r| (r.s - max_dkds_s).abs() <= 1.0 && r.s <= max_dkds_s);
    let window_after = rows.iter().find(|r| r.s >= max_dkds_s + 3.0);
    if let (Some(before), Some(after)) = (window_before, window_after) {
        let traj_jump = (after.kappa_traj - before.kappa_traj).abs();
        let track_jump = (after.kappa_track - before.kappa_track).abs();
        eprintln!(
            "TASK-2-30 §2.1: 同区間の kappa_track 変化 = {track_jump:.5} \
             (kappa_traj 変化 = {traj_jump:.5}・比 track/traj = {:.4})",
            track_jump / traj_jump.max(1e-6)
        );
        eprintln!(
            "  before: s={:.1} kappa_traj={:.5} kappa_track={:.5}",
            before.s, before.kappa_traj, before.kappa_track
        );
        eprintln!(
            "  after:  s={:.1} kappa_traj={:.5} kappa_track={:.5}",
            after.s, after.kappa_traj, after.kappa_track
        );
    }

    // §2.2: s∈[3280,3360] で a_lat_req > a_lat_max の連続区間を列挙。
    let sub: Vec<&Row> = rows
        .iter()
        .filter(|r| (3280.0..=3360.0).contains(&r.s))
        .collect();
    let mut exceed_intervals: Vec<(f64, f64, f64, f64, f64)> = Vec::new(); // (start,end,max_ratio,req_at_max,max_at_max)
    let mut in_interval = false;
    let mut interval_start = 0.0_f64;
    let mut interval_max_ratio = 0.0_f64;
    let mut interval_req_at_max = 0.0_f64;
    let mut interval_max_at_max = 0.0_f64;
    for r in &sub {
        let exceeds = r.a_lat_req > r.a_lat_max;
        if exceeds && !in_interval {
            in_interval = true;
            interval_start = r.s;
            interval_max_ratio = 0.0;
        }
        if exceeds {
            let ratio = r.a_lat_req / r.a_lat_max.max(1e-6);
            if ratio > interval_max_ratio {
                interval_max_ratio = ratio;
                interval_req_at_max = r.a_lat_req;
                interval_max_at_max = r.a_lat_max;
            }
        }
        if !exceeds && in_interval {
            in_interval = false;
            exceed_intervals.push((
                interval_start,
                r.s,
                interval_max_ratio,
                interval_req_at_max,
                interval_max_at_max,
            ));
        }
    }
    if in_interval {
        exceed_intervals.push((
            interval_start,
            sub.last().unwrap().s,
            interval_max_ratio,
            interval_req_at_max,
            interval_max_at_max,
        ));
    }

    eprintln!("\nTASK-2-30 §2.2: a_lat_req(s) > a_lat_max(s) の区間（s∈[3280,3360]）:");
    if exceed_intervals.is_empty() {
        eprintln!("  N/A・超過なし");
    } else {
        for (start, end, ratio, req, max) in &exceed_intervals {
            eprintln!(
                "  s∈[{start:.1},{end:.1}] (length={:.1}m) max(req/max)={ratio:.4} \
                 (a_lat_req={req:.3} a_lat_max={max:.3})",
                end - start
            );
        }
    }

    // §3 反証条件の機械判定。
    let f_2_30_a = exceed_intervals.is_empty();
    let f_2_30_b_boundary = at_station_boundary;
    // track_jump/traj_jump 比が小さい（<0.2）ことを「アーティファクトの疑い」の追加条件とする。
    let f_2_30_b_track_flat = window_before.zip(window_after).is_some_and(|(b, a)| {
        let traj_jump = (a.kappa_traj - b.kappa_traj).abs();
        let track_jump = (a.kappa_track - b.kappa_track).abs();
        traj_jump > 1e-6 && (track_jump / traj_jump) < 0.20
    });
    let f_2_30_b = f_2_30_b_boundary && f_2_30_b_track_flat;
    let h_2_30 = exceed_intervals
        .iter()
        .any(|(start, end, ..)| (end - start) >= 1.0);

    eprintln!(
        "\n=== TASK-2-30 §3 判定材料: F-2-30-a(超過区間なし)={f_2_30_a} \
         F-2-30-b(ステーション境界一致={f_2_30_b_boundary} かつ track側は平坦={f_2_30_b_track_flat} \
         => {f_2_30_b}) H-2-30(1m以上の超過区間あり)={h_2_30} ==="
    );

    assert!(!rows.is_empty());
}
