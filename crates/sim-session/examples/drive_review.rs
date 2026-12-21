//! Matched spectator-preset driving review. No vehicle input or scenario overrides.
//! See docs/driving-review.md for invocation and metric definitions.
use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use std::io::{BufWriter, Write};
use std::path::Path;

const HZ: u64 = 60;
const THRESHOLDS: [f64; 4] = [0.1, 20., 50., 100.];

#[derive(Default)]
struct Car {
    prev: f64,
    launch: [Option<f64>; 4],
    moved: bool,
    yawed: bool,
    stalled: u64,
}

impl Car {
    fn observe_launch(&mut self, frame: u64, speed: f64) {
        for (&kmh, target) in THRESHOLDS.iter().zip(&mut self.launch) {
            if target.is_none() && self.prev < kmh && speed >= kmh {
                let fraction = (speed - kmh) / (speed - self.prev);
                *target = Some((frame as f64 - fraction) / HZ as f64);
            }
        }
        self.prev = speed;
        self.moved |= speed > 2.;
    }
}

#[derive(Default)]
struct Measures {
    cars: [Car; CARS],
    first_checker: Option<u64>,
    invalid: u64,
    early_brake: u64,
    outside: u64,
    centre_off: u64,
    heading: u64,
    excursions: u64,
    slow: u64,
    slow_on_fast_profile: u64,
    stopped: u64,
    longest: u64,
    contact_samples: u64,
    contact_ticks: u64,
    hard_samples: u64,
    peak_kn: f64,
    pressure_kn_s: f64,
    follow: u64,
    slow_follow: u64,
}

fn race(mode: &str, seed: u64, assets: &Path) -> Result<RaceSession, Box<dyn std::error::Error>> {
    let (mut config, spec, arm) = match mode {
        "F5" | "F8" => (
            Pb2Config::app(false, mode[1..].parse()?),
            "formula_x",
            StrategyArm::All,
        ),
        "G5" | "G8" | "W5" | "W8" => (
            Pb2Config::app_gt3(true, mode[1..].parse()?),
            "gt_proto_a",
            StrategyArm::All,
        ),
        "R5" => (Pb2Config::app_road(), "road_supra", StrategyArm::None),
        _ => return Err("Expected F5, F8, G5, G8, W5, W8, or R5".into()),
    };
    if mode.starts_with('W') {
        config.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
    }
    let read = |path: &str| std::fs::read_to_string(assets.join(path));
    let mut session = RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json")?,
        &read(&format!("vehicles/{spec}.spec.json"))?,
        &read("tracks/aoyama_ring.pit.json")?,
        seed,
        arm,
        &config.with_desktop_pits(),
    )?;
    session.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    Ok(session)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    if !(4..=7).contains(&args.len()) {
        return Err("drive_review TAG MODE SEED [GREEN_SECONDS [CSV_STEP [ASSETS]]]".into());
    }
    let tag = &args[1];
    if tag.is_empty()
        || !tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err("TAG may contain only letters, digits, '-' and '_'".into());
    }
    let mode = &args[2];
    let seed: u64 = args[3].parse()?;
    let seconds: u64 = args.get(4).map_or("1200", String::as_str).parse()?;
    let step: u64 = args.get(5).map_or("0", String::as_str).parse()?;
    let assets = Path::new(args.get(6).map_or("assets", String::as_str));
    let deadline = seconds
        .checked_mul(HZ)
        .ok_or("Invalid simulation duration")?;
    let mut r = race(mode, seed, assets)?;
    std::fs::create_dir_all("target/exp")?;
    let base = format!("target/exp/{tag}-{mode}-{seed}");
    let mut log = std::fs::File::create(format!("{base}.log"))?;
    let mut csv = if step != 0 {
        let mut out = BufWriter::new(std::fs::File::create(format!("{base}.csv"))?);
        writeln!(out, "tick,car,lap,pos,s,t,v,heading,th,br,steer,clutch,gear,rpm,frontSlip,rearSlip,safe,lead,target,restriction,thSource,brSource,mode,profile,edge,hit,attack,setup,return,opp,pit,paint")?;
        Some(out)
    } else {
        None
    };

    // Read the actual used delayed/noisy driver view without observing twice.
    let mut witness = if matches!(mode.as_str(), "G5" | "G8" | "W5" | "W8")
        && std::env::var_os("GT3_YIELD_WITNESS").as_deref() == Some(std::ffi::OsStr::new("1"))
    {
        let mut out = BufWriter::new(std::fs::File::create(format!("{base}.gt3-eye.tsv"))?);
        writeln!(
            out,
            "tick\traw_tick\tcar\tpeer\tyield_peer\tsafe_peer\tview_age\tview_complete\tactual_s\tactual_dt\tactual_ds\tactual_kmh\tactual_peer_kmh\tbrake\tthrottle\tpeer_brake\ttarget_kmh\tinteraction_kmh\thard_kmh\tcap_reason\tbrake_reason\tcoast\tseen_s\tseen_ego_t\tseen_ds\tseen_dt\tseen_bumper\tseen_rel_mps\tseen_close_mps\tseen_solo_t\tpath_owner\tpath_form\tpath_t_at_peer"
        )?;
        Some(out)
    } else {
        None
    };
    let mut last_yield = [0u32; CARS];
    let mut m = Measures::default();
    let secs = |ticks: u64| ticks as f64 / HZ as f64;
    loop {
        r.step(1);
        let Some(green) = r.green_tick() else {
            continue;
        };
        let tick = r.sim_tick() - green;
        let w = r.world();
        let cars = w.vehicles();
        let status = r.car_status();
        let mut crossed = 0;
        let mut retired = 0;
        let mut contact = false;
        for (i, (car, st)) in cars.iter().zip(&status).enumerate() {
            if r.checker_crossing(i).is_some() {
                m.first_checker.get_or_insert(tick);
                crossed += 1;
                continue;
            }
            if st.run_state != 0 {
                retired += 1;
                continue;
            }
            let id = VehicleId(i);
            let state = car.vehicle.state();
            let speed = state.forward_speed() * 3.6;
            let (s, t) = (car.coord.s, car.coord.t);
            let forward = state.forward();
            let frame = w.track().frame_at(s);
            let tangent = frame.tangent;
            let heading = (forward.x * tangent.z - forward.z * tangent.x)
                .atan2(forward.x * tangent.x + forward.z * tangent.z);
            let line = w.racing_line_of(id).unwrap();
            let (lo, hi) = line.corridor().white_bounds(s);
            // The planner's white-line corridor includes the car's half-width
            // and a reserve. Track a centre crossing of the paint independently.
            let edge = (hi - t).min(t - lo);
            let paint = (frame.width_left - t).min(t + frame.width_right);
            let profile = line.speed_profile().v_at(s) * 3.6;
            let input = w.last_tick_inputs()[i];
            let force = w.last_vehicle_contact(id).map_or(0., |e| e.force.length());
            if ![speed, s, t, heading, force]
                .into_iter()
                .all(f64::is_finite)
                || state.recovered_steps != 0
            {
                m.invalid += 1;
            }
            if force > 0. {
                contact = true;
                m.contact_samples += 1;
                m.pressure_kn_s += force / 60000.;
                m.peak_kn = m.peak_kn.max(force * 0.001);
                if force > 50_000.0 {
                    m.hard_samples += 1;
                    let d = w.driver(id).unwrap();
                    writeln!(
                        log,
                        "impact {:.3} {} s={s:.1} t={t:.1} v={speed:.1} hit={:.2} edge={edge:.2} paint={paint:.2} lead={:?} atk={} restr={:?}",
                        secs(tick), i + 1, force / 1_000.0, d.safe_bound().1.map(|x| x + 1),
                        d.engagement_status().decision, d.target_restriction()
                    )?;
                }
            }
            let c = &mut m.cars[i];
            c.observe_launch(tick, speed);
            m.early_brake += u64::from(c.moved && c.launch[3].is_none() && input.brake > 0.1);
            if st.pit_phase == 0 {
                m.outside += u64::from(edge < 0.);
                m.centre_off += u64::from(paint < 0.);
                m.heading += u64::from(heading.abs() > 0.40);
                if !c.yawed && heading.abs() > 1.3 {
                    c.yawed = true;
                    m.excursions += 1;
                    writeln!(
                        log,
                        "yaw {} {:.2} s={s:.1} t={t:.1} heading={heading:.3} v={speed:.2}",
                        i + 1,
                        secs(tick)
                    )?;
                } else if heading.abs() < 0.5 {
                    c.yawed = false;
                }
                if tick > 45 * HZ {
                    m.slow += u64::from(speed < 60.);
                    m.slow_on_fast_profile += u64::from(speed < 60. && profile > 110.);
                    if speed.abs() < 7.2 {
                        c.stalled += 1;
                        m.stopped += 1;
                        m.longest = m.longest.max(c.stalled);
                        if c.stalled == 3 * HZ {
                            writeln!(log,"stopped {} {:.2} s={s:.1} t={t:.1} heading={heading:.3} v={speed:.2}",i+1,secs(tick))?;
                        }
                    } else {
                        c.stalled = 0;
                    }
                    if tick % 6 == 0
                        && cars.iter().enumerate().any(|(j, other)| {
                            let ahead = w.track().signed_delta_s(s, other.coord.s);
                            j != i
                                && (0.5..20.).contains(&ahead)
                                && (other.coord.t - t).abs() < 2.5
                                && status[j].pit_phase == 0
                                && status[j].run_state == 0
                        })
                    {
                        m.follow += 1;
                        m.slow_follow += u64::from(profile > 110. && speed < 70.);
                    }
                }
            } else {
                c.stalled = 0;
                c.yawed = false;
            }
            if let Some(out) = &mut witness {
                let d = w.driver(id).unwrap();
                let (yield_count, yield_id) = d.start_yield_debug();
                let yield_id = yield_id.filter(|_| yield_count != last_yield[i]);
                last_yield[i] = yield_count;
                if (660..=1020).contains(&tick) && matches!(i, 1 | 15) {
                    // Always keep the historical rival, even if a different cap now binds.
                    let focus = if i == 1 { 0 } else { 13 };
                    let (safe, safe_id) = d.safe_bound();
                    let plan = d.plan();
                    let eye = d.perceived();
                    let view = d.traffic();
                    let tr = line.trajectory();
                    let yaw = sim_math::wrap_angle(eye.heading_error + tr.heading_offset_at(eye.s));
                    let eye_t_dot = eye.speed.max(0.0) * yaw.sin();
                    for peer in view.relative_cars(w.track()).filter(|p| {
                        p.id == focus || yield_id == Some(p.id) || safe_id == Some(p.id)
                    }) {
                        let j = peer.id as usize;
                        let other = &cars[j];
                        let ds_true = w.track().signed_delta_s(s, other.coord.s);
                        let side = peer.t - eye.t;
                        let close = ((eye_t_dot - peer.t_dot) * side.signum()).max(0.0);
                        let bumper = peer.ds - car.vehicle.params().dimensions.length * 0.5
                            - peer.half_length;
                        let peer_station = w.track().wrap_s(eye.s + peer.ds);
                        let solo_t = tr.t_at(peer_station);
                        let (owner, form, path_t) = plan.offset.map_or(
                            ("None".to_string(), "Solo", solo_t),
                            |p| {
                                let form = match p.lateral {
                                    sim_driver::LateralPath::Lane(_) => "Lane",
                                    sim_driver::LateralPath::Offset(_) => "Offset",
                                    sim_driver::LateralPath::Settling(_) => "Settling",
                                };
                                (
                                    format!("{:?}", p.owner),
                                    form,
                                    solo_t + p.lateral.dt(w.track(), peer_station),
                                )
                            },
                        );
                        write!(
                            out,
                            "{tick}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{s:.4}\t{:.5}\t{ds_true:.5}\t{speed:.5}\t{:.5}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:.6}\t{:?}\t{:?}\t{}",
                            r.sim_tick(), i + 1, j + 1, yield_id.map_or(0, |k| k + 1),
                            safe_id.map_or(0, |k| k + 1), view.snapshot().age_ticks().unwrap_or(u64::MAX),
                            view.is_complete(), other.coord.t - t, other.vehicle.state().forward_speed() * 3.6,
                            input.brake, input.throttle, w.last_tick_inputs()[j].brake, plan.v_target * 3.6,
                            safe * 3.6, d.hard_bound_for_tests() * 3.6, d.target_restriction(),
                            d.pedal_restrictions().brake, plan.gap_coast
                        )?;
                        writeln!(
                            out,
                            "\t{:.5}\t{:.5}\t{:.5}\t{side:.5}\t{bumper:.5}\t{:.5}\t{close:.5}\t{solo_t:.5}\t{owner}\t{form}\t{path_t:.5}",
                            eye.s, eye.t, peer.ds, peer.s_dot - eye.speed
                        )?;
                    }
                }
            }
            if let Some(out) = &mut csv {
                if tick % step == 0 {
                    let d = w.driver(id).unwrap();
                    let plan = d.plan();
                    let pedals = d.pedal_restrictions();
                    let engagement = d.engagement_status();
                    let axle = |k: usize| {
                        state.wheels[k]
                            .slip_ratio
                            .min(state.wheels[k + 1].slip_ratio)
                    };
                    write!(out, "{tick},{},{},{},{s:.3},{t:.3},{speed:.3},{heading:.4},{:.4},{:.4},{:.4},{:.4},{},{:.1},",
                        i+1,car.laps_completed,st.position,input.throttle,input.brake,input.steer,input.clutch,input.gear,state.engine_rpm)?;
                    writeln!(out, "{:.5},{:.5},{:.3},{},{:.3},{:?},{:?},{:?},{:?},{profile:.3},{edge:.3},{force:.1},{},{},{},{},{},{paint:.3}",
                        axle(0),axle(2),plan.safe_v*3.6,d.safe_bound().1.map_or(0,|id|id+1),plan.v_target*3.6,
                        d.target_restriction(),pedals.throttle,pedals.brake,d.intent().mode,engagement.decision,engagement.setup_decision,
                        engagement.return_decision,engagement.decision_opponent.map_or(0,|id|id+1),st.pit_phase)?;
                }
            }
        }
        m.contact_ticks += u64::from(contact);
        let done = tick >= deadline || crossed + retired == CARS;
        if done || tick == 45 * HZ || tick % (60 * HZ) == 0 {
            writeln!(log, concat!(
                "m={} seed={} t={:.2} win={:.2} chk={} dnf={} bad={} passes={} stops={} br={:.2} off={:.2}",
                " slip={:.2} spin={} slow={:.1} fastslow={:.1} stuck={:.1} longest={:.1} tail={:.1} slowlead={:.1}",
                " hit={} hitTicks={} hard={} peak={:.2} score={:.2} centreOff={:.2}"
            ), mode,seed,secs(tick),secs(m.first_checker.unwrap_or(0)),crossed,retired,m.invalid,
                r.passes().len(),status.iter().map(|x| x.stops).sum::<u32>(),secs(m.early_brake),
                secs(m.outside),secs(m.heading),m.excursions,secs(m.slow),secs(m.slow_on_fast_profile),
                secs(m.stopped),secs(m.longest),m.follow as f64 / 10.,m.slow_follow as f64 / 10.,
                m.contact_samples,m.contact_ticks,m.hard_samples,m.peak_kn,m.pressure_kn_s,secs(m.centre_off))?;
        }
        if tick == 45 * HZ || done && tick < 45 * HZ {
            for (i, kmh) in THRESHOLDS.iter().enumerate() {
                let mut times: Vec<_> = m.cars.iter().filter_map(|c| c.launch[i]).collect();
                times.sort_by(f64::total_cmp);
                let n = times.len();
                if n > 0 {
                    let median = (times[(n - 1) / 2] + times[n / 2]) * 0.5;
                    writeln!(
                        log,
                        "launch {:.5} {median:.5} {:.5} n={n} kmh={kmh}",
                        times[0],
                        times[n - 1]
                    )?;
                } else {
                    writeln!(log, "launch NaN NaN NaN n=0 kmh={kmh}")?;
                }
            }
        }
        if done {
            break;
        }
    }
    if let Some(out) = &mut witness {
        out.flush()?;
    }
    if let Some(out) = &mut csv {
        out.flush()?;
    }
    let green = r.green_tick().ok_or("No green signal")?;
    for pass in r.passes() {
        writeln!(
            log,
            "pass {:.3} {} {}",
            secs(pass.tick.saturating_sub(green)),
            pass.car + 1,
            pass.opponent.map_or(0, |id| id + 1)
        )?;
    }
    writeln!(
        log,
        "order {:?} checks {:?} pits {:?} stops {:?}",
        r.classification()
            .into_iter()
            .map(|i| i + 1)
            .collect::<Vec<_>>(),
        (0..CARS).map(|i| r.checker_crossing(i)).collect::<Vec<_>>(),
        r.pit_entry_laps(),
        r.car_status().iter().map(|x| x.stops).collect::<Vec<_>>()
    )?;
    println!("{base}.log");
    Ok(())
}
