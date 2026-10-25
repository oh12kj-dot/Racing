//! Test-only diagnostic: is front lock-up from pedal on a reduced-grip kerb sufficient to
//! cause car 5's hairpin departure (Stage C replica, seed 0x5C00_0001)?
//!
//! The test owns the `Driver`s and runs the sim-tick (Driver phase + 4 physics ticks) itself
//! through the public `World::step`, so a pedal filter can be applied on every 240 Hz physics
//! tick while the Driver still runs normally at 60 Hz. Mode `none` must reproduce the stock
//! `World::step_sim_tick` run (checked by `diag_lockrelease_equivalence`).
//!
//! Env: `DIAG_MODE` = none | a | b ; `DIAG_TICKS` (sim ticks, default 162_500);
//! `DIAG_B_FROM` (default 162_200); `DIAG_B_CARS` = "5" | "all"; `DIAG_B_THRESH` (0.15);
//! `DIAG_B_GAIN` (0.7); `DIAG_A_FROM/TO` (162_225/162_330); `DIAG_A_CAP` (0.40);
//! `DIAG_OUT` (default target/diag-lockrelease.txt).
//! Run: `cargo test --release -p sim-core --test diag_car5_lockrelease -- --ignored --nocapture`.

#![allow(
    clippy::needless_range_loop,
    clippy::useless_vec,
    clippy::type_complexity,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::unnecessary_map_or
)] // read-only diagnostic harness; style lints are not worth restructuring it

#[path = "blue_flag_stage_c/identity.rs"]
#[allow(dead_code)]
mod id;

use sim_core::{ControlInput, Driver, DriverModel, RacingLine, VehicleId, World, STATIONARY_HOLD};
use sim_driver::{DriverObservation, NeighbourTruth};
use sim_math::wrap_angle;
use sim_race::{build_grid, CarSnapshot, GridSpec, RaceConfig, RaceControl, RaceState};
use sim_track::{load_track, SurfaceKind};
use sim_vehicle::{AeroWake, VehicleParams};
use std::fmt::Write as _;
use std::path::PathBuf;

const N: usize = id::CARS;

fn params() -> VehicleParams {
    VehicleParams::from_json_str(include_str!(
        "../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("gt_proto_a loads")
}

struct Sim {
    world: World,
    drivers: Vec<Driver>,
    sim_tick: u64,
    rc: RaceControl,
}

fn build() -> Sim {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut world = World::new(track);
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    world.attach_racing_line(line);
    let coords = {
        let track = world.track();
        let line = world.racing_line().unwrap();
        let corridor = line.corridor();
        let trajectory = line.trajectory();
        let p = params();
        let spec = GridSpec {
            n: N,
            car_length: p.dimensions.length,
            car_width: p.dimensions.width,
            d_lat: id::D_LAT_M,
            start_finish_s: track.start_finish_s(),
        };
        build_grid(
            track,
            spec,
            |s| trajectory.t_at(s),
            |s| corridor.white_bounds(s),
        )
        .expect("grid fits")
    };
    let models: Vec<DriverModel> = id::abilities();
    let race = sim_math::Rng::from_seed(id::RACE_SEED);
    let mut drivers = Vec::new();
    for (i, coord) in coords.iter().enumerate() {
        let vid = VehicleId(i);
        let rng = sim_core::rng::driver_rng(&race, vid);
        drivers.push(Driver::new(models[i], &params(), rng).unwrap());
        world.spawn(params(), coord.s, coord.t).unwrap();
    }
    let reaction: Vec<f64> = models.iter().map(|m| m.reaction_time).collect();
    let mut rc = RaceControl::new(
        &reaction,
        RaceConfig {
            sim_dt: sim_core::SIM_DT,
            countdown_ticks: id::COUNTDOWN_TICKS,
            total_laps: id::TOTAL_LAPS,
            retire_stall_ticks: id::RETIRE_STALL_TICKS,
            retire_stall_ds: id::RETIRE_STALL_DS_M,
        },
    );
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    Sim {
        world,
        drivers,
        sim_tick: 0,
        rc,
    }
}

/// Pedal filter: (car, sim_tick, driver cmd, true max front |slip ratio|, speed) -> applied cmd.
type Filter<'a> = &'a dyn Fn(usize, u64, ControlInput, f64, f64) -> ControlInput;

impl Sim {
    fn step(&mut self, filter: Filter) {
        let tick = self.sim_tick;
        let snaps: Vec<CarSnapshot> = self
            .world
            .vehicles()
            .iter()
            .map(|e| CarSnapshot {
                laps: e.laps_completed,
                s: e.coord.s,
            })
            .collect();
        self.rc.update(tick, &snaps);
        let held: Vec<bool> = (0..N).map(|i| self.rc.is_held(i)).collect();

        // Driver phase (mirrors World::step_sim_tick_with_overrides).
        let track = self.world.track();
        let mut neighbours: Vec<NeighbourTruth> = Vec::with_capacity(N);
        for (i, entry) in self.world.vehicles().iter().enumerate() {
            let s = track.wrap_s(entry.coord.s);
            let frame = track.frame_at(s);
            let v = entry.vehicle.state().velocity;
            let dims = entry.vehicle.params().dimensions;
            neighbours.push(NeighbourTruth {
                id: i as u32,
                s,
                t: entry.coord.t,
                speed: entry.vehicle.state().forward_speed(),
                s_dot: v.dot(frame.tangent),
                t_dot: v.dot(frame.lateral),
                yaw_rel: wrap_angle(
                    entry.vehicle.state().yaw() - (-frame.tangent.z).atan2(frame.tangent.x),
                ),
                half_length: dims.length * 0.5,
                half_width: dims.width * 0.5,
            });
        }
        let mut order: Vec<usize> = (0..N).collect();
        order.sort_by(|&a, &b| {
            neighbours[a]
                .s
                .partial_cmp(&neighbours[b].s)
                .unwrap_or(core::cmp::Ordering::Equal)
                .then(a.cmp(&b))
        });
        let line = self.world.racing_line().unwrap();
        let mut inputs: Vec<ControlInput> = Vec::with_capacity(N);
        for i in 0..N {
            if held[i] {
                inputs.push(STATIONARY_HOLD);
                continue;
            }
            let cands = candidates(i, &order, &neighbours, track);
            let entry = &self.world.vehicles()[i];
            let dims = entry.vehicle.params().dimensions;
            let wake = self
                .world
                .aero_wake(VehicleId(i))
                .unwrap_or(AeroWake::NEUTRAL);
            let obs = DriverObservation {
                sim_tick: tick,
                blue_flag: None,
                track,
                corridor: line.corridor(),
                trajectory: line.trajectory(),
                speed_profile: line.speed_profile(),
                state: entry.vehicle.state(),
                coord: entry.coord,
                neighbours: &neighbours,
                ego_id: i as u32,
                race_car_count: N as u32,
                target_offset_m: 0.0,
                traffic_candidates: &cands,
                ego_half_length: dims.length * 0.5,
                ego_half_width: dims.width * 0.5,
                own_aero_wake: wake,
                laps_completed: &[],
            };
            inputs.push(self.drivers[i].update(&obs));
        }

        // Physics phase with per-physics-tick filter.
        let mut applied = inputs.clone();
        for _ in 0..sim_driver::PHYSICS_TICKS_PER_SIM_TICK {
            for i in 0..N {
                if held[i] {
                    continue;
                }
                let st = self.world.vehicles()[i].vehicle.state();
                let slip = st.wheels[0]
                    .slip_ratio
                    .abs()
                    .max(st.wheels[1].slip_ratio.abs());
                applied[i] = filter(i, tick, inputs[i], slip, st.forward_speed());
            }
            self.world.step(&applied);
        }
        self.sim_tick += 1;
    }
}

fn candidates(
    i: usize,
    order: &[usize],
    nb: &[NeighbourTruth],
    track: &sim_track::Track,
) -> Vec<NeighbourTruth> {
    let mut out = Vec::new();
    let n = order.len();
    let pos = order.iter().position(|&x| x == i).unwrap();
    let s_i = nb[i].s;
    let (mut p, mut steps, mut cnt) = (pos, 0usize, 0usize);
    while steps < n - 1 && cnt < 12 {
        p = (p + 1) % n;
        steps += 1;
        let j = order[p];
        if j == i {
            continue;
        }
        let ds = track.signed_delta_s(s_i, nb[j].s);
        if !(0.0..=750.0).contains(&ds) {
            break;
        }
        out.push(nb[j]);
        cnt += 1;
    }
    let (mut p, mut steps, mut cnt) = (pos, 0usize, 0usize);
    while steps < n - 1 && cnt < 4 {
        p = (p + n - 1) % n;
        steps += 1;
        let j = order[p];
        if j == i {
            continue;
        }
        let ds = track.signed_delta_s(s_i, nb[j].s);
        if !(-50.0..0.0).contains(&ds) {
            break;
        }
        out.push(nb[j]);
        cnt += 1;
    }
    out
}

fn env_u64(k: &str, d: u64) -> u64 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
}
fn env_f64(k: &str, d: f64) -> f64 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
}

fn obb_overlap(a: &sim_core::VehicleEntry, b: &sim_core::VehicleEntry) -> bool {
    let (sa, sb) = (a.vehicle.state(), b.vehicle.state());
    let d = sb.position - sa.position;
    let (da, db) = (a.vehicle.params().dimensions, b.vehicle.params().dimensions);
    if (d.x * d.x + d.z * d.z).sqrt() > da.length + db.length {
        return false;
    }
    let axes = |yaw: f64| ((yaw.cos(), -yaw.sin()), (-yaw.sin(), -yaw.cos()));
    let (fa, la) = axes(sa.yaw());
    let (fb, lb) = axes(sb.yaw());
    let ext = |dim: &sim_vehicle::Dimensions, ax: (f64, f64), f: (f64, f64), l: (f64, f64)| {
        let pf = (ax.0 * f.0 + ax.1 * f.1).abs() * dim.length * 0.5;
        let pl = (ax.0 * l.0 + ax.1 * l.1).abs() * dim.width * 0.5;
        pf + pl
    };
    for ax in [fa, la, fb, lb] {
        let dist = (d.x * ax.0 + d.z * ax.1).abs();
        if dist > ext(&da, ax, fa, la) + ext(&db, ax, fb, lb) {
            return false;
        }
    }
    true
}

#[test]
#[ignore]
fn diag_lockrelease() {
    let mode = std::env::var("DIAG_MODE").unwrap_or_else(|_| "none".into());
    let ticks = env_u64("DIAG_TICKS", 162_500);
    let b_from = env_u64("DIAG_B_FROM", 162_200);
    let b_all = std::env::var("DIAG_B_CARS")
        .map(|v| v == "all")
        .unwrap_or(false);
    let b_thr = env_f64("DIAG_B_THRESH", 0.15);
    let b_gain = env_f64("DIAG_B_GAIN", 0.7);
    let a_from = env_u64("DIAG_A_FROM", 162_225);
    let a_to = env_u64("DIAG_A_TO", 162_330);
    let a_cap = env_f64("DIAG_A_CAP", 0.40);
    let out_path =
        std::env::var("DIAG_OUT").unwrap_or_else(|_| "target/diag-lockrelease.txt".into());
    let focus = env_u64("DIAG_FOCUS", 5) as usize;

    let filter = |car: usize, tick: u64, cmd: ControlInput, slip: f64, v: f64| -> ControlInput {
        let mut c = cmd;
        match mode.as_str() {
            "a" if car == 5 && (a_from..=a_to).contains(&tick) => c.brake = cmd.brake.min(a_cap),
            "b" if (b_all || car == 5) && tick >= b_from && v > 8.0 && slip > b_thr => {
                c.brake = cmd.brake * b_gain
            }
            _ => {}
        }
        c
    };

    let mut sim = build();
    let mut out = String::new();
    let mut prev_s = vec![0.0f64; N];
    let mut locked = vec![[false; 4]; N];
    let mut lock_front = 0u32;
    let mut lock_rear = 0u32;
    let mut lock_per_car = vec![0u32; N];
    let mut off_state = vec![false; N];
    let mut excursions = 0u32;
    let mut exc_per_car = vec![0u32; N];
    let mut contact_state = vec![false; N * N];
    let mut contacts = 0u32;
    let mut last_laps = vec![0u32; N];
    let mut last_lap_tick = vec![0u64; N];
    let mut laps: Vec<Vec<f64>> = vec![Vec::new(); N];
    // focus-car window stats
    let (w0, w1) = (162_100u64, 162_500u64);
    let mut min_slip = [0.0f64; 4];
    let mut out_limits = false;
    let mut first_brake: Option<(u64, f64, f64)> = None;
    let mut max_abs_t = 0.0f64;

    for _ in 0..ticks {
        let tick = sim.sim_tick;
        sim.step(&filter);
        let tk = sim.sim_tick;
        let world = &sim.world;
        let track = world.track();
        for i in 0..N {
            let e = &world.vehicles()[i];
            let st = e.vehicle.state();
            // locks
            for k in 0..4 {
                let lk = st.wheels[k].slip_ratio < -0.9 && st.forward_speed() > 8.0;
                if lk && !locked[i][k] {
                    if k < 2 {
                        lock_front += 1;
                    } else {
                        lock_rear += 1;
                    }
                    lock_per_car[i] += 1;
                }
                locked[i][k] = lk;
            }
            // excursions: any wheel contact on grass/gravel
            let mut off = false;
            if e.coord.t.abs() > 4.0 {
                for wi in sim_vehicle::WheelIndex::ALL.iter() {
                    let (center, _) = e.vehicle.wheel_world_transform(*wi);
                    let contact = center - st.up() * e.vehicle.params().tyre_radius(*wi);
                    let c = track.world_to_track(contact, Some(e.coord.s));
                    if matches!(
                        track.surface_at(c),
                        SurfaceKind::Grass | SurfaceKind::Gravel
                    ) {
                        off = true;
                    }
                }
            }
            if off && !off_state[i] {
                excursions += 1;
                exc_per_car[i] += 1;
            }
            off_state[i] = off;
            // laps
            if e.laps_completed != last_laps[i] {
                if last_laps[i] >= 1 {
                    laps[i].push((tk - last_lap_tick[i]) as f64 * sim_core::SIM_DT);
                }
                last_laps[i] = e.laps_completed;
                last_lap_tick[i] = tk;
            }
            for j in (i + 1)..N {
                let ov = obb_overlap(e, &world.vehicles()[j]);
                if ov && !contact_state[i * N + j] {
                    contacts += 1;
                }
                contact_state[i * N + j] = ov;
            }
        }
        // focus car window
        if tk >= w0 && tk <= w1 {
            let e = &world.vehicles()[focus];
            let st = e.vehicle.state();
            let s = e.coord.s;
            for k in 0..4 {
                if s > 3000.0 && s < 3400.0 {
                    min_slip[k] = min_slip[k].min(st.wheels[k].slip_ratio);
                }
            }
            if s > 3100.0 && s < 3400.0 {
                max_abs_t = max_abs_t.max(e.coord.t.abs());
                if !track.is_within_limits(e.coord) {
                    out_limits = true;
                }
            }
            if first_brake.is_none() && s > 3000.0 && s < 3400.0 && st.last_input.brake > 0.1 {
                first_brake = Some((tk, s, st.forward_speed()));
            }
            let tty = {
                let f = track.frame_at(s);
                (-f.tangent.z).atan2(f.tangent.x)
            };
            for chk in [3150.0, 3200.0, 3240.0, 3270.0, 3290.0, 3310.0, 3330.0] {
                if prev_s[focus] < chk && s >= chk {
                    let _ = writeln!(
                        out,
                        "S car {focus} tick {tk} at {chk} t={:.2} v={:.2} yaw_rel={:.3} yawrate={:.3} steer={:.3} brk={:.2} slipFL={:.3} slipFR={:.3} grip FL={:.2} FR={:.2}",
                        e.coord.t, st.forward_speed(), wrap_angle(st.yaw() - tty), st.angular_velocity.y,
                        st.last_input.steer, st.last_input.brake, st.wheels[0].slip_ratio, st.wheels[1].slip_ratio,
                        st.wheels[0].grip_usage, st.wheels[1].grip_usage
                    );
                }
            }
        }
        for i in 0..N {
            prev_s[i] = world.vehicles()[i].coord.s;
        }
        let _ = tick;
    }

    let mean = |v: &[f64], n: usize| -> f64 {
        let k = v.len().min(n);
        if k == 0 {
            f64::NAN
        } else {
            v[..k].iter().sum::<f64>() / k as f64
        }
    };
    let all: Vec<f64> = laps.iter().flatten().copied().collect();
    let _ = writeln!(out, "RESULT mode={mode} ticks={ticks} focus={focus}");
    let _ = writeln!(
        out,
        "window[{w0},{w1}] car{focus} min slip (s 3000..3400) FL={:.3} FR={:.3} RL={:.3} RR={:.3} out_of_limits(3100..3400)={out_limits} max|t|={:.1} first_brake(tick,s,v)={:?}",
        min_slip[0], min_slip[1], min_slip[2], min_slip[3], max_abs_t, first_brake
    );
    let _ = writeln!(
        out,
        "TOTALS locks front={lock_front} rear={lock_rear} excursions(grass/gravel onsets)={excursions} contacts(OBB onsets)={contacts} laps_total={}",
        all.len()
    );
    for c in [0usize, 5] {
        let _ = writeln!(
            out,
            "car{c}: locks={} excursions={} laps={} mean_first10={:.3} mean_all={:.3} first_laps={:?}",
            lock_per_car[c], exc_per_car[c], laps[c].len(), mean(&laps[c], 10), mean(&laps[c], 1000),
            laps[c].iter().take(10).map(|x| (x * 100.0).round() / 100.0).collect::<Vec<_>>()
        );
    }
    let _ = writeln!(
        out,
        "all-car mean lap={:.3} ; mean of per-car first10 means={:.3}",
        mean(&all, usize::MAX),
        laps.iter()
            .map(|l| mean(l, 10))
            .filter(|x| x.is_finite())
            .sum::<f64>()
            / laps.iter().filter(|l| !l.is_empty()).count().max(1) as f64
    );
    std::fs::write(&out_path, &out).unwrap();
    println!("{out}");
}

/// Mode `none` must be bit-identical to the stock `World::step_sim_tick` run.
#[test]
#[ignore]
fn diag_lockrelease_equivalence() {
    let n = env_u64("DIAG_EQ_TICKS", 20_000);
    let mut sim = build();
    for _ in 0..n {
        sim.step(&|_, _, c, _, _| c);
    }
    // stock world
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .unwrap();
    let mut w = World::new(track);
    let line = RacingLine::generate(w.track(), &params(), RacingLine::DEFAULT_STEP_M);
    w.attach_racing_line(line);
    let coords = {
        let track = w.track();
        let line = w.racing_line().unwrap();
        let p = params();
        build_grid(
            track,
            GridSpec {
                n: N,
                car_length: p.dimensions.length,
                car_width: p.dimensions.width,
                d_lat: id::D_LAT_M,
                start_finish_s: track.start_finish_s(),
            },
            |s| line.trajectory().t_at(s),
            |s| line.corridor().white_bounds(s),
        )
        .unwrap()
    };
    let models = id::abilities();
    let race = sim_math::Rng::from_seed(id::RACE_SEED);
    for (i, c) in coords.iter().enumerate() {
        let rng = sim_core::rng::driver_rng(&race, VehicleId(i));
        w.spawn_with_driver(params(), c.s, c.t, models[i], rng)
            .unwrap();
    }
    let reaction: Vec<f64> = models.iter().map(|m| m.reaction_time).collect();
    let mut rc = RaceControl::new(
        &reaction,
        RaceConfig {
            sim_dt: sim_core::SIM_DT,
            countdown_ticks: id::COUNTDOWN_TICKS,
            total_laps: id::TOTAL_LAPS,
            retire_stall_ticks: id::RETIRE_STALL_TICKS,
            retire_stall_ds: id::RETIRE_STALL_DS_M,
        },
    );
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    for _ in 0..n {
        let tick = w.sim_tick();
        let snaps: Vec<CarSnapshot> = w
            .vehicles()
            .iter()
            .map(|e| CarSnapshot {
                laps: e.laps_completed,
                s: e.coord.s,
            })
            .collect();
        rc.update(tick, &snaps);
        let ov: Vec<Option<ControlInput>> = (0..N)
            .map(|i| rc.is_held(i).then_some(STATIONARY_HOLD))
            .collect();
        if ov.iter().any(|o| o.is_some()) {
            w.step_sim_tick_with_overrides(&ov);
        } else {
            w.step_sim_tick();
        }
    }
    for i in 0..N {
        let a = sim.world.vehicles()[i].vehicle.state();
        let b = w.vehicles()[i].vehicle.state();
        assert_eq!(a.position.x.to_bits(), b.position.x.to_bits(), "car {i} x");
        assert_eq!(a.position.z.to_bits(), b.position.z.to_bits(), "car {i} z");
        assert_eq!(a.velocity.x.to_bits(), b.velocity.x.to_bits(), "car {i} vx");
        assert_eq!(
            sim.world.vehicles()[i].laps_completed,
            w.vehicles()[i].laps_completed
        );
    }
    println!("equivalence OK after {n} sim ticks");
}
