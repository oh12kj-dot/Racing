//! TASK-4-7b Q0b — B2 非空虚性の実測（src に触る前・停止条件つき診断）。
//!
//! `TODO.md` `## TASK-4-7b` 契約 B 節 Q0b。B2（seed 7・`varied_models(0xB2,24)`・
//! 10 周・静止発進を含む）を**現行 src**（本タスクが `sim-driver`/`sim-core` の
//! src へ触れる前）で走らせ、毎 tick・全ての自車・他車の組（`|Δs| <= 750 m` の
//! 前方候補）について、`## TASK-4-7b` A-3 の**進入**述語（正常走行ガード・
//! 接近ゲート・4-1/4-2/4-3・基準線上の横重なり）を**真値**で評価する。
//!
//! **停止条件**: 進入述語が真なのに、対象車が真値で「異常」
//! （`|beta| > 0.5`・トラックリミット外・あるいはスタック `s_dot < 0.5*v_profile`）
//! でなかった件数が 1 件以上あれば、A-2 以降の実装に着手せず Architect へ返す
//! （しきい値の調整は禁止）。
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

fn world_with_line() -> World {
    let track = track();
    let mut world = World::new(track);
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
    let a_tyre = env.tyre_brake_decel(v, 0.0, mu_s, a_lat).min(env.max_brake_decel);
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

#[test]
#[ignore = "TASK-4-7b Q0b: B2 非空虚性の実測診断（release で約 5 分以内）。\
            `TODO.md`「## TASK-4-7b」B 節 Q0b・停止条件つき。"]
fn t_core_task4_7_b2_hazard_census() {
    const LAPS: f64 = 10.0;
    const MAX_TICKS: u64 = 90_000;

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

    // 類型別・周回別（0..=9 + overflow bucket）の真の件数。
    let mut by_lap_type: Vec<TypeCounts> = vec![TypeCounts::default(); LAPS as usize + 1];
    let mut total = TypeCounts::default();
    let mut violations: Vec<Sample> = Vec::new();
    let mut samples: Vec<Sample> = Vec::new();
    const SAMPLE_CAP: usize = 200;
    const VIOLATION_CAP: usize = 200;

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

        // 各車の a_plan（自車の braking_skill・自車の s での曲率）を tick ごとに 1 回。
        let mut a_plan = [0.0_f64; N_CARS];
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
                let v_p = speed_profile.v_at(s_obj);

                let normal = t_r <= obj.t && obj.t <= t_l && obj.s_dot >= Q3_NORMAL_RATIO * v_p;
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
                let type2 =
                    yaw_line.abs() > YAW_SPIN_THRESHOLD_RAD || t_dot_line.abs() > T_DOT_SPIN_THRESHOLD_MPS;
                let a_needed =
                    (v_self - obj.s_dot).max(0.0).powi(2) / (2.0 * (gap - margin).max(0.1));
                let type3 = a_needed > CLOSING_SAFETY_FACTOR * a_plan[i];

                if !(type1 || type2 || type3) {
                    continue;
                }

                // 横重なり（確定済み経路。現行 src にはオフセット回避が無いので
                // committed offset は常に無=基準線そのもの）。
                let t_plan = trajectory.t_at(s_obj);
                let t_pred = (obj.t + obj.t_dot * gap / v_self.max(1.0)).clamp(t_r, t_l);
                let overlap = (t_plan - t_pred).abs() < ego.half_width + obj.half_width + OVERLAP_MARGIN_M;
                if !overlap {
                    continue;
                }

                if type1 {
                    by_lap_type[lap_idx].type1 += 1;
                    total.type1 += 1;
                }
                if type2 {
                    by_lap_type[lap_idx].type2 += 1;
                    total.type2 += 1;
                }
                if type3 {
                    by_lap_type[lap_idx].type3 += 1;
                    total.type3 += 1;
                }

                if samples.len() < SAMPLE_CAP {
                    samples.push(Sample {
                        tick,
                        ego: i,
                        obj: j,
                        s_obj,
                        ratio_s_dot_v_p: obj.s_dot / v_p.max(1e-6),
                        yaw_line,
                        t_dot_line,
                    });
                }

                let stuck = obj.s_dot < 0.5 * v_p;
                let abnormal = obj.sideslip.abs() > 0.5 || !obj.within_limits || stuck;
                if !abnormal && violations.len() < VIOLATION_CAP {
                    violations.push(Sample {
                        tick,
                        ego: i,
                        obj: j,
                        s_obj,
                        ratio_s_dot_v_p: obj.s_dot / v_p.max(1e-6),
                        yaw_line,
                        t_dot_line,
                    });
                }
            }
        }
    }

    eprintln!(
        "Q0b census: {tick} ticks, total entries type1={} type2={} type3={}",
        total.type1, total.type2, total.type3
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

    eprintln!(
        "Q0b STOP CONDITION check: {} entry-true-but-not-abnormal violations found",
        violations.len()
    );
    for v in &violations {
        eprintln!(
            "  VIOLATION tick={} ego={} obj={} s_obj={:.1} s_dot/v_p={:.3} yaw_line={:.3} t_dot_line={:.3}",
            v.tick, v.ego, v.obj, v.s_obj, v.ratio_s_dot_v_p, v.yaw_line, v.t_dot_line
        );
    }

    assert!(
        violations.is_empty(),
        "Q0b STOP CONDITION: {} pair-ticks had a true A-3 entry predicate for an object car \
         that was NOT actually abnormal (|beta|<=0.5, within limits, s_dot>=0.5*v_profile). \
         Per contract, do not proceed to A-2 — report to Architect.",
        violations.len()
    );
}
