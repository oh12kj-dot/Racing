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
    let qa_prior = std::env::var_os("SIM_QA_PRIOR_CAPACITY").is_some();

    let qa_route = std::env::var_os("SIM_QA_TRACE_MERGE").is_some();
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
    let qa_window=std::env::var_os("SIM_QA_NATIVE_WINDOW").is_some();
    let qa_long_window=qa_window && std::env::var_os("SIM_QA_NATIVE_LONG_WINDOW").is_some();
    let qa_stop_world=if qa_long_window {1274}else{1218};
    let qa_deadline=if qa_long_window {1200}else{1140};
    if std::env::var_os("SIM_QA_SINGLE_NATIVE_ADMIT").is_some() && (mode!="F8" || seed!=88579
        || (!qa_window && deadline!=1080) || (qa_window && deadline!=qa_deadline)) {
        return Err("disposable native admission lab must stop at green tick1080".into());
    }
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

    let mut m = Measures::default();
    let mut qa_prev: Option<sim_driver::PlanOffset> = None;
    let secs = |ticks: u64| ticks as f64 / HZ as f64;
    loop {
        let phys_before=r.world().sim_tick();
        r.step(1);
        if qa_window && r.world().qa17_window_stop() {
            if r.world().qa17_window_stop(){assert_eq!(r.world().sim_tick(),phys_before,"blocked step must not publish physics");}
            eprintln!("native-window stopped before next physics; world={}, green={:?}, accepted_until_world={}",r.world().sim_tick(),r.green_tick(),r.world().sim_tick());
            break;
        }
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
            if i == 16 && (1078..=1082).contains(&tick) && std::env::var_os("SIM_QA_17_EXACT").is_some() {
                eprintln!("qa17truth tick={} green={} world={} s={:.12} t={:.12} speed={:.12}",tick,green,r.sim_tick(),car.coord.s,car.coord.t,state.forward_speed());
            }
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
            if qa_prior && ((mode=="F5" && ((i==22 && [970,1020,1080,1130].contains(&tick)) || (i==7 && [660,690,710].contains(&tick))))
                || (mode=="F8" && ((i==16 && [930,980,1030,1080].contains(&tick)) || (i==5 && [650,680,695].contains(&tick))))) {
                let d=w.driver(id).unwrap();
                let r=d.perceived();
                if let Some(p)=d.plan().offset {
                    let all: Vec<_>=d.traffic().relative_cars(w.track()).map(|o|(o.id+1,o.ds,o.t,o.s_dot,o.t_dot,o.yaw_rel,o.half_length,o.half_width)).collect();
                    let tr=line.trajectory();
                    let env=sim_line::PerformanceEnvelope::from_params(car.vehicle.params());
                    writeln!(log,"priorobs {tick} own={} {:.6} {:.6} {:.6} {:?} {all:?}",i+1,r.s,r.t,r.speed,d.lane_debug().0.map(|o|o.2))?;
                    for ix in 0..=320 {
                        let at=w.track().wrap_s(r.s+ix as f64);
                        let (lo,hi)=line.corridor().white_bounds(at);
                        let bank=w.track().frame_at(at).banking;
                        let lat=[30.,40.,50.,60.,70.].map(|v| env.max_lat_accel(v,bank,1.,1.).min(env.max_lat_accel(v,bank,1.,-1.)));
                        writeln!(log,"priorline {tick} own={} {ix} {at:.6} {lo:.6} {hi:.6} {:.8} {:.8} {:.8} {:.10} {:.10} {:.10} {lat:?}",
                            i+1,tr.t_at(at),tr.heading_offset_at(at),tr.curvature_at(at),p.lateral.dt(w.track(),at),p.lateral.dt1(w.track(),at),p.lateral.dt2(w.track(),at))?;
                    }
                }
            }
            if qa_route && i==11 && (1490..=1575).contains(&tick) {
                let d=w.driver(id).unwrap();
                let r=d.perceived();
                if let Some(current)=d.plan().offset {
                    let allies: Vec<_> = d.traffic().relative_cars(w.track())
                        .map(|o| (o.id+1,o.ds,o.t,o.s_dot,o.t_dot,o.yaw_rel,o.half_length,o.half_width)).collect();
                    let vp = car.vehicle.params();
                    let env = sim_line::PerformanceEnvelope::from_params(vp);
                    writeln!(log, "scanobs {tick} {:.6} {:.6} {:.6} {:.6} {allies:?}", r.s,r.t,r.speed,r.heading_error)?;
                    let tr=line.trajectory();
                    for ix in 0..=180 {
                        let ds=ix as f64;
                        let at=w.track().wrap_s(r.s+ds);
                        let (lo,hi)=line.corridor().white_bounds(at);
                        let bank=w.track().frame_at(at).banking;
                        let va = [25.,35.,45.,55.,65.].map(|v| env.max_lat_accel(v,bank,1.0,1.0).min(env.max_lat_accel(v,bank,1.0,-1.0)));
                        let older=qa_prev.unwrap_or(current).lateral;
                        writeln!(log, "scanline {tick} {ix} {at:.6} {lo:.6} {hi:.6} {:.8} {:.8} {:.8} {:.10} {:.10} {:.10} {va:?}",
                            tr.t_at(at),tr.heading_offset_at(at),tr.curvature_at(at),
                            older.dt(w.track(),at),older.dt1(w.track(),at),older.dt2(w.track(),at))?;
                    }
                    let branches = [qa_prev.unwrap_or(current),current];
                    for (k, route) in branches.into_iter().enumerate() {
                        let tr=line.trajectory();
                        let (lo_self,hi_self)=line.corridor().white_bounds(r.s);
                        for ds in [0.0,10.0,20.0,30.0,40.0,50.0,60.0,75.0,90.0,105.0,115.0,125.0,135.0,150.0] {
                            let at=w.track().wrap_s(r.s+ds);
                            let y=tr.t_at(at)+route.lateral.dt(w.track(),at);
                            let (lo,hi)=line.corridor().white_bounds(at);
                            let curvature=route.lateral.kappa_path(w.track(),tr,at);
                            let v=r.speed;
                            let solo=line.speed_profile().v_at(at);
                            writeln!(log, "probe {tick} {k} {ds:.3} {at:.3} {y:.3} {lo:.3} {hi:.3} {curvature:.6} {v:.3} {solo:.3} {lo_self:.3} {hi_self:.3}")?;
                        }
                    }
                    qa_prev=Some(current);
                }
            }
            if qa_route && (540..=1710).contains(&tick) && [9, 11, 22].contains(&i) {
                let d = w.driver(id).unwrap();
                let p = d.plan();
                let r = d.perceived();
                let a = p.offset.map(|z| {
                    let tr = line.trajectory();
                    let route = [0.0, 15.0, 30.0, 60.0].map(|ds| {
                        let at = w.track().wrap_s(r.s + ds);
                        tr.t_at(at) + z.lateral.dt(w.track(), at)
                    });
                    (z.owner, z.path, route)
                });
                let car_view: Vec<_> = d.traffic().relative_cars(w.track())
                    .filter(|j| [9,11,22].contains(&(j.id as usize)))
                    .map(|j| (j.id+1,j.ds,j.t,j.s_dot,j.t_dot,j.yaw_rel)).collect();
                let (merge, held) = d.lane_debug();
                let n = d.traffic_snapshot();
                writeln!(log, "qa {tick} {} pos={} s={s:.3} y={t:.3} v={speed:.2} steer={:.4} th={:.3} br={:.3} p=({:.3},{:.3},{:.2}) sample={:?} route={a:?} merge={merge:?} held={held} aim={:.3} bound={:.2} target={:.2} lead={:?} gap={:?} mode={:?} avoid={:?} res={:?} view={car_view:?}",
                    i+1, st.position,input.steer,input.throttle,input.brake,r.s,r.t,r.speed*3.6,n.sample_tick(),p.t_target,p.safe_v*3.6,p.v_target*3.6,d.safe_bound().1.map(|x|x+1),d.gap(),d.intent().mode,d.intent().avoidance,d.target_restriction())?;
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
        let done = tick >= deadline || crossed + retired == CARS || (qa_window && r.world().sim_tick()>=qa_stop_world);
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
