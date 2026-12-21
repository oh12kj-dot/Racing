//! Driving acceptance probe. Diagnostic only; no runtime input or policy changes.
//! See docs/driving-review.md for invocation and metric definitions.
use sim_core::VehicleId;
use sim_vehicle::WheelIndex;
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
    if mode=="R5" && std::env::var_os("DRIVE_V2_WET_ROAD").is_some() { r.diagnostic_set_wet_road_contact(); }
    let only:Option<usize>=std::env::var("DRIVE_V2_SOLO_SLOT").ok().map(|x|x.parse::<usize>().unwrap()-1);
    if let Some(i)=only { r.diagnostic_launch_only(i); }
    if std::env::var_os("DRIVE_V2_LAUNCH_TRACTION").is_some() {r.diagnostic_enable_road_launch_traction();}
    std::fs::create_dir_all("target/exp")?;
    let base = format!("target/exp/{tag}-{mode}-{seed}");
    let mut log = std::fs::File::create(format!("{base}.log"))?;
    let mut csv = if step != 0 {
        let mut out = BufWriter::new(std::fs::File::create(format!("{base}.csv"))?);
        writeln!(out, "tick,car,lap,pos,s,t,v,heading,th,br,steer,clutch,gear,rpm,frontSlip,rearSlip,safe,lead,target,restriction,thSource,brSource,mode,profile,edge,hit,attack,setup,return,opp,pit,paint,loaded_out,loaded_total,vehicle_length,vehicle_width,track_length_m,blue_active,path_owner,wheel_force_long_n,driven_force_n,grip_max,throttle_actual,brake_actual,clutch_actual,gear_actual,engine_curve_nm,closer_front_m,closer_front_id,raw_engine_demand,driven_max_slip,driven_max_grip,stock_same_state,increment_same_state,pulse_stock_accel,pulse_open_accel,pulse_stock_force,pulse_open_force,pulse_stock_remaining_long_grip,pulse_open_remaining_long_grip,pulse_stock_peak_slip,pulse_open_peak_slip,pulse_stock_high_grip,pulse_open_high_grip,quarter_accel,quarter_slip,quarter_usage,half_accel,half_slip,half_usage,threequarter_accel,threequarter_slip,threequarter_usage,tyre_kappa_peak")?;
        Some(out)
    } else {
        None
    };

    let mut m = Measures::default();
    let start_clock=std::time::Instant::now();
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
            if only.is_some_and(|ego| i!=ego) { continue; }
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
                    write!(out, "{:.5},{:.5},{:.3},{},{:.3},{:?},{:?},{:?},{:?},{profile:.3},{edge:.3},{force:.1},{},{},{},{},{},{paint:.3}",
                        axle(0),axle(2),plan.safe_v*3.6,d.safe_bound().1.map_or(0,|id|id+1),plan.v_target*3.6,
                        d.target_restriction(),pedals.throttle,pedals.brake,d.intent().mode,engagement.decision,engagement.setup_decision,
                        engagement.return_decision,engagement.decision_opponent.map_or(0,|id|id+1),st.pit_phase)?;
                    let mut loaded_out=0;
                    let mut loaded_total=0;
                    for wheel in WheelIndex::ALL {
                        let st=&state.wheels[wheel as usize];
                        if !st.grounded || st.load <= 0. { continue; }
                        let Some(hit)=car.vehicle.last_wheel_ground(wheel) else { continue };
                        loaded_total += 1;
                        let c=w.track().world_to_track(hit.point,Some(s));
                        if !w.track().is_within_limits(c) { loaded_out += 1; }
                    }
                    let dim=&car.vehicle.params().dimensions;
                    let blue=r.last_blue_flags().get(i).is_some_and(Option::is_some);
                    write!(out,",{loaded_out},{loaded_total},{:.5},{:.5},{:.8},{},{:?}",
                        dim.length,dim.width,w.track().length(),u8::from(blue),
                                                plan.offset.map(|e|e.owner))?;
                    let pp=car.vehicle.params();
                    let drive=state.wheels.iter().map(|x|x.force_long).sum::<f64>();
                    let driven=sim_vehicle::WheelIndex::ALL.iter().filter(|w|match pp.drivetrain.layout { sim_vehicle::DrivetrainLayout::Rwd => !w.is_front(), sim_vehicle::DrivetrainLayout::Fwd => w.is_front(), _=>true })
                        .map(|w|state.wheels[*w as usize].force_long).sum::<f64>();
                    let grip=state.wheels.iter().fold(0.0_f64,|a,x|a.max(x.grip_usage));
                    let actual=state.last_input;
                    let eng=sim_vehicle::powertrain::torque_at_rpm(&pp.engine.torque_curve,state.engine_rpm);
                    let closest=cars.iter().enumerate().filter_map(|(j,p)|{
                          if j==i || w.is_withdrawn(VehicleId(j)) || status[j].run_state!=0 {return None;}
                          let d=w.track().signed_delta_s(s,p.coord.s);
                          let pd=p.vehicle.params().dimensions;
                          let selfd=pp.dimensions;
                          (d>0. && (p.coord.t-t).abs()<0.5*(pd.width+selfd.width)).then_some((d-0.5*(pd.length+selfd.length),j+1))
                        }).min_by(|a,b|a.0.total_cmp(&b.0)).unwrap_or((f64::INFINITY,0));
                    write!(out,",{drive:.2},{driven:.2},{grip:.4},{:.4},{:.4},{:.4},{},{eng:.2},{:.4},{}",
                        actual.throttle,actual.brake,actual.clutch,actual.gear,closest.0,closest.1)?;
                    let raw=d.diagnostic_before_traction();
                    let drive_w=sim_vehicle::WheelIndex::ALL.iter().filter(|w|match pp.drivetrain.layout { sim_vehicle::DrivetrainLayout::Rwd => !w.is_front(), sim_vehicle::DrivetrainLayout::Fwd => w.is_front(), _=>true });
                    let max_slip=drive_w.clone().map(|w|state.wheels[*w as usize].slip_ratio.abs()).fold(0.,f64::max);
                    let max_grip=drive_w.map(|w|state.wheels[*w as usize].grip_usage).fold(0.,f64::max);
                    let (stk,inc)=d.diagnostic_traction_pedals();
                    write!(out,",{raw:.5},{max_slip:.6},{max_grip:.6},{stk:.6},{inc:.6}")?;
                    if only==Some(i) && std::env::var_os("DRIVE_V2_SKIP_PULSE").is_none() && tick%12==0 && tick<=10*HZ && state.gear>0 && input.brake<0.01
                        && raw>input.throttle+0.03 && format!("{:?}",pedals.throttle)=="TractionLimit"
                        && force==0. && actual.gear==state.gear {
                        let mut raw_input=actual;
                        raw_input.throttle=raw;
                        if let Some([a,b,c,e,f])=w.diagnostic_launch_pulse(id,actual,raw_input,9) {
                           write!(out,",{:.5},{:.5},{:.1},{:.1},{:.1},{:.1},{:.5},{:.5},{:.5},{:.5}",
                               a.0,b.0,a.1,b.1,a.2,b.2,a.3,b.3,a.4,b.4)?;
                           let kp=(std::f64::consts::FRAC_PI_2/pp.tyre.cx).tan()/pp.tyre.bx;
                           write!(out,",{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{:.5},{kp:.5}",c.0,c.3,c.4,e.0,e.3,e.4,f.0,f.3,f.4)?;
                        }
                    }
                    writeln!(out)?;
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
            writeln!(log,"benchmark simulation_and_observer_ms {:.3}",1000.*start_clock.elapsed().as_secs_f64())?;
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
