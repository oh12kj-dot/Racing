//! Read-only diagnostic: why does Stage C car 5 not turn in at the left hairpin (s~3300 m)?
//!
//! Flag-free replica of the Stage C configuration (same as `diag_projection_stage_c.rs`).
//! Logs, per sim tick, the Driver layer chain (mode, avoidance request, plan, offset path,
//! controller output) and the vehicle state (applied steer, wheel steer/slip/grip/load) for
//! car 5 in `[DIAG_FROM, DIAG_TO]` (default 161800..162400) and, for comparison, for cars
//! 3/4/5/6 on every lap while `s in [3100, 3330]`. Also per-car/per-lap hairpin summaries.
//! Output: `$DIAG_OUT` (default `target/diag-car5.txt`).
//! Run: `cargo test --release -p sim-core --test diag_car5_hairpin -- --ignored --nocapture`.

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

use sim_core::{DriverModel, RacingLine, VehicleId, World, STATIONARY_HOLD};
use sim_driver::{DriverMode, LateralPath};
use sim_math::{wrap_angle, Rng, Vec3};
use sim_race::{build_grid, CarSnapshot, GridSpec, RaceConfig, RaceControl, RaceState};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use std::fmt::Write as _;
use std::path::PathBuf;

const N: usize = id::CARS;

fn params() -> VehicleParams {
    VehicleParams::from_json_str(include_str!(
        "../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("gt_proto_a loads")
}

fn build_world() -> World {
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
    let race = Rng::from_seed(id::RACE_SEED);
    for (i, coord) in coords.iter().enumerate() {
        let vid = VehicleId(i);
        let rng = sim_core::rng::driver_rng(&race, vid);
        world
            .spawn_with_driver(params(), coord.s, coord.t, models[i], rng)
            .unwrap();
    }
    world
}

fn rc_config() -> RaceConfig {
    RaceConfig {
        sim_dt: sim_core::SIM_DT,
        countdown_ticks: id::COUNTDOWN_TICKS,
        total_laps: id::TOTAL_LAPS,
        retire_stall_ticks: id::RETIRE_STALL_TICKS,
        retire_stall_ds: id::RETIRE_STALL_DS_M,
    }
}

fn env_u64(k: &str, d: u64) -> u64 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
}

fn mode_str(m: DriverMode) -> &'static str {
    match m {
        DriverMode::FreeAir => "Free",
        DriverMode::Following => "Follow",
        DriverMode::Attacking => "Attack",
        DriverMode::Defending => "Defend",
        DriverMode::SideBySide => "SbS",
        DriverMode::Avoiding => "Avoid",
        DriverMode::Recovering => "Recov",
        _ => "Other",
    }
}

fn row(world: &World, i: usize, tick: u64, tag: &str, out: &mut String) {
    let e = &world.vehicles()[i];
    let track = world.track();
    let line = world.racing_line().unwrap();
    let traj = line.trajectory();
    let prof = line.speed_profile();
    let st = e.vehicle.state();
    let drv = world.driver(VehicleId(i)).unwrap();
    let intent = drv.intent();
    let plan = drv.plan();
    let per = drv.perceived();
    let s = e.coord.s;
    let fr = track.frame_at(s);
    let (av_cap, av_lat) = match intent.avoidance {
        Some(a) => (
            a.v_cap.unwrap_or(f64::NAN),
            a.lateral_target.unwrap_or(f64::NAN),
        ),
        None => (f64::NAN, f64::NAN),
    };
    let (off_kind, off_tgt, off_start, off_l, off_aim_t, kpath, owner) = match &plan.offset {
        None => (
            "none",
            f64::NAN,
            f64::NAN,
            f64::NAN,
            f64::NAN,
            traj.curvature_at(per.s),
            "-".to_string(),
        ),
        Some(po) => {
            let (k, tgt, so, l) = match &po.lateral {
                LateralPath::Offset(p) => ("off", p.target, p.start_offset, p.l_trans),
                LateralPath::Settling(_) => ("settle", po.lateral.target(), f64::NAN, f64::NAN),
            };
            (
                k,
                tgt,
                so,
                l,
                po.aim_t,
                po.lateral.kappa_path(track, traj, per.s),
                format!("{:?}", po.owner),
            )
        }
    };
    // Reconstructed pure pursuit (same formula as Controller::update 1-1..1-3).
    let veh_frame = track.frame_at(per.s);
    let veh_pos = veh_frame.position + veh_frame.lateral * per.t;
    let tty = (-veh_frame.tangent.z).atan2(veh_frame.tangent.x);
    let veh_yaw = tty + traj.heading_offset_at(per.s) + per.heading_error;
    let fwd = Vec3::new(veh_yaw.cos(), 0.0, -veh_yaw.sin());
    let left = Vec3::new(-veh_yaw.sin(), 0.0, -veh_yaw.cos());
    let aim_world = match &plan.offset {
        None => traj.world_at(track.wrap_s(plan.aim_s), track),
        Some(po) => {
            let f = track.frame_at(track.wrap_s(plan.aim_s));
            f.position + f.lateral * po.aim_t
        }
    };
    let d = aim_world - veh_pos;
    let (xv, yv) = (d.dot(fwd), d.dot(left));
    let alpha = yv.atan2(xv.max(1e-3));
    let chord = (xv * xv + yv * yv).sqrt().max(1e-3);
    let delta_pp = (2.0 * 2.75 * alpha.sin()).atan2(chord);
    let w = &st.wheels;
    let inp = drv.last_input();
    let tru_yaw_rel = wrap_angle(st.yaw() - tty);
    let gap = drv.gap();
    let tr = drv.traffic();
    let mut tstr = String::new();
    for c in tr.cars.iter().flatten().take(3) {
        let _ = write!(
            tstr,
            " [id{} ds{:.1} t{:.1} sd{:.1}]",
            c.id, c.ds, c.t, c.s_dot
        );
    }
    let (mut near_id, mut near_d) = (99usize, f64::INFINITY);
    for (j, o) in world.vehicles().iter().enumerate() {
        if j != i {
            let dd = (o.vehicle.state().position - st.position).length();
            if dd < near_d {
                near_d = dd;
                near_id = j;
            }
        }
    }
    let wk = world
        .aero_wake(VehicleId(i))
        .unwrap_or(sim_vehicle::AeroWake::NEUTRAL);
    let (mut ah_id, mut ah_ds, mut ah_dt, mut ah_v) = (99usize, f64::INFINITY, 0.0, 0.0);
    for (j, o) in world.vehicles().iter().enumerate() {
        if j != i {
            let ds = track.signed_delta_s(s, o.coord.s);
            if ds > 0.0 && ds < ah_ds {
                ah_id = j;
                ah_ds = ds;
                ah_dt = o.coord.t - e.coord.t;
                ah_v = o.vehicle.state().forward_speed();
            }
        }
    }
    let wsurf = wheel_surfaces(world, i);
    let _ = writeln!(
        out,
        "{tag} tick {tick} car {i} lap {} s={:.2} t={:.2} v={:.2} vprof={:.2} yaw_rel={:.3} yawrate={:.3} he={:.3} beta={:.3} | \
         mode={} eng={:.2} av(vcap={:.1},lat={:.2}) | plan t_tgt={:.2} v_tgt={:.2} look={:.1} aim_s={:.1} off={} tgt={:.2} start={:.2} L={:.1} aim_t={:.2} owner={} kpath={:.4} kref={:.4} kroad={:.4} | \
         pp_alpha={:.3} d_pp={:.3} | cmd steer={:.3} thr={:.2} brk={:.2} gear={} applied steer={:.3} brk={:.2} | \
         wheel_steer FL={:.3} FR={:.3} | slip FL={:.3} FR={:.3} RL={:.3} RR={:.3} | grip FL={:.2} FR={:.2} RL={:.2} RR={:.2} | \
         Fy FL={:.0} FR={:.0} RL={:.0} RR={:.0} | load FL={:.0} FR={:.0} RL={:.0} RR={:.0} | gap={:?} | tr{} | nearest car {} d={:.1} | inlim={} | ext sr FL={:.3} FR={:.3} RL={:.3} RR={:.3} Fx FL={:.0} FR={:.0} RL={:.0} RR={:.0} spin FL={:.1} FR={:.1} RL={:.1} RR={:.1} flim FL={:.0} FR={:.0} wake cd={:.3} clf={:.3} clr={:.3} ahead id={} ds={:.1} dt={:.2} vahead={:.1} | wsurf {}",
        e.laps_completed, s, e.coord.t, st.forward_speed(), prof.v_at(s), tru_yaw_rel, st.angular_velocity.y, per.heading_error, per.sideslip,
        mode_str(intent.mode), intent.engagement, av_cap, av_lat,
        plan.t_target, plan.v_target, plan.lookahead_m, plan.aim_s, off_kind, off_tgt, off_start, off_l, off_aim_t, owner, kpath, traj.curvature_at(per.s), fr.curvature,
        alpha, delta_pp, inp.steer, inp.throttle, inp.brake, inp.gear, st.last_input.steer, st.last_input.brake,
        w[0].steer_angle, w[1].steer_angle, w[0].slip_angle, w[1].slip_angle, w[2].slip_angle, w[3].slip_angle,
        w[0].grip_usage, w[1].grip_usage, w[2].grip_usage, w[3].grip_usage,
        w[0].force_lat, w[1].force_lat, w[2].force_lat, w[3].force_lat,
        w[0].load, w[1].load, w[2].load, w[3].load,
        gap.map(|g| (g.gap_s, g.relative_speed)), tstr, near_id, near_d, per.within_limits,
        w[0].slip_ratio, w[1].slip_ratio, w[2].slip_ratio, w[3].slip_ratio,
        w[0].force_long, w[1].force_long, w[2].force_long, w[3].force_long,
        w[0].spin, w[1].spin, w[2].spin, w[3].spin, w[0].friction_limit, w[1].friction_limit,
        wk.cd_mult, wk.cl_front_mult, wk.cl_rear_mult, ah_id, ah_ds, ah_dt, ah_v, wsurf
    );
}

fn wheel_surfaces(world: &World, i: usize) -> String {
    let e = &world.vehicles()[i];
    let track = world.track();
    let st = e.vehicle.state();
    let params = e.vehicle.params();
    let names = ["FL", "FR", "RL", "RR"];
    let mut wsurf = String::new();
    for (k, wi) in sim_vehicle::WheelIndex::ALL.iter().enumerate() {
        let (center, _) = e.vehicle.wheel_world_transform(*wi);
        let contact = center - st.up() * params.tyre_radius(*wi);
        let c = track.world_to_track(contact, Some(e.coord.s));
        let _ = write!(
            wsurf,
            "{}t={:.2}:{:?}:w{:.2} ",
            names[k],
            c.t,
            track.surface_at(c),
            track.surface_at(c).properties().grip_multiplier
        );
    }
    wsurf
}

#[test]
#[ignore]
fn diag_car5_hairpin() {
    let ticks = env_u64("DIAG_TICKS", 162_500);
    let from = env_u64("DIAG_FROM", 161_800);
    let to = env_u64("DIAG_TO", 162_400);
    let out_path = std::env::var("DIAG_OUT").unwrap_or_else(|_| "target/diag-car5.txt".into());
    let mut world = build_world();
    let models = id::abilities();
    let reaction: Vec<f64> = models.iter().map(|m| m.reaction_time).collect();
    let mut rc = RaceControl::new(&reaction, rc_config());
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    let mut out = String::new();
    let mut prev_s = vec![0.0f64; N];
    let cmp_cars: Vec<usize> = std::env::var("DIAG_CARS")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
        .unwrap_or_else(|| vec![3, 4, 5, 6]);
    let off_tick = env_u64("DIAG_OFFSET_TICK", u64::MAX);
    let off_m: f64 = std::env::var("DIAG_OFFSET_M")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let mut locked = vec![[false; 4]; N];
    // FR wheel off plain asphalt (kerb or beyond) bookkeeping, hairpin zone only.
    let mut last_fr_off = vec![u64::MAX; N];
    // outcome watches: (start_tick, kind, went_out, max_abs_t)
    let mut watch: Vec<Option<(u64, usize, bool, f64)>> = vec![None; N];
    for _ in 0..ticks {
        let tick = world.sim_tick();
        let snaps: Vec<CarSnapshot> = world
            .vehicles()
            .iter()
            .map(|e| CarSnapshot {
                laps: e.laps_completed,
                s: e.coord.s,
            })
            .collect();
        rc.update(tick, &snaps);
        let any_held = (0..N).any(|i| rc.is_held(i));
        if tick == off_tick {
            world.set_lateral_offset_target(VehicleId(5), off_m);
        }
        if tick >= 1 {
            for i in 0..N {
                let e = &world.vehicles()[i];
                let sc = e.coord.s;
                if (3150.0..=3330.0).contains(&sc) {
                    let st = e.vehicle.state();
                    let (center, _) = e
                        .vehicle
                        .wheel_world_transform(sim_vehicle::WheelIndex::FrontRight);
                    let contact = center
                        - st.up()
                            * e.vehicle
                                .params()
                                .tyre_radius(sim_vehicle::WheelIndex::FrontRight);
                    let c = world.track().world_to_track(contact, Some(sc));
                    if world.track().surface_at(c) != sim_track::SurfaceKind::Asphalt {
                        last_fr_off[i] = tick;
                    }
                }
                if let Some((t0, kind, out_flag, mx)) = watch[i].as_mut() {
                    if !world.track().is_within_limits(e.coord) {
                        *out_flag = true;
                    }
                    *mx = mx.max(e.coord.t.abs());
                    if tick >= *t0 + 900 {
                        let _ = writeln!(
                            out,
                            "R car {i} start {t0} kind {} out_of_limits_within_15s={} max|t|={:.1}",
                            if *kind == 0 { "FL" } else { "FR" },
                            out_flag,
                            mx
                        );
                        watch[i] = None;
                    }
                }
            }
            // census: front/rear wheel lock-up onsets (slip ratio < -0.9 above 8 m/s)
            for i in 0..N {
                let st = world.vehicles()[i].vehicle.state();
                for k in 0..4 {
                    let lk = st.wheels[k].slip_ratio < -0.9 && st.forward_speed() > 8.0;
                    if lk && !locked[i][k] {
                        if k < 2 && watch[i].is_none() {
                            watch[i] = Some((tick, k, false, 0.0));
                        }
                        let e = &world.vehicles()[i];
                        let _ = writeln!(
                            out,
                            "K tick {tick} car {i} lap {} wheel {k} s={:.1} t={:.2} v={:.1} brk={:.2} fr_off_asphalt_ticks_ago={} | {}",
                            e.laps_completed, e.coord.s, e.coord.t, st.forward_speed(), st.last_input.brake,
                            if last_fr_off[i] == u64::MAX { -1 } else { (tick - last_fr_off[i]) as i64 },
                            wheel_surfaces(&world, i)
                        );
                    }
                    locked[i][k] = lk;
                }
            }
            if tick >= from && tick <= to {
                row(&world, 5, tick, "W", &mut out);
            }
            for &i in cmp_cars.iter() {
                let s = world.vehicles()[i].coord.s;
                if (3100.0..=3330.0).contains(&s)
                    && (i != 5 || tick < from || tick > to)
                    && (tick % 3 == 0 || i == 5)
                {
                    row(&world, i, tick, "L", &mut out);
                }
            }
            for i in 0..N {
                let e = &world.vehicles()[i];
                let s = e.coord.s;
                let p = prev_s[i];
                let st = e.vehicle.state();
                let track = world.track();
                let line = world.racing_line().unwrap();
                let tty = {
                    let f = track.frame_at(s);
                    (-f.tangent.z).atan2(f.tangent.x)
                };
                for chk in [3150.0, 3200.0, 3240.0, 3270.0, 3290.0, 3310.0] {
                    if p < chk && s >= chk {
                        let _ = writeln!(
                            out,
                            "S car {i} lap {} tick {tick} at {chk} t={:.2} v={:.2} vprof={:.2} yaw_rel={:.3} yawrate={:.3} steer={:.3} brk={:.2}",
                            e.laps_completed,
                            e.coord.t,
                            st.forward_speed(),
                            line.speed_profile().v_at(s),
                            wrap_angle(st.yaw() - tty),
                            st.angular_velocity.y,
                            st.last_input.steer,
                            st.last_input.brake
                        );
                    }
                }
                prev_s[i] = s;
            }
        }
        if any_held {
            let overrides: Vec<Option<sim_core::ControlInput>> = (0..N)
                .map(|i| rc.is_held(i).then_some(STATIONARY_HOLD))
                .collect();
            world.step_sim_tick_with_overrides(&overrides);
        } else {
            world.step_sim_tick();
        }
    }
    std::fs::write(&out_path, &out).unwrap();
    println!("wrote {} bytes to {out_path}", out.len());
}
