//! TASK-4-7b Q4/Q5 — T-RACE-06（接触ロバスト性）/ T-RACE-08（多重衝突からの復帰）。
//!
//! 両方とも「発進時に前列の車を `ControlInput` の上書きで恒久的に停止させる」
//! 同じ構成（`sim-race::RaceControl` の通常のグリッド発進手順に、前列だけ
//! `STATIONARY_HOLD` の恒久上書きを重ねる）から作る。Transform の直接操作は
//! しない（原則 1）。`crates/**/src/**` は無変更（測定・検証専用）。

use sim_math::DetMath;
use sim_core::{
    ControlInput, DriverModel, RacingLine, Track, TrackGround, VehicleEntry, VehicleId, World,
};
use sim_math::{Rng, Vec2, Vec3};
use sim_race::{build_grid, CarSnapshot, GridSpec, RaceConfig, RaceControl, RaceState};
use sim_track::load_track;
use sim_vehicle::{GroundProbe, VehicleParams};
use std::path::PathBuf;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const D_LAT_M: f64 = 2.117;
const N_CARS: usize = 24;
/// 前列で永久に停止させる台数（Q5 の構成値）。コース幅を完全に塞がない台数に
/// 抑える（全幅を塞ぐと Phase 4（追い抜き非実装）では構造的に「再開」が
/// 不可能になり、回避オフセットの効果を検証できなくなるため）。
const STALLED_COUNT: usize = 2;
/// 重力加速度 [m/s²]（吹き飛び判定の許容加速度に使う）。
const G: f64 = 9.81;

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

fn race_config() -> RaceConfig {
    RaceConfig {
        sim_dt: sim_core::SIM_DT,
        countdown_ticks: 120,
        total_laps: 50, // 十分大きく取り Finished へ遷移させない。
        retire_stall_ticks: 3600,
        retire_stall_ds: 0.5,
    }
}

fn race_control_green(world: &World, cfg: RaceConfig) -> RaceControl {
    let reaction_times: Vec<f64> = (0..world.vehicles().len())
        .map(|i| world.driver(VehicleId(i)).unwrap().model().reaction_time)
        .collect();
    let mut rc = RaceControl::new(&reaction_times, cfg);
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    rc
}

/// 1 sim tick 進める。`stalled_count` 台（先頭スロット）は常時 `STATIONARY_HOLD`
/// で上書きし、それ以外は `RaceControl::is_held` に従う（`sim-race` は
/// `ControlInput` を知らないので配線はここで行う・`race_start.rs` と同じ形）。
fn step_race(world: &mut World, rc: &mut RaceControl, stalled_count: usize) {
    let snapshots: Vec<CarSnapshot> = world
        .vehicles()
        .iter()
        .map(|e| CarSnapshot {
            laps: e.laps_completed,
            s: e.coord.s,
        })
        .collect();
    rc.update(world.sim_tick(), &snapshots);

    let overrides: Vec<Option<ControlInput>> = (0..world.vehicles().len())
        .map(|i| {
            if i < stalled_count {
                Some(sim_core::STATIONARY_HOLD)
            } else {
                rc.is_held(i).then_some(sim_core::STATIONARY_HOLD)
            }
        })
        .collect();
    world.step_sim_tick_with_overrides(&overrides);
}

/// 水平面（XZ）上の OBB。`crates/sim-core/src/contact.rs` の `Obb` と同一定義
/// （`grid_spawn.rs::ContactObb` の複製・片方を変えたらもう片方も変えること）。
struct ContactObb {
    c: Vec2,
    f: Vec2,
    r: Vec2,
    hl: f64,
    hw: f64,
}

impl ContactObb {
    fn from_entry(e: &VehicleEntry) -> Self {
        let st = e.vehicle.state();
        let f = (st.orientation * Vec3::X)
            .xz()
            .try_normalize()
            .unwrap_or(Vec2::X);
        let d = e.vehicle.params().dimensions;
        ContactObb {
            c: st.position.xz(),
            f,
            r: f.perp(),
            hl: d.length * 0.5,
            hw: d.width * 0.5,
        }
    }

    fn radius(&self, axis: Vec2) -> f64 {
        self.f.dot(axis).abs() * self.hl + self.r.dot(axis).abs() * self.hw
    }
}

fn sat_depth(a: &ContactObb, b: &ContactObb) -> Option<f64> {
    let delta = b.c - a.c;
    let mut min_overlap = f64::INFINITY;
    for axis in [a.f, a.r, b.f, b.r] {
        let overlap = a.radius(axis) + b.radius(axis) - delta.dot(axis).abs();
        if overlap <= 0.0 {
            return None;
        }
        if overlap < min_overlap {
            min_overlap = overlap;
        }
    }
    Some(min_overlap)
}

struct ActiveEpisode {
    onset_sign: f64,
    onset_closing_speed: f64,
    max_depth: f64,
}

/// Q2 裁定 7: `fling_dy_raw`（旧定義）1 tick ぶんの記録（内訳の報告に使う。ゲートではない）。
#[derive(Clone, Copy)]
struct FlingEvent {
    tick: u64,
    car: usize,
    within_limits: bool,
    abs_t: f64,
    in_contact_episode: bool,
    avoidance_recent: bool,
    stalled: bool,
    surface: sim_track::SurfaceKind,
    /// Acceptance 監査 F-1 (3): 裁定 5 の正式な定義（最初のリミット外が、`Avoiding` 中で
    /// `lateral_target` が `Some`、またはその解除後 120 tick 以内）。代理指標
    /// （`avoidance_recent`）とは別に算出する。
    avoidance_caused_r5: bool,
}

/// Q2 裁定 6（Architect 所見 3）: 貫通の是正条件に使う `min(hw_i, hw_j)`。
fn min_half_width() -> f64 {
    params().dimensions.width * 0.5
}

/// Q2 裁定 6: 地面基準の接地高さ `y_ground`（`sim_core::TrackGround::probe` を
/// 1 本、車の位置から鉛直下方へ引く）。取れなければ `None`（「接地なし」）。
fn y_ground(track: &Track, position: Vec3, hint: Option<f64>) -> Option<f64> {
    let mut ground = TrackGround::new(track);
    if let Some(h) = hint {
        ground.set_hint(h);
    }
    ground.probe(position, f64::INFINITY).map(|hit| hit.point.y)
}

/// 強制接触バーストの周期 [tick]（3 s ごとに 1 台を強制急制動する）。
const BURST_PERIOD_TICKS: u64 = 180;
/// 強制急制動の持続 [tick]（0.25 s）。
const BURST_LEN_TICKS: u64 = 15;

/// Q2 裁定 6: 貫通の是正済み集計（`penetration_raw` は旧定義・記録のみ）。
struct Q4Result {
    episode_count: u64,
    nan_count: u64,
    penetration_raw: u64,
    penetration_count: u64,
    fling_dv_count: u64,
    fling_dy_raw: u64,
    fling_dy_count: u64,
    max_depth_overall: f64,
}

/// TASK-4-7b Q4 — T-RACE-06 のシナリオ本体（Q2 裁定 6 で述語を是正・`avoidance`/`ticks`
/// をパラメータ化。回避有効・108000 tick が本番、回避無効・36000 tick が対照）。
/// `contact.rs` は変更しない（Transform の直接操作もしない・原則 1）。
fn run_q4_scenario(ticks: u64, avoidance: bool, label: &str, race_seed: u64) -> Q4Result {
    let mut world = world_with_line();
    world.set_traffic_avoidance_enabled(avoidance);
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xC6, N_CARS);
    spawn_grid_varied(&mut world, &coords, race_seed, &models);
    let mut rc = race_control_green(&world, race_config());

    let mut active: std::collections::HashMap<(usize, usize), ActiveEpisode> =
        std::collections::HashMap::new();
    let mut episode_count: u64 = 0;
    let mut nan_count: u64 = 0;
    let mut penetration_raw: u64 = 0;
    let mut penetration_count: u64 = 0;
    let mut fling_dv_count: u64 = 0;
    let mut fling_dy_raw: u64 = 0;
    let mut fling_dy_count: u64 = 0;
    let mut max_depth_overall = 0.0_f64;
    let hw = min_half_width();
    let mut prev_pos: Vec<Vec3> = world
        .vehicles()
        .iter()
        .map(|e| e.vehicle.state().position)
        .collect();
    let mut prev_vel: Vec<Vec3> = world
        .vehicles()
        .iter()
        .map(|e| e.vehicle.state().velocity)
        .collect();
    let track0 = world.track();
    let mut prev_y_ground: Vec<Option<f64>> = world
        .vehicles()
        .iter()
        .map(|e| y_ground(track0, e.vehicle.state().position, Some(e.coord.s)))
        .collect();
    let mut last_avoiding_tick: Vec<Option<u64>> = vec![None; N_CARS];
    let mut avoidance_caused_fling_dy: u64 = 0;
    // Q2 裁定 7: `fling_dy_raw`（旧定義）の内訳用の毎イベント記録（報告のみ）。
    let mut fling_events: Vec<FlingEvent> = Vec::new();
    // Acceptance 監査 F-1 (2): 全実行を通した「リミット外にいた car-tick の総数」。
    let mut off_limit_car_ticks_total: u64 = 0;
    // Acceptance 監査 F-1 (3): 裁定 5 の正式な定義用。`Avoiding` 中に `lateral_target=Some`
    // だった直近 tick。
    let mut last_lateral_target_some_tick: Vec<Option<u64>> = vec![None; N_CARS];
    let mut first_off_tick: Vec<Option<u64>> = vec![None; N_CARS];
    let mut avoidance_caused_r5_flag: Vec<Option<bool>> = vec![None; N_CARS];

    for tick in 0..ticks {
        // RaceControl の通常発進手順（is_held）の上に、周期的な強制急制動バーストを
        // 重ねる（原則 1: ControlInput の上書きのみ・Transform は触らない）。
        let snapshots: Vec<CarSnapshot> = world
            .vehicles()
            .iter()
            .map(|e| CarSnapshot {
                laps: e.laps_completed,
                s: e.coord.s,
            })
            .collect();
        rc.update(world.sim_tick(), &snapshots);
        let burst_target = ((tick / BURST_PERIOD_TICKS) % N_CARS as u64) as usize;
        let in_burst = tick % BURST_PERIOD_TICKS < BURST_LEN_TICKS;
        let stalled_now: Vec<bool> = (0..world.vehicles().len())
            .map(|i| rc.is_held(i) || (in_burst && i == burst_target))
            .collect();
        let overrides: Vec<Option<ControlInput>> = (0..world.vehicles().len())
            .map(|i| {
                if rc.is_held(i) {
                    Some(sim_core::STATIONARY_HOLD)
                } else if in_burst && i == burst_target {
                    // クラッチは切る（`STATIONARY_HOLD` と同じ理由: 制動中にエンジン
                    // ブレーキトルクを混ぜず、純粋な制動だけを強制する）。ギアは直前の
                    // AI 出力のギアを保つ（固定ギアだと速度とのミスマッチで非現実的な
                    // 駆動系反力が乗るのを避ける）。
                    let gear = world
                        .driver(VehicleId(i))
                        .map(|d| d.last_input().gear)
                        .unwrap_or(3);
                    Some(ControlInput {
                        steer: 0.0,
                        throttle: 0.0,
                        brake: 1.0,
                        clutch: 1.0,
                        gear,
                        drs: false,
                    })
                } else {
                    None
                }
            })
            .collect();
        world.step_sim_tick_with_overrides(&overrides);

        let vehicles = world.vehicles();

        for i in 0..vehicles.len() {
            if let Some(d) = world.driver(VehicleId(i)) {
                let intent = d.intent();
                if intent.mode == sim_core::DriverMode::Avoiding {
                    last_avoiding_tick[i] = Some(tick);
                    if intent.avoidance.and_then(|a| a.lateral_target).is_some() {
                        last_lateral_target_some_tick[i] = Some(tick);
                    }
                }
            }
            let track = world.track();
            if !track.is_within_limits(vehicles[i].coord) {
                off_limit_car_ticks_total += 1;
                if first_off_tick[i].is_none() {
                    first_off_tick[i] = Some(tick);
                    avoidance_caused_r5_flag[i] = Some(
                        last_lateral_target_some_tick[i]
                            .is_some_and(|lt| tick.saturating_sub(lt) <= 120),
                    );
                }
            }
        }

        // NaN/Inf。
        for (i, e) in vehicles.iter().enumerate() {
            let st = e.vehicle.state();
            let finite = st.position.x.is_finite()
                && st.position.y.is_finite()
                && st.position.z.is_finite()
                && st.velocity.x.is_finite()
                && st.velocity.y.is_finite()
                && st.velocity.z.is_finite();
            if !finite {
                nan_count += 1;
                eprintln!(
                    "TASK-4-7b Q4 NaN/Inf at tick={tick} car={i}: pos={:?} vel={:?}",
                    st.position, st.velocity
                );
            }
        }

        // 鉛直変位（吹き飛び・全車・毎 tick）。Q2 裁定 6: 旧定義（世界座標の y）は
        // `fling_dy_raw` として残す。ゲートの定義は地面基準 `|Δ(y - y_ground)|`
        // に改める（`TrackGround::probe` を車の位置から鉛直下方へ 1 本）。
        {
            let track = world.track();
            for (i, e) in vehicles.iter().enumerate() {
                let dy_raw = (e.vehicle.state().position.y - prev_pos[i].y).abs();
                if dy_raw > 0.10 {
                    fling_dy_raw += 1;
                    fling_events.push(FlingEvent {
                        tick,
                        car: i,
                        within_limits: track.is_within_limits(e.coord),
                        abs_t: e.coord.t.abs(),
                        in_contact_episode: active.keys().any(|&(a, b)| a == i || b == i),
                        avoidance_recent: last_avoiding_tick[i]
                            .is_some_and(|t| tick.saturating_sub(t) <= 120),
                        stalled: stalled_now[i],
                        surface: track.surface_at(e.coord),
                        avoidance_caused_r5: avoidance_caused_r5_flag[i].unwrap_or(false),
                    });
                }
                let yg_now = y_ground(track, e.vehicle.state().position, Some(e.coord.s));
                match (prev_y_ground[i], yg_now) {
                    (Some(prev_g), Some(now_g)) => {
                        let dy_ground = ((e.vehicle.state().position.y - now_g)
                            - (prev_pos[i].y - prev_g))
                            .abs();
                        if dy_ground > 0.10 {
                            fling_dy_count += 1;
                            let within = track.is_within_limits(e.coord);
                            let has_incident = active.keys().any(|&(a, b)| a == i || b == i);
                            let avoidance_recent = last_avoiding_tick[i]
                                .is_some_and(|t| tick.saturating_sub(t) <= 120);
                            if avoidance_recent {
                                avoidance_caused_fling_dy += 1;
                            }
                            // F-4-7-13（Q2 裁定 6）: リミット外 かつ 地面へ追従（延長された
                            // 地面平面上のコース外走行）の記録のみ。
                            let f_4_7_13 = !within;
                            eprintln!(
                                "TASK-4-7b Q4[{label}] fling(dy_ground) at tick={tick} car={i}: \
                                 dy_ground={dy_ground:.4} m dy_raw={dy_raw:.4} m t={:.2} within_limits={within} \
                                 in_contact_episode={has_incident} avoidance_recent={avoidance_recent} \
                                 f_4_7_13={f_4_7_13}",
                                e.coord.t
                            );
                        }
                    }
                    _ => {
                        // 接地が取れない tick は「接地なし」として吹き飛びには数えない。
                    }
                }
                prev_y_ground[i] = yg_now;
            }
        }

        let obbs: Vec<ContactObb> = vehicles.iter().map(ContactObb::from_entry).collect();
        let mut overlapping_now: std::collections::HashSet<(usize, usize)> =
            std::collections::HashSet::new();
        let track = world.track();
        for i in 0..vehicles.len() {
            for j in (i + 1)..vehicles.len() {
                let Some(depth) = sat_depth(&obbs[i], &obbs[j]) else {
                    continue;
                };
                overlapping_now.insert((i, j));
                max_depth_overall = max_depth_overall.max(depth);
                let closing = (vehicles[i].vehicle.state().velocity
                    - vehicles[j].vehicle.state().velocity)
                    .xz()
                    .length();
                let sign = track
                    .signed_delta_s(vehicles[i].coord.s, vehicles[j].coord.s)
                    .signum();
                match active.get_mut(&(i, j)) {
                    Some(ep) => {
                        ep.max_depth = ep.max_depth.max(depth);
                        if sign != 0.0 && ep.onset_sign != 0.0 && sign != ep.onset_sign {
                            penetration_raw += 1;
                            // Q2 裁定 6（所見 3）: 「通り抜け」の深さ条件を加える。入れ替わりが
                            // 起きたエピソードの最大深さが min(hw_i, hw_j) 以上でなければ、
                            // 擦過（通り抜けではない）としてゲートには数えない。
                            let delta = obbs[j].c - obbs[i].c;
                            let lateral_dist_i = delta.dot(obbs[i].r).abs();
                            let heading_diff = obbs[i].f.dot(obbs[j].f).clamp(-1.0, 1.0).dacos();
                            let is_penetration = ep.max_depth >= hw;
                            if is_penetration {
                                penetration_count += 1;
                            }
                            eprintln!(
                                "TASK-4-7b Q4[{label}] penetration_raw at tick={tick} pair=({i},{j}): \
                                 onset_sign={} now_sign={} episode_max_depth={:.4} m hw={hw:.4} m \
                                 lateral_dist_i={lateral_dist_i:.4} m heading_diff={heading_diff:.4} rad \
                                 gate={is_penetration}",
                                ep.onset_sign, sign, ep.max_depth,
                            );
                            ep.onset_sign = sign; // 二重計上を避ける。
                        }
                    }
                    None => {
                        episode_count += 1;
                        active.insert(
                            (i, j),
                            ActiveEpisode {
                                onset_sign: sign,
                                onset_closing_speed: closing,
                                max_depth: depth,
                            },
                        );
                    }
                }
            }
        }
        active.retain(|k, _| overlapping_now.contains(k));

        // 吹き飛び（速度変化・アクティブなエピソードに関与する車だけ）。
        let mut bound: Vec<Option<f64>> = vec![None; vehicles.len()];
        for (&(i, j), ep) in active.iter() {
            let b = ep.onset_closing_speed + 3.0 * G * sim_core::SIM_DT;
            bound[i] = Some(bound[i].map_or(b, |cur: f64| cur.max(b)));
            bound[j] = Some(bound[j].map_or(b, |cur: f64| cur.max(b)));
        }
        for (i, e) in vehicles.iter().enumerate() {
            if let Some(b) = bound[i] {
                let dv = (e.vehicle.state().velocity - prev_vel[i]).length();
                if dv > b {
                    fling_dv_count += 1;
                    eprintln!(
                        "TASK-4-7b Q4 fling(dv) at tick={tick} car={i}: dv={dv:.3} bound={b:.3}"
                    );
                }
            }
        }

        prev_pos = vehicles
            .iter()
            .map(|e| e.vehicle.state().position)
            .collect();
        prev_vel = vehicles
            .iter()
            .map(|e| e.vehicle.state().velocity)
            .collect();
    }

    eprintln!(
        "TASK-4-7b Q4[{label}]: episodes={episode_count} nan={nan_count} \
         penetration_raw={penetration_raw} penetration={penetration_count} \
         fling_dv={fling_dv_count} fling_dy_raw={fling_dy_raw} fling_dy={fling_dy_count} \
         avoidance_caused_fling_dy={avoidance_caused_fling_dy} max_depth={max_depth_overall:.4} m"
    );

    // Q2 裁定 7（裁定 2・必須の報告）: `fling_dy_raw` の内訳を車ごとの連続区間にまとめる。
    // ゲートではない。F-4-7-13（記録）・F-4-7-14（回避が原因の分・候補）の材料。
    {
        struct FlingInterval {
            car: usize,
            start: u64,
            end: u64,
            ticks: u64,
            any_off_limits: bool,
            max_abs_t: f64,
            any_in_contact: bool,
            any_avoidance_recent: bool,
            any_stalled: bool,
            surfaces: Vec<sim_track::SurfaceKind>,
            any_avoidance_caused_r5: bool,
        }
        let mut intervals: Vec<FlingInterval> = Vec::new();
        for ev in &fling_events {
            let extend = intervals
                .last_mut()
                .filter(|iv| iv.car == ev.car && ev.tick == iv.end + 1);
            match extend {
                Some(iv) => {
                    iv.end = ev.tick;
                    iv.ticks += 1;
                    iv.any_off_limits |= !ev.within_limits;
                    iv.max_abs_t = iv.max_abs_t.max(ev.abs_t);
                    iv.any_in_contact |= ev.in_contact_episode;
                    iv.any_avoidance_recent |= ev.avoidance_recent;
                    iv.any_stalled |= ev.stalled;
                    if !iv.surfaces.contains(&ev.surface) {
                        iv.surfaces.push(ev.surface);
                    }
                    iv.any_avoidance_caused_r5 |= ev.avoidance_caused_r5;
                }
                None => intervals.push(FlingInterval {
                    car: ev.car,
                    start: ev.tick,
                    end: ev.tick,
                    ticks: 1,
                    any_off_limits: !ev.within_limits,
                    max_abs_t: ev.abs_t,
                    any_in_contact: ev.in_contact_episode,
                    any_avoidance_recent: ev.avoidance_recent,
                    any_stalled: ev.stalled,
                    surfaces: vec![ev.surface],
                    any_avoidance_caused_r5: ev.avoidance_caused_r5,
                }),
            }
        }
        let off_limits_car_ticks = fling_events.iter().filter(|e| !e.within_limits).count();
        eprintln!(
            "TASK-4-7b Q4[{label}] fling_dy_raw breakdown: {} intervals ({} raw ticks); \
             off-limits car-ticks among raw fling ticks={off_limits_car_ticks}; \
             off-limits car-ticks over the WHOLE run={off_limit_car_ticks_total}",
            intervals.len(),
            fling_events.len()
        );
        if intervals.len() > 50 {
            let mut by_car: std::collections::HashMap<usize, (usize, u64)> =
                std::collections::HashMap::new();
            for iv in &intervals {
                let e = by_car.entry(iv.car).or_insert((0, 0));
                e.0 += 1;
                e.1 += iv.ticks;
            }
            let mut by_car_sorted: Vec<_> = by_car.into_iter().collect();
            by_car_sorted.sort_by_key(|b| std::cmp::Reverse(b.1 .1));
            for (car, (n_intervals, n_ticks)) in &by_car_sorted {
                eprintln!(
                    "TASK-4-7b Q4[{label}] fling_dy_raw by-car car={car}: intervals={n_intervals} ticks={n_ticks}"
                );
            }
            let mut top = intervals;
            top.sort_by_key(|b| std::cmp::Reverse(b.ticks));
            for iv in top.iter().take(20) {
                eprintln!(
                    "TASK-4-7b Q4[{label}] fling_dy_raw top-interval car={} tick=[{},{}] ticks={} \
                     any_off_limits={} max_abs_t={:.2} any_in_contact_episode={} \
                     any_avoidance_recent={} any_stalled={} surfaces={:?} \
                     any_avoidance_caused_r5={}",
                    iv.car,
                    iv.start,
                    iv.end,
                    iv.ticks,
                    iv.any_off_limits,
                    iv.max_abs_t,
                    iv.any_in_contact,
                    iv.any_avoidance_recent,
                    iv.any_stalled,
                    iv.surfaces,
                    iv.any_avoidance_caused_r5,
                );
            }
        } else {
            for iv in &intervals {
                eprintln!(
                    "TASK-4-7b Q4[{label}] fling_dy_raw interval car={} tick=[{},{}] ticks={} \
                     any_off_limits={} max_abs_t={:.2} any_in_contact_episode={} \
                     any_avoidance_recent={} any_stalled={} surfaces={:?} \
                     any_avoidance_caused_r5={}",
                    iv.car,
                    iv.start,
                    iv.end,
                    iv.ticks,
                    iv.any_off_limits,
                    iv.max_abs_t,
                    iv.any_in_contact,
                    iv.any_avoidance_recent,
                    iv.any_stalled,
                    iv.surfaces,
                    iv.any_avoidance_caused_r5,
                );
            }
        }
    }

    Q4Result {
        episode_count,
        nan_count,
        penetration_raw,
        penetration_count,
        fling_dv_count,
        fling_dy_raw,
        fling_dy_count,
        max_depth_overall,
    }
}

/// TASK-4-7b Q4 行 R（Q2 裁定 7）— `contact.rs` の頑健性そのものの回帰。回避は
/// `contact.rs` の挙動に影響しないので、この行だけで construction target（エピソード
/// 100 件以上）を満たせばよい（`avoidance=off`）。
///
/// F-1 の前の記録（`TICKS=36000`・race_seed=11）: 109 件、fling_dy_raw 43、
/// max_depth 0.6581 m（Q3 裁定 2・旧定義）。F-1 の後（TASK-4-7c Step 2）: 同じ
/// `TICKS=36000` でエピソードが 49 件まで減った——後続車が接近速度に運動学的に
/// 反応するようになり、強制急制動バーストへの追突そのものが減ったため
/// （`contact.rs` 自体の頑健性の反証ではない。NaN・貫通・fling_dv・fling_dy は
/// すべて 0 のまま）。
///
/// **`TICKS` を延ばす方針は撤回した**（Architect 監査・Step 2 監査対応への裁定・裁定4）:
/// この試験は決定的（seed 固定）なので `TICKS=108000` で走らせても最初の 36000 tick
/// の内訳は変わらず、実測は [0,36000)=49 件・[36000,108000)=9 件だった（合計 58 件、
/// 事前登録の約 147 件を大きく下回った）。接触は隊列が密な序盤に集中し、後半は
/// 隊列がばらけて追突の機会自体が減る構造だからである。`TICKS` を延ばしても
/// 独立な標本は増えない。
///
/// 代わりに、同じシナリオを独立な `race_seed` 4 本（11・12・13・14。事前登録・
/// 結果を見て追加/変更しない）で走らせ、`episode_count` を合算する
/// （下限 100・シナリオ・下限の意味は不変——独立反復の合算は rule of three の
/// 標本数としてそのまま有効）。`TICKS=36000` に戻す。
///
/// 実測（TASK-4-7c 着地）: race_seed=11 は既知値 49 件と完全一致（決定性確認）。
/// 4 seed 合計 = 223 件（seed 11=49・12=61・13=47・14=66）。
#[test]
#[ignore = "long-running stress test (TASK-4-7b Q4 Row R: contact.rs robustness). Run explicitly and record results."]
fn t_race_06_contact_robustness_row_r_avoidance_off() {
    const TICKS: u64 = 36_000; // TASK-4-7c Step 2 監査対応への裁定（裁定4）: 108000から復元。
    const RACE_SEEDS: [u64; 4] = [11, 12, 13, 14]; // 事前登録・4本合算。

    let mut total_episodes: u64 = 0;
    let mut total_nan: u64 = 0;
    let mut total_penetration: u64 = 0;
    let mut total_fling_dv: u64 = 0;
    let mut total_fling_dy: u64 = 0;

    for &seed in &RACE_SEEDS {
        let r = run_q4_scenario(TICKS, false, "off", seed);
        eprintln!(
            "TASK-4-7b Q4[off] race_seed={seed}: episodes={} max_depth={:.4} m \
             fling_dy_raw={}",
            r.episode_count, r.max_depth_overall, r.fling_dy_raw
        );
        if seed == 11 {
            // 事前登録した決定性の確認: race_seed=11 は単独実行時の既知の値と一致するはず。
            assert_eq!(
                r.episode_count, 49,
                "TASK-4-7b Q4 行 R: race_seed=11 の episode_count が既知値 49 と \
                 一致しない（決定性が崩れている可能性）。停止して Architect へ返すこと。"
            );
        }
        total_episodes += r.episode_count;
        total_nan += r.nan_count;
        total_penetration += r.penetration_count;
        total_fling_dv += r.fling_dv_count;
        total_fling_dy += r.fling_dy_count;
        assert_eq!(
            r.nan_count, 0,
            "TASK-4-7b Q4 行 R (seed={seed}): NaN/Inf detected"
        );
        assert_eq!(
            r.penetration_count, 0,
            "TASK-4-7b Q4 行 R (seed={seed}): penetration detected (post-correction gate; \
             penetration_raw={})",
            r.penetration_raw
        );
        assert_eq!(
            r.fling_dv_count, 0,
            "TASK-4-7b Q4 行 R (seed={seed}): velocity fling detected"
        );
        assert_eq!(
            r.fling_dy_count, 0,
            "TASK-4-7b Q4 行 R (seed={seed}): ground-relative vertical fling detected \
             post-correction (fling_dy_raw={})",
            r.fling_dy_raw
        );
    }

    eprintln!(
        "TASK-4-7b Q4[off] TOTAL over {} seeds: episodes={total_episodes} nan={total_nan} \
         penetration={total_penetration} fling_dv={total_fling_dv} fling_dy={total_fling_dy}",
        RACE_SEEDS.len()
    );
    assert!(
        total_episodes >= 100,
        "TASK-4-7b Q4 行 R: scenario must produce >=100 contact episodes (summed across \
         {} independent race seeds), got {} \
         (this is contact.rs's own robustness sample size — do not relax; report to Architect if it trips)",
        RACE_SEEDS.len(),
        total_episodes
    );
}

/// TASK-4-7b Q4 行 A（Q2 裁定 7）— 回避が作る接触配置でも `contact.rs` が壊れないことの
/// 回帰。エピソード件数そのものは回避の効果（接触頻度の減少）を反映するので、
/// 「100 件以上」ではなく緩い下限（30 件・rule of three で 95% 上限を Q2 の
/// blocked ゲートと同じ 10% 水準にそろえた値）だけを課す（`avoidance=on・TICKS=108000`）。
#[test]
#[ignore = "long-running stress test (TASK-4-7b Q4 Row A: avoidance regression). Run explicitly and record results."]
fn t_race_06_contact_robustness_row_a_avoidance_on() {
    const TICKS: u64 = 108_000; // 1800 s（Q2 裁定 6）。
    let r = run_q4_scenario(TICKS, true, "on", 11);

    assert!(
        r.episode_count >= 30,
        "TASK-4-7b Q4 行 A: scenario must produce >=30 contact episodes even with avoidance \
         reducing contact frequency, got {} (do not relax without Architect ruling)",
        r.episode_count
    );
    assert_eq!(r.nan_count, 0, "TASK-4-7b Q4 行 A: NaN/Inf detected");
    assert_eq!(
        r.penetration_count, 0,
        "TASK-4-7b Q4 行 A: penetration detected (post-correction gate; penetration_raw={})",
        r.penetration_raw
    );
    assert_eq!(
        r.fling_dv_count, 0,
        "TASK-4-7b Q4 行 A: velocity fling detected"
    );
    assert_eq!(
        r.fling_dy_count, 0,
        "TASK-4-7b Q4 行 A: ground-relative vertical fling detected post-correction \
         (fling_dy_raw={}); see fling_dy_raw breakdown for contact-episode/avoidance attribution",
        r.fling_dy_raw
    );
}

/// TASK-4-7b Q5 — T-RACE-08。前列 `STALLED_COUNT` 台を永久停止させ、多重衝突を
/// 起こす。停止させていない全車が、衝突開始から 60 s 以内に 200 m 以上進む
/// （「再開」）か、`RaceControl` の `retire_stall_ticks` で正常にリタイアすること。
#[test]
#[ignore = "long-running stress test (TASK-4-7b Q5). Run explicitly and record results."]
fn t_race_08_multi_collision_recovery() {
    const TICKS: u64 = 9000; // 150 s (onset を検出後 60 s の余裕を残す)
    const RECOVER_TICKS: u64 = 3600; // 60 s
    const RECOVER_DISTANCE_M: f64 = 200.0;

    let mut world = world_with_line();
    // Q2 裁定 7: 既定が無効になったので明示する（本試験は回避有効での多重衝突復帰を測る）。
    world.set_traffic_avoidance_enabled(true);
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xC6, N_CARS);
    spawn_grid_varied(&mut world, &coords, 11, &models);
    let mut rc = race_control_green(&world, race_config());
    let track_len = world.track().length();

    let mut onset_tick: Vec<Option<u64>> = vec![None; N_CARS];
    let mut onset_dist: Vec<f64> = vec![0.0; N_CARS];
    let mut recovered: Vec<bool> = vec![false; N_CARS];

    let total_dist = |e: &VehicleEntry| e.laps_completed as f64 * track_len + e.coord.s;

    for tick in 0..TICKS {
        step_race(&mut world, &mut rc, STALLED_COUNT);
        let vehicles = world.vehicles();
        let obbs: Vec<ContactObb> = vehicles.iter().map(ContactObb::from_entry).collect();

        let mut touched = [false; N_CARS];
        for i in 0..vehicles.len() {
            for j in (i + 1)..vehicles.len() {
                if sat_depth(&obbs[i], &obbs[j]).is_some() {
                    touched[i] = true;
                    touched[j] = true;
                }
            }
        }
        for i in STALLED_COUNT..N_CARS {
            if touched[i] && onset_tick[i].is_none() {
                onset_tick[i] = Some(tick);
                onset_dist[i] = total_dist(&vehicles[i]);
            }
            if let Some(onset) = onset_tick[i] {
                if !recovered[i] && tick.saturating_sub(onset) <= RECOVER_TICKS {
                    let d = total_dist(&vehicles[i]) - onset_dist[i];
                    if d >= RECOVER_DISTANCE_M {
                        recovered[i] = true;
                    }
                }
            }
        }
    }

    let mut retired_non_stalled = 0u64;
    let mut failures: Vec<usize> = Vec::new();
    for i in STALLED_COUNT..N_CARS {
        let ok = match onset_tick[i] {
            None => true, // 一度も衝突に関与しなかった車は対象外。
            Some(_) => recovered[i] || rc.is_retired(i),
        };
        if rc.is_retired(i) {
            retired_non_stalled += 1;
        }
        if !ok {
            failures.push(i);
        }
    }

    eprintln!(
        "TASK-4-7b Q5: stalled={STALLED_COUNT} onset_detected={} recovered={} retired_non_stalled={retired_non_stalled}",
        onset_tick.iter().filter(|o| o.is_some()).count(),
        recovered.iter().filter(|&&r| r).count(),
    );
    if retired_non_stalled > 0 {
        eprintln!(
            "TASK-4-7b Q5 N4: {retired_non_stalled} non-stalled car(s) retired via retire_stall_ticks"
        );
    }

    assert!(
        failures.is_empty(),
        "TASK-4-7b Q5: cars {failures:?} neither resumed (>=200m within 60s) nor retired after a collision"
    );
}

/// 診断専用（TASK-4-7b Q4 切り分け）: 他車がいない単独走行で、瞬間フルロック制動
/// （ペダルレート制限を経由しない `ControlInput` 直接上書き）だけで鉛直変位が
/// 0.10 m/tick を超えるかを見る。接触が原因かどうかを切り分ける。
#[test]
#[ignore = "diagnostic: TASK-4-7b Q4 solo instant-full-brake isolation check"]
fn t_diag_q4_solo_instant_brake_no_contact() {
    let mut world = world_with_line();
    let coords = build_real_grid(&world, N_CARS);
    let models = varied_models(0xC6, N_CARS);
    spawn_grid_varied(&mut world, &coords, 11, &models);
    let mut rc = race_control_green(&world, race_config());

    let mut max_dy = 0.0_f64;
    let mut prev_pos: Vec<f64> = world
        .vehicles()
        .iter()
        .map(|e| e.vehicle.state().position.y)
        .collect();

    for tick in 0..3600u64 {
        let snapshots: Vec<CarSnapshot> = world
            .vehicles()
            .iter()
            .map(|e| CarSnapshot {
                laps: e.laps_completed,
                s: e.coord.s,
            })
            .collect();
        rc.update(world.sim_tick(), &snapshots);
        // car 0 だけを毎 3 秒ごと 0.25 秒間フルロック制動。他車には何もしない
        // （AI で普通に走らせる。car 0 は他車から十分離れたポールなので接触しない）。
        let in_burst = tick % 180 < 15;
        let gear0 = world
            .driver(VehicleId(0))
            .map(|d| d.last_input().gear)
            .unwrap_or(3);
        let overrides: Vec<Option<ControlInput>> = (0..world.vehicles().len())
            .map(|i| {
                if rc.is_held(i) {
                    Some(sim_core::STATIONARY_HOLD)
                } else if in_burst && i == 0 {
                    Some(ControlInput {
                        steer: 0.0,
                        throttle: 0.0,
                        brake: 1.0,
                        clutch: 1.0,
                        gear: gear0,
                        drs: false,
                    })
                } else {
                    None
                }
            })
            .collect();
        world.step_sim_tick_with_overrides(&overrides);

        let y = world.vehicles()[0].vehicle.state().position.y;
        let dy = (y - prev_pos[0]).abs();
        if dy > max_dy {
            max_dy = dy;
            eprintln!("TASK-4-7b Q4 diag: tick={tick} car0 dy={dy:.4} m (new max)");
        }
        prev_pos[0] = y;
    }
    eprintln!(
        "TASK-4-7b Q4 diag: max dy for solo car0 under instant full-lock brake = {max_dy:.4} m"
    );
}
