//! TASK-4-7b Q0b — B2 非空虚性の実測（src に触る前・停止条件つき診断）。
//! **再実行版（`## TASK-4-7b Q0b 裁定（Opus・2026-09-24）` 反映後）**。
//!
//! `TODO.md` `## TASK-4-7b` 契約 B 節 Q0b。B2（seed 7・`varied_models(0xB2,24)`・
//! 10 周・静止発進を含む）を**現行 src**（本タスクが `sim-driver`/`sim-core` の
//! src へ触れる前）で走らせ、毎 tick・全ての自車・他車の組（`|Δs| <= 750 m` の
//! 前方候補）について、`## TASK-4-7b` A-3 の**進入**述語（正常走行ガード・
//! 接近ゲート・4-1/4-2/4-3・基準線上の横重なり）を**真値**で評価する。
//! 4-3 は Q0b 裁定で対象条件 `slow_or_off_in`（リミット外 || `s_dot < STOP_RATIO_THRESHOLD*v_p`）
//! が追加されている。
//!
//! **停止条件（Q0b 裁定で改訂）**: 進入述語が真の組-tick のうち、対象車が真値で
//! 「異常」（`|beta| > 0.5`・トラックリミット外・あるいはスタック `s_dot < 0.5*v_profile`）
//! である tick が、そのヒット tick の ±120 tick（±2.0 s）以内に 1 つも無かったものを
//! 違反とする。違反が 1 件以上あれば、A-1 以降の実装に着手せず Architect へ返す
//! （しきい値の調整は禁止）。違反総数は上限なしで数える。
//!
//! 本テストは `sim-driver`/`sim-core` の `src/**` を一切変更せずに書ける
//! **既存の公開 API のみ**で構成する（`World`/`Track`/`RacingLine`/`DriverModel`/
//! `PerformanceEnvelope` など）。`deliverable_brake_decel`（`sim-driver::controller`
//! の `pub(crate)`）は `crates/sim-core/tests/world_ai.rs::task233_deliverable_brake_decel`
//! と同じ「逐語再現」方式で複製する（本体は変更していないので複製元と同一式）。

use std::path::PathBuf;

use sim_core::{DriverModel, RacingLine, Track, VehicleId, World};
use sim_line::{Corridor, PerformanceEnvelope, SpeedProfile, Trajectory};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::load_track;
use sim_vehicle::{VehicleParams, AIR_DENSITY};

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const D_LAT_M: f64 = 2.117;
const N_CARS: usize = 24;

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

/// 監査 N-2: Q0b は回避の実装前の census であり、回避無効が正しい構成である。
/// `traffic_avoidance_enabled` の既定値（回避既定有効化の裁定・2026-09-27で `true`）に
/// 依存させず明示する。本ファイルは TASK-4-7b 実装前の診断であり、着地のゲートではない。
fn world_with_line() -> World {
    let track = track();
    let mut world = World::new(track);
    world.set_traffic_avoidance_enabled(false);
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    world.attach_racing_line(line);
    world
}

fn build_real_grid(world: &World, n: usize) -> Vec<sim_track::TrackCoord> {
    let track = world.track();
    let line = world.racing_line().expect("racing line attached");
    let corridor = line.corridor();
    let trajectory = line.trajectory();
    let p = params();
    let spec = GridSpec {
        n,
        car_length: p.dimensions.length,
        car_width: p.dimensions.width,
        d_lat: D_LAT_M,
        start_finish_s: track.start_finish_s(),
    };
    build_grid(
        track,
        spec,
        |s| trajectory.t_at(s),
        |s| corridor.white_bounds(s),
    )
    .expect("24-car grid fits the real S/F straight under d_lat=2.117m")
}

fn varied_models(seed: u64, n: usize) -> Vec<DriverModel> {
    let mut rng = Rng::from_seed(seed).derive("varied_models");
    (0..n)
        .map(|_| DriverModel {
            pace: rng.range_f64(0.4, 0.9),
            braking_skill: rng.range_f64(0.4, 0.9),
            cornering_skill: rng.range_f64(0.4, 0.9),
            racecraft: rng.range_f64(0.1, 0.9),
            aggression: rng.range_f64(0.1, 0.9),
            consistency: rng.range_f64(0.5, 1.0),
            overtaking_skill: rng.range_f64(0.3, 0.8),
            defending_skill: rng.range_f64(0.3, 0.8),
            wet_skill: rng.range_f64(0.3, 0.8),
            tyre_management: rng.range_f64(0.3, 0.8),
            risk_tolerance: rng.range_f64(0.1, 0.9),
            reaction_time: rng.range_f64(0.15, 0.35),
            spatial_awareness: rng.range_f64(0.6, 1.0),
            error_rate: rng.range_f64(0.0, 0.2),
        })
        .collect()
}

fn spawn_grid_varied(
    world: &mut World,
    coords: &[sim_track::TrackCoord],
    race_seed: u64,
    models: &[DriverModel],
) {
    let race = Rng::from_seed(race_seed);
    for (i, coord) in coords.iter().enumerate() {
        let id = VehicleId(i);
        let rng = sim_core::rng::driver_rng(&race, id);
        let got = world
            .spawn_with_driver(params(), coord.s, coord.t, models[i], rng)
            .unwrap();
        assert_eq!(got, id);
    }
}

// --- `controller.rs::deliverable_brake_decel`（`pub(crate)`）の逐語再現。
// `crates/sim-core/tests/world_ai.rs::task233_deliverable_brake_decel` と同一の方式
// （本体は変更していないので同一式・値も一致する）。
mod ctrl_consts {
    pub const A_BRAKE_UTIL: f64 = 0.95;
    pub const TRAIL_MIN: f64 = 0.35;
    pub const KAPPA_TRAIL: f64 = 0.03;
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn saturate(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}

fn deliverable_brake_decel(
    env: &PerformanceEnvelope,
    v: f64,
    kappa_traj: f64,
    braking_skill: f64,
    mu_s: f64,
) -> f64 {
    use ctrl_consts::{A_BRAKE_UTIL, KAPPA_TRAIL, TRAIL_MIN};
    let v = v.max(0.0);
    let a_lat = v * v * kappa_traj.abs();
    let a_tyre = env
        .tyre_brake_decel(v, 0.0, mu_s, a_lat)
        .min(env.max_brake_decel);
    let drag = 0.5 * AIR_DENSITY * v * v * env.cd_a;
    let trail = lerp(1.0, TRAIL_MIN, saturate(kappa_traj.abs() / KAPPA_TRAIL));
    let reduction = (1.0 - trail) * lerp(1.0, 0.6, braking_skill.clamp(0.0, 1.0));
    let trail_factor = 1.0 - reduction;
    A_BRAKE_UTIL * a_tyre * trail_factor + drag / env.mass_kg
}

// --- 契約 A-3 の定数（結果を見て変えない）。
const STOP_RATIO_THRESHOLD: f64 = 0.5;
const Q3_NORMAL_RATIO: f64 = 0.8;
const YAW_SPIN_THRESHOLD_RAD: f64 = 0.5;
const T_DOT_SPIN_THRESHOLD_MPS: f64 = 5.0;
const CLOSING_SAFETY_FACTOR: f64 = 0.9;
const V_CLOSE_MIN_MPS: f64 = 2.0;
const OVERLAP_MARGIN_M: f64 = 0.3;
const STOP_BUFFER_M: f64 = 2.0;
const BRAKE_PLAN_SAFETY: f64 = 0.9;
const CORE_FWD_WINDOW_M: f64 = 750.0;

#[derive(Clone, Copy)]
struct Truth {
    s: f64,
    t: f64,
    speed: f64,
    s_dot: f64,
    t_dot: f64,
    yaw_rel: f64,
    half_length: f64,
    half_width: f64,
    sideslip: f64,
    within_limits: bool,
}

fn wrap_angle(a: f64) -> f64 {
    sim_math::wrap_angle(a)
}

fn snapshot(world: &World) -> Vec<Truth> {
    let track = world.track();
    world
        .vehicles()
        .iter()
        .map(|e| {
            let s = track.wrap_s(e.coord.s);
            let frame = track.frame_at(s);
            let v = e.vehicle.state().velocity;
            let s_dot = v.dot(frame.tangent);
            let t_dot = v.dot(frame.lateral);
            let yaw = e.vehicle.state().yaw();
            let track_tan_yaw = (-frame.tangent.z).atan2(frame.tangent.x);
            let yaw_rel = wrap_angle(yaw - track_tan_yaw);
            let dims = e.vehicle.params().dimensions;
            let speed = e.vehicle.state().forward_speed();
            let sideslip = if speed.abs() < 0.5 {
                0.0
            } else {
                let v_fwd = v.dot(e.vehicle.state().forward());
                let v_right = v.dot(e.vehicle.state().right());
                v_right.atan2(v_fwd.max(1e-3))
            };
            Truth {
                s,
                t: e.coord.t,
                speed,
                s_dot,
                t_dot,
                yaw_rel,
                half_length: dims.length * 0.5,
                half_width: dims.width * 0.5,
                sideslip,
                within_limits: track.is_within_limits(e.coord),
            }
        })
        .collect()
}

#[derive(Default, Clone, Copy)]
struct TypeCounts {
    type1: u64,
    type2: u64,
    type3: u64,
}

#[derive(Clone)]
struct Sample {
    tick: u64,
    ego: usize,
    obj: usize,
    s_obj: f64,
    ratio_s_dot_v_p: f64,
    yaw_line: f64,
    t_dot_line: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HazardType {
    Type1,
    Type2,
    Type3,
}

/// 進入述語が真だった組-tick 1 件（全類型・上限なし）。Q0b 違反判定の入力。
#[derive(Clone, Copy)]
struct Hit {
    tick: u64,
    ego: usize,
    obj: usize,
    ty: HazardType,
    s_obj: f64,
    ratio_s_dot_v_p: f64,
    yaw_line: f64,
    t_dot_line: f64,
}

/// ±`Q0B_EPISODE_TICKS` 以内に `abnormal_ticks`（昇順ソート済み）の要素があるか。
fn has_abnormal_within(abnormal_ticks: &[u64], tick: u64, window: u64) -> bool {
    let lo = tick.saturating_sub(window);
    let hi = tick.saturating_add(window);
    let start = abnormal_ticks.partition_point(|&t| t < lo);
    abnormal_ticks.get(start).is_some_and(|&t| t <= hi)
}

/// TASK-4-7b 実装前の診断（Q0b）。停止条件は「A-1 以降へ着手しない」ことで、
/// A-1〜A-7 が実装された時点（Q0b 裁定 2）で役目を終えている——**着地のゲートでは
/// ない**（TASK-4-7c Step 2 監査対応への裁定・裁定2、2026-09-27）。
///
/// master（C0）でもこの `assert_eq!(violation_total, 0)` は元から赤で、Q0b 裁定 2
/// が既に「合格」として受理した 12 件（obj 17・s≈181〜184）がそのまま残っている。
/// Cβ で 192 件（20 episode）まで増え、F-1 を加えると 82 件（15 episode、
/// すべて s∈[1945.6,1952.6]）に減る——C0/Cβ/Cβ+F-1 = 12/192/82。全件が type2（4-2 の
/// `t_dot_line` 単独）で、type3（4-3）は 0 件。性質（プロファイルより約25%遅い・
/// 線から約17°向きを外す・約5m/sで線を横切る）は Q0b 裁定 2 が受理した類型と同じ。
/// 「F-1 が 4-3 の境界を動かした」という仮説（TASK-4-7c Step 2 監査対応 完了報告に
/// 記載）は**反証済み**——4-3 は無関係で、増加の原因は Cβ である。
/// 唯一新しい点は、Cβ 以降 s≈1946 の一箇所で obj 17 がほぼ毎周（約6060tick毎）に
/// 境界をかすめること（Q0b 裁定 2 の「系統的な縁ではない」という前提がこの地点では
/// 崩れている）。回避は既定で無効なので、この述語は既定ビルドの挙動に影響しない。
/// 回避の既定有効化を裁定する際の証拠として持ち越す。
#[test]
#[ignore = "TASK-4-7b 実装前の診断（Q0b）。停止条件は A-1 着手前に消化済み。\
            master（C0）でも Q0b 裁定2が受理した12件で赤のまま（着地のゲートではない）。\
            `TODO.md`「## TASK-4-7b」B 節 Q0b・TASK-4-7c Step 2 監査対応への裁定・裁定2。"]
fn t_core_task4_7_b2_hazard_census() {
    const LAPS: f64 = 10.0;
    const MAX_TICKS: u64 = 90_000;
    const Q0B_EPISODE_TICKS: u64 = 120;

    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    let envelope = PerformanceEnvelope::from_params(&params());
    let track_length = world.track().length();

    let mut prev_s: Vec<f64> = world.vehicles().iter().map(|e| e.coord.s).collect();
    let mut traveled = [0.0_f64; N_CARS];
    let mut done = [false; N_CARS];
    let mut laps_completed = [0u32; N_CARS];

    // 類型別・周回別（0..=9 + overflow bucket）の真の件数（改訂後の 4-3＝slow_or_off_in 込み）。
    let mut by_lap_type: Vec<TypeCounts> = vec![TypeCounts::default(); LAPS as usize + 1];
    let mut total = TypeCounts::default();
    // 旧 4-3（対象条件なし）が立っていたであろう件数（記録のみ）。
    let mut total_type3_old: u64 = 0;
    let mut samples: Vec<Sample> = Vec::new();
    const SAMPLE_CAP: usize = 200;

    // 進入述語が真だった組-tick 全件（上限なし）。事後の Q0b 違反判定に使う。
    let mut hits: Vec<Hit> = Vec::new();
    // 対象車ごとの「真に異常」だった tick（昇順で push されるので既にソート済み）。
    let mut abnormal_ticks: Vec<Vec<u64>> = vec![Vec::new(); N_CARS];

    let mut tick: u64 = 0;
    while tick < MAX_TICKS && !done.iter().all(|&d| d) {
        world.step_sim_tick();
        tick += 1;

        let vehicles = world.vehicles();
        for (i, e) in vehicles.iter().enumerate() {
            traveled[i] += world.track().signed_delta_s(prev_s[i], e.coord.s);
            prev_s[i] = e.coord.s;
            if traveled[i] >= track_length * LAPS {
                done[i] = true;
            }
            laps_completed[i] = e.laps_completed;
        }

        let truths = snapshot(&world);
        let track = world.track();
        let line = world.racing_line().unwrap();
        let corridor: &Corridor = line.corridor();
        let trajectory: &Trajectory = line.trajectory();
        let speed_profile: &SpeedProfile = line.speed_profile();

        // 各車の a_plan（自車の braking_skill・自車の s での曲率）と、自車位置の v_profile、
        // 真の異常判定を tick ごとに 1 回。
        let mut a_plan = [0.0_f64; N_CARS];
        let mut v_p_self = [0.0_f64; N_CARS];
        for i in 0..N_CARS {
            let model = world.driver(VehicleId(i)).unwrap().model();
            let kappa_self = trajectory.curvature_at(truths[i].s);
            let skill = lerp(0.80, 1.00, model.braking_skill.clamp(0.0, 1.0));
            a_plan[i] = deliverable_brake_decel(
                &envelope,
                truths[i].speed,
                kappa_self,
                model.braking_skill,
                1.0,
            ) * skill
                * BRAKE_PLAN_SAFETY;
            v_p_self[i] = speed_profile.v_at(truths[i].s);

            let stuck = truths[i].s_dot < 0.5 * v_p_self[i];
            let abnormal = truths[i].sideslip.abs() > 0.5 || !truths[i].within_limits || stuck;
            if abnormal {
                abnormal_ticks[i].push(tick);
            }
        }

        for i in 0..N_CARS {
            let ego = &truths[i];
            let v_self = ego.speed;
            let lap_idx = (laps_completed[i] as usize).min(LAPS as usize);
            for j in 0..N_CARS {
                if i == j {
                    continue;
                }
                let obj = &truths[j];
                let gap = track.signed_delta_s(ego.s, obj.s);
                if !(gap > 0.0 && gap <= CORE_FWD_WINDOW_M) {
                    continue;
                }
                let s_obj = track.wrap_s(obj.s);
                let hl_sum = ego.half_length + obj.half_length;
                let (t_r, t_l) = corridor.limit_bounds(s_obj);
                let v_p = v_p_self[j];

                let within_corridor = t_r <= obj.t && obj.t <= t_l;
                let normal = within_corridor && obj.s_dot >= Q3_NORMAL_RATIO * v_p;
                if normal {
                    continue;
                }
                let closing_gate = v_self - obj.s_dot > V_CLOSE_MIN_MPS;
                if !closing_gate {
                    continue;
                }

                let h = trajectory.heading_offset_at(s_obj);
                let yaw_line = wrap_angle(obj.yaw_rel - h);
                let t_dot_line = obj.t_dot - obj.s_dot * h.tan();
                let margin = hl_sum + STOP_BUFFER_M;

                let type1 = obj.s_dot < STOP_RATIO_THRESHOLD * v_p
                    && obj.s_dot < STOP_RATIO_THRESHOLD * v_self;
                let type2 = yaw_line.abs() > YAW_SPIN_THRESHOLD_RAD
                    || t_dot_line.abs() > T_DOT_SPIN_THRESHOLD_MPS;
                let a_needed =
                    (v_self - obj.s_dot).max(0.0).powi(2) / (2.0 * (gap - margin).max(0.1));
                let type3_old_cond = a_needed > CLOSING_SAFETY_FACTOR * a_plan[i];
                // Q0b 裁定: 4-3 の対象条件（進入）。リミット外、または s_dot < STOP_RATIO_THRESHOLD*v_p。
                let slow_or_off_in = !within_corridor || obj.s_dot < STOP_RATIO_THRESHOLD * v_p;
                let type3 = slow_or_off_in && type3_old_cond;

                if !(type1 || type2 || type3 || type3_old_cond) {
                    continue;
                }

                // 横重なり（確定済み経路。現行 src にはオフセット回避が無いので
                // committed offset は常に無=基準線そのもの）。
                let t_plan = trajectory.t_at(s_obj);
                let t_pred = (obj.t + obj.t_dot * gap / v_self.max(1.0)).clamp(t_r, t_l);
                let overlap =
                    (t_plan - t_pred).abs() < ego.half_width + obj.half_width + OVERLAP_MARGIN_M;
                if !overlap {
                    continue;
                }

                // 旧 4-3（対象条件なし）が立っていたであろう件数（記録のみ・overlap 判定は共通）。
                if type3_old_cond {
                    total_type3_old += 1;
                }

                if !(type1 || type2 || type3) {
                    continue;
                }

                let ratio_s_dot_v_p = obj.s_dot / v_p.max(1e-6);

                if type1 {
                    by_lap_type[lap_idx].type1 += 1;
                    total.type1 += 1;
                    hits.push(Hit {
                        tick,
                        ego: i,
                        obj: j,
                        ty: HazardType::Type1,
                        s_obj,
                        ratio_s_dot_v_p,
                        yaw_line,
                        t_dot_line,
                    });
                }
                if type2 {
                    by_lap_type[lap_idx].type2 += 1;
                    total.type2 += 1;
                    hits.push(Hit {
                        tick,
                        ego: i,
                        obj: j,
                        ty: HazardType::Type2,
                        s_obj,
                        ratio_s_dot_v_p,
                        yaw_line,
                        t_dot_line,
                    });
                }
                if type3 {
                    by_lap_type[lap_idx].type3 += 1;
                    total.type3 += 1;
                    hits.push(Hit {
                        tick,
                        ego: i,
                        obj: j,
                        ty: HazardType::Type3,
                        s_obj,
                        ratio_s_dot_v_p,
                        yaw_line,
                        t_dot_line,
                    });
                }

                if samples.len() < SAMPLE_CAP {
                    samples.push(Sample {
                        tick,
                        ego: i,
                        obj: j,
                        s_obj,
                        ratio_s_dot_v_p,
                        yaw_line,
                        t_dot_line,
                    });
                }
            }
        }
    }

    eprintln!(
        "Q0b census: {tick} ticks, total entries (revised 4-3) type1={} type2={} type3={} \
         [old 4-3 (no target condition) would have hit {} pair-ticks]",
        total.type1, total.type2, total.type3, total_type3_old
    );
    for (lap, c) in by_lap_type.iter().enumerate() {
        if c.type1 > 0 || c.type2 > 0 || c.type3 > 0 {
            eprintln!(
                "  lap {lap}: type1={} type2={} type3={}",
                c.type1, c.type2, c.type3
            );
        }
    }
    eprintln!("  sample entries (first {}):", samples.len());
    for s in &samples {
        eprintln!(
            "    tick={} ego={} obj={} s_obj={:.1} s_dot/v_p={:.3} yaw_line={:.3} t_dot_line={:.3}",
            s.tick, s.ego, s.obj, s.s_obj, s.ratio_s_dot_v_p, s.yaw_line, s.t_dot_line
        );
    }

    // Q0b 違反判定（裁定で改訂）: ヒットごとに、対象車の異常 tick が ±Q0B_EPISODE_TICKS 以内に
    // 1 つも無ければ違反。上限なしで数える。
    let mut violation_total: u64 = 0;
    let mut violation_by_type = TypeCounts::default();
    let mut violation_samples: Vec<(Hit, HazardType)> = Vec::new();
    const VIOLATION_SAMPLE_CAP: usize = 200;
    for hit in &hits {
        let ticks = &abnormal_ticks[hit.obj];
        if !has_abnormal_within(ticks, hit.tick, Q0B_EPISODE_TICKS) {
            violation_total += 1;
            match hit.ty {
                HazardType::Type1 => violation_by_type.type1 += 1,
                HazardType::Type2 => violation_by_type.type2 += 1,
                HazardType::Type3 => violation_by_type.type3 += 1,
            }
            if violation_samples.len() < VIOLATION_SAMPLE_CAP {
                violation_samples.push((*hit, hit.ty));
            }
        }
    }

    eprintln!(
        "Q0b STOP CONDITION check (revised): {violation_total} violations found \
         (type1={} type2={} type3={}); {} total entry-true hits scanned",
        violation_by_type.type1,
        violation_by_type.type2,
        violation_by_type.type3,
        hits.len()
    );
    for (h, ty) in &violation_samples {
        let ty_name = match ty {
            HazardType::Type1 => "type1",
            HazardType::Type2 => "type2",
            HazardType::Type3 => "type3",
        };
        eprintln!(
            "  VIOLATION[{ty_name}] tick={} ego={} obj={} s_obj={:.1} s_dot/v_p={:.3} yaw_line={:.3} t_dot_line={:.3}",
            h.tick, h.ego, h.obj, h.s_obj, h.ratio_s_dot_v_p, h.yaw_line, h.t_dot_line
        );
    }

    assert_eq!(
        violation_total, 0,
        "Q0b STOP CONDITION: {violation_total} pair-ticks had a true A-3 entry predicate (revised \
         4-3) for an object car with no truly-abnormal tick (|beta|>0.5, outside limits, or stuck \
         s_dot<0.5*v_profile) within +/-{Q0B_EPISODE_TICKS} ticks. Per contract, do not proceed to \
         A-1 onward — report to Architect."
    );
}
