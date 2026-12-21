//! Off-default, read-only deterministic witness for the early ROAD backup route.
//! cargo run -p sim-session --example road_native_eye --release --offline
//!   [--features road-native-diag] -- SEED ASSETS OUTPUT_PREFIX [--capture]
use sim_core::{VehicleId, World};
#[cfg(feature = "road-native-diag")]
use sim_line::PerformanceEnvelope;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

type Output = BufWriter<File>;
type Any = Result<(), Box<dyn std::error::Error>>;
fn output(prefix: &str, suffix: &str) -> std::io::Result<Output> {
    File::create(format!("{prefix}.{suffix}")).map(BufWriter::new)
}

/// Exact native episode selectors, QA only. Always step the authentic race with no overrides.
fn cases(seed: u64) -> &'static [(usize, u64, u64, &str)] {
    match seed {
        42 => &[
            (6, 2376, 3312, "abort_42_6"),
            (14, 2628, 3228, "pass_42_14"),
        ],
        66231 => &[
            (9, 2280, 2952, "pass_66231_9"),
            (13, 2508, 3156, "pass_66231_13"),
            (13, 9588, 10488, "abort_66231_13"),
            (13, 10758, 11040, "abort_late_66231_13"),
        ],
        _ => &[],
    }
}

fn digest(w: &World, mut h: u64) -> u64 {
    fn fold(h: &mut u64, x: u64) {
        *h = (*h ^ x).wrapping_mul(0x100000001b3);
    }
    for (id, car) in w.vehicles().iter().enumerate() {
        let state = car.vehicle.state();
        let inp = state.last_input;
        for x in [
            state.position.x,
            state.position.y,
            state.position.z,
            state.yaw(),
            state.pitch(),
            state.roll(),
            state.velocity.x,
            state.velocity.y,
            state.velocity.z,
            state.angular_velocity.x,
            state.angular_velocity.y,
            state.angular_velocity.z,
            state.engine_rpm,
            inp.throttle,
            inp.brake,
            inp.steer,
            inp.clutch,
            w.diagnostic_car_contact_force(VehicleId(id)).unwrap_or(0.0),
        ] {
            fold(&mut h, x.to_bits());
        }
        for x in [state.gear as u64, inp.gear as u64, inp.drs as u64] {
            fold(&mut h, x);
        }
        for q in &state.wheels {
            for x in [
                q.steer_angle,
                q.load,
                q.slip_ratio,
                q.slip_angle,
                q.force_long,
                q.force_lat,
                q.spin,
                q.rotation,
                q.compression,
                q.compression_velocity,
                q.friction_limit,
                q.grip_usage,
            ] {
                fold(&mut h, x.to_bits());
            }
            fold(&mut h, q.grounded as u64);
        }
        if let Some(d) = w.driver(VehicleId(id)) {
            let p = d.plan();
            let e = d.perceived();
            let (a, b) = d.safe_bound();
            for x in [
                p.t_target,
                p.v_target,
                p.lookahead_m,
                p.aim_s,
                p.safe_v,
                p.safe_brake_decel.unwrap_or(f64::INFINITY),
                e.s,
                e.t,
                e.speed,
                e.heading_error,
                e.sideslip,
                e.yaw_rate,
                e.grip_usage_max,
                a,
            ] {
                fold(&mut h, x.to_bits());
            }
            fold(&mut h, b.map_or(u64::MAX, u64::from));
            fold(&mut h, d.target_restriction() as u64);
            if let Some(p) = p.offset.as_ref() {
                for v in [
                    p.lateral.start_s(),
                    p.lateral.span(),
                    p.lateral.target(),
                    p.aim_t,
                ] {
                    fold(&mut h, v.to_bits());
                }
            }
            if let Some(b) = d.engagement() {
                fold(&mut h, b.phase as u64);
                fold(&mut h, b.phase_entered_at);
                fold(&mut h, b.opponent as u64);
            }
        }
    }
    h
}

#[cfg(feature = "road-native-diag")]
struct Capture {
    rows: Output,
    snapshots: Output,
    axles: Output,
}
#[cfg(feature = "road-native-diag")]
impl Capture {
    fn open(prefix: &str) -> std::io::Result<Self> {
        let mut this = Self {
            rows: output(prefix, "native.csv")?,
            snapshots: output(prefix, "eyes.csv")?,
            axles: output(prefix, "axles.csv")?,
        };
        writeln!(this.rows, "case,world_raw,car,lap,decision_tick,sample_tick,age,complete,raw_sample_tick,raw_complete,raw_issue,eye_actors,raw_actors,self_s,self_t,self_v,self_heading_error,self_yaw_rate,self_sideslip,world_s,world_t,world_speed,actual_gear,engine_rpm,requested_gear,requested_steer,requested_throttle,requested_brake,requested_clutch,applied_steer,applied_throttle,applied_brake,reaction_s,perceived_grip,perceived_mass,phase,phase_tick,opponent,engagement_decision,return_decision,setup_decision,target_restriction,throttle_restriction,brake_restriction,hard_v,hard_car,free,gap,planned_v,raw_target_t,smoothed_target_t,aim_s,raw_aim_t,clamped_aim_t,controller_s,controller_nominal_k,controller_actual_t,controller_tracker_blend,ref_k,nominal_path_k,plan_owner,path_start,path_span,path_offset,preview_s,preview_k,preview_speed,preview_brake,preview_dist,preview_reachable,steer_rate_limited,steer_filtered,steer_observer,track_bank,track_grade,nominal_lat_demand_at_actual_speed,max_lat_accel,available_tyre_brake,available_drive,front_model_usage,rear_model_usage")?;
        writeln!(this.snapshots, "case,world_raw,car,stream,decision_tick,sample_tick,peer,peer_s,peer_ds,peer_t,peer_v,peer_s_dot,peer_t_dot,peer_yaw,half_l,half_w,withdrawn")?;
        writeln!(this.axles, "case,world_raw,car,axle,gear,rpm,steer_L,steer_R,grounded_L,grounded_R,Fz,Fx,Fy,left_muN,right_muN,left_usage,right_usage,actual_drive_nm,requested_service_brake_nm,actual_resist_brake_nm")?;
        Ok(this)
    }
    fn write(&mut self, session: &RaceSession, id: usize, label: &str) -> Any {
        let w = session.world();
        let vid = VehicleId(id - 1);
        let track = w.track();
        let line = w.racing_line_of(vid).ok_or("line missing")?;
        let traj = line.trajectory();
        let raw = w.sim_tick();
        let d = w.driver(vid).ok_or("driver missing")?;
        let p = d.plan();
        let perceived = d.perceived();
        let view = d.traffic();
        let noisy = view.snapshot();
        let delayed = d.traffic_snapshot();
        let at = &session.car_status()[vid.0];
        let veh = &w.vehicles()[vid.0].vehicle;
        let s = veh.state();
        let inp = d.last_input();
        let v_inp = s.last_input;
        let f = track.frame_at(at.s);
        let intent = d.pedal_restrictions();
        let eg = d.engagement_status();
        let (phase, phase_tick, opp) = eg.belief.map_or(("-".to_owned(), 0, 0), |e| {
            (format!("{:?}", e.phase), e.phase_entered_at, e.opponent + 1)
        });
        let (safe, safe_id) = d.safe_bound();
        let (free, gap) = d.gap_speeds();
        let (current_q, aim_q, aim_t, k, owner, pstart, pspan, ptarget) = match p.offset {
            None => (
                0.0,
                0.0,
                traj.t_at(p.aim_s),
                traj.curvature_at(perceived.s),
                "-".to_owned(),
                f64::NAN,
                f64::NAN,
                f64::NAN,
            ),
            Some(q) => (
                q.lateral.dt(track, perceived.s),
                q.lateral.dt(track, p.aim_s),
                q.aim_t,
                q.lateral.kappa_path(track, traj, perceived.s),
                format!("{:?}", q.owner),
                q.lateral.start_s(),
                q.lateral.span(),
                q.lateral.target(),
            ),
        };
        let (cs, ck, ct, blend) = d.road_tracking_probe();
        let (hs, hk, hv, ha, hd, hreach) = d.road_preview_probe().unwrap_or((
            f64::NAN,
            f64::NAN,
            f64::NAN,
            f64::NAN,
            f64::NAN,
            f64::NAN,
        ));
        let (rl, filtered, observer) = d.steer_state();
        let perf = PerformanceEnvelope::from_params(veh.params());
        let actual_v = s.forward_speed().max(0.0);
        let v_grip = d.perceived_grip().unwrap_or(1.0);
        let lateral = actual_v * actual_v * k.abs();
        let al = perf.max_lat_accel(actual_v, f.banking, v_grip, k.signum());
        let ab = perf.tyre_brake_decel(actual_v, f.banking, v_grip, lateral);
        let am = perf.drive_accel(actual_v, f.banking, v_grip, k.abs());
        let (fu, ru) = perf.axle_usage(actual_v, lateral);
        write!(
            self.rows,
            "{label},{raw},{id},{},{},{},{},{},{},{},{:?},{},{},",
            at.laps,
            noisy.now_tick(),
            noisy.sample_tick().unwrap_or(u64::MAX),
            noisy.age_ticks().unwrap_or(u64::MAX),
            noisy.is_complete(),
            delayed.sample_tick().unwrap_or(u64::MAX),
            delayed.is_complete(),
            delayed.issue(),
            noisy.cars().len(),
            delayed.cars().len()
        )?;
        write!(self.rows, "{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{},{:.15},{},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},",
               perceived.s, perceived.t, perceived.speed, perceived.heading_error, perceived.yaw_rate,
               perceived.sideslip, at.s, at.t, at.speed_mps, s.gear, s.engine_rpm, inp.gear,
               inp.steer, inp.throttle, inp.brake, inp.clutch, v_inp.steer, v_inp.throttle,
               v_inp.brake, d.model().reaction_time, v_grip, d.perceived_mass().unwrap_or(f64::NAN))?;
        write!(self.rows, "{phase},{phase_tick},{opp},{},{},{},{:?},{:?},{:?},{safe:.15},{},{free:.15},{gap:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{aim_t:.15},",
               eg.decision, eg.return_decision, eg.setup_decision, d.target_restriction(), intent.throttle,
               intent.brake, safe_id.map_or(0, |x| x+1), p.v_target, traj.t_at(perceived.s) + current_q,
               p.t_target, p.aim_s, traj.t_at(p.aim_s) + aim_q)?;
        writeln!(self.rows, "{cs:.15},{ck:.15},{ct:.15},{blend:.15},{:.15},{k:.15},{owner},{pstart:.15},{pspan:.15},{ptarget:.15},{hs:.15},{hk:.15},{hv:.15},{ha:.15},{hd:.15},{hreach:.15},{rl:.15},{filtered:.15},{observer:.15},{:.15},{:.15},{lateral:.15},{al:.15},{ab:.15},{am:.15},{fu:.15},{ru:.15}",
                 traj.curvature_at(perceived.s), f.banking, f.tangent.y)?;
        for (label_stream, q) in [("noisy", noisy), ("raw", &delayed)] {
            for c in q.cars() {
                writeln!(self.snapshots, "{label},{raw},{id},{label_stream},{},{},{},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{}",
                         q.now_tick(), q.sample_tick().unwrap_or(u64::MAX), c.id+1, c.s,
                         track.signed_delta_s(view.ego_s(), c.s), c.t, c.speed, c.s_dot, c.t_dot,
                         c.yaw_rel, c.half_length, c.half_width, c.withdrawn)?;
            }
        }
        let (torque, brake, opposing) = veh.road_actuator_torques();
        for (axis, l, r) in [("front", 0, 1), ("rear", 2, 3)] {
            let (a, b) = (&s.wheels[l], &s.wheels[r]);
            writeln!(self.axles, "{label},{raw},{id},{axis},{},{:.15},{:.15},{:.15},{},{},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15},{:.15}",
                     s.gear, s.engine_rpm, a.steer_angle, b.steer_angle, a.grounded, b.grounded,
                     a.load+b.load, a.force_long+b.force_long, a.force_lat+b.force_lat,
                     a.friction_limit, b.friction_limit, a.grip_usage, b.grip_usage,
                     torque[l]+torque[r], brake[l]+brake[r], opposing[l]+opposing[r])?;
        }
        Ok(())
    }
}

fn main() -> Any {
    let a = std::env::args().collect::<Vec<_>>();
    if a.len() != 4 && !(a.len() == 5 && a[4] == "--capture") {
        return Err("usage: road_native_eye SEED ASSETS OUTPUT_PREFIX [--capture]".into());
    }
    let seed = a[1].parse::<u64>()?;
    let enabled = a.len() == 5;
    #[cfg(not(feature = "road-native-diag"))]
    if enabled {
        return Err("--capture requires --features road-native-diag".into());
    }
    let selected = cases(seed);
    let end = selected
        .iter()
        .map(|&(_, _, n, _)| n)
        .max()
        .ok_or("witness seeds are 42 and 66231")?;
    let root = Path::new(&a[2]);
    let read = |p: &str| std::fs::read_to_string(root.join(p));
    let mut r = RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json")?,
        &read("vehicles/gt_proto_a.spec.json")?,
        &read("tracks/aoyama_ring.pit.json")?,
        seed,
        StrategyArm::All,
        &Pb2Config::app_road(),
    )?;
    r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    let mut bytes = output(&a[3], "bits")?;
    #[cfg(feature = "road-native-diag")]
    let mut sink = enabled.then(|| Capture::open(&a[3])).transpose()?;
    for _ in 0..end {
        r.step(1);
        let w = r.world();
        bytes.write_all(&digest(w, w.sim_tick()).to_le_bytes())?;
        #[cfg(feature = "road-native-diag")]
        if let Some(out) = &mut sink {
            for &(car, lo, hi, name) in selected {
                if (lo..=hi).contains(&w.sim_tick()) {
                    out.write(&r, car, name)?;
                }
            }
        }
    }
    bytes.flush()?;
    Ok(())
}
