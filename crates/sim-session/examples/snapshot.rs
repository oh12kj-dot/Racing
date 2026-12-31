//! Native checkpoint tool. See docs/snapshot/README.md.
use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{
    snapshot_file::{load_snapshot_file, save_snapshot_file, snapshot_file_info, SnapshotIdentity},
    Pb2Config, RaceSession, SessionState, StrategyArm, GRID_LINE_CROSSINGS, RUN_RUNNING,
};
use sim_snapshot::sha256;
#[allow(dead_code)]
#[path = "../tests/snapshot_long/history.rs"]
mod history_diagnostic;
#[allow(dead_code)]
#[path = "../tests/snapshot_long/projection.rs"]
mod projection;
use sim_track::surface::SurfaceCondition;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    env,
    error::Error,
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const HZ: u64 = 60;
const DEFAULT_SEED: u64 = 0x6C0A_0051;
const SEARCH_LIMIT: u64 = HZ * 3600;
const USAGE: &str = "snapshot save CASE --at LOCATION [--seed SEED] --out FILE\n\
snapshot run FILE --for SECONDS [--log CSV] [--fp-every TICKS] [--carry-over]\n\
snapshot verify CASE --at LOCATION --for SECONDS [--seed SEED]\n\
snapshot verify-file FILE --for SECONDS\n\
snapshot checkpoints CASE [--every lap|SECONDS] [--seed SEED] --out DIRECTORY\n\
snapshot scenario start|overtake|pit-entry|wall-recovery CASE [--seed SEED] [--index N]\n\
snapshot --info FILE";

struct Options {
    values: BTreeMap<String, String>,
    flags: BTreeSet<String>,
}

impl Options {
    fn parse(args: &[String], keys: &[&str], flags: &[&str]) -> Result<Self> {
        let mut out = Self {
            values: BTreeMap::new(),
            flags: BTreeSet::new(),
        };
        let mut args = args.iter();
        while let Some(key) = args.next() {
            if flags.contains(&key.as_str()) {
                if !out.flags.insert(key.clone()) {
                    return Err(format!("repeated option {key}").into());
                }
            } else if keys.contains(&key.as_str()) {
                let value = args
                    .next()
                    .ok_or_else(|| format!("missing value for {key}"))?;
                if value.starts_with("--")
                    || out.values.insert(key.clone(), value.clone()).is_some()
                {
                    return Err(format!("invalid or repeated {key}").into());
                }
            } else {
                return Err(format!("unknown option {key}").into());
            }
        }
        Ok(out)
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }

    fn require(&self, key: &str) -> Result<&str> {
        self.get(key)
            .ok_or_else(|| format!("missing required {key}").into())
    }

    fn seed(&self) -> Result<u64> {
        match self.get("--seed") {
            Some(value) if value.starts_with("0x") => Ok(u64::from_str_radix(&value[2..], 16)?),
            Some(value) => Ok(value.parse()?),
            None => Ok(DEFAULT_SEED),
        }
    }
}

fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

struct Case {
    config: Pb2Config,
    spec: &'static str,
    venue: bool,
    consequence: bool,
    arm: StrategyArm,
    racecraft_parts: Option<u32>,
}

impl Case {
    fn parse(name: &str) -> Result<Self> {
        if let Some((base, stewards)) = name
            .strip_suffix("-stewards")
            .map(|b| (b, true))
            .or_else(|| name.strip_suffix("-observed").map(|b| (b, false)))
        {
            let mut case = Self::parse(base)?;
            if case.config.incident_log {
                return Err("incident suffix must be supplied once".into());
            }
            case.config.incident_log = true;
            case.config.stewards = stewards;
            return Ok(case);
        }
        if let Some(name) = name.strip_prefix("collision-") {
            let (class, v2) = name
                .strip_suffix("-v2")
                .map_or((name, false), |class| (class, true));
            let (mut config, spec) = match class {
                "gt3" => (
                    Pb2Config::app_gt3(true, 5).with_desktop_pits(),
                    "gt_proto_a",
                ),
                "formula" => (Pb2Config::app(false, 5).with_desktop_pits(), "formula_x"),
                "road" => (Pb2Config::app_road_laps(5), "gt_proto_a"),
                _ => return Err(format!("unknown collision_eval class {class}").into()),
            };
            config.racecraft_v2 = v2;
            return Ok(Self {
                config,
                spec,
                venue: true,
                consequence: true,
                arm: StrategyArm::All,
                racecraft_parts: None,
            });
        }
        let audit = match name {
            "app5" => Some(Pb2Config::app(true, 5).with_desktop_pits()),
            "gt3_5" | "gt3_5_rain" => Some(Pb2Config::app_gt3(true, 5).with_desktop_pits()),
            "gt3_8" => Some(Pb2Config::app_gt3(true, 8).with_desktop_pits()),
            "legacy" => Some(Pb2Config::default()),
            "road" | "road_rain" => Some(Pb2Config::app_road()),
            _ => None,
        };
        if let Some(mut config) = audit {
            if name.ends_with("_rain") {
                config.surface_condition = SurfaceCondition::LightRainWithWets;
            }
            return Ok(Self {
                config,
                spec: "gt_proto_a",
                venue: false,
                consequence: false,
                arm: StrategyArm::All,
                racecraft_parts: None,
            });
        }
        let (name, v2) = name
            .strip_prefix("old-")
            .map_or((name, true), |mode| (mode, false));
        let (mode, consequence) = name
            .strip_suffix('C')
            .map_or((name, false), |mode| (mode, true));
        let wet = mode.ends_with('W') || mode.starts_with('W');
        let mode = mode.strip_suffix('W').unwrap_or(mode);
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
            "R5" | "R8" => (
                Pb2Config::app_road_laps(mode[1..].parse()?),
                "road_supra",
                StrategyArm::None,
            ),
            _ => return Err(format!("unknown race case {name}").into()),
        };
        if wet {
            config.surface_condition = SurfaceCondition::LightRainWithWets;
        }
        config.racecraft_v2 = v2;
        Ok(Self {
            config: config.with_desktop_pits(),
            spec,
            venue: true,
            consequence,
            arm,
            racecraft_parts: v2.then_some(u32::MAX),
        })
    }

    fn build(&self, seed: u64) -> Result<RaceSession> {
        let assets = project().join("assets");
        let read = |path: &str| fs::read_to_string(assets.join(path));
        let mut race = RaceSession::new_with_config(
            &read("tracks/aoyama_ring.track.json")?,
            &read(&format!("vehicles/{}.spec.json", self.spec))?,
            &read("tracks/aoyama_ring.pit.json")?,
            seed,
            self.arm,
            &self.config,
        )?;
        if self.venue {
            race.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
        }
        if self.venue && !race.configure_contact_consequence(self.consequence) {
            return Err("could not configure contact consequence before the race".into());
        }
        if let Some(parts) = self.racecraft_parts {
            race.set_racecraft_parts(parts);
        }
        Ok(race)
    }

    fn identity(&self, case: &str, seed: u64) -> Result<SnapshotIdentity> {
        Ok(SnapshotIdentity::from_race(case, &self.build(seed)?)?)
    }
}

fn ticks(seconds: &str) -> Result<u64> {
    let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || fraction.len() > 9
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(format!("invalid decimal seconds {seconds}").into());
    }
    let whole: u64 = whole.parse()?;
    let denominator = 10u64.pow(fraction.len() as u32);
    let fraction = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<u64>()?
    };
    let whole_ticks = whole.checked_mul(HZ).ok_or("seconds overflow")?;
    Ok(whole_ticks
        .checked_add((fraction * HZ + denominator / 2) / denominator)
        .ok_or("seconds overflow")?)
}

enum Target {
    Tick(u64),
    Green(u64),
    Lap(u32, Option<usize>),
}

fn location(text: &str) -> Result<(Target, u64)> {
    let (text, prior) = if let Some((base, seconds)) = text.rsplit_once('-') {
        (
            base,
            ticks(seconds.strip_suffix('s').ok_or("offset needs s suffix")?)?,
        )
    } else {
        (text, 0)
    };
    let (kind, value) = text
        .split_once(':')
        .ok_or("location needs tick:, t:, or lap:")?;
    let target = match kind {
        "tick" => Target::Tick(value.parse()?),
        "t" => Target::Green(ticks(value)?),
        "lap" => {
            let (lap, car) = if let Some((lap, car)) = value.split_once(":car=") {
                (
                    lap,
                    Some(
                        car.parse::<usize>()?
                            .checked_sub(1)
                            .ok_or("car number starts at 1")?,
                    ),
                )
            } else {
                (value, None)
            };
            let lap = lap
                .parse::<u32>()?
                .checked_sub(1)
                .ok_or("lap must be positive")?;
            Target::Lap(
                lap.checked_add(GRID_LINE_CROSSINGS).ok_or("lap overflow")?,
                car,
            )
        }
        _ => return Err(format!("unknown location {kind}").into()),
    };
    if prior > 60 * HZ {
        return Err("at most 60 seconds of lookback can be retained".into());
    }
    Ok((target, prior))
}

fn leading_laps(race: &RaceSession) -> u32 {
    race.world()
        .vehicles()
        .iter()
        .map(|car| car.laps_completed)
        .max()
        .unwrap_or(0)
}

fn advance(race: &mut RaceSession, n: u32) -> Result<()> {
    let target = race
        .sim_tick()
        .checked_add(u64::from(n))
        .ok_or("tick overflow")?;
    race.step(n);
    if race.sim_tick() != target {
        return Err(format!(
            "simulation stopped before requested boundary: {:?}",
            race.contact_observation_status()
        )
        .into());
    }
    match race.contact_observation_status() {
        Ok(()) | Err(sim_session::IncidentCaptureError::Disabled) => Ok(()),
        Err(error) => Err(format!("incident capture incomplete: {error:?}").into()),
    }
}

fn at(race: &mut RaceSession, target: Target, prior: u64) -> Result<SessionState> {
    if let Target::Tick(tick) = target {
        let tick = tick
            .checked_sub(prior)
            .ok_or("checkpoint before tick zero")?;
        if tick > SEARCH_LIMIT {
            return Err("checkpoint exceeds search budget".into());
        }
        advance(race, tick.try_into()?)?;
        return Ok(race.save_state()?);
    }
    if let Target::Lap(_, Some(car)) = target {
        if car >= race.world().vehicles().len() {
            return Err("car ID out of range".into());
        }
    }
    let mut history = VecDeque::new();
    loop {
        let now = race.sim_tick();
        if now > SEARCH_LIMIT {
            return Err("location not found within search budget".into());
        }
        let event = match target {
            Target::Green(delta) => race
                .green_tick()
                .and_then(|green| green.checked_add(delta))
                .filter(|&tick| tick <= now),
            Target::Lap(lap, car) => {
                let current = car.map_or_else(
                    || leading_laps(race),
                    |id| race.world().vehicles()[id].laps_completed,
                );
                (current >= lap).then_some(now)
            }
            Target::Tick(_) => unreachable!(),
        };
        if let Some(tick) = event {
            let desired = tick
                .checked_sub(prior)
                .ok_or("checkpoint before tick zero")?;
            if desired == now {
                return Ok(race.save_state()?);
            }
            return recover_at(race, &history, desired);
        }
        if complete(race) {
            return Err("location not found before all car results fixed".into());
        }
        remember(race, &mut history, prior)?;
        advance(race, 1)?;
    }
}

const ANCHOR_INTERVAL: u64 = 60;

fn remember(race: &RaceSession, history: &mut VecDeque<SessionState>, prior: u64) -> Result<()> {
    let tick = race.sim_tick();
    if tick.is_multiple_of(ANCHOR_INTERVAL) {
        history.push_back(race.save_state()?);
    }
    let needed = tick.saturating_sub(prior + ANCHOR_INTERVAL + 2);
    while history.front().is_some_and(|state| state.tick() < needed) {
        history.pop_front();
    }
    Ok(())
}

fn recover_at(
    race: &RaceSession,
    history: &VecDeque<SessionState>,
    tick: u64,
) -> Result<SessionState> {
    let anchor = history
        .iter()
        .rev()
        .find(|state| state.tick() <= tick)
        .ok_or("checkpoint lookback not retained")?;
    let mut replay = RaceSession::resume(&race.resume_inputs()?, anchor)?;
    advance(&mut replay, (tick - anchor.tick()).try_into()?)?;
    Ok(replay.save_state()?)
}

fn fingerprint(race: &RaceSession, buffer: &mut Vec<u8>) -> Result<String> {
    use std::fmt::Write as _;
    race.write_continuation(buffer)?;
    let mut result = String::with_capacity(64);
    for byte in sha256(buffer) {
        write!(result, "{byte:02x}")?;
    }
    Ok(result)
}

fn verify(
    race: &mut RaceSession,
    saved: &SessionState,
    duration: u64,
    prefix_time: Duration,
) -> Result<()> {
    if duration > SEARCH_LIMIT {
        return Err("interval exceeds one-hour simulation limit".into());
    }
    let start = Instant::now();
    let resumed = RaceSession::resume(&race.resume_inputs()?, saved)?;
    let restored_time = start.elapsed();
    compare_resume(
        race,
        saved,
        resumed,
        duration,
        prefix_time,
        restored_time,
        "resume_memory_s",
    )
}

fn compare_resume(
    race: &mut RaceSession,
    saved: &SessionState,
    mut resumed: RaceSession,
    duration: u64,
    prefix_time: Duration,
    mut restored_time: Duration,
    metric: &str,
) -> Result<()> {
    let mut uninterrupted_time = prefix_time;
    if race.sim_tick() != saved.tick() {
        return Err("verify start tick differs".into());
    }
    if race.save_state()?.canonical_bytes()? != saved.canonical_bytes()? {
        return Err("uninterrupted A and selected checkpoint full T bodies differ".into());
    }
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let mut registry = projection::Registry::new();
    for offset in 0..=duration {
        let ca = registry.bind(race.write_proof_continuation(&mut a)?)?;
        let cb = registry.bind(resumed.write_proof_continuation(&mut b)?)?;
        if !ca.equivalent(&cb) || a != b {
            let a_full = race.save_state()?.canonical_bytes()?;
            let b_full = resumed.save_state()?.canonical_bytes()?;
            return Err(format!(
                "first differing tick {}: {}",
                race.sim_tick(),
                history_diagnostic::first_difference(&a_full, &b_full)
            )
            .into());
        }
        let observed_a = race.snapshot_observation_digest();
        let observed_b = resumed.snapshot_observation_digest();
        if observed_a != observed_b {
            let (mut av, mut bv) = (Vec::new(), Vec::new());
            race.snapshot_observation_bits(&mut av);
            resumed.snapshot_observation_bits(&mut bv);
            let i = av
                .iter()
                .zip(&bv)
                .position(|(a, b)| a != b)
                .unwrap_or(av.len().min(bv.len()));
            eprintln!(
                "first external field word {i}: {:?} / {:?}",
                av.get(i),
                bv.get(i)
            );
            return Err(format!(
                "first differing tick {} external observation: {observed_a:016x} / {observed_b:016x}",
                race.sim_tick()
            ).into());
        }
        if offset < duration {
            let start = Instant::now();
            advance(race, 1)?;
            uninterrupted_time += start.elapsed();
            let start = Instant::now();
            advance(&mut resumed, 1)?;
            restored_time += start.elapsed();
        }
    }
    if race.save_state()?.canonical_bytes()? != resumed.save_state()?.canonical_bytes()? {
        return Err("final snapshot bytes differ".into());
    }
    println!("matched ticks {}..{}", saved.tick(), race.sim_tick());
    println!(
        "uninterrupted_s={:.3} {metric}={:.3}",
        uninterrupted_time.as_secs_f64(),
        restored_time.as_secs_f64()
    );
    Ok(())
}
const REVIEW_COLUMNS: &str = "tick,car,lap,pos,s,t,v,heading,th,br,steer,clutch,gear,rpm,frontSlip,rearSlip,safe,lead,target,restriction,thSource,brSource,mode,profile,edge,hit,attack,setup,return,opp,pit,paint,vfree,vgap,fpCap,fpCorner,fpHorizon,fpPace,fpPath,limiter,rpeer,pds,pt,pv,phase,held,lawKind,lawH,owner,pathKind,latTarget,tTarget,avoid,blue,hl,hw,cx,elapsed_s,run_state";
fn log_row(out: &mut impl Write, race: &RaceSession, start: u64) -> Result<()> {
    let tick = race.sim_tick();
    let w = race.world();
    for (i, (st, car)) in race.car_status().iter().zip(w.vehicles()).enumerate() {
        let id = VehicleId(i);
        let state = car.vehicle.state();
        let speed = state.forward_speed() * 3.6;
        let (s, t) = (car.coord.s, car.coord.t);
        let forward = state.forward();
        let frame = w.track().frame_at(s);
        let tangent = frame.tangent;
        let heading = (forward.x * tangent.z - forward.z * tangent.x)
            .atan2(forward.x * tangent.x + forward.z * tangent.z);
        let line = w.racing_line_of(id).ok_or("missing race line")?;
        let (lo, hi) = line.corridor().white_bounds(s);
        let edge = (hi - t).min(t - lo);
        let paint = (frame.width_left - t).min(t + frame.width_right);
        let profile = line.speed_profile().v_at(s) * 3.6;
        let input = w
            .last_tick_inputs()
            .get(i)
            .copied()
            .unwrap_or(state.last_input);
        let force = w.last_vehicle_contact(id).map_or(0., |e| e.force.length());
        let d = w.driver(id).ok_or("missing AI driver")?;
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
            "{owner},{kind},{target:.2},{:.2},{},{},{:.3},{:.3},{:.3},{:.4},{}",
            plan.t_target,
            d.intent()
                .avoidance
                .map_or("-", |a| if a.lateral_target.is_some() {
                    "Lateral"
                } else {
                    "BrakeOnly"
                }),
            u8::from(race.last_blue_flags().get(i).is_some_and(|f| f.is_some())),
            0.5 * bound.length,
            0.5 * bound.width,
            bound.center_x,
            (tick - start) as f64 / HZ as f64,
            st.run_state
        )?;
    }
    Ok(())
}

fn run(path: &Path, opts: Options) -> Result<()> {
    let header = snapshot_file_info(path)?;
    let case = Case::parse(header.case())?;
    let base = case.build(header.seed())?;
    let expected = SnapshotIdentity::from_race(header.case(), &base)?;
    let carry = opts.flags.contains("--carry-over");
    let (saved, info, differences) = load_snapshot_file(path, &expected, carry)?;
    let mut race = RaceSession::resume(&base.resume_inputs()?, &saved)?;
    let duration = ticks(opts.require("--for")?)?;
    if duration > SEARCH_LIMIT {
        return Err("interval exceeds one-hour simulation limit".into());
    }
    let initial_passes = race.passes().len();
    let initial_stops: u32 = race.car_status().iter().map(|s| s.stops).sum();
    let mut interval_contact_samples = 0_u64;
    let interval = opts
        .get("--fp-every")
        .map(str::parse::<u64>)
        .transpose()?
        .unwrap_or(300);
    if interval == 0 {
        return Err("fingerprint interval must be positive".into());
    }
    let mut csv = opts
        .get("--log")
        .map(|path| {
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
        })
        .transpose()?
        .map(BufWriter::new);
    if info.carry_over {
        println!("carry-over / not valid for gates: {differences:?}");
    }
    if let Some(out) = &mut csv {
        if info.carry_over {
            writeln!(out, "# carry-over / not valid for gates")?;
        }
        writeln!(out, "{REVIEW_COLUMNS}")?;
    }
    let mut buffer = Vec::new();
    for offset in 0..=duration {
        if offset % interval == 0 || offset == duration {
            println!(
                "tick {} internal={} external={:016x}",
                race.sim_tick(),
                fingerprint(&race, &mut buffer)?,
                race.snapshot_observation_digest()
            );
        }
        if let Some(out) = &mut csv {
            log_row(out, &race, saved.tick())?;
        }
        if offset < duration {
            advance(&mut race, 1)?;
            interval_contact_samples += (0..race.world().vehicles().len())
                .filter(|&car| {
                    race.world()
                        .last_vehicle_contact(VehicleId(car))
                        .is_some_and(|c| c.force.length() > 0.0)
                })
                .count() as u64;
        }
    }
    if let Some(out) = &mut csv {
        out.flush()?;
    }
    println!(
        "interval passes={} stops={} contact_car_ticks={}",
        race.passes().len() - initial_passes,
        race.car_status()
            .iter()
            .map(|status| status.stops)
            .sum::<u32>()
            - initial_stops,
        interval_contact_samples,
    );
    Ok(())
}

fn verify_file(path: &Path, opts: Options) -> Result<()> {
    let header = snapshot_file_info(path)?;
    let duration = ticks(opts.require("--for")?)?;
    if duration > SEARCH_LIMIT || header.tick > SEARCH_LIMIT {
        return Err("proof exceeds simulation limit".into());
    }
    let case = Case::parse(header.case())?;
    let start = Instant::now();
    let mut a = case.build(header.seed())?;
    let build_time = start.elapsed();
    let setup_start = Instant::now();
    let identity = SnapshotIdentity::from_race(header.case(), &a)?;
    let inputs = a.resume_inputs()?;
    let start = Instant::now();
    let (saved, info, mismatches) = load_snapshot_file(path, &identity, false)?;
    if info.carry_over || !mismatches.is_empty() {
        return Err("verification requires strict same-binary file".into());
    }
    let b = RaceSession::resume(&inputs, &saved)?;
    let resumed_time = build_time + setup_start.elapsed();
    let start = Instant::now();
    advance(&mut a, saved.tick().try_into()?)?;
    let prefix_time = build_time + start.elapsed();
    compare_resume(
        &mut a,
        &saved,
        b,
        duration,
        prefix_time,
        resumed_time,
        "resume_file_s",
    )
}

fn checkpoints(name: &str, opts: Options) -> Result<()> {
    let case = Case::parse(name)?;
    if name == "legacy" {
        return Err("legacy has no checker. Use save with an explicit tick".into());
    }
    let seed = opts.seed()?;
    let identity = case.identity(name, seed)?;
    let directory = Path::new(opts.require("--out")?);
    fs::create_dir_all(directory)?;
    let interval = match opts.get("--every").unwrap_or("lap") {
        "lap" => None,
        value => Some(ticks(value)?),
    };
    if interval == Some(0) {
        return Err("checkpoint interval must be positive".into());
    }
    let mut race = case.build(seed)?;
    let mut last_laps = 0;
    while race.sim_tick() <= SEARCH_LIMIT {
        let now = race.sim_tick();
        let laps = leading_laps(&race);
        let due = interval.map_or(
            laps >= GRID_LINE_CROSSINGS && laps > last_laps,
            |interval| now % interval == 0,
        );
        let finished = race.green_tick().is_some()
            && race.car_status().iter().all(|car| {
                car.run_state != RUN_RUNNING || race.checker_crossing(car.car as usize).is_some()
            });
        if due || now == 0 || finished {
            let path = directory.join(format!("tick-{now:08}.racesnap"));
            save_snapshot_file(&path, &race.save_state()?, identity.clone())?;
            println!("{}", path.display());
        }
        if finished {
            return Ok(());
        }
        last_laps = laps;
        advance(&mut race, 1)?;
    }
    Err("checker not recorded before the checkpoint search limit".into())
}

fn complete(race: &RaceSession) -> bool {
    race.green_tick().is_some()
        && race.car_status().iter().all(|car| {
            car.run_state != RUN_RUNNING || race.checker_crossing(car.car as usize).is_some()
        })
}

// Own this index exclusively while appending a valid JSON object; preserve
// prior entries and atomically replace only this task's index.
fn append_scenario_index(root: &Path, record: &str) -> Result<()> {
    let lock_path = root.join("scenarios.lock");
    let lock = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock_path)?;
    struct Lock(PathBuf, Option<fs::File>);
    impl Drop for Lock {
        fn drop(&mut self) {
            drop(self.1.take());
            let _ = fs::remove_file(&self.0);
        }
    }
    let _lock = Lock(lock_path, Some(lock));
    let index = root.join("scenarios.json");
    let old = if index.exists() {
        fs::read_to_string(&index)?
    } else {
        "[]".into()
    };
    let inner = old
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or("invalid scenario index; preserve for inspection")?
        .trim();
    if !inner.is_empty()
        && !inner.lines().all(|line| {
            let line = line.trim().trim_end_matches(',');
            line.starts_with('{') && line.ends_with('}')
        })
    {
        return Err("unexpected scenario index layout; preserve for inspection".into());
    }
    let body = if inner.is_empty() {
        format!("[\n{}\n]\n", record.trim())
    } else {
        format!("[\n{inner},\n{}\n]\n", record.trim())
    };
    let tmp = root.join(format!("scenarios-{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;
    let result = (|| -> Result<()> {
        file.write_all(body.as_bytes())?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, &index)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn scenario(kind: &str, name: &str, opts: Options) -> Result<()> {
    let case = Case::parse(name)?;
    let seed = opts.seed()?;
    let index = opts
        .get("--index")
        .map(str::parse::<usize>)
        .transpose()?
        .unwrap_or(0);
    let mut race = case.build(seed)?;
    let (saved, duration_ticks, car, event_tick) = if kind == "start" {
        if index != 0 {
            return Err("start has only one occurrence".into());
        }
        let saved = at(&mut race, Target::Green(0), 2 * HZ)?;
        (
            saved,
            40 * HZ,
            None,
            race.green_tick().ok_or("missing green tick")?,
        )
    } else {
        let prior = match kind {
            "overtake" => 8 * HZ,
            "pit-entry" => 10 * HZ,
            "wall-recovery" if case.venue && name.starts_with('F') => 3 * HZ,
            "wall-recovery" => {
                return Err("wall-recovery requires a venue-enabled Formula case such as F5".into())
            }
            _ => return Err(format!("unknown scenario {kind}").into()),
        };
        let mut history = VecDeque::new();
        let mut seen = 0;
        let mut pass_count = 0;
        let mut pit_visited = vec![false; race.world().vehicles().len()];
        let mut rejoining = vec![false; pit_visited.len()];
        let mut contacted_wall = vec![false; pit_visited.len()];
        loop {
            let now = race.sim_tick();
            if now > SEARCH_LIMIT || complete(&race) || (name == "legacy" && now >= 9000) {
                return Err(format!("scenario {kind} not found").into());
            }
            let mut events = Vec::new();
            match kind {
                "overtake" => {
                    events.extend(
                        race.passes()[pass_count..]
                            .iter()
                            .map(|pass| (pass.tick, pass.car as usize)),
                    );
                    pass_count = race.passes().len();
                }
                "pit-entry" => {
                    for (car, lap) in race.pit_entry_laps().into_iter().enumerate() {
                        if lap > 0 && !pit_visited[car] {
                            events.push((now, car));
                        }
                        pit_visited[car] |= lap > 0;
                    }
                }
                "wall-recovery" => {
                    for (car, active) in rejoining.iter_mut().enumerate() {
                        let rejoin = race
                            .world()
                            .driver(VehicleId(car))
                            .is_some_and(|driver| driver.rejoin_status().0);
                        let entry = &race.world().vehicles()[car];
                        let inside = race.world().track().is_within_limits(entry.coord);
                        if inside {
                            contacted_wall[car] = false;
                        } else {
                            contacted_wall[car] |=
                                entry.vehicle.snapshot_applied_chassis_constraint();
                        }
                        if rejoin && !*active && contacted_wall[car] && !inside {
                            events.push((now, car));
                        }
                        *active = rejoin;
                    }
                }
                _ => unreachable!(),
            }
            events.sort_unstable();
            let found = events.get(index.saturating_sub(seen)).copied();
            if let Some((event, car)) = found {
                let wanted = event
                    .checked_sub(prior)
                    .ok_or("scenario precedes tick zero")?;
                let saved = recover_at(&race, &history, wanted)?;
                let duration = if kind == "overtake" {
                    15 * HZ
                } else {
                    let mut end = event;
                    let mut completed = false;
                    while end < event + 180 * HZ {
                        advance(&mut race, 1)?;
                        end = race.sim_tick();
                        let car_status = race.car_status()[car];
                        if car_status.run_state != RUN_RUNNING {
                            return Err("scenario car retired before completing the event".into());
                        }
                        let done = if kind == "pit-entry" {
                            race.snapshot_pit_done(car)
                        } else {
                            race.world()
                                .driver(VehicleId(car))
                                .is_some_and(|driver| !driver.rejoin_status().0)
                                && race
                                    .world()
                                    .track()
                                    .is_within_limits(race.world().vehicles()[car].coord)
                                && car_status.speed_mps > 0.0
                        };
                        if done {
                            completed = true;
                            break;
                        }
                    }
                    if !completed {
                        return Err("scenario remained incomplete".into());
                    }
                    end - wanted + if kind == "pit-entry" { 5 * HZ } else { 0 }
                };
                break (saved, duration, Some(car + 1), event);
            }
            seen += events.len();
            remember(&race, &mut history, prior)?;
            advance(&mut race, 1)?;
        }
    };
    let seconds = duration_ticks as f64 / HZ as f64;
    let id = case.identity(name, seed)?;
    let prefix: String = id.revision().chars().take(12).collect();
    let out = project()
        .join("target/snapshots")
        .join(&prefix)
        .join(format!("{name}-{seed:016x}"));
    fs::create_dir_all(&out)?;
    let path = out.join(format!("{kind}-{index}.racesnap"));
    save_snapshot_file(&path, &saved, id.clone())?;
    let record = format!("{{\"case\":\"{name}\",\"seed\":{seed},\"revision\":\"{}\",\"tick\":{},\"event_tick\":{event_tick},\"car\":{},\"reason\":\"{kind}\",\"seconds\":{seconds:.6},\"duration_ticks\":{duration_ticks},\"file\":\"{prefix}/{name}-{seed:016x}/{kind}-{index}.racesnap\"}}\n",
        id.revision(), saved.tick(), car.map_or_else(|| "null".to_owned(), |car| car.to_string()));
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out.join(format!("{kind}-{index}.json")))?
        .write_all(record.as_bytes())?;
    append_scenario_index(&project().join("target/snapshots"), &record)?;
    println!("{}; run for {seconds:.6} seconds", path.display());
    Ok(())
}

fn execute(args: &[String]) -> Result<()> {
    let Some(command) = args.first() else {
        return Err(USAGE.into());
    };
    if command == "--help" {
        println!("{USAGE}");
        return Ok(());
    }
    let target = args.get(1).ok_or(USAGE)?;
    match command.as_str() {
        "--info" if args.len() == 2 => {
            let info = snapshot_file_info(Path::new(target))?;
            if info.carry_over {
                println!("carry-over / not valid for gates");
            }
            print!("{}", info.json());
            Ok(())
        }
        "run" => run(
            Path::new(target),
            Options::parse(
                &args[2..],
                &["--for", "--log", "--fp-every"],
                &["--carry-over"],
            )?,
        ),
        "verify-file" => verify_file(
            Path::new(target),
            Options::parse(&args[2..], &["--for"], &[])?,
        ),
        "checkpoints" => checkpoints(
            target,
            Options::parse(&args[2..], &["--every", "--seed", "--out"], &[])?,
        ),
        "scenario" => {
            let name = args.get(2).ok_or(USAGE)?;
            scenario(
                target,
                name,
                Options::parse(&args[3..], &["--seed", "--index"], &[])?,
            )
        }
        "save" | "verify" => {
            let keys = if command == "save" {
                ["--at", "--seed", "--out"]
            } else {
                ["--at", "--seed", "--for"]
            };
            let opts = Options::parse(&args[2..], &keys, &[])?;
            let (location, prior) = location(opts.require("--at")?)?;
            let case = Case::parse(target)?;
            let seed = opts.seed()?;
            let prefix_start = Instant::now();
            let mut race = case.build(seed)?;
            let saved = at(&mut race, location, prior)?;
            if command == "save" {
                let path = Path::new(opts.require("--out")?);
                save_snapshot_file(path, &saved, case.identity(target, seed)?)?;
                println!("saved tick {} to {}", saved.tick(), path.display());
                Ok(())
            } else {
                let mut prefix_time = prefix_start.elapsed();
                if race.sim_tick() != saved.tick() {
                    let start = Instant::now();
                    race = case.build(seed)?;
                    advance(&mut race, saved.tick().try_into()?)?;
                    prefix_time = start.elapsed();
                }
                verify(
                    &mut race,
                    &saved,
                    ticks(opts.require("--for")?)?,
                    prefix_time,
                )
            }
        }
        _ => Err(USAGE.into()),
    }
}

fn main() {
    if let Err(error) = execute(&env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("snapshot: {error}");
        std::process::exit(1);
    }
}
