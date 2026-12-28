//! Matched spectator-preset driving review. No vehicle input or scenario overrides.
//! See docs/driving-review.md for invocation and metric definitions.
use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use std::io::{BufWriter, Write};
use std::path::Path;

#[cfg(feature = "snapshot-file-tools")]
#[path = "support/window.rs"]
mod snapshot_window;

const HZ: u64 = 60;
const THRESHOLDS: [f64; 4] = [0.1, 20., 50., 100.];

#[derive(Default)]
struct Car {
    prev: f64,
    launch: [Option<f64>; 4],
    moved: bool,
    yawed: bool,
    stalled: u64,
    recovered_steps: u64,
}

fn invalid_recovery_sample(previous: &mut u64, current: u64, interval: bool) -> bool {
    let changed = current != *previous;
    *previous = current;
    if interval {
        changed
    } else {
        current != 0
    }
}

// An interval beginning inside the hysteresis band cannot know its earlier
// excursion latch. Conservatively wait for the original reset threshold.
fn starting_yaw_latch(heading: f64, racing: bool) -> bool {
    racing && heading.abs() >= 0.5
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

fn race(
    mode: &str,
    seed: u64,
    assets: &Path,
    v2: bool,
    personas: bool,
) -> Result<RaceSession, Box<dyn std::error::Error>> {
    // A trailing C turns on the severe-contact consequence, as the app and collision_eval do.
    let (mode, consequence) = match mode.strip_suffix('C') {
        Some(rest) => (rest, true),
        None => (mode, false),
    };
    // A trailing W runs the same preset in the wet (W5/W8 stay the GT3 names).
    let (base, wet) = match mode.strip_suffix('W') {
        Some(base) => (base, true),
        None => (mode, mode.starts_with('W')),
    };
    let (mut config, spec, arm) = match base {
        "F5" | "F8" => (
            Pb2Config::app(false, base[1..].parse()?),
            "formula_x",
            StrategyArm::All,
        ),
        "G5" | "G8" | "W5" | "W8" => (
            Pb2Config::app_gt3(true, base[1..].parse()?),
            "gt_proto_a",
            StrategyArm::All,
        ),
        "R5" | "R8" => (
            Pb2Config::app_road_laps(base[1..].parse()?),
            "road_supra",
            StrategyArm::None,
        ),
        _ => return Err("Expected F5, F8, G5, G8, W5, W8, R5, or R8, with W added for the wet (F5W) and C for the contact consequence (G5C)".into()),
    };
    config.racecraft_v2 = v2;
    config.personas = personas.then_some(seed);
    if wet {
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
    session.configure_contact_consequence(consequence);
    Ok(session)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[allow(unused_mut)]
    let mut args: Vec<_> = std::env::args().collect();
    #[cfg(feature = "snapshot-file-tools")]
    let window = snapshot_window::Window::parse(&mut args)?;
    #[cfg(not(feature = "snapshot-file-tools"))]
    if args.iter().any(|arg| arg == "--from" || arg == "--for") {
        return Err("snapshot intervals require --features snapshot-file-tools".into());
    }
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
    // A TAG that starts with "v2" drives as the product does (racecraft v2); any other tag drives
    // the old way. "v2m5..." has only the parts of the mask 5.
    let v2 = tag.starts_with("v2");
    // "v2p..." is the product with driver personalities, the roster drawn from the race seed.
    let mut r = race(mode, seed, assets, v2, tag.starts_with("v2p"))?;
    if v2 {
        let digits: String = tag
            .strip_prefix("v2m")
            .unwrap_or("")
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        r.set_racecraft_parts(digits.parse().unwrap_or(u32::MAX));
    }
    #[cfg(feature = "snapshot-file-tools")]
    let window_range = if let Some(window) = window {
        r = window.resume(&r)?;
        Some((r.sim_tick(), u64::from(window.ticks)))
    } else {
        None
    };
    #[cfg(not(feature = "snapshot-file-tools"))]
    let window_range: Option<(u64, u64)> = None;
    let launch_visible = window_range.is_none() || r.green_tick().is_none();
    let initial_stops = if window_range.is_some() {
        r.car_status().iter().map(|car| car.stops).sum()
    } else {
        0u32
    };
    let initial_passes = if window_range.is_some() {
        r.passes().len()
    } else {
        0
    };
    std::fs::create_dir_all("target/exp")?;
    let suffix = if window_range.is_some() {
        "-window"
    } else {
        ""
    };
    let base = format!("target/exp/{tag}-{mode}-{seed}{suffix}");
    let mut log = std::fs::File::create(format!("{base}.log"))?;
    if let Some((start, duration)) = window_range {
        writeln!(
            log,
            "diagnostic carry-over; tick {start}, {duration} ticks; not valid for gates"
        )?;
    }
    let mut csv = if step != 0 {
        let mut out = BufWriter::new(std::fs::File::create(format!("{base}.csv"))?);
        if window_range.is_some() {
            writeln!(out, "# diagnostic carry-over; not valid for gates")?;
        }
        writeln!(out, "tick,car,lap,pos,s,t,v,heading,th,br,steer,clutch,gear,rpm,frontSlip,rearSlip,safe,lead,target,restriction,thSource,brSource,mode,profile,edge,hit,attack,setup,return,opp,pit,paint,vfree,vgap,fpCap,fpCorner,fpHorizon,fpPace,fpPath,limiter,rpeer,pds,pt,pv,phase,held,lawKind,lawH,owner,pathKind,latTarget,tTarget,avoid,blue,hl,hw,cx")?;
        Some(out)
    } else {
        None
    };

    // The reasons, for looking into a race afterwards without running it again: what every driver
    // compared, the path it follows and how the car lies on it. Same rows as the main table.
    let mut why = if step != 0 && v2 {
        let mut out = BufWriter::new(std::fs::File::create(format!("{base}.why.csv"))?);
        if window_range.is_some() {
            writeln!(out, "# diagnostic carry-over; not valid for gates")?;
        }
        writeln!(out, "tick,car,kind,rival,side,choR,choL,askR,askL,keepT,keepScore,lineT,bestScore,bestKind,hitT,meets,gained,options,refRoad,refPath,refCars,why,besideR,besideL,room,giveV,giveCar,pathR,pathL,span,start,lineAt,pathAt,pathSlope,pathKappa,lineKappa,roadKappa,roadLo,roadHi,yawRate,slip,gripF,gripR,eye,need,fearA,fearDv,fearWorst,payNeeds,payGain,paySide,payShare")?;
        Some(out)
    } else {
        None
    };
    let mut last_choice = [(0_u8, 0_u32, 0_i8); CARS];

    let mut m = Measures::default();
    if window_range.is_some() {
        let status = r.car_status();
        for (i, (metrics, entry)) in m.cars.iter_mut().zip(r.world().vehicles()).enumerate() {
            let state = entry.vehicle.state();
            metrics.prev = state.forward_speed() * 3.6;
            metrics.moved = metrics.prev > 2.0;
            metrics.recovered_steps = state.recovered_steps;
            let tangent = r.world().track().frame_at(entry.coord.s).tangent;
            let forward = state.forward();
            let heading = (forward.x * tangent.z - forward.z * tangent.x)
                .atan2(forward.x * tangent.x + forward.z * tangent.z);
            metrics.yawed = starting_yaw_latch(
                heading,
                status[i].pit_phase == 0 && status[i].run_state == 0,
            );
            if let Some(d) = r.world().driver(VehicleId(i)) {
                let c = d.racecraft_trace();
                last_choice[i] = (c.kind, c.rival, c.side as i8);
            }
        }
    }
    let mut green_observed_ticks = 0u64;
    let secs = |ticks: u64| ticks as f64 / HZ as f64;
    loop {
        if window_range.is_some_and(|(start, duration)| r.sim_tick() - start >= duration) {
            break;
        }
        r.step(1);
        let Some(green) = r.green_tick() else {
            continue;
        };
        green_observed_ticks += 1;
        let tick = r.sim_tick() - green;
        let w = r.world();
        let cars = w.vehicles();
        let status = r.car_status();
        let mut crossed = 0;
        let mut retired = 0;
        let mut contact = false;
        for (i, (car, st)) in cars.iter().zip(&status).enumerate() {
            if r.checker_crossing(i).is_some() {
                if window_range.is_none_or(|(start, _)| {
                    r.checker_crossing(i)
                        .is_some_and(|(_, crossing)| crossing > start)
                }) {
                    m.first_checker.get_or_insert(tick);
                }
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
            let recovered = invalid_recovery_sample(
                &mut m.cars[i].recovered_steps,
                state.recovered_steps,
                window_range.is_some(),
            );
            if ![speed, s, t, heading, force]
                .into_iter()
                .all(f64::is_finite)
                || recovered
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
            if launch_visible {
                c.observe_launch(tick, speed);
                m.early_brake += u64::from(c.moved && c.launch[3].is_none() && input.brake > 0.1);
            }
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
            if let Some(out) = &mut why {
                let d = w.driver(id).unwrap();
                let c = d.racecraft_trace();
                // Every change of mind at its own tick.
                let choice = (c.kind, c.rival, c.side as i8);
                if choice != last_choice[i] {
                    last_choice[i] = choice;
                    writeln!(
                        log,
                        "choice {:.3} {} s={s:.1} t={t:.1} v={speed:.1} kind={} rival={} side={} to=({:.1},{:.1}) why={} keep={:.2}/{:.2} line={:.2} best={:.2}",
                        secs(tick), i + 1, c.kind, c.rival, c.side, c.chosen.0, c.chosen.1, c.why,
                        c.keep_time, c.keep_score, c.line_time, c.best_score
                    )?;
                }
                if tick % step == 0 {
                    let (track, tr) = (w.track(), line.trajectory());
                    let path = d.plan().offset.as_ref().map(|o| o.lateral);
                    let at = tr.t_at(s);
                    let (r, l) = match path {
                        Some(LateralPath::Share(p)) => p.widths(),
                        _ => (0.0, 0.0),
                    };
                    write!(out, "{tick},{},{},{},{},{:.2},{:.2},{:.2},{:.2},{:.3},{:.3},{:.3},{:.3},{},{:.2},{},{},{},{},{},{},{},{},{},{:.2},{:.2},{},",
                        i + 1, c.kind, c.rival, c.side, c.chosen.0, c.chosen.1, c.asked.0, c.asked.1,
                        c.keep_time, c.keep_score, c.line_time, c.best_score, c.best_kind, c.hit,
                        u8::from(c.meets), c.gained, c.options, c.refused[0], c.refused[1], c.refused[2],
                        c.why, c.beside.0, c.beside.1, c.least_room, c.give_way.0 * 3.6, c.give_way.1)?;
                    let grip = |k: usize| {
                        state.wheels[k]
                            .grip_usage
                            .max(state.wheels[k + 1].grip_usage)
                    };
                    let v = state.velocity;
                    let (ax, ay) = (
                        v.x * forward.x + v.z * forward.z,
                        v.x * -forward.z + v.z * forward.x,
                    );
                    writeln!(out, "{r:.2},{l:.2},{:.1},{:.1},{at:.3},{:.3},{:.4},{:.5},{:.5},{:.5},{lo:.2},{hi:.2},{:.4},{:.4},{:.2},{:.2},{},{:.2},{:.2},{:.2},{},{:.2},{:.2},{},{:.3}",
                        path.map_or(0.0, |p| p.span()), path.map_or(0.0, |p| p.start_s()),
                        at + path.map_or(0.0, |p| p.dt(track, s)), path.map_or(0.0, |p| p.dt1(track, s)),
                        path.map_or(tr.curvature_at(s), |p| p.kappa_path(track, tr, s)),
                        tr.curvature_at(s), frame.curvature,
                        state.angular_velocity.y, ay.atan2(ax.abs().max(1.0)), grip(0), grip(2), d.eye_status().0, c.need, c.fear.0, c.fear.1, u8::from(c.fear.2), c.unpaid.0, c.unpaid.1, c.unpaid.2, c.unpaid.3)?;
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
                    write!(out, "{:.5},{:.5},{:.3},{},{:.3},{:?},{:?},{:?},{:?},{profile:.3},{edge:.3},{force:.1},{},{},{},{},{},{paint:.3},",
                        axle(0),axle(2),plan.safe_v*3.6,d.safe_bound().1.map_or(0,|id|id+1),plan.v_target*3.6,
                        d.target_restriction(),pedals.throttle,pedals.brake,d.intent().mode,engagement.decision,engagement.setup_decision,
                        engagement.return_decision,engagement.decision_opponent.map_or(0,|id|id+1),st.pit_phase)?;
                    // Read-only cause columns (docs/driving/baseline.md): speeds in km/h, car
                    // numbers from 1 (0 is none), the peer as this driver saw it.
                    let peer = d.target_restriction_peer().or(d.safe_bound().1);
                    let seen = peer.and_then(|p| d.traffic().car(p, w.track()));
                    let (law_h, law_kind) = d.gap_law_for_tests();
                    let lateral = plan.offset.as_ref();
                    let kind = lateral.map_or("-", |o| match o.lateral {
                        LateralPath::Offset(_) => "Offset",
                        LateralPath::Settling(_) => "Settling",
                        LateralPath::Lane(_) => "Lane",
                        LateralPath::Share(_) => "Share",
                    });
                    let owner = lateral.map_or("-".into(), |o| format!("{:?}", o.owner));
                    let target = lateral.map_or(0., |o| o.lateral.target());
                    let bound = car.vehicle.params().collision_box();
                    let kmh = |v: f64| v * 3.6;
                    write!(
                        out,
                        "{:.2},{:.2},",
                        kmh(d.gap_speeds().0),
                        kmh(d.gap_speeds().1)
                    )?;
                    for v in d.free_parts() {
                        write!(out, "{:.2},", kmh(v))?;
                    }
                    write!(
                        out,
                        "{},{},{:.2},{:.2},{:.2},{},{:.2},{law_kind},{law_h:.2},",
                        d.limiter_debug().0,
                        d.target_restriction_peer().map_or(0, |id| id + 1),
                        seen.map_or(f64::NAN, |c| c.ds),
                        seen.map_or(f64::NAN, |c| c.t),
                        seen.map_or(f64::NAN, |c| kmh(c.s_dot)),
                        engagement
                            .belief
                            .map_or("-".into(), |b| format!("{:?}", b.phase)),
                        engagement.held_up_fraction.unwrap_or(f64::NAN)
                    )?;
                    writeln!(
                        out,
                        "{owner},{kind},{target:.2},{:.2},{},{},{:.3},{:.3},{:.3}",
                        plan.t_target,
                        d.intent()
                            .avoidance
                            .map_or("-", |a| if a.lateral_target.is_some() {
                                "Lateral"
                            } else {
                                "BrakeOnly"
                            }),
                        u8::from(r.last_blue_flags().get(i).is_some_and(|f| f.is_some())),
                        0.5 * bound.length,
                        0.5 * bound.width,
                        bound.center_x
                    )?;
                }
            }
        }
        m.contact_ticks += u64::from(contact);
        let done = window_range.map_or(tick >= deadline, |(start, duration)| {
            r.sim_tick() - start >= duration
        }) || crossed + retired == CARS;
        if done || tick == 45 * HZ || tick % (60 * HZ) == 0 {
            writeln!(log, concat!(
                "m={} seed={} t={:.2} win={:.2} chk={} dnf={} bad={} passes={} stops={} br={:.2} off={:.2}",
                " slip={:.2} spin={} slow={:.1} fastslow={:.1} stuck={:.1} longest={:.1} tail={:.1} slowlead={:.1}",
                " hit={} hitTicks={} hard={} peak={:.2} score={:.2} centreOff={:.2}"
            ), mode,seed,secs(tick),secs(m.first_checker.unwrap_or(0)),crossed,retired,m.invalid,
                r.passes().len() - initial_passes,status.iter().map(|x| x.stops).sum::<u32>() - initial_stops,secs(m.early_brake),
                secs(m.outside),secs(m.heading),m.excursions,secs(m.slow),secs(m.slow_on_fast_profile),
                secs(m.stopped),secs(m.longest),m.follow as f64 / 10.,m.slow_follow as f64 / 10.,
                m.contact_samples,m.contact_ticks,m.hard_samples,m.peak_kn,m.pressure_kn_s,secs(m.centre_off))?;
        }
        if launch_visible && (tick == 45 * HZ || done && tick < 45 * HZ) {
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
    if let Some((start, requested)) = window_range {
        writeln!(
            log,
            "interval_start={} requested_ticks={} elapsed_ticks={} observed_green_ticks={}",
            start,
            requested,
            r.sim_tick() - start,
            green_observed_ticks
        )?;
        writeln!(log, "race_total: following classification, pit entries, stops and racecraft counters are cumulative, not interval counts")?;
    }
    let green = r.green_tick().unwrap_or(r.sim_tick());
    for pass in &r.passes()[initial_passes..] {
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
    if v2 {
        for i in 0..CARS {
            if let Some(d) = r.world().driver(VehicleId(i)) {
                writeln!(
                    log,
                    "{}racecraft {} {:?}",
                    if window_range.is_some() {
                        "race_total_"
                    } else {
                        ""
                    },
                    i + 1,
                    d.racecraft_counters()
                )?;
            }
        }
    }
    println!("{base}.log");
    Ok(())
}

#[cfg(test)]
mod interval_tests {
    use super::*;
    #[test]
    fn restored_recovery_counter_and_yaw_are_not_new_events() {
        let mut previous = 4;
        assert!(!invalid_recovery_sample(&mut previous, 4, true));
        assert!(invalid_recovery_sample(&mut previous, 5, true));
        assert!(!invalid_recovery_sample(&mut previous, 5, true));
        assert!(invalid_recovery_sample(&mut previous, 5, false));
        assert!(starting_yaw_latch(1.6, true));
        assert!(starting_yaw_latch(0.8, true));
        assert!(!starting_yaw_latch(0.4, true));
        assert!(!starting_yaw_latch(1.6, false));
    }
}
