//! 診断専用（TASK-4-7b Q3 B2-4 根本原因調査）。B2 と同一構成（seed 7・
//! `varied_models(0xB2,24)`）を走らせ、tick 7600-8300 の間、car 17/18/19/20/21/22/23
//! の Decision/Plan 状態（`Driver::intent()`/`Driver::plan()`/`Driver::traffic()`。
//! すべて既存の公開 API）を出力する。`src` は一切変更しない。

use sim_core::{
    Corridor, DriverMode, DriverModel, RacingLine, SpeedProfile, Track, Trajectory, VehicleId,
    World,
};
use sim_driver::{OffsetPath, PerceivedCar};
use sim_math::Rng;
use sim_race::{build_grid, GridSpec};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::path::PathBuf;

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

/// Q2 裁定 7 の 5・監査 N-1: `traffic_avoidance_enabled` の既定は `false` になった
/// （TASK-4-7c で F-4-7-12 是正まで）。この診断ファイルの全関数は回避有効の B2 の
/// 事象（(3,4)@13986・(17,18)@36356・車 3 のスピン@13966・D-M3′/D-M4）を追うので、
/// ここで明示的に有効化する。
fn world_with_line() -> World {
    let track = track();
    let mut world = World::new(track);
    world.set_traffic_avoidance_enabled(true);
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

#[test]
#[ignore = "diagnostic: TASK-4-7b Q3 B2-4 root cause trace (post-Opus-fix residual: pair (3,4))"]
fn t_diag_q3_b2_trace_3_4_window() {
    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    const WATCH: [usize; 4] = [2, 3, 4, 6];
    const FROM: u64 = 13000;
    const TO: u64 = 14050;

    for tick in 0..TO {
        world.step_sim_tick();
        if tick < FROM {
            continue;
        }
        for &i in &WATCH {
            let d = world.driver(VehicleId(i)).unwrap();
            let entry = &world.vehicles()[i];
            let intent = d.intent();
            let plan = d.plan();
            let traffic = d.traffic();
            let latch_info: Vec<String> = traffic
                .cars
                .iter()
                .flatten()
                .map(|c| {
                    format!(
                        "id={} ds={:.2} t={:.2} tdot={:.2}",
                        c.id, c.ds, c.t, c.t_dot
                    )
                })
                .collect();
            eprintln!(
                "tick={tick} car={i} s={:.2} t={:.2} mode={:?} avoid={:?} v_target={:.2} t_target={:.2} traffic=[{}]",
                entry.coord.s,
                entry.coord.t,
                intent.mode,
                intent.avoidance,
                plan.v_target,
                plan.t_target,
                latch_info.join(", "),
            );
        }
    }
    let _ = DriverMode::Avoiding; // keep import used regardless of formatting
}

// ============================================================= TASK-4-7b Q3 裁定 2
// D-1〜D-5（`## TASK-4-7b Q3 裁定 2` B 節）。公開 API だけから A-3 の述語を再構成する。
// src には一切触れない。`a_plan` は `pub(crate)` の外にあるので正確には再現できない
// （4-3 の `a_needed` はそのまま出し、`a_plan` との比較は「不明」とする——裁定の指示どおり）。

/// A-3 の定数の複製（`decision.rs` は変更していないので同一値）。
mod a3_consts {
    pub const STOP_RATIO_THRESHOLD: f64 = 0.5;
    pub const Q3_NORMAL_RATIO: f64 = 0.8;
    pub const YAW_SPIN_THRESHOLD_RAD: f64 = 0.5;
    pub const T_DOT_SPIN_THRESHOLD_MPS: f64 = 5.0;
    pub const V_CLOSE_MIN_MPS: f64 = 2.0;
    pub const OVERLAP_MARGIN_M: f64 = 0.3;
    pub const EXIT_OVERLAP_EXTRA_M: f64 = 0.5;
    pub const STOP_BUFFER_M: f64 = 2.0;
    pub const REAR_CLEAR_MARGIN_M: f64 = 10.0;
    pub const EXIT_MARGIN: f64 = 1.2;
}

fn wrap_angle(a: f64) -> f64 {
    sim_math::wrap_angle(a)
}

/// 公開 API から再構成した候補 1 件ぶんの診断値。
struct CandidateRecon {
    id: u32,
    ds: f64,
    t_perceived: f64,
    t_r: f64,
    t_l: f64,
    in_limits_perceived: bool,
    s_dot_perceived: f64,
    v_p: f64,
    yaw_line: f64,
    t_dot_line: f64,
    normal: bool,
    closing_gate: bool,
    e4_1_entry: bool,
    e4_2_yaw: bool,
    e4_2_tdot: bool,
    e4_3_gap_gt_margin: bool,
    e4_3_slow_or_off_in: bool,
    e4_3_a_needed: f64,
    overlap_committed: bool,
    gap: f64,
    t_pred: f64,
    t_plan_committed: f64,
    t_dot: f64,
    // 真値。
    t_true: f64,
    in_limits_true: bool,
    s_dot_true: f64,
}

/// `world.vehicles()[id]` から真値の `t` / `within_limits` / `s_dot` を読む。
fn true_values(world: &World, id: u32, track: &Track) -> (f64, bool, f64) {
    let e = &world.vehicles()[id as usize];
    let s = track.wrap_s(e.coord.s);
    let frame = track.frame_at(s);
    let v = e.vehicle.state().velocity;
    let s_dot = v.dot(frame.tangent);
    (e.coord.t, track.is_within_limits(e.coord), s_dot)
}

/// 前方候補 1 件を A-3 の式で再構成する（`decision.rs::candidate_geom` 相当・
/// `t_pred` は Q3 裁定の改訂式）。`committed` は自車の確定済みオフセット経路
/// （`Driver::plan().offset.map(|po| po.path)`）。
#[allow(clippy::too_many_arguments)]
fn reconstruct_candidate(
    world: &World,
    c: &PerceivedCar,
    self_s: f64,
    v_self: f64,
    ego_half_length: f64,
    ego_half_width: f64,
    track: &Track,
    trajectory: &Trajectory,
    corridor: &Corridor,
    speed_profile: &SpeedProfile,
    committed: Option<OffsetPath>,
) -> CandidateRecon {
    use a3_consts::*;
    let s_obj = track.wrap_s(self_s + c.ds);
    let (t_r, t_l) = corridor.limit_bounds(s_obj);
    let v_p = speed_profile.v_at(s_obj);
    let h = trajectory.heading_offset_at(s_obj);
    let yaw_line = wrap_angle(c.yaw_rel - h);
    let t_dot_line = c.t_dot - c.s_dot * h.tan();
    let in_limits = t_r <= c.t && c.t <= t_l;
    let normal = in_limits && c.s_dot >= Q3_NORMAL_RATIO * v_p;
    let closing_gate = v_self - c.s_dot > V_CLOSE_MIN_MPS;
    let e4_1_entry =
        c.s_dot < STOP_RATIO_THRESHOLD * v_p && c.s_dot < STOP_RATIO_THRESHOLD * v_self;
    let e4_2_yaw = yaw_line.abs() > YAW_SPIN_THRESHOLD_RAD;
    let e4_2_tdot = t_dot_line.abs() > T_DOT_SPIN_THRESHOLD_MPS;
    let hl_sum = ego_half_length + c.half_length;
    let margin = hl_sum + STOP_BUFFER_M;
    let gap = c.ds;
    let e4_3_gap_gt_margin = gap > margin;
    let e4_3_slow_or_off_in = !in_limits || c.s_dot < STOP_RATIO_THRESHOLD * v_p;
    let e4_3_a_needed = (v_self - c.s_dot).max(0.0).powi(2) / (2.0 * (gap - margin).max(0.1));
    // 横重なり（進入・確定済み経路。Q3 裁定の t_pred 改訂式）。
    let t_pred = (c.t + c.t_dot * gap / v_self.max(1.0)).clamp(t_r.min(c.t), t_l.max(c.t));
    let t_plan = trajectory.t_at(s_obj) + committed.map_or(0.0, |p| p.dt(track, s_obj));
    // Q3 裁定 3: 横重なりは c.half_width ではなく w_obj（対象車の向きを考慮した
    // 横方向の半幅）を使う。前回の (3,4) 診断は c.half_width のままだった——今回是正する。
    let w_obj = c.half_length * yaw_line.sin().abs() + c.half_width * yaw_line.cos().abs();
    let overlap_committed = (t_plan - t_pred).abs() < ego_half_width + w_obj + OVERLAP_MARGIN_M;
    let _ = EXIT_MARGIN; // D-3 で使う（この関数では未使用）。
    let _ = EXIT_OVERLAP_EXTRA_M;
    let _ = REAR_CLEAR_MARGIN_M;

    let (t_true, in_limits_true, s_dot_true) = true_values(world, c.id, track);

    CandidateRecon {
        id: c.id,
        ds: c.ds,
        t_perceived: c.t,
        t_r,
        t_l,
        in_limits_perceived: in_limits,
        s_dot_perceived: c.s_dot,
        v_p,
        yaw_line,
        t_dot_line,
        normal,
        closing_gate,
        e4_1_entry,
        e4_2_yaw,
        e4_2_tdot,
        e4_3_gap_gt_margin,
        e4_3_slow_or_off_in,
        e4_3_a_needed,
        overlap_committed,
        gap,
        t_pred,
        t_plan_committed: t_plan,
        t_dot: c.t_dot,
        t_true,
        in_limits_true,
        s_dot_true,
    }
}

/// D-3: 保持述語 3 条件（是正 3 (i)(ii)(iii)）を再構成する。
#[allow(clippy::too_many_arguments)]
fn reconstruct_hold(
    latch_id: u32,
    traffic_cars: &[Option<PerceivedCar>],
    self_s: f64,
    v_self: f64,
    ego_half_length: f64,
    ego_half_width: f64,
    track: &Track,
    trajectory: &Trajectory,
    corridor: &Corridor,
    speed_profile: &SpeedProfile,
    scenario_offset: f64,
) -> String {
    use a3_consts::*;
    let Some(c) = traffic_cars.iter().flatten().find(|c| c.id == latch_id) else {
        return format!("latch id={latch_id} not visible in traffic() at exit tick");
    };
    let s_obj = track.wrap_s(self_s + c.ds);
    let (t_r, t_l) = corridor.limit_bounds(s_obj);
    let v_p = speed_profile.v_at(s_obj);
    let h = trajectory.heading_offset_at(s_obj);
    let yaw_line = wrap_angle(c.yaw_rel - h);
    let t_dot_line = c.t_dot - c.s_dot * h.tan();
    let in_limits = t_r <= c.t && c.t <= t_l;
    let hl_sum = ego_half_length + c.half_length;
    let margin = hl_sum + STOP_BUFFER_M;
    let gap = c.ds;

    // (i) rear_clear_ok
    let rear_clear_ok = track.signed_delta_s(self_s, s_obj) >= -(REAR_CLEAR_MARGIN_M + hl_sum);
    // (ii) 退出版類型。
    let h4_1 = c.s_dot < EXIT_MARGIN * STOP_RATIO_THRESHOLD * v_p;
    let h4_2 = yaw_line.abs() > YAW_SPIN_THRESHOLD_RAD / EXIT_MARGIN
        || t_dot_line.abs() > T_DOT_SPIN_THRESHOLD_MPS / EXIT_MARGIN;
    let slow_or_off_hold = !in_limits || c.s_dot < EXIT_MARGIN * STOP_RATIO_THRESHOLD * v_p;
    let a_needed = (v_self - c.s_dot).max(0.0).powi(2) / (2.0 * (gap - margin).max(0.1));
    let h4_3_gap_gt_margin = gap > margin;
    // (iii) 回避しない経路との横重なり。
    let t_pred = (c.t + c.t_dot * gap / v_self.max(1.0)).clamp(t_r.min(c.t), t_l.max(c.t));
    let t_plan_scenario = trajectory.t_at(s_obj) + scenario_offset;
    let w_obj = c.half_length * yaw_line.sin().abs() + c.half_width * yaw_line.cos().abs();
    let overlap_scenario = (t_plan_scenario - t_pred).abs()
        < ego_half_width + w_obj + OVERLAP_MARGIN_M + EXIT_OVERLAP_EXTRA_M;

    format!(
        "latch id={latch_id} ds={gap:.2} (i)rear_clear_ok={rear_clear_ok} \
         (ii)h4_1={h4_1} h4_2(yaw={:.3},tdot={:.3})={h4_2} h4_3(gap>margin={h4_3_gap_gt_margin},slow_or_off={slow_or_off_hold},a_needed={a_needed:.3},a_plan=unknown) \
         (iii)overlap_scenario={overlap_scenario} (t_plan_scenario={t_plan_scenario:.3} t_pred={t_pred:.3})",
        yaw_line, t_dot_line,
    )
}

/// D-1〜D-5（`## TASK-4-7b Q3 裁定 2`）。組 (3,4)・tick 13986 の接触の根本原因調査。
/// 公開 API のみで A-3 を再構成する。src・定数は一切変更しない。
#[test]
#[ignore = "diagnostic: TASK-4-7b Q3 裁定 2 — D-1..D-5 for pair (3,4) at tick 13986"]
fn t_diag_q3b_d1_d5_pair_3_4() {
    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    const CAR_A: usize = 3;
    const CAR_B: usize = 4;
    const D1_FROM: u64 = 13386;
    const D1_TO: u64 = 13992;
    const CONTACT_TICK: u64 = 13986;
    const D4_WINDOW: u64 = 30;

    let half_length = params().dimensions.length * 0.5;
    let half_width = params().dimensions.width * 0.5;

    // 車 4 の「推定ラッチ対象」を、進入 tick で検出した最小 gap の候補として追跡する。
    let mut estimated_latch: Option<u32> = None;
    let mut prev_mode_b = DriverMode::FreeAir;

    // D-5 の影響フラグ。
    let mut influence_i = false;
    let mut influence_detail: Vec<String> = Vec::new();

    for tick in 0..D1_TO {
        world.step_sim_tick();
        if tick < D1_FROM.min(CONTACT_TICK.saturating_sub(D4_WINDOW)) {
            continue;
        }

        let track = world.track();
        let line = world.racing_line().unwrap();
        let corridor: &Corridor = line.corridor();
        let trajectory: &Trajectory = line.trajectory();
        let speed_profile: &SpeedProfile = line.speed_profile();

        // D-1: 毎 tick、車 3・車 4 の状態を出す（D1_FROM..=D1_TO の範囲だけ）。
        if (D1_FROM..=D1_TO).contains(&tick) {
            for &i in &[CAR_A, CAR_B] {
                let d = world.driver(VehicleId(i)).unwrap();
                let intent = d.intent();
                let plan = d.plan();
                let entry = &world.vehicles()[i];
                let s = track.wrap_s(entry.coord.s);
                let t_ref = trajectory.t_at(s);
                let speed_true = entry.vehicle.state().forward_speed();
                let binding = match intent.avoidance.and_then(|a| a.v_cap) {
                    Some(vc) => plan.v_target.to_bits() == vc.to_bits(),
                    None => false,
                };
                eprintln!(
                    "D1 tick={tick} car={i} mode={:?} avoid={:?} v_target={:.3} t_target={:.3} \
                     t_true={:.3} speed_true={:.3} t_ref={t_ref:.3} binding={binding}",
                    intent.mode,
                    intent.avoidance,
                    plan.v_target,
                    plan.t_target,
                    entry.coord.t,
                    speed_true
                );

                if i == CAR_B {
                    let lt_some = intent.avoidance.and_then(|a| a.lateral_target).is_some();
                    if (D1_FROM..=CONTACT_TICK).contains(&tick) && (binding || lt_some) {
                        influence_i = true;
                        influence_detail.push(format!(
                            "tick={tick} car={i} binding={binding} lateral_target_some={lt_some}"
                        ));
                    }
                }
            }
            // D-5 も car 3 側を見る。
            {
                let d = world.driver(VehicleId(CAR_A)).unwrap();
                let intent = d.intent();
                let plan = d.plan();
                let binding = match intent.avoidance.and_then(|a| a.v_cap) {
                    Some(vc) => plan.v_target.to_bits() == vc.to_bits(),
                    None => false,
                };
                let lt_some = intent.avoidance.and_then(|a| a.lateral_target).is_some();
                if (D1_FROM..=CONTACT_TICK).contains(&tick) && (binding || lt_some) {
                    influence_i = true;
                    influence_detail.push(format!(
                        "tick={tick} car={CAR_A} binding={binding} lateral_target_some={lt_some}"
                    ));
                }
            }
        }

        // D-2 / D-3: 車 4 の Avoiding への出入りを検出する。
        if (D1_FROM..=D1_TO).contains(&tick) {
            let d = world.driver(VehicleId(CAR_B)).unwrap();
            let mode_b = d.intent().mode;
            let entry_b = &world.vehicles()[CAR_B];
            let self_s = track.wrap_s(entry_b.coord.s);
            let v_self = entry_b.vehicle.state().forward_speed();
            let committed = d.plan().offset.map(|po| po.path);

            if mode_b == DriverMode::Avoiding && prev_mode_b != DriverMode::Avoiding {
                // D-2: 進入 tick。前方スロットの各候補を再構成する。
                let traffic = d.traffic();
                eprintln!("D2 tick={tick}: car={CAR_B} enters Avoiding, forward candidates:");
                let mut best: Option<(f64, u32)> = None;
                for c in traffic.cars[..4].iter().flatten() {
                    let r = reconstruct_candidate(
                        &world,
                        c,
                        self_s,
                        v_self,
                        half_length,
                        half_width,
                        track,
                        trajectory,
                        corridor,
                        speed_profile,
                        committed,
                    );
                    eprintln!(
                        "  cand id={} ds={:.2} t_perc={:.2} [t_r={:.2},t_l={:.2}] in_limits_perc={} \
                         s_dot_perc={:.2} v_p={:.2} s_dot/v_p={:.3} yaw_line={:.3} t_dot_line={:.3} \
                         normal={} closing_gate={} e4_1={} e4_2(yaw={},tdot={}) \
                         e4_3(gap>margin={},slow_or_off={},a_needed={:.3},a_plan=unknown) \
                         overlap_committed={} | TRUE t={:.2} in_limits={} s_dot={:.2}",
                        r.id, r.ds, r.t_perceived, r.t_r, r.t_l, r.in_limits_perceived,
                        r.s_dot_perceived, r.v_p, r.s_dot_perceived / r.v_p.max(1e-6), r.yaw_line,
                        r.t_dot_line, r.normal, r.closing_gate, r.e4_1_entry, r.e4_2_yaw,
                        r.e4_2_tdot, r.e4_3_gap_gt_margin, r.e4_3_slow_or_off_in, r.e4_3_a_needed,
                        r.overlap_committed, r.t_true, r.in_limits_true, r.s_dot_true,
                    );
                    let qualifies = !r.normal
                        && r.closing_gate
                        && (r.e4_1_entry || r.e4_2_yaw || r.e4_2_tdot || r.e4_3_gap_gt_margin)
                        && r.overlap_committed;
                    if qualifies {
                        match best {
                            None => best = Some((r.gap, r.id)),
                            Some((bg, bid)) if r.gap < bg || (r.gap == bg && r.id < bid) => {
                                best = Some((r.gap, r.id))
                            }
                            _ => {}
                        }
                    }
                }
                estimated_latch = best.map(|(_, id)| id);
                eprintln!("D2 tick={tick}: estimated latch target = {estimated_latch:?}");
            }

            if mode_b != DriverMode::Avoiding && prev_mode_b == DriverMode::Avoiding {
                // D-3: 退出 tick。直前の推定ラッチ対象について保持述語を再構成する。
                if let Some(latch_id) = estimated_latch {
                    let traffic = d.traffic();
                    let detail = reconstruct_hold(
                        latch_id,
                        &traffic.cars,
                        self_s,
                        v_self,
                        half_length,
                        half_width,
                        track,
                        trajectory,
                        corridor,
                        speed_profile,
                        0.0,
                    );
                    eprintln!("D3 tick={tick}: car={CAR_B} exits Avoiding. {detail}");
                } else {
                    eprintln!(
                        "D3 tick={tick}: car={CAR_B} exits Avoiding, no estimated latch on record"
                    );
                }
            }
            prev_mode_b = mode_b;
        }

        // D-4: 接触 tick の +/- 30 tick。
        if tick.abs_diff(CONTACT_TICK) <= D4_WINDOW {
            for &i in &[CAR_A, CAR_B] {
                let entry = &world.vehicles()[i];
                let s = track.wrap_s(entry.coord.s);
                let t_ref = trajectory.t_at(s);
                let frame = track.frame_at(s);
                let v = entry.vehicle.state().velocity;
                let t_dot_true = v.dot(frame.lateral);
                let track_tan_yaw = (-frame.tangent.z).atan2(frame.tangent.x);
                let yaw_rel_true = wrap_angle(entry.vehicle.state().yaw() - track_tan_yaw);
                eprintln!(
                    "D4 tick={tick} car={i} s={s:.3} t={:.3} t_ref={t_ref:.3} t_dot_true={t_dot_true:.3} yaw_rel_true={yaw_rel_true:.3}",
                    entry.coord.t
                );
            }
            let sa = &world.vehicles()[CAR_A];
            let sb = &world.vehicles()[CAR_B];
            let delta = track.signed_delta_s(sb.coord.s, sa.coord.s); // >0 なら車 3 が車 4 より前
            eprintln!(
                "D4 tick={tick}: signed_delta_s(car4->car3)={delta:.3} ({} is ahead)",
                if delta > 0.0 { "car3" } else { "car4" }
            );
        }
    }

    eprintln!(
        "D5 influence flag I = {influence_i} (details: {} entries)",
        influence_detail.len()
    );
    for line in influence_detail.iter().take(20) {
        eprintln!("D5 detail: {line}");
    }
}

/// D-1..D-5 (post-`## TASK-4-7b Q3 裁定 3` residual). Pair (17,18) at tick 36356.
/// Same reconstruction logic re-pointed at the new clean-contact pair; no new code
/// beyond re-parameterizing (`reconstruct_candidate`/`reconstruct_hold` reused).
/// Public API only. src/constants untouched.
#[test]
#[ignore = "diagnostic: TASK-4-7b Q3 裁定 3 residual — D-1..D-5 for pair (17,18) at tick 36356"]
fn t_diag_q3b_d1_d5_pair_17_18() {
    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    const CAR_A: usize = 17;
    const CAR_B: usize = 18;
    const D1_FROM: u64 = 35756;
    const D1_TO: u64 = 36400;
    const CONTACT_TICK: u64 = 36356;
    const D4_WINDOW: u64 = 30;

    let half_length = params().dimensions.length * 0.5;
    let half_width = params().dimensions.width * 0.5;

    let mut estimated_latch: Option<u32> = None;
    let mut prev_mode_b = DriverMode::FreeAir;
    // decision.rs は `committed_offset` に「前 tick の Plan.offset」を使う
    // （`driver.rs`: `committed_offset: self.last_plan.offset.map(|o| o.path)`）。
    // `Driver::plan()` を今 tick のステップ後に読むと「今 tick の結果」を読んでしまうので、
    // 1 tick 遅らせて追跡する（前回の (3,4) 診断はこの遅延を入れておらず、
    // 今回是正する）。`Driver::new` の初期値は `Plan::zeroed()` なので `None` から始める。
    let mut prev_committed_b: Option<OffsetPath> = None;

    let mut influence_i = false;
    let mut influence_detail: Vec<String> = Vec::new();

    for tick in 0..D1_TO {
        world.step_sim_tick();
        if tick < D1_FROM.min(CONTACT_TICK.saturating_sub(D4_WINDOW)) {
            prev_committed_b = world
                .driver(VehicleId(CAR_B))
                .unwrap()
                .plan()
                .offset
                .map(|po| po.path);
            continue;
        }

        let track = world.track();
        let line = world.racing_line().unwrap();
        let corridor: &Corridor = line.corridor();
        let trajectory: &Trajectory = line.trajectory();
        let speed_profile: &SpeedProfile = line.speed_profile();

        if (D1_FROM..=D1_TO).contains(&tick) {
            for &i in &[CAR_A, CAR_B] {
                let d = world.driver(VehicleId(i)).unwrap();
                let intent = d.intent();
                let plan = d.plan();
                let entry = &world.vehicles()[i];
                let s = track.wrap_s(entry.coord.s);
                let t_ref = trajectory.t_at(s);
                let speed_true = entry.vehicle.state().forward_speed();
                let binding = match intent.avoidance.and_then(|a| a.v_cap) {
                    Some(vc) => plan.v_target.to_bits() == vc.to_bits(),
                    None => false,
                };
                eprintln!(
                    "D1' tick={tick} car={i} mode={:?} avoid={:?} v_target={:.3} t_target={:.3} \
                     t_true={:.3} speed_true={:.3} t_ref={t_ref:.3} binding={binding}",
                    intent.mode,
                    intent.avoidance,
                    plan.v_target,
                    plan.t_target,
                    entry.coord.t,
                    speed_true
                );

                if i == CAR_B {
                    let lt_some = intent.avoidance.and_then(|a| a.lateral_target).is_some();
                    if (D1_FROM..=CONTACT_TICK).contains(&tick) && (binding || lt_some) {
                        influence_i = true;
                        influence_detail.push(format!(
                            "tick={tick} car={i} binding={binding} lateral_target_some={lt_some}"
                        ));
                    }
                }
            }
            {
                let d = world.driver(VehicleId(CAR_A)).unwrap();
                let intent = d.intent();
                let plan = d.plan();
                let binding = match intent.avoidance.and_then(|a| a.v_cap) {
                    Some(vc) => plan.v_target.to_bits() == vc.to_bits(),
                    None => false,
                };
                let lt_some = intent.avoidance.and_then(|a| a.lateral_target).is_some();
                if (D1_FROM..=CONTACT_TICK).contains(&tick) && (binding || lt_some) {
                    influence_i = true;
                    influence_detail.push(format!(
                        "tick={tick} car={CAR_A} binding={binding} lateral_target_some={lt_some}"
                    ));
                }
            }
        }

        if (D1_FROM..=D1_TO).contains(&tick) {
            let d = world.driver(VehicleId(CAR_B)).unwrap();
            let mode_b = d.intent().mode;
            // decision.rs::update は perceived（予見遅延つきの自車状態）を使う。
            // 真値の forward_speed()/coord.s ではなく Driver::perceived() を使う
            // （前回の (3,4) 診断は真値を使っていた——今回は是正する）。
            let perceived_b = d.perceived();
            let self_s = track.wrap_s(perceived_b.s);
            let v_self = perceived_b.speed.max(0.0);
            let committed = prev_committed_b;

            if mode_b == DriverMode::Avoiding && prev_mode_b != DriverMode::Avoiding {
                let traffic = d.traffic();
                eprintln!("D2' tick={tick}: car={CAR_B} enters Avoiding, forward candidates:");
                let mut best: Option<(f64, u32)> = None;
                for c in traffic.cars[..4].iter().flatten() {
                    let r = reconstruct_candidate(
                        &world,
                        c,
                        self_s,
                        v_self,
                        half_length,
                        half_width,
                        track,
                        trajectory,
                        corridor,
                        speed_profile,
                        committed,
                    );
                    eprintln!(
                        "  cand id={} ds={:.2} t_perc={:.2} [t_r={:.2},t_l={:.2}] in_limits_perc={} \
                         s_dot_perc={:.2} v_p={:.2} s_dot/v_p={:.3} yaw_line={:.3} t_dot_line={:.3} \
                         normal={} closing_gate={} e4_1={} e4_2(yaw={},tdot={}) \
                         e4_3(gap>margin={},slow_or_off={},a_needed={:.3},a_plan=unknown) \
                         t_dot={:.3} t_pred={:.3} t_plan_committed={:.3} \
                         overlap_committed={} | TRUE t={:.2} in_limits={} s_dot={:.2}",
                        r.id, r.ds, r.t_perceived, r.t_r, r.t_l, r.in_limits_perceived,
                        r.s_dot_perceived, r.v_p, r.s_dot_perceived / r.v_p.max(1e-6), r.yaw_line,
                        r.t_dot_line, r.normal, r.closing_gate, r.e4_1_entry, r.e4_2_yaw,
                        r.e4_2_tdot, r.e4_3_gap_gt_margin, r.e4_3_slow_or_off_in, r.e4_3_a_needed,
                        r.t_dot, r.t_pred, r.t_plan_committed,
                        r.overlap_committed, r.t_true, r.in_limits_true, r.s_dot_true,
                    );
                    let qualifies = !r.normal
                        && r.closing_gate
                        && (r.e4_1_entry || r.e4_2_yaw || r.e4_2_tdot || r.e4_3_gap_gt_margin)
                        && r.overlap_committed;
                    if qualifies {
                        match best {
                            None => best = Some((r.gap, r.id)),
                            Some((bg, bid)) if r.gap < bg || (r.gap == bg && r.id < bid) => {
                                best = Some((r.gap, r.id))
                            }
                            _ => {}
                        }
                    }
                }
                estimated_latch = best.map(|(_, id)| id);
                eprintln!("D2' tick={tick}: estimated latch target = {estimated_latch:?}");
            }

            if mode_b != DriverMode::Avoiding && prev_mode_b == DriverMode::Avoiding {
                if let Some(latch_id) = estimated_latch {
                    let traffic = d.traffic();
                    let detail = reconstruct_hold(
                        latch_id,
                        &traffic.cars,
                        self_s,
                        v_self,
                        half_length,
                        half_width,
                        track,
                        trajectory,
                        corridor,
                        speed_profile,
                        0.0,
                    );
                    eprintln!("D3' tick={tick}: car={CAR_B} exits Avoiding. {detail}");
                } else {
                    eprintln!(
                        "D3' tick={tick}: car={CAR_B} exits Avoiding, no estimated latch on record"
                    );
                }
            }
            prev_mode_b = mode_b;
        }

        // 次 tick の `committed_offset` 用に今 tick の Plan.offset を保存する。
        prev_committed_b = world
            .driver(VehicleId(CAR_B))
            .unwrap()
            .plan()
            .offset
            .map(|po| po.path);

        if tick.abs_diff(CONTACT_TICK) <= D4_WINDOW {
            for &i in &[CAR_A, CAR_B] {
                let entry = &world.vehicles()[i];
                let s = track.wrap_s(entry.coord.s);
                let t_ref = trajectory.t_at(s);
                let frame = track.frame_at(s);
                let v = entry.vehicle.state().velocity;
                let t_dot_true = v.dot(frame.lateral);
                let track_tan_yaw = (-frame.tangent.z).atan2(frame.tangent.x);
                let yaw_rel_true = wrap_angle(entry.vehicle.state().yaw() - track_tan_yaw);
                eprintln!(
                    "D4' tick={tick} car={i} s={s:.3} t={:.3} t_ref={t_ref:.3} t_dot_true={t_dot_true:.3} yaw_rel_true={yaw_rel_true:.3}",
                    entry.coord.t
                );
            }
            let sa = &world.vehicles()[CAR_A];
            let sb = &world.vehicles()[CAR_B];
            let delta = track.signed_delta_s(sb.coord.s, sa.coord.s);
            eprintln!(
                "D4' tick={tick}: signed_delta_s(car{CAR_B}->car{CAR_A})={delta:.3} ({} is ahead)",
                if delta > 0.0 { "carA" } else { "carB" }
            );
        }
    }

    eprintln!(
        "D5' influence flag I = {influence_i} (details: {} entries)",
        influence_detail.len()
    );
    for line in influence_detail.iter().take(30) {
        eprintln!("D5' detail: {line}");
    }
}

// ============================================================= TASK-4-7b Q2 裁定 5
// D-M1〜D-M3（`## TASK-4-7b Q2 裁定 5` 3.）。B2-4=7 の起点機構（車 3 のスピン・
// tick 13966）を R-1（F-4-7-9 型）/ R-2（F-4-7-2 型）/ R-3 に数値で分類する診断。
// 裁定 5 に限り「これ以上は拡張しない」規則を解除する（裁定の明示指示）。
// 判断・修正はしない。既存の関数は変えない。公開 API のみ。src・定数・
// `grid_spawn.rs` には触れない。B2 と完全に同一構成（seed 7・`varied_models(0xB2,24)`）。

/// D-M1〜D-M3 一括診断。`t_core_grid_b2_ten_laps_…`（B2）と同一構成で 90,000 tick
/// フルレンジを走らせ、車 3（起点候補）・車 4（(3,4) の相手）を毎 tick 追跡し、
/// 参加車の初回スピン・初回コース外を記録する。
#[test]
#[ignore = "diagnostic: TASK-4-7b Q2 裁定 5 — D-M1..D-M3 for B2-4=7 origin (car 3 spin @13966)"]
fn t_diag_q2r5_dm1_dm3_b2_chain() {
    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    const MAX_TICKS: u64 = 90_000;
    const CAR_A: usize = 3; // 裁定 4 の起点候補（スピン @13966）。
    const CAR_B: usize = 4; // (3,4) の相手。
    const DM1_FROM: u64 = 13730;
    const DM1_TO: u64 = 13990;
    const DM2_FROM: u64 = 13840;
    const DM2_TO: u64 = 13990;
    // D-M3 で 7 件のクリーン接触に現れる車（Q2 裁定 5 検証より）。
    const PARTICIPANTS: [usize; 10] = [3, 4, 8, 15, 16, 17, 18, 19, 20, 21];

    let half_length = params().dimensions.length * 0.5;
    let half_width = params().dimensions.width * 0.5;

    let mut last_avoiding_tick: [Option<u64>; N_CARS] = [None; N_CARS];
    let mut first_off_tick: [Option<u64>; N_CARS] = [None; N_CARS];
    let mut avoidance_caused_off: [Option<bool>; N_CARS] = [None; N_CARS];
    let mut first_spin: [Option<(u64, u64)>; N_CARS] = [None; N_CARS];

    // D-M1 の R-1/R-2 分類用（車 3）: (tick, |e|, brake, binding)。
    let mut e_hist: Vec<(u64, f64, f64, bool)> = Vec::new();

    let mut prev_committed_b: Option<OffsetPath> = None;

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let track = world.track();
        let line = world.racing_line().unwrap();
        let corridor: &Corridor = line.corridor();
        let trajectory: &Trajectory = line.trajectory();
        let speed_profile: &SpeedProfile = line.speed_profile();
        let vehicles = world.vehicles();

        // 全車: last_avoiding_tick・first_off_tick（回避が原因かの判定つき）・first_spin。
        // beta / 起点除外規則は grid_spawn.rs（Q3 裁定 4・最終）と同一式。
        for i in 0..N_CARS {
            let d = world.driver(VehicleId(i)).unwrap();
            if d.intent().mode == DriverMode::Avoiding {
                last_avoiding_tick[i] = Some(tick);
            }
            let e = &vehicles[i];
            let within_i = track.is_within_limits(e.coord);
            if !within_i && first_off_tick[i].is_none() {
                first_off_tick[i] = Some(tick);
                avoidance_caused_off[i] =
                    Some(last_avoiding_tick[i].is_some_and(|t| tick.saturating_sub(t) <= 120));
            }
            let speed = e.vehicle.state().forward_speed();
            let beta = if speed.abs() < 0.5 {
                0.0
            } else {
                let v = e.vehicle.state().velocity;
                let v_fwd = v.dot(e.vehicle.state().forward());
                let v_right = v.dot(e.vehicle.state().right());
                v_right.atan2(v_fwd.max(1e-3))
            };
            if within_i && beta.abs() > 0.5 && first_spin[i].is_none() {
                let since = last_avoiding_tick[i].map_or(u64::MAX, |t| tick.saturating_sub(t));
                first_spin[i] = Some((tick, since));
            }
        }

        // D-M1: 車 3 の毎 tick 出力。
        if (DM1_FROM..=DM1_TO).contains(&tick) {
            let d = world.driver(VehicleId(CAR_A)).unwrap();
            let intent = d.intent();
            let plan = d.plan();
            let entry = &vehicles[CAR_A];
            let s = track.wrap_s(entry.coord.s);
            let t_ref = trajectory.t_at(s);
            let t_true = entry.coord.t;
            let e_val = t_true - plan.t_target;
            let speed = entry.vehicle.state().forward_speed();
            let v = entry.vehicle.state().velocity;
            let v_fwd = v.dot(entry.vehicle.state().forward());
            let v_right = v.dot(entry.vehicle.state().right());
            let beta = if speed.abs() < 0.5 {
                0.0
            } else {
                v_right.atan2(v_fwd.max(1e-3))
            };
            let yaw_rate = entry.vehicle.state().angular_velocity.y;
            let a_lat = speed * yaw_rate;
            let curvature = trajectory.curvature_at(s);
            let input = d.last_input();
            let binding = match intent.avoidance.and_then(|a| a.v_cap) {
                Some(vc) => plan.v_target.to_bits() == vc.to_bits(),
                None => false,
            };
            eprintln!(
                "DM1 tick={tick} car={CAR_A} s={s:.2} t={t_true:.3} t_ref={t_ref:.3} \
                 t_target={:.3} e={e_val:.3} speed={speed:.3} beta={beta:.3} yaw_rate={yaw_rate:.3} \
                 a_lat={a_lat:.3} max_lat_accel=unknown(no public accessor) curvature={curvature:.5} \
                 mode={:?} avoid={:?} v_target={:.3} binding={binding} \
                 throttle={:.3} brake={:.3} steer={:.3}",
                plan.t_target,
                intent.mode,
                intent.avoidance,
                plan.v_target,
                input.throttle,
                input.brake,
                input.steer,
            );
            e_hist.push((tick, e_val.abs(), input.brake, binding));
        }

        // D-M2: 車 4 の毎 tick 出力（車 3 に対する A-3 再構成つき。1 tick 遅延の
        // `committed_offset` は `t_diag_q3b_d1_d5_pair_17_18` と同じ規律）。
        if (DM2_FROM..=DM2_TO).contains(&tick) {
            let d = world.driver(VehicleId(CAR_B)).unwrap();
            let intent = d.intent();
            let plan = d.plan();
            let entry = &vehicles[CAR_B];
            let perceived_b = d.perceived();
            let self_s = track.wrap_s(perceived_b.s);
            let v_self = perceived_b.speed.max(0.0);
            let traffic = d.traffic();
            let car_a_perceived = traffic.cars.iter().flatten().find(|c| c.id == CAR_A as u32);
            let recon = car_a_perceived.map(|c| {
                reconstruct_candidate(
                    &world,
                    c,
                    self_s,
                    v_self,
                    half_length,
                    half_width,
                    track,
                    trajectory,
                    corridor,
                    speed_profile,
                    prev_committed_b,
                )
            });
            // Following の前走車 id: `PerceivedGap` に id フィールドは無い（`gap_s`・
            // `relative_speed` のみ）ので公開 API からは読めない。「不明」と明記する。
            eprintln!(
                "DM2 tick={tick} car={CAR_B} mode={:?} avoid={:?} v_target={:.3} t={:.3} \
                 following_leader_id=unknown(PerceivedGap has no id field) car3_visible={} recon=[{}]",
                intent.mode,
                intent.avoidance,
                plan.v_target,
                entry.coord.t,
                car_a_perceived.is_some(),
                recon.as_ref().map_or("n/a".to_string(), |r| format!(
                    "ds={:.2} t_pred={:.3} t_plan_committed={:.3} overlap_committed={} \
                     e4_1={} e4_2(yaw={},tdot={}) e4_3(gap>margin={},slow_or_off={},a_needed={:.3})",
                    r.ds,
                    r.t_pred,
                    r.t_plan_committed,
                    r.overlap_committed,
                    r.e4_1_entry,
                    r.e4_2_yaw,
                    r.e4_2_tdot,
                    r.e4_3_gap_gt_margin,
                    r.e4_3_slow_or_off_in,
                    r.e4_3_a_needed,
                )),
            );
        }
        // decision.rs::update は前 tick の Plan.offset を `committed_offset` として使う
        // （`t_diag_q3b_d1_d5_pair_17_18` と同じ理由で 1 tick 遅らせる）。
        if tick + 1 >= DM2_FROM {
            prev_committed_b = world
                .driver(VehicleId(CAR_B))
                .unwrap()
                .plan()
                .offset
                .map(|po| po.path);
        }
    }

    eprintln!("--- D-M3 summary (participants of the 7 B2-4 clean-contact pairs) ---");
    for &i in &PARTICIPANTS {
        eprintln!(
            "DM3 car={i} first_spin(tick,ticks_since_avoiding)={:?} first_off_tick={:?} \
             avoidance_caused_off={:?}",
            first_spin[i], first_off_tick[i], avoidance_caused_off[i]
        );
    }
    eprintln!("DM3 avoidance-caused off-track, all 24 cars (report only):");
    for i in 0..N_CARS {
        if let (Some(off), Some(caused)) = (first_off_tick[i], avoidance_caused_off[i]) {
            if caused {
                eprintln!("DM3 car={i} first_off_tick={off} avoidance_caused_off=true");
            }
        }
    }

    // R-1/R-2 分類（Q2 裁定 5・4.）: 車 3 の |e| が 1 m 未満から 3 m 以上へ広がる
    // 最初の区間で、brake>=0.45 かつ拘束フラグが真の tick の割合を出す。判断はしない。
    let mut start_idx = None;
    let mut window: Option<(usize, usize)> = None;
    for (idx, &(_, e_abs, _, _)) in e_hist.iter().enumerate() {
        if e_abs < 1.0 && start_idx.is_none() {
            start_idx = Some(idx);
        }
        if e_abs >= 3.0 {
            if let Some(si) = start_idx {
                window = Some((si, idx));
                break;
            }
        }
    }
    match window {
        Some((si, ei)) => {
            let seg = &e_hist[si..=ei];
            let n = seg.len();
            let brake_ge = seg.iter().filter(|&&(_, _, brake, _)| brake >= 0.45).count();
            let binding_true = seg.iter().filter(|&&(_, _, _, b)| b).count();
            eprintln!(
                "DM1 R-classification: window tick {}..={} n={n} brake>=0.45: {brake_ge}/{n} \
                 ({:.1}%) binding_true: {binding_true}/{n} ({:.1}%) \
                 (R-1 threshold: both >=80%; R-2 threshold: brake<0.45 majority)",
                e_hist[si].0,
                e_hist[ei].0,
                100.0 * brake_ge as f64 / n as f64,
                100.0 * binding_true as f64 / n as f64,
            );
        }
        None => {
            eprintln!("DM1 R-classification: |e| 1m->3m window not found in DM1 range {DM1_FROM}..={DM1_TO}");
        }
    }
}

// ============================================================= TASK-4-7b Q2 裁定 6
// D-M3′/D-M4（`## TASK-4-7b Q2 裁定 6` 3./4.）。裁定 6 に限り、裁定 4/5 の
// 「これ以上は拡張しない」を再度解除する（裁定の明示指示）。分類・判断はしない。
// 既存の関数は変えない。公開 API のみ。src・定数・`grid_spawn.rs` には触れない。
// B2 と完全に同一構成（seed 7・`varied_models(0xB2,24)`）。

/// D-M3′/D-M4 一括診断。
///
/// **Q2 裁定 7 の記録（重要な制約）**:
/// - D-M3′ の「K-material」（`a_involved_before_start`/`b_involved_before_start`）は
///   **簡略指標**である。各車の *first-ever* な接触/スピン/コース外だけを追跡し、
///   事前登録の (b)「持続する障害物」（前方 150m のリミット内に既に関与した車がいるか）
///   は実装していない。**分類（K-wreck/K-rear/K-other）には使わない。** 特に
///   (15,16)/(19,20)/(20,21) の `involved_before` は tick 134〜149 の発進時過渡を
///   誤って拾っており信頼できない（裁定 7 で確認済み）。K 述語の正式な実装と判定は
///   TASK-4-7c で行う。
/// - 一方で「窓内の全スピン区間」（`spin_intervals`）は仕様どおりに実装されている。
///   裁定 6 所見 2 の「接触より前のスピンは車 3 だけ」は、この全区間データで**否定・
///   撤回された**（実際には車 6・3・7・13・10・20 が接触前にスピンしていた）。
/// - D-M4 の F-4-7-2 一般性の集計（`candidate_ticks`/`candidate_then_spin_within_30`）は
///   **無効**（裁定 7 所見 4）。除外条件が `Avoiding` とその後 120 tick だけで、
///   コース外で立ち往生した車・リタイア相当の車・既にスピン中の車・事故後の車を
///   除外できておらず、全体 tick の 41.7% が「候補」になるという非現実的な値になった。
///   さらに 30 tick 窓の重なりで件数が水増しされている。この集計は一般性を支持も
///   否定もしない。是正した定義は TASK-4-7c Step 0 (c) で決める。
#[test]
#[ignore = "diagnostic: TASK-4-7b Q2 裁定 6 — D-M3'/D-M4 chain classification and stage1/stage2 evidence"]
fn t_diag_q2r6_dm3p_dm4() {
    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    const MAX_TICKS: u64 = 90_000;
    // 裁定 5 の検証（Architect のプローブ）で確定した B2-4=7 の 7 組・開始 tick。
    const PAIRS: [(usize, usize, u64); 7] = [
        (3, 4, 13982),
        (3, 4, 13998),
        (4, 8, 14309),
        (15, 16, 14756),
        (17, 18, 14906),
        (19, 20, 15163),
        (20, 21, 15185),
    ];
    const SPIN_WINDOW_FROM: u64 = 13900;
    const SPIN_WINDOW_TO: u64 = 15300;

    #[derive(Clone, Copy)]
    struct Car3Sample {
        tick: u64,
        s: f64,
        laps: u32,
        speed: f64,
        v_target: f64,
        brake: f64,
        steer: f64,
        e: f64,
        yaw_rate: f64,
    }
    let mut car3_trace: Vec<Car3Sample> = Vec::new();

    let mut spin_intervals: Vec<Vec<(u64, u64)>> = vec![Vec::new(); N_CARS];
    let mut spin_open: Vec<Option<u64>> = vec![None; N_CARS];
    let mut last_avoiding_tick: [Option<u64>; N_CARS] = [None; N_CARS];
    let mut first_contact_or_spin_tick: [Option<u64>; N_CARS] = [None; N_CARS];
    let mut first_off_tick: [Option<u64>; N_CARS] = [None; N_CARS];

    // F-4-7-2 一般性の材料（D-M4 対照）: 正常走行（非 Avoiding・解除後 120 tick 超）で
    // forward_speed<15・|steer|>=0.8・throttle>=0.5 が同時に成り立った tick 数と、
    // そのうち 30 tick 以内に |beta|>0.5 に至った件数。
    let mut candidate_ticks: u64 = 0;
    let mut candidate_then_spin: u64 = 0;
    let mut pending: Vec<(usize, u64)> = Vec::new(); // (car, candidate_tick)

    // 段 2 出力用（tick 13900〜13966・車 3）。
    let mut stage2_rows: Vec<(u64, f64, f64, f64, f64, f64, f64)> = Vec::new(); // tick,throttle,steer,speed,yaw_rate,beta,a_lat
    let mut throttle_crossed_03 = false;
    let mut throttle_crossed_05 = false;

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let track = world.track();
        let line = world.racing_line().unwrap();
        let trajectory: &Trajectory = line.trajectory();
        let vehicles = world.vehicles();

        // 接触検出はしない（7 組・開始 tick は裁定 5 で確定済み・PAIRS に転記）。
        // ここでは、車ごとの初回接触/スピン関与・初回コース外だけを追跡する
        // （D-M3′ の先行事象 (a)(b) 判定に使う簡略指標）。

        for i in 0..N_CARS {
            let d = world.driver(VehicleId(i)).unwrap();
            let mode_i = d.intent().mode;
            if mode_i == DriverMode::Avoiding {
                last_avoiding_tick[i] = Some(tick);
            }
            let e = &vehicles[i];
            let within_i = track.is_within_limits(e.coord);
            if !within_i && first_off_tick[i].is_none() {
                first_off_tick[i] = Some(tick);
            }
            let speed = e.vehicle.state().forward_speed();
            let v_state = e.vehicle.state();
            let beta = if speed.abs() < 0.5 {
                0.0
            } else {
                let v = v_state.velocity;
                let v_fwd = v.dot(v_state.forward());
                let v_right = v.dot(v_state.right());
                v_right.atan2(v_fwd.max(1e-3))
            };
            let is_spinning = within_i && beta.abs() > 0.5;

            // D-M3′: スピン区間（開始・終了）を [SPIN_WINDOW_FROM, SPIN_WINDOW_TO] で記録。
            if (SPIN_WINDOW_FROM..=SPIN_WINDOW_TO).contains(&tick) {
                match (spin_open[i], is_spinning) {
                    (None, true) => spin_open[i] = Some(tick),
                    (Some(start), false) => {
                        spin_intervals[i].push((start, tick - 1));
                        spin_open[i] = None;
                    }
                    _ => {}
                }
            }

            // 先行事象の簡略指標: 初回にスピンまたはコース外になった tick
            // （接触は PAIRS の開始 tick を直接使うので、ここでは扱わない）。
            if (is_spinning || !within_i) && first_contact_or_spin_tick[i].is_none() {
                first_contact_or_spin_tick[i] = Some(tick);
            }

            // F-4-7-2 一般性材料（D-M4 対照）。
            let recently_avoiding =
                last_avoiding_tick[i].is_some_and(|t| tick.saturating_sub(t) <= 120);
            if mode_i != DriverMode::Avoiding && !recently_avoiding {
                let input = d.last_input();
                if speed < 15.0 && input.steer.abs() >= 0.8 && input.throttle >= 0.5 {
                    candidate_ticks += 1;
                    pending.push((i, tick));
                }
            }
            if beta.abs() > 0.5 {
                let mut j = 0;
                while j < pending.len() {
                    if pending[j].0 == i {
                        candidate_then_spin += 1;
                        pending.remove(j);
                    } else {
                        j += 1;
                    }
                }
            }
        }
        pending.retain(|&(_, t0)| tick.saturating_sub(t0) <= 30);

        // 車 3 の毎 tick トレース（段 1 対照・全走行を通して記録）。
        {
            let d = world.driver(VehicleId(3)).unwrap();
            let plan = d.plan();
            let entry = &vehicles[3];
            let s = track.wrap_s(entry.coord.s);
            let speed = entry.vehicle.state().forward_speed();
            let yaw_rate = entry.vehicle.state().angular_velocity.y;
            let input = d.last_input();
            car3_trace.push(Car3Sample {
                tick,
                s,
                laps: entry.laps_completed,
                speed,
                v_target: plan.v_target,
                brake: input.brake,
                steer: input.steer,
                e: entry.coord.t - plan.t_target,
                yaw_rate,
            });
        }

        // 段 2（13900〜13966・車 3）。
        if (13900..=13966).contains(&tick) {
            let d = world.driver(VehicleId(3)).unwrap();
            let entry = &vehicles[3];
            let speed = entry.vehicle.state().forward_speed();
            let v_state = entry.vehicle.state();
            let yaw_rate = v_state.angular_velocity.y;
            let beta = if speed.abs() < 0.5 {
                0.0
            } else {
                let v = v_state.velocity;
                let v_fwd = v.dot(v_state.forward());
                let v_right = v.dot(v_state.right());
                v_right.atan2(v_fwd.max(1e-3))
            };
            let a_lat = speed * yaw_rate;
            let input = d.last_input();
            stage2_rows.push((tick, input.throttle, input.steer, speed, yaw_rate, beta, a_lat));
            if !throttle_crossed_03 && input.throttle > 0.3 {
                throttle_crossed_03 = true;
                eprintln!(
                    "DM4 stage2 throttle first > 0.3 at tick={tick}: |steer|={:.3} beta={beta:.3} yaw_rate={yaw_rate:.3}",
                    input.steer.abs()
                );
            }
            if !throttle_crossed_05 && input.throttle > 0.5 {
                throttle_crossed_05 = true;
                eprintln!(
                    "DM4 stage2 throttle first > 0.5 at tick={tick}: |steer|={:.3} beta={beta:.3} yaw_rate={yaw_rate:.3}",
                    input.steer.abs()
                );
            }
        }
        let _ = trajectory;
    }

    // --- D-M3′ 出力: 7 組それぞれの先行事象と K 分類材料。 ---
    eprintln!("--- D-M3' pairs ---");
    for &(a, b, start_tick) in &PAIRS {
        let track = world.track();
        let entry_a = &world.vehicles()[a];
        let entry_b = &world.vehicles()[b];
        let sign = track.signed_delta_s(entry_a.coord.s, entry_b.coord.s);
        let (rear, front) = if sign > 0.0 { (a, b) } else { (b, a) };
        eprintln!(
            "DM3' pair=({a},{b}) start_tick={start_tick} rear_car={rear} front_car={front} \
             a_first_contact_or_spin={:?} b_first_contact_or_spin={:?} \
             a_first_off={:?} b_first_off={:?}",
            first_contact_or_spin_tick[a],
            first_contact_or_spin_tick[b],
            first_off_tick[a],
            first_off_tick[b],
        );
        // K 分類材料: 両車とも start_tick より前に (a_first.../b_first...) が
        // 起きていなければ K-wreck の対象外。車3の起点(13966)はこの指標に含まれる。
        let a_involved_before = first_contact_or_spin_tick[a].is_some_and(|t| t < start_tick)
            || first_off_tick[a].is_some_and(|t| t < start_tick);
        let b_involved_before = first_contact_or_spin_tick[b].is_some_and(|t| t < start_tick)
            || first_off_tick[b].is_some_and(|t| t < start_tick);
        eprintln!(
            "DM3' pair=({a},{b}) K-material: a_involved_before_start={a_involved_before} \
             b_involved_before_start={b_involved_before} \
             (K-wreck candidate if either true; K-rear/K-other candidate if both false — \
             judgment left to Architect)"
        );
    }

    // --- D-M3′ スピン区間（全 24 台・窓 [13900,15300]）。 ---
    eprintln!("--- D-M3' spin intervals in [13900,15300] ---");
    for i in 0..N_CARS {
        if !spin_intervals[i].is_empty() {
            eprintln!("DM3' car={i} spin_intervals={:?}", spin_intervals[i]);
        }
    }

    // --- D-M4 段 1: 車 3 の直前周回との対照。 ---
    // インシデント周回（tick 13730〜13990 相当）の s 範囲を車 3 の実トレースから取る。
    let incident_rows: Vec<&Car3Sample> = car3_trace
        .iter()
        .filter(|r| (13730..=13990).contains(&r.tick))
        .collect();
    if let (Some(first), Some(last)) = (incident_rows.first(), incident_rows.last()) {
        let incident_lap = first.laps;
        eprintln!(
            "DM4 stage1: incident lap={incident_lap} s_range=[{:.1},{:.1}]",
            first.s, last.s
        );
        // 直前周回（laps == incident_lap - 1）で同じ s 範囲を通過した行を集める。
        let prev_lap_rows: Vec<&Car3Sample> = car3_trace
            .iter()
            .filter(|r| {
                r.laps + 1 == incident_lap && r.s >= first.s.min(last.s) && r.s <= first.s.max(last.s)
            })
            .collect();
        eprintln!(
            "DM4 stage1: previous-lap rows in same s-range: n={}",
            prev_lap_rows.len()
        );
        if !prev_lap_rows.is_empty() {
            let prev_max_e = prev_lap_rows
                .iter()
                .map(|r| r.e.abs())
                .fold(0.0_f64, f64::max);
            eprintln!("DM4 stage1: previous-lap max|e|={prev_max_e:.3} m (incident lap max|e|~4.5m per 裁定5)");
            // v_target 比較（5m 刻みで最寄りの行を対応付け）。
            const STEP_M: f64 = 5.0;
            let mut below_count = 0usize;
            let mut compared = 0usize;
            let s_lo = first.s.min(last.s);
            let s_hi = first.s.max(last.s);
            let mut s = s_lo;
            while s <= s_hi {
                let inc_row = incident_rows
                    .iter()
                    .min_by(|a, b| (a.s - s).abs().partial_cmp(&(b.s - s).abs()).unwrap());
                let prev_row = prev_lap_rows
                    .iter()
                    .min_by(|a, b| (a.s - s).abs().partial_cmp(&(b.s - s).abs()).unwrap());
                if let (Some(ir), Some(pr)) = (inc_row, prev_row) {
                    compared += 1;
                    if ir.v_target < pr.v_target {
                        below_count += 1;
                    }
                }
                s += STEP_M;
            }
            eprintln!(
                "DM4 stage1: v_target below previous-lap at same s: {below_count}/{compared} \
                 ({:.1}%)",
                100.0 * below_count as f64 / compared.max(1) as f64
            );
        } else {
            eprintln!("DM4 stage1: no previous-lap rows found in this s-range (car may not have completed a prior lap through here, or trace window too narrow)");
        }
    } else {
        eprintln!("DM4 stage1: no car3 trace rows in tick range 13730..=13990 (unexpected)");
    }

    // --- D-M4 段 2: 出力済み（throttle 0.3/0.5 越えの行）。全 tick の生データも出す。 ---
    eprintln!("--- D-M4 stage2 raw (tick,throttle,steer,speed,yaw_rate,beta,a_lat) ---");
    for row in &stage2_rows {
        eprintln!(
            "DM4 stage2 tick={} throttle={:.3} steer={:.3} speed={:.3} yaw_rate={:.3} beta={:.3} a_lat={:.3}",
            row.0, row.1, row.2, row.3, row.4, row.5, row.6
        );
    }

    // --- D-M4 対照（F-4-7-2 の一般性）。 ---
    eprintln!(
        "DM4 F-4-7-2 generality: candidate_ticks(speed<15,|steer|>=0.8,throttle>=0.5,normal-driving)={candidate_ticks} \
         candidate_then_spin_within_30={candidate_then_spin} ({:.2}%)",
        100.0 * candidate_then_spin as f64 / candidate_ticks.max(1) as f64
    );
}

// ============================================================= TASK-4-7c Step 0
// (b)(c)(e)（`## TASK-4-7c` Step 0）。裁定 7 で撤回された「単一の連鎖」ではなく
// F-4-7-12 の一般性そのものを調べる。判断・分類の量化子は Step 0 の事前登録どおり
// 固定する。分類はしない（T-12/T-other の数値を出すだけ）。公開 API のみ。
// src・定数・grid_spawn.rs には触れない。

/// 水平面 OBB（`grid_spawn.rs::ContactObb`/`sat_depth` と同一定義の複製）。
struct Step0Obb {
    c: sim_math::Vec2,
    f: sim_math::Vec2,
    r: sim_math::Vec2,
    hl: f64,
    hw: f64,
}
impl Step0Obb {
    fn from_entry(e: &sim_core::VehicleEntry) -> Self {
        let st = e.vehicle.state();
        let f = (st.orientation * sim_math::Vec3::X)
            .xz()
            .try_normalize()
            .unwrap_or(sim_math::Vec2::X);
        let d = e.vehicle.params().dimensions;
        Step0Obb {
            c: st.position.xz(),
            f,
            r: f.perp(),
            hl: d.length * 0.5,
            hw: d.width * 0.5,
        }
    }
    fn radius(&self, axis: sim_math::Vec2) -> f64 {
        self.f.dot(axis).abs() * self.hl + self.r.dot(axis).abs() * self.hw
    }
}
fn step0_sat_overlap(a: &Step0Obb, b: &Step0Obb) -> bool {
    let delta = b.c - a.c;
    for axis in [a.f, a.r, b.f, b.r] {
        let overlap = a.radius(axis) + b.radius(axis) - delta.dot(axis).abs();
        if overlap <= 0.0 {
            return false;
        }
    }
    true
}

#[derive(Clone, Copy, Default)]
struct Step0Sample {
    brake: f64,
    steer: f64,
    throttle: f64,
    yaw_rate: f64,
    speed: f64,
}

/// (b) の事前登録どおりの分類。
#[derive(Debug, PartialEq, Eq)]
enum T12Class {
    T12,
    TOther,
}

/// (b) 1 件ぶんの数値と分類。
struct SpinOnsetRow {
    car: usize,
    tick: u64,
    mode: sim_core::DriverMode,
    is_avoiding: bool,
    ticks_since_avoiding: Option<u64>,
    longest_run: u32,
    max_throttle_40: f64,
    countersteer_before: bool,
    first_yaw_over_1_steer: Option<f64>,
    steer_rate_20: f64,
    class: T12Class,
}

/// (b)(c)(e) の分類・数値を、`avoidance` 1 通りぶん計算する（90,000 tick 全体）。
/// 戻り値: (b)の行一覧, (c)の(候補car-tick数, 立ち上がりエピソード数, 60tick以内にスピンした件数)。
#[allow(clippy::type_complexity)]
fn run_step0_b_c(avoidance: bool) -> (Vec<SpinOnsetRow>, (u64, u64, u64)) {
    let mut world = world_with_line();
    world.set_traffic_avoidance_enabled(avoidance);
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    const MAX_TICKS: u64 = 90_000;
    const HIST_LEN: usize = 130; // onset-120 まで遡れるだけの余裕。

    let mut hist: Vec<std::collections::VecDeque<Step0Sample>> =
        (0..N_CARS).map(|_| std::collections::VecDeque::with_capacity(HIST_LEN)).collect();
    let mut last_contact_tick: Vec<Option<u64>> = vec![None; N_CARS];
    let mut was_spinning = vec![false; N_CARS];
    let mut last_avoiding_tick: Vec<Option<u64>> = vec![None; N_CARS];
    let mut rows: Vec<SpinOnsetRow> = Vec::new();

    // (c) 事前登録の除外条件用の状態。
    let mut ever_off = vec![false; N_CARS];
    let mut recent_contact_or_spin: Vec<Option<u64>> = vec![None; N_CARS]; // 直前300tick以内
    let mut episode_open = vec![false; N_CARS];
    let mut candidate_car_ticks: u64 = 0;
    let mut episode_count: u64 = 0;
    let mut episode_then_spin: u64 = 0;
    let mut pending_episode: Vec<(usize, u64)> = Vec::new(); // (car, rising_edge_tick)

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let track = world.track();
        let vehicles = world.vehicles();
        let obbs: Vec<Step0Obb> = vehicles.iter().map(Step0Obb::from_entry).collect();

        // 接触検出（全ペア）。
        let mut contacted_now = vec![false; N_CARS];
        for i in 0..N_CARS {
            for j in (i + 1)..N_CARS {
                if step0_sat_overlap(&obbs[i], &obbs[j]) {
                    contacted_now[i] = true;
                    contacted_now[j] = true;
                }
            }
        }

        for i in 0..N_CARS {
            let d = world.driver(sim_core::VehicleId(i)).unwrap();
            let mode_i = d.intent().mode;
            if mode_i == sim_core::DriverMode::Avoiding {
                last_avoiding_tick[i] = Some(tick);
            }
            let e = &vehicles[i];
            let within_i = track.is_within_limits(e.coord);
            if !within_i {
                ever_off[i] = true;
            }
            let st = e.vehicle.state();
            let speed = st.forward_speed();
            let beta = if speed.abs() < 0.5 {
                0.0
            } else {
                let v = st.velocity;
                let v_fwd = v.dot(st.forward());
                let v_right = v.dot(st.right());
                v_right.atan2(v_fwd.max(1e-3))
            };
            let is_spinning = within_i && beta.abs() > 0.5;
            let input = d.last_input();
            let yaw_rate = st.angular_velocity.y;

            if contacted_now[i] {
                last_contact_tick[i] = Some(tick);
            }
            if is_spinning || contacted_now[i] {
                recent_contact_or_spin[i] = Some(tick);
            }

            // --- (b): 接触の無いスピンの立ち上がり。 ---
            if is_spinning && !was_spinning[i] {
                let no_recent_contact = last_contact_tick[i].is_none_or(|t| tick - t > 60);
                if no_recent_contact {
                    let h = &hist[i];
                    // 最長連続 [onset-120, onset) の run（brake>=0.3 && |steer|>=0.5 &&
                    // |speed*yaw_rate| < 2.0）。
                    let mut longest_run = 0u32;
                    let mut cur_run = 0u32;
                    for s in h.iter() {
                        let ok = s.brake >= 0.3
                            && s.steer.abs() >= 0.5
                            && (s.speed * s.yaw_rate).abs() < 2.0;
                        if ok {
                            cur_run += 1;
                            longest_run = longest_run.max(cur_run);
                        } else {
                            cur_run = 0;
                        }
                    }
                    // onset の 40 tick 前から onset までの throttle 最大値。
                    let max_throttle_40 = h
                        .iter()
                        .rev()
                        .take(40)
                        .map(|s| s.throttle)
                        .fold(0.0_f64, f64::max);
                    // onset までにカウンターステア（steer の符号反転）があったか。
                    let mut countersteer_before = false;
                    let mut prev_sign = 0.0_f64;
                    for s in h.iter() {
                        if s.steer.abs() > 0.05 {
                            let sign = s.steer.signum();
                            if prev_sign != 0.0 && sign != prev_sign {
                                countersteer_before = true;
                            }
                            prev_sign = sign;
                        }
                    }
                    // |yaw_rate| が初めて 1.0 を超えた tick の |steer|。
                    let first_yaw_over_1_steer = h
                        .iter()
                        .find(|s| s.yaw_rate.abs() > 1.0)
                        .map(|s| s.steer.abs());
                    // onset 直前 20 tick の steer の変化率（平均 |Δsteer|/tick）。
                    let last20: Vec<f64> = h.iter().rev().take(20).map(|s| s.steer).collect();
                    let steer_rate_20 = if last20.len() >= 2 {
                        let mut sum = 0.0;
                        for w in last20.windows(2) {
                            sum += (w[0] - w[1]).abs();
                        }
                        sum / (last20.len() - 1) as f64
                    } else {
                        0.0
                    };

                    let class = if longest_run >= 20
                        && max_throttle_40 >= 0.5
                        && !countersteer_before
                    {
                        T12Class::T12
                    } else {
                        T12Class::TOther
                    };

                    let ticks_since_avoiding =
                        last_avoiding_tick[i].map(|t| tick.saturating_sub(t));
                    rows.push(SpinOnsetRow {
                        car: i,
                        tick,
                        mode: mode_i,
                        is_avoiding: mode_i == sim_core::DriverMode::Avoiding,
                        ticks_since_avoiding,
                        longest_run,
                        max_throttle_40,
                        countersteer_before,
                        first_yaw_over_1_steer,
                        steer_rate_20,
                        class,
                    });
                }
            }
            was_spinning[i] = is_spinning;

            // --- (c): 是正した一般性の集計。 ---
            let excluded = ever_off[i]
                || !within_i
                || recent_contact_or_spin[i].is_some_and(|t| tick.saturating_sub(t) <= 300)
                || mode_i == sim_core::DriverMode::Avoiding
                || last_avoiding_tick[i].is_some_and(|t| tick.saturating_sub(t) <= 120)
                || speed < 1.0;
            let is_candidate =
                !excluded && speed < 15.0 && input.steer.abs() >= 0.8 && input.throttle >= 0.5;
            if is_candidate {
                if !episode_open[i] {
                    episode_count += 1;
                    pending_episode.push((i, tick));
                }
                candidate_car_ticks += 1;
            }
            episode_open[i] = is_candidate;
            if is_spinning {
                let mut k = 0;
                while k < pending_episode.len() {
                    if pending_episode[k].0 == i {
                        episode_then_spin += 1;
                        pending_episode.remove(k);
                    } else {
                        k += 1;
                    }
                }
            }

            // 履歴バッファへ積む。
            let hq = &mut hist[i];
            if hq.len() == HIST_LEN {
                hq.pop_front();
            }
            hq.push_back(Step0Sample {
                brake: input.brake,
                steer: input.steer,
                throttle: input.throttle,
                yaw_rate,
                speed,
            });
        }
        pending_episode.retain(|&(_, t0)| tick.saturating_sub(t0) <= 60);
    }

    (rows, (candidate_car_ticks, episode_count, episode_then_spin))
}

/// (e) 車 6 の最初のコース外の直前 300 tick（原因の記録のみ）。回避有効の B2 で走らせる。
fn run_step0_e_car6() {
    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xB2, N_CARS);
    spawn_grid_varied(&mut world, &coords, 7, &models);

    const MAX_TICKS: u64 = 90_000;
    const CAR6: usize = 6;
    let mut first_off: Option<u64> = None;
    let mut ring: std::collections::VecDeque<(u64, sim_core::DriverMode, f64, f64, f64, f64)> =
        std::collections::VecDeque::with_capacity(310);

    for tick in 0..MAX_TICKS {
        world.step_sim_tick();
        let track = world.track();
        let d = world.driver(sim_core::VehicleId(CAR6)).unwrap();
        let plan = d.plan();
        let entry = &world.vehicles()[CAR6];
        let within = track.is_within_limits(entry.coord);
        let input = d.last_input();
        if ring.len() == 310 {
            ring.pop_front();
        }
        ring.push_back((
            tick,
            d.intent().mode,
            input.throttle,
            input.brake,
            input.steer,
            entry.coord.t - plan.t_target,
        ));
        if !within && first_off.is_none() {
            first_off = Some(tick);
            break;
        }
    }

    eprintln!("STEP0(e) car=6 first_off={first_off:?}");
    for (tick, mode, throttle, brake, steer, e) in &ring {
        eprintln!(
            "STEP0(e) tick={tick} mode={mode:?} throttle={throttle:.3} brake={brake:.3} steer={steer:.3} e={e:.3}"
        );
    }
}

#[test]
#[ignore = "diagnostic: TASK-4-7c Step 0 (b)(c)(e) — contact-free spin enumeration, corrected generality, car 6 root cause"]
fn t_diag_4_7c_step0_b_c_e() {
    // (b)(c) 回避有効。
    let (rows_on, (cand_on, ep_on, ep_spin_on)) = run_step0_b_c(true);
    eprintln!("--- STEP0(b) contact-free spin onsets (avoidance=on) ---");
    for r in &rows_on {
        eprintln!(
            "STEP0(b) car={} tick={} mode={:?} is_avoiding={} ticks_since_avoiding={:?} \
             longest_run={} max_throttle_40={:.3} countersteer_before={} \
             first_yaw_over_1_steer={:?} steer_rate_20={:.4} class={:?}",
            r.car, r.tick, r.mode, r.is_avoiding, r.ticks_since_avoiding, r.longest_run,
            r.max_throttle_40, r.countersteer_before, r.first_yaw_over_1_steer,
            r.steer_rate_20, r.class,
        );
    }
    let t12_on = rows_on.iter().filter(|r| r.class == T12Class::T12).count();
    eprintln!(
        "STEP0(b) summary (avoidance=on): n={} T-12={} T-other={}",
        rows_on.len(), t12_on, rows_on.len() - t12_on
    );

    // (c) 回避無効（対照）。
    let (_, (cand_off, ep_off, ep_spin_off)) = run_step0_b_c(false);

    eprintln!(
        "STEP0(c) generality (corrected): avoidance=on candidate_car_ticks={cand_on} \
         episodes={ep_on} episodes_then_spin_within_60={ep_spin_on} ({:.2}%)",
        100.0 * ep_spin_on as f64 / ep_on.max(1) as f64
    );
    eprintln!(
        "STEP0(c) generality (corrected): avoidance=off candidate_car_ticks={cand_off} \
         episodes={ep_off} episodes_then_spin_within_60={ep_spin_off} ({:.2}%)",
        100.0 * ep_spin_off as f64 / ep_off.max(1) as f64
    );

    // (e) 車 6。
    run_step0_e_car6();
}

// ============================================================= TASK-4-7c Step 0′
// D-2（`## TASK-4-7c Step 1 裁定 1` Step 0′）。実効の操舵レートの照合。
// 純計算（シミュレーション無し）。src・定数には触れない。

#[test]
#[ignore = "diagnostic: TASK-4-7c Step 0' D-2 — effective steer rate reconciliation"]
fn t_diag_4_7c_step0p_d2() {
    let models = varied_models(0xB2, N_CARS);
    const SIM_DT: f64 = 1.0 / 60.0;
    for (i, m) in models.iter().enumerate() {
        let precision = (0.5 * m.consistency + 0.5 * m.cornering_skill).clamp(0.0, 1.0);
        let max_steer_rate = 2.5 + (6.0 - 2.5) * precision; // lerp(2.5,6.0,precision)
        let tau = 0.10 + (0.04 - 0.10) * precision; // lerp(0.10,0.04,precision)
        let m_step = max_steer_rate * SIM_DT;
        let k = 1.0 - (-SIM_DT / tau).exp();
        let p_hat = m_step * k;
        eprintln!(
            "STEP0D2 car={i} precision={precision:.4} max_steer_rate={max_steer_rate:.4} \
             tau={tau:.4} m={m_step:.4} k={k:.4} p_hat={p_hat:.4}"
        );
    }
}
