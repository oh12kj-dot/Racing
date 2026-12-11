//! Exercise shadow targets through live GT3 steering, pedals, and responding opponents.
use sim_core::{VehicleId, World};
use sim_driver::DriverModel;
use sim_math::Rng;
use sim_session::Pb2Config;
use sim_vehicle::ControlInput;
use std::{
    collections::BTreeMap,
    io::{BufWriter, Write},
    path::Path,
};

#[derive(Clone, Copy)]
struct Sample {
    time: f64,
    s: f64,
    v: f64,
    lat: f64,
}
#[derive(Clone, Copy)]
struct Spawn {
    id: usize,
    s: f64,
    t: f64,
    v: f64,
    heading: f64,
}

fn at(path: &[Sample], time: f64) -> Sample {
    let k = path
        .partition_point(|p| p.time < time)
        .clamp(1, path.len() - 1);
    let a = path[k - 1];
    let b = path[k];
    let w = ((time - a.time) / (b.time - a.time)).clamp(0., 1.);
    Sample {
        time,
        s: a.s + (b.s - a.s) * w,
        v: a.v + (b.v - a.v) * w,
        lat: a.lat + (b.lat - a.lat) * w,
    }
}

fn construct(starts: &[Spawn]) -> Result<World, Box<dyn std::error::Error>> {
    let def = sim_track::track_from_json_str(&std::fs::read_to_string(
        "assets/tracks/aoyama_ring.track.json",
    )?)?;
    let track = sim_track::Track::build(&def).map_err(|e| format!("{e:?}"))?;
    let mut w = World::new(track);
    let specs = (0..3)
        .map(sim_core::variants::spectator_gt3_params)
        .collect::<Vec<_>>();
    w.enable_overtaking_foundation();
    w.attach_spectator_gt3_lines(&specs, sim_core::RacingLine::DEFAULT_STEP_M)?;
    Pb2Config::app(true, 1).apply_world_settings(&mut w);
    w.set_consumables(Some(sim_core::ConsumablesConfig::race_default()));
    w.configure_venue_walls(Some(&std::fs::read_to_string(
        "assets/tracks/aoyama_ring.venue.json",
    )?))?;
    for c in starts {
        w.spawn_with_driver_rolling_heading(
            specs[c.id % 3].clone(),
            c.s,
            c.t,
            DriverModel::balanced(),
            Rng::from_seed(901 + c.id as u64),
            c.v,
            c.heading,
        )?;
    }
    Ok(w)
}

fn station(path: &[Sample], s: f64) -> Sample {
    let k = path.partition_point(|p| p.s < s).clamp(1, path.len() - 1);
    let a = path[k - 1];
    let b = path[k];
    let w = ((s - a.s) / (b.s - a.s).max(1e-8)).clamp(0., 1.);
    Sample {
        time: a.time + (b.time - a.time) * w,
        s,
        v: a.v + (b.v - a.v) * w,
        lat: a.lat + (b.lat - a.lat) * w,
    }
}

fn command(
    w: &World,
    ego: usize,
    path: &[Sample],
    time: f64,
    guided: bool,
) -> Option<ControlInput> {
    let e = &w.vehicles()[ego];
    let state = e.vehicle.state();
    let params = e.vehicle.params();
    // The driver's own proposed gear; the applied command must not feed
    // back into the gear source (otherwise it remains in first gear).
    let d = w.driver(VehicleId(ego)).unwrap();
    let native = d.last_input();
    let v = state.forward_speed().max(0.);
    let track = w.track();
    let ds_origin = track.signed_delta_s(track.wrap_s(path[0].s), e.coord.s);
    let s_here = path[0].s + ds_origin;
    let p = at(path, time);
    let preview = (0.17 + 7. / v.max(10.)).clamp(0.28, 0.62);
    let future = at(path, time + preview);
    let now_s = e.coord.s;
    let frame = track.frame_at(now_s + v * preview);
    let steer_to = |target_t| {
        let dest = frame.position + frame.lateral * target_t;
        let delta = dest - state.position;
        let fw = state.forward().xz();
        let aim = delta.xz();
        let len = aim.length().max(1.);
        let yaw = (fw.x * aim.y - fw.y * aim.x).atan2(fw.dot(aim));
        ((2. * params.dimensions.wheelbase * yaw.sin() / len).atan()
            / params.steering.max_steer_angle)
            .clamp(-0.8, 0.8)
    };
    if guided {
        // Only a bounded nudge on top of the normal controller. Query the
        // reference by real station rather than steering at an unreachable
        // time sample if the car lost ground under braking.
        if time < 0.15 || time > 7.5 {
            return None;
        }
        let aim_s = s_here + v * preview;
        let mut cmd = native;
        let forecast = station(path, aim_s);
        let centre = w
            .racing_line_of(VehicleId(ego))
            .unwrap()
            .trajectory()
            .t_at(now_s + v * preview);
        let current_aim = d.plan().offset.map_or(centre, |x| x.aim_t);
        // Retain the stock side when its active room requirement contradicts this plan.
        let (_, room, _) = d.side_clearance_debug();
        let (wanted, _, _) = d.side_clearance_debug();
        let (lo, hi) = if room > wanted + 0.02 {
            (room, f64::INFINITY)
        } else if room < wanted - 0.02 {
            (-f64::INFINITY, room)
        } else {
            (-f64::INFINITY, f64::INFINITY)
        };
        let target = forecast.lat.clamp(lo, hi);
        let blend = (time / 0.7).clamp(0., 1.) * ((7.5 - time) / 1.5).clamp(0., 1.);
        let correction = (steer_to(target) - steer_to(current_aim)).clamp(-0.055, 0.055);
        cmd.steer = (native.steer + blend * correction).clamp(-0.8, 0.8);
        let want = station(path, s_here + v * 0.18).v;
        if v > want + 0.25 {
            cmd.throttle = 0.;
            cmd.brake = cmd.brake.max((blend * (v - want) * 0.14).clamp(0., 0.45));
        }
        return Some(cmd);
    }
    let ds = track.signed_delta_s(now_s, track.wrap_s(p.s));
    let ax = (at(path, time + 0.1).v - p.v) / 0.1;
    let demand = ax + 1.25 * (p.v - v) + 0.45 * ds;
    let mut cmd = ControlInput {
        steer: steer_to(future.lat),
        throttle: ((demand + 0.35) / 4.0).clamp(0., 1.),
        brake: (-demand / 9.0).clamp(0., 0.86),
        gear: native.gear.max(1),
        ..ControlInput::default()
    };
    if cmd.brake > 0.025 {
        cmd.throttle = 0.;
    }
    Some(cmd)
}

fn run(
    src: &Path,
    count: usize,
    mode: &str,
    variant: u8,
    summary: &mut impl Write,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut starts = Vec::new();
    let mut paths = BTreeMap::<String, Vec<Sample>>::new();
    for row in std::fs::read_to_string(src)?.lines() {
        let x = row.split(',').collect::<Vec<_>>();
        if x[0] == "car" {
            starts.push(Spawn {
                id: x[1].parse()?,
                s: x[2].parse()?,
                t: x[3].parse()?,
                v: x[4].parse()?,
                heading: x[5].parse()?,
            });
        } else {
            paths.entry(x[0].into()).or_default().push(Sample {
                time: x[1].parse()?,
                s: x[2].parse()?,
                v: x[3].parse()?,
                lat: x[4].parse()?,
            });
        }
    }
    let (mut w, ego, rival) = if count == 24 {
        let key = src.file_stem().unwrap().to_string_lossy();
        let mut fields = key.split('-').skip(1);
        let seed = fields.next().ok_or("missing race seed")?.parse()?;
        let _car_no = fields.next().ok_or("missing car number")?;
        let tick: u64 = fields.next().ok_or("missing race tick")?.parse()?;
        let read = |file: &str| std::fs::read_to_string(Path::new("assets").join(file));
        let config = Pb2Config {
            spectator_gt3: true,
            ..Pb2Config::app(true, 1)
        };
        let mut r = sim_session::RaceSession::new_with_config(
            &read("tracks/aoyama_ring.track.json")?,
            &read("vehicles/gt_proto_a.spec.json")?,
            &read("tracks/aoyama_ring.pit.json")?,
            seed,
            sim_session::StrategyArm::All,
            &config,
        )?;
        r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
        for _ in 0..tick {
            r.step(1);
        }
        let actual = r.world().vehicles()[starts[0].id].coord;
        // Fail rather than start from an unrelated regression or a different
        // deterministic build's starting grid.
        if r.world()
            .track()
            .signed_delta_s(actual.s, starts[0].s)
            .abs()
            > 0.10
            || (actual.t - starts[0].t).abs() > 0.05
        {
            return Err(format!("warm pose not reproduced {key}: {actual:?}").into());
        }
        (r.into_diagnostic_world(), starts[0].id, starts[1].id)
    } else {
        (construct(&starts[..count])?, 0, 1)
    };
    let n = 11 * 60;
    let mut touches = 0;
    let mut was_touch = false;
    let mut edge: f64 = 100.;
    let mut body_edge: f64 = 100.;
    let (mut out_ticks, mut ahead, mut passed, mut behind, mut retreated) = (0, 0, false, 0, false);
    let mut sq = 0.;
    let mut sq_s = 0.;
    let mut avg = 0usize;
    let mut speed = 0.;
    let mut last_sep = 0.;
    let mut peak: f64 = 0.;
    let mut attack_ticks = 0;
    let mut yielded = false;
    let mut first_fallback = None;
    let mut pause_until = 0.;
    let mut commanded_ticks = 0;
    for i in 0..n {
        let sec = i as f64 / 60.;
        if let Some(path) = paths.get(mode) {
            if variant == 2 && sec >= 0.15 && !yielded {
                let e = &w.vehicles()[ego];
                let tr = w.track();
                let f = tr.frame_at(e.coord.s);
                let actual_s = path[0].s + tr.signed_delta_s(tr.wrap_s(path[0].s), e.coord.s);
                let local = station(path, actual_s);
                let planned = at(path, sec);
                let space = (f.width_left - e.coord.t).min(f.width_right + e.coord.t)
                    - e.vehicle.params().dimensions.width * 0.5;
                let ai = w.driver(VehicleId(ego)).unwrap();
                let traffic_braking =
                    ai.last_input().brake > 0.22 && ai.gap_speeds().1 + 0.5 < ai.gap_speeds().0;
                yielded = (local.lat - e.coord.t).abs() > 0.65
                    || (planned.s - actual_s).abs() > 3.5
                    || space < 0.35
                    || traffic_braking;
                if yielded {
                    first_fallback = Some(sec);
                }
            }
            // The re-anchored variant reads the planned spatial shape rather
            // than pretending the open-loop timing is still valid. Only the
            // normal driver's already perceived traffic is used as a veto.
            if variant == 3 && sec >= 0.15 && sec < 7.5 {
                let e = &w.vehicles()[ego];
                let tr = w.track();
                let f = tr.frame_at(e.coord.s);
                let actual_s = path[0].s + tr.signed_delta_s(tr.wrap_s(path[0].s), e.coord.s);
                let local = station(path, actual_s);
                let d = w.driver(VehicleId(ego)).unwrap();
                let dims = e.vehicle.params().dimensions;
                let fw = e.vehicle.state().forward().dot(f.lateral).abs().min(1.);
                let half = (dims.width * (1. - fw * fw).sqrt() + dims.length * fw) * 0.5;
                let side = (f.width_left - e.coord.t).min(f.width_right + e.coord.t) - half;
                let gap = d.gap_speeds();
                let unsafe_now = side < 0.48
                    || (local.lat - e.coord.t).abs() > 0.85
                    || (d.last_input().brake > 0.16 && gap.1 + 0.4 < gap.0)
                    || d.has_room_obligation()
                    || d.intent().avoidance.is_some();
                if unsafe_now {
                    pause_until = sec + 0.40;
                    first_fallback.get_or_insert(sec);
                }
            }
            let cmd = if yielded || sec < pause_until {
                None
            } else {
                command(&w, ego, path, sec, variant != 0)
            };
            commanded_ticks += cmd.is_some() as usize;
            let mut commands = [None; 24];
            commands[ego] = cmd;
            w.step_sim_tick_with_commands(&commands[..count]);
        } else {
            w.step_sim_tick();
        }
        let state = &w.vehicles()[ego];
        let tr = w.track();
        let f = tr.frame_at(state.coord.s);
        let hw = state.vehicle.params().dimensions.width * 0.5;
        let heading = (state.vehicle.state().forward().dot(f.lateral)).clamp(-1., 1.);
        let hl = state.vehicle.params().dimensions.length * 0.5;
        let body = hw * (1. - heading * heading).sqrt() + hl * heading.abs();
        let margin = (f.width_left - state.coord.t).min(f.width_right + state.coord.t);
        edge = edge.min(margin);
        body_edge = body_edge.min(margin - body);
        if margin < 0. {
            out_ticks += 1;
        }
        let force = w.diagnostic_car_contact_force(VehicleId(ego)).unwrap();
        let hit = force > 1.;
        peak = peak.max(force);
        if hit && !was_touch {
            touches += 1;
        }
        was_touch = hit;
        let gap = tr.signed_delta_s(w.vehicles()[rival].coord.s, state.coord.s);
        let pair = hl + w.vehicles()[rival].vehicle.params().dimensions.length * 0.5;
        ahead = if gap > pair + 1. { ahead + 1 } else { 0 };
        if ahead >= 60 {
            passed = true;
        }
        behind = if gap < -pair - 4.
            && (state.coord.t
                - w.racing_line_of(VehicleId(ego))
                    .unwrap()
                    .trajectory()
                    .t_at(state.coord.s))
            .abs()
                < 0.7
        {
            behind + 1
        } else {
            0
        };
        if behind >= 60 && sec > 4. {
            retreated = true;
        }
        if let Some(path) = paths.get(mode) {
            let p = at(path, sec + 1. / 60.);
            if sec < 3. {
                sq += (p.lat - state.coord.t).powi(2);
                sq_s += tr.signed_delta_s(state.coord.s, tr.wrap_s(p.s)).powi(2);
                avg += 1;
            }
        }
        attack_ticks += w
            .driver(VehicleId(ego))
            .and_then(|d| d.engagement())
            .is_some_and(|e| e.phase.in_attack()) as usize;
        speed = state.vehicle.state().forward_speed();
        last_sep = gap;
    }
    let label = match variant {
        0 => "raw",
        1 => "guided",
        2 => "guarded",
        _ => "reanchored",
    };
    writeln!(summary,"{},{count},{mode},{label},{touches},{peak:.1},{out_ticks},{edge:.3},{body_edge:.3},{passed},{retreated},{:.3},{:.3},{last_sep:.2},{speed:.2},{attack_ticks},{:.3},{commanded_ticks}",
        src.file_stem().unwrap().to_string_lossy(),(sq/avg.max(1) as f64).sqrt(),(sq_s/avg.max(1) as f64).sqrt(),first_fallback.unwrap_or(-1.))?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut a = std::env::args().skip(1);
    let root = a.next().expect("fixture directory");
    let mut out = BufWriter::new(std::fs::File::create(a.next().expect("output CSV"))?);
    writeln!(out,"case,cars,mode,variant,contact,peak_force_n,out_ticks,min_center_margin,min_body_margin,pass,return_behind,lat_rms_first3,long_rms_first3,final_gap,final_speed,attack_ticks,fallback_sec,commanded_ticks")?;
    let filter = a.next();
    let option = a.next();
    let warm = option.as_deref() == Some("--warm");
    let counts: &[usize] = if warm { &[24] } else { &[2, 3] };
    let guards_only = option.as_deref() == Some("--guarded-only");
    let reactive_only = warm || option.as_deref() == Some("--reanchored-only");
    let mut files = std::fs::read_dir(root)?
        .map(|p| p.map(|x| x.path()))
        .collect::<Result<Vec<_>, _>>()?;
    files.sort();
    for f in files.into_iter().filter(|f| {
        f.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("case-")
            && filter
                .as_ref()
                .is_none_or(|name| f.file_stem().unwrap() == name.as_str())
    }) {
        let s = std::fs::read_to_string(&f)?;
        for &n in counts {
            run(&f, n, "stock", 0, &mut out)?;
            for m in ["go", "retreat", "follow"] {
                if s.lines().any(|l| l.starts_with(&format!("{m},"))) {
                    for version in if guards_only {
                        2..3
                    } else if reactive_only {
                        3..4
                    } else {
                        0..4
                    } {
                        run(&f, n, m, version, &mut out)?;
                    }
                }
            }
        }
        out.flush()?;
    }
    Ok(())
}
