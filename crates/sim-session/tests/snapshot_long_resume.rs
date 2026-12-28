#![cfg(feature = "snapshot-tools")]
//! Stage 2 only: an exact, same-executable continuation proof.
//! Run the ignored gate once after the short and independent checks pass.

#[path = "snapshot_long/history.rs"]
mod history;
#[path = "snapshot_long/projection.rs"]
mod projection;
#[path = "snapshot_long/reuse.rs"]
mod reuse;
use reuse::Prior;
#[path = "snapshot_long/sha256.rs"]
mod proof_sha256;
use projection::{Meta, Registry};
use std::cell::RefCell;

#[path = "common/formula_wall_fixture.rs"]
mod formula_fixture;
#[path = "snapshot_long/formula_wall.rs"]
mod formula_wall;

use history::{first_difference, History};
use proof_sha256::digest as sha256;
use sim_core::VehicleId;
use sim_session::{
    CarStatus, Pb2Config, RaceSession, ResumeInputs, SessionState, StrategyArm, PIT_STATIONARY,
    RUN_RUNNING,
};
use sim_track::surface::SurfaceCondition;
use std::{
    collections::{hash_map::DefaultHasher, VecDeque},
    error::Error,
    fs::{self, File},
    hash::{Hash, Hasher},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const SEED: u64 = 0x6C0A_0051;
const HZ: u64 = 60;
// KJ 2026-12-28 15:43:49 JST: targeted exact proof windows.
const WINDOW: u64 = 10 * HZ;
// PassEvent.tick is the input tick; A observes the event after that step.
const LOOKBACK: u64 = 5 * HZ + 1;
const STRIDE: u64 = 30;
const REPLAY_HISTORY: u64 = LOOKBACK + STRIDE - 1;
const LEGACY_END: u64 = 9000;
const MAX_TICKS: u64 = 1200 * HZ;
const OBSERVATION_WORDS: usize = 1 + 24 * (7 + 28 + 25 + 19);
const OBSERVATION_RESERVE: usize =
    (LOOKBACK + STRIDE) as usize * OBSERVATION_WORDS * std::mem::size_of::<u64>()
        + (LOOKBACK + STRIDE) as usize * projection::META_HEAP_BYTES
        + 1024 * std::mem::size_of::<ObservedTick>();
const DIGESTS: &str = include_str!("../../../tools/check/digests.json");

#[derive(Clone, Copy)]
struct Case {
    name: &'static str,
    config: Pb2Config,
    laps: Option<u32>,
    pits: bool,
    wet: bool,
}

impl Case {
    fn build(self) -> Result<RaceSession> {
        let mut config = self.config;
        if self.wet {
            config.surface_condition = SurfaceCondition::LightRainWithWets;
        }
        Ok(RaceSession::new_with_config(
            TRACK,
            SPEC,
            PIT,
            SEED,
            StrategyArm::All,
            &config,
        )?)
    }

    fn baseline(self) -> Result<(u64, u64)> {
        let prefix = format!("\"{}\": [", self.name);
        let row = DIGESTS
            .lines()
            .find_map(|line| line.trim().strip_prefix(&prefix))
            .ok_or("product digest entry missing")?;
        let (ticks, digest) = row
            .split_once(", \"")
            .ok_or("invalid product digest entry")?;
        let (digest, _) = digest
            .split_once("\"]")
            .ok_or("invalid product digest token")?;
        Ok((ticks.parse()?, u64::from_str_radix(digest, 16)?))
    }
}

fn cases() -> [Case; 7] {
    let app5 = Case {
        name: "app5",
        config: Pb2Config::app(true, 5).with_desktop_pits(),
        laps: Some(5),
        pits: false,
        wet: false,
    };
    let gt3 = Case {
        name: "gt3_5",
        config: Pb2Config::app_gt3(true, 5).with_desktop_pits(),
        ..app5
    };
    let road = Case {
        name: "road",
        config: Pb2Config::app_road(),
        ..app5
    };
    [
        app5,
        gt3,
        Case {
            name: "gt3_5_rain",
            wet: true,
            ..gt3
        },
        Case {
            name: "gt3_8",
            config: Pb2Config::app_gt3(true, 8).with_desktop_pits(),
            laps: Some(8),
            pits: true,
            ..gt3
        },
        Case {
            name: "legacy",
            config: Pb2Config::default(),
            laps: None,
            ..app5
        },
        road,
        Case {
            name: "road_rain",
            wet: true,
            ..road
        },
    ]
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Fingerprint {
    external: u64,
    internal: [u8; 32],
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

struct ObservedTick {
    tick: u64,
    external: u64,
    words: Vec<u64>,
    meta: Meta,
    canonical: std::cell::OnceCell<[u8; 32]>,
}

impl ObservedTick {
    fn capture(
        race: &RaceSession,
        body: &mut Vec<u8>,
        registry: &RefCell<Registry>,
    ) -> Result<Self> {
        let actual = race.write_proof_continuation(body)?;
        let meta = registry.borrow_mut().bind(actual)?;
        let mut words = Vec::with_capacity(OBSERVATION_WORDS);
        let external = race.snapshot_observation_bits(&mut words);
        assert!(words.len() <= OBSERVATION_WORDS);
        Ok(Self {
            tick: race.sim_tick(),
            external,
            words,
            meta,
            canonical: std::cell::OnceCell::new(),
        })
    }

    fn fingerprint(&self, body: &BaselineBody<'_>) -> Result<Fingerprint> {
        let internal = if let Some(value) = self.canonical.get() {
            *value
        } else {
            let value = body
                .digest(&self.meta)
                .ok_or("exact A body missing for fingerprint")?;
            let _ = self.canonical.set(value);
            value
        };
        Ok(Fingerprint {
            external: self.external,
            internal,
        })
    }
}

#[derive(Clone, Copy)]
struct Event {
    name: &'static str,
    lookback: u64,
    through_finish: bool,
}

const HARD_LIMIT: Duration = Duration::from_secs(20 * 60);

struct GateControl {
    started: Instant,
    cancelled: AtomicBool,
    first_error: Mutex<Option<String>>,
}

impl GateControl {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            cancelled: AtomicBool::new(false),
            first_error: Mutex::new(None),
        }
    }
    fn check(&self) -> Result<()> {
        if self.started.elapsed() >= HARD_LIMIT - Duration::from_secs(5) {
            return Err(
                "20-minute proof deadline approaching; stop cooperatively to retain evidence"
                    .into(),
            );
        }
        if self.cancelled.load(Ordering::Acquire) {
            return Err("peer case failed; proof cancelled".into());
        }
        Ok(())
    }
    fn fail(&self, description: &str) {
        let mut first = self.first_error.lock().unwrap();
        if first.is_none() {
            *first = Some(description.to_owned());
        }
        self.cancelled.store(true, Ordering::Release);
    }
}

struct ActiveWindow {
    event: Event,
    start: u64,
    event_tick: u64,
    source_tick: u64,
    resumed: RaceSession,
    body: Vec<u8>,
    log: BufWriter<File>,
}

struct HistoricalReplay<'a> {
    inputs: &'a ResumeInputs,
    exact: &'a History,
    points: &'a VecDeque<ObservedTick>,
    sparse: &'a VecDeque<SessionState>,
    out: &'a Path,
    control: &'a GateControl,
    registry: &'a RefCell<Registry>,
}

impl HistoricalReplay<'_> {
    fn at(&self, tick: u64) -> Result<&ObservedTick> {
        let first = self.points.front().ok_or("empty observation ring")?.tick;
        self.points
            .get(
                tick.checked_sub(first)
                    .ok_or("tick before observation ring")? as usize,
            )
            .filter(|point| point.tick == tick)
            .ok_or_else(|| format!("baseline tick {tick} missing").into())
    }
}

impl ActiveWindow {
    fn start(
        event: Event,
        event_tick: u64,
        current_tick: u64,
        history: &HistoricalReplay<'_>,
    ) -> Result<Self> {
        let start = event_tick
            .checked_sub(event.lookback)
            .ok_or_else(|| format!("{} precedes tick zero", event.name))?;
        let anchor = history
            .sparse
            .iter()
            .rev()
            .find(|s| s.tick() <= start)
            .ok_or("sparse anchor missing")?;
        let source_tick = anchor.tick();
        assert!(start - source_tick < STRIDE);
        let mut replay = RaceSession::resume(history.inputs, anchor)?;
        let mut body = Vec::new();
        let mut log = BufWriter::new(File::create(
            history.out.join(format!("{}-continuation.csv", event.name)),
        )?);
        writeln!(
            log,
            "phase,tick,A_fnv1a64,A_proof_sha256,B_fnv1a64,B_proof_sha256"
        )?;
        let historical_compare =
            |phase, replay: &RaceSession, body: &mut Vec<u8>, log: &mut BufWriter<File>| {
                let tick = replay.sim_tick();
                compare_point(
                    replay,
                    history.at(tick)?,
                    BaselineBody::Historical(history.exact, tick),
                    body,
                    log,
                    phase,
                    event.name,
                    history.out,
                    history.registry,
                )
            };
        loop {
            history.control.check()?;
            historical_compare("anchor-to-T", &replay, &mut body, &mut log)?;
            if replay.sim_tick() == start {
                break;
            }
            replay.step(1);
        }

        // This is B, fresh from the checkpoint at T. Compare both digests
        // before stepping it, and retain the exact A/B canonical artifacts.
        let checkpoint = replay.save_state()?;
        let mut resumed = RaceSession::resume(history.inputs, &checkpoint)?;
        historical_compare("resumed", &resumed, &mut body, &mut log)?;
        let expected_at_t = history
            .exact
            .exact(start)
            .ok_or_else(|| format!("exact baseline T={start} missing for {}", event.name))?;
        let expected_at_t = history.at(start)?.meta.reconstruct(&expected_at_t)?;
        let captured_at_t = checkpoint.canonical_bytes()?;
        let resumed_at_t = resumed.save_state()?.canonical_bytes()?;
        if captured_at_t != expected_at_t {
            compare_endpoint(
                &format!("{}-T-capture", event.name),
                start,
                &expected_at_t,
                &captured_at_t,
                history.out,
            )?;
        }
        compare_endpoint(
            &format!("{}-T", event.name),
            start,
            &expected_at_t,
            &resumed_at_t,
            history.out,
        )?;
        while resumed.sim_tick() < current_tick {
            history.control.check()?;
            resumed.step(1);
            historical_compare("resumed", &resumed, &mut body, &mut log)?;
        }
        log.flush()?;
        Ok(Self {
            event,
            start,
            event_tick,
            source_tick,
            resumed,
            body,
            log,
        })
    }

    fn advance(
        &mut self,
        tick: u64,
        want: &ObservedTick,
        baseline: &[u8],
        out: &Path,
        registry: &RefCell<Registry>,
    ) -> Result<()> {
        assert_eq!(self.resumed.sim_tick() + 1, tick);
        self.resumed.step(1);
        compare_point(
            &self.resumed,
            want,
            BaselineBody::Live(baseline),
            &mut self.body,
            &mut self.log,
            "resumed",
            self.event.name,
            out,
            registry,
        )
    }

    fn end_tick(&self, finish: Option<u64>) -> Option<u64> {
        if self.event.through_finish {
            finish
        } else {
            Some(self.start + WINDOW)
        }
    }
}

fn status_has_finish(race: &RaceSession, statuses: &[CarStatus]) -> bool {
    statuses
        .iter()
        .any(|c| race.checker_crossing(c.car as usize).is_some())
        && statuses
            .iter()
            .all(|c| c.run_state != RUN_RUNNING || race.checker_crossing(c.car as usize).is_some())
}

fn observe(
    race: &RaceSession,
    case: Case,
    statuses: &[CarStatus],
    tick: u64,
    mut event: impl FnMut(Event, Option<u64>) -> Result<()>,
) -> Result<()> {
    let is_first_lap =
        |c: &CarStatus| c.run_state == RUN_RUNNING && c.laps <= sim_session::GRID_LINE_CROSSINGS;
    let leaders = || {
        statuses
            .iter()
            .filter(|c| c.run_state == RUN_RUNNING)
            .map(|c| c.laps)
            .max()
            .unwrap_or(0)
    };
    let first_contact = || {
        statuses.iter().any(|c| {
            is_first_lap(c)
                && race
                    .world()
                    .last_vehicle_contact(VehicleId(c.car as usize))
                    .is_some()
        })
    };
    let noop = |name| Event {
        name,
        lookback: 0,
        through_finish: false,
    };

    event(
        Event {
            name: "pre-green",
            lookback: 2 * HZ,
            through_finish: case.name == "gt3_8",
        },
        race.green_tick(),
    )?;
    event(
        Event {
            name: "first-contact",
            lookback: 1,
            through_finish: false,
        },
        (race.green_tick().is_some() && first_contact()).then_some(tick),
    )?;
    event(
        Event {
            name: "overtake",
            lookback: 1,
            through_finish: false,
        },
        race.passes().first().map(|pass| pass.tick),
    )?;
    event(
        noop("rejoin"),
        statuses
            .iter()
            .any(|c| {
                c.run_state == RUN_RUNNING
                    && race
                        .world()
                        .driver(VehicleId(c.car as usize))
                        .is_some_and(|d| d.rejoin_status().0)
            })
            .then_some(tick),
    )?;

    if case.pits {
        event(
            Event {
                name: "pre-pit-entry",
                lookback: 5 * HZ,
                through_finish: false,
            },
            race.pit_entry_laps()
                .iter()
                .any(|&lap| lap > 0)
                .then_some(tick),
        )?;
        event(
            noop("pit-service"),
            statuses
                .iter()
                .any(|c| {
                    c.pit_phase == PIT_STATIONARY && race.pit_stationary_s(c.car as usize) > 0.0
                })
                .then_some(tick),
        )?;
    }
    if case.wet {
        event(
            noop("wet-midrace"),
            case.laps
                .filter(|laps| leaders() >= laps / 2 + sim_session::GRID_LINE_CROSSINGS)
                .map(|_| tick),
        )?;
    }
    if let Some(laps) = case.laps {
        // The first grid-line crossing isn't a racing lap.
        event(
            noop("last-lap"),
            (leaders() >= laps - 1 + sim_session::GRID_LINE_CROSSINGS).then_some(tick),
        )?;
        event(
            noop("post-checker"),
            (0..race.cars())
                .any(|i| race.checker_crossing(i).is_some())
                .then_some(tick),
        )?;
    }
    Ok(())
}

fn required(case: Case) -> Vec<&'static str> {
    let mut names = vec!["pre-green", "first-contact", "overtake", "rejoin"];
    if case.pits {
        names.extend(["pre-pit-entry", "pit-service"]);
    }
    if case.wet {
        names.push("wet-midrace");
    }
    if case.laps.is_some() {
        names.extend(["last-lap", "post-checker"]);
    }
    names
}

fn retrospective_horizon(case: Case, selected: &[&str], reused: &[reuse::WindowReceipt]) -> u64 {
    let mut horizon = 0;
    for (name, lookback) in [
        ("pre-green", 2 * HZ + 1),
        ("first-contact", 1),
        ("overtake", 2), // PassEvent tick precedes observation by one tick.
        ("pre-pit-entry", 5 * HZ + 1),
    ] {
        if (name != "pre-pit-entry" || case.pits)
            && !selected.contains(&name)
            && !reused.iter().any(|window| window.name == name)
        {
            horizon = horizon.max(lookback);
        }
    }
    horizon
}

fn observed_stochastic(name: &str) -> bool {
    matches!(name, "first-contact" | "overtake" | "rejoin")
}

fn retain_interrupted_representative(
    case: Case,
    race: &RaceSession,
    active: &[ActiveWindow],
    out: &Path,
    report: &mut impl Write,
) -> Result<()> {
    if case.name != "gt3_8" {
        return Ok(());
    }
    if let Some(window) = active.iter().find(|w| w.event.through_finish) {
        let a_tick = race.sim_tick();
        let b_tick = window.resumed.sim_tick();
        // No additional tick and no claim of equality at the two stop
        // coordinates. This is evidence only, not a Stage 3 file resume.
        fs::write(
            out.join(format!("interrupted-A-tick-{a_tick}.state")),
            race.save_state()?.canonical_bytes()?,
        )?;
        fs::write(
            out.join(format!("interrupted-B-tick-{b_tick}.state")),
            window.resumed.save_state()?.canonical_bytes()?,
        )?;
        writeln!(
            report,
            "interrupted_full_evidence,A_tick={a_tick},B_tick={b_tick},not-a-continuation-pass"
        )?;
        report.flush()?;
    }
    Ok(())
}

fn uninterrupted(
    case: Case,
    out: &Path,
    report: &mut impl Write,
    control: &GateControl,
    prior: &Prior,
) -> Result<()> {
    let (digest_tick, expected_digest) = case.baseline()?;
    if case.laps.is_none() && digest_tick != LEGACY_END {
        return Err("legacy product digest must be at its approved tick 9000 endpoint".into());
    }
    let mut race = case.build()?;
    let inputs = race.resume_inputs()?;
    let reused = if case.name == "gt3_8" {
        prior.representative.as_slice()
    } else {
        &[]
    };
    if case.name == "gt3_8" {
        let actual = race.save_state()?.canonical_bytes()?;
        if actual != prior.representative_t0 {
            compare_endpoint(
                "prior-representative-T0",
                0,
                &prior.representative_t0,
                &actual,
                out,
            )?;
        }
    }
    let registry = RefCell::new(Registry::new());
    let mut bindings_log = BufWriter::new(File::create(out.join("construction-bindings.csv"))?);
    writeln!(bindings_log, "tick,world_field,token,raw_bytes,raw_sha256")?;
    let mut logged_bindings = 0usize;
    let mut points = VecDeque::<ObservedTick>::new();
    // A retroactive T may be LOOKBACK behind discovery; the sparse anchor
    // may precede T by STRIDE-1 more ticks. Capture raw A only while needed.
    let mut exact = History::new(REPLAY_HISTORY, OBSERVATION_RESERVE);
    let mut sparse = VecDeque::<SessionState>::new();
    let mut active = Vec::<ActiveWindow>::new();
    let mut selected = Vec::new();
    let mut body = Vec::new();
    let mut product = DefaultHasher::new();
    let mut finish = None;
    let mut peak = 0;
    let mut digest_ok = false;
    let mut captured_ticks = 0u64;
    let mut history_ticks = 0u64;
    let mut live_compared_ticks = 0u64;
    let mut had_history = false;
    for tick in 0..=MAX_TICKS {
        if let Err(error) = control.check() {
            retain_interrupted_representative(case, &race, &active, out, report)?;
            return Err(error);
        }
        assert_eq!(tick, race.sim_tick());
        let statuses = race.car_status();
        let mut pending = Vec::<(Event, u64)>::new();
        observe(&race, case, &statuses, tick, |event, detected| {
            if let Some(event_tick) = detected {
                if !selected.contains(&event.name) {
                    if let Some(old) = reused.iter().find(|old| old.name == event.name) {
                        let start = event_tick
                            .checked_sub(event.lookback)
                            .ok_or("reused event precedes tick zero")?;
                        if event_tick != old.event_tick || start != old.start {
                            return Err(format!("previously proved event {} changed: prior event/T={}/{}, actual={event_tick}/{start}", event.name, old.event_tick, old.start).into());
                        }
                        writeln!(
                            report,
                            "reused-window-confirmed,{},{},{},{},{}",
                            case.name, event.name, event_tick, start, old.end
                        )?;
                        report.flush()?;
                        selected.push(event.name);
                    } else {
                        pending.push((event, event_tick));
                    }
                }
            }
            Ok(())
        })?;
        let horizon = retrospective_horizon(case, &selected, reused);
        let needs_history = horizon != 0;

        // Keep actual A bytes for every possible retrospective anchor until
        // those events have been found. Afterwards capture only live
        // comparison windows or the actual current tick of a new event.
        // SHA-256 is computed lazily on the retained A bytes when a comparison
        // really uses that tick, never by replaying an inferred baseline.
        if !needs_history && had_history {
            exact = History::new(REPLAY_HISTORY, OBSERVATION_RESERVE);
            sparse.clear();
            points.clear();
        }
        had_history = needs_history;
        let needs_body = needs_history || !pending.is_empty() || !active.is_empty();
        if needs_body {
            let point = ObservedTick::capture(&race, &mut body, &registry)?;
            let registry_read = registry.borrow();
            for (id, token, length, digest) in registry_read.receipts().skip(logged_bindings) {
                writeln!(
                    bindings_log,
                    "{tick},{id},{token},{length},{}",
                    hex(&digest)
                )?;
                logged_bindings += 1;
                bindings_log.flush()?;
            }
            drop(registry_read);
            captured_ticks += 1;
            if case.name == "gt3_8" {
                if let Some(old) = prior.prefix.get(tick as usize) {
                    let actual = point.fingerprint(&BaselineBody::Live(&body))?;
                    if actual != *old {
                        return Err(format!("prior representative prefix differs at tick {tick}: prior {old:?}, current {actual:?}").into());
                    }
                    if tick + 1 == prior.prefix.len() as u64 {
                        writeln!(report, "prior-prefix-match-through,{tick}")?;
                        report.flush()?;
                    }
                }
            }
            if needs_history {
                let retention = horizon + STRIDE - 1;
                exact.shrink_lookback(retention)?;
                let cutoff = tick.saturating_sub(retention);
                while points.front().is_some_and(|point| point.tick < cutoff) {
                    points.pop_front();
                }
                points.push_back(point);
                exact.keep(tick, &body)?;
                history_ticks += 1;
                peak = peak.max(exact.bytes_retained() + OBSERVATION_RESERVE);
                while sparse.len() > 1
                    && sparse
                        .get(1)
                        .is_some_and(|s| s.tick() <= tick.saturating_sub(horizon))
                {
                    sparse.pop_front();
                }
                if tick % STRIDE == 0 {
                    sparse.push_back(race.save_state()?);
                }
            } else {
                // Current-only captures do not require replay or a lengthy
                // history. Retain the exact A state if an event is selected.
                points.clear();
                points.push_back(point);
                if !pending.is_empty() {
                    exact = History::new(REPLAY_HISTORY, OBSERVATION_RESERVE);
                    exact.keep(tick, &body)?;
                    sparse.clear();
                    sparse.push_back(race.save_state()?);
                }
            }
            if !active.is_empty() {
                live_compared_ticks += 1;
            }
            for w in &mut active {
                w.advance(
                    tick,
                    points.back().expect("current observation"),
                    &body,
                    out,
                    &registry,
                )?;
            }
            let history = HistoricalReplay {
                inputs: &inputs,
                exact: &exact,
                points: &points,
                sparse: &sparse,
                out,
                control,
                registry: &registry,
            };
            for (event, event_tick) in pending {
                let w = ActiveWindow::start(event, event_tick, tick, &history)?;
                writeln!(report, "selected,{},{},{}", event.name, event_tick, w.start)?;
                report.flush()?;
                selected.push(event.name);
                active.push(w);
            }
        }

        // All seven product digests retain the original full-run algorithm,
        // true preset and tick, even between checkpoint comparison windows.
        if tick != 0 && tick <= digest_tick && tick % 300 == 0 {
            format!("{statuses:?}").hash(&mut product);
        }
        if tick == digest_tick {
            format!("{:?}", race.passes()).hash(&mut product);
            let actual = product.finish();
            writeln!(
                report,
                "product,{tick},{expected_digest:016x},{actual:016x}"
            )?;
            report.flush()?;
            if actual != expected_digest {
                return Err(format!("{} product digest differs at tick {tick}: expected {expected_digest:016x}, got {actual:016x}", case.name).into());
            }
            digest_ok = true;
        }

        if case.laps.is_none() && tick == LEGACY_END
            || case.laps.is_some() && finish.is_none() && status_has_finish(&race, &statuses)
        {
            finish = Some(tick);
        }
        let mut index = 0;
        while index < active.len() {
            if active[index].end_tick(finish) == Some(tick) {
                let mut w = active.remove(index);
                assert_eq!(w.resumed.sim_tick(), tick);
                let saved_a = race.save_state()?.canonical_bytes()?;
                let saved_b = w.resumed.save_state()?.canonical_bytes()?;
                let expected_full = points.back().expect("current A").meta.reconstruct(&body)?;
                if saved_a != expected_full {
                    compare_endpoint(
                        &format!("{}-end-save-A", w.event.name),
                        tick,
                        &expected_full,
                        &saved_a,
                        out,
                    )?;
                }
                if saved_b != expected_full {
                    compare_endpoint(
                        &format!("{}-end-save-B", w.event.name),
                        tick,
                        &expected_full,
                        &saved_b,
                        out,
                    )?;
                }
                compare_endpoint(
                    &format!("{}-end", w.event.name),
                    tick,
                    &saved_a,
                    &saved_b,
                    out,
                )?;
                writeln!(
                    report,
                    "full_endpoint_sha256,{},{tick},{}",
                    w.event.name,
                    hex(&sha256(&saved_a))
                )?;
                w.log.flush()?;
                writeln!(
                    report,
                    "pass,{},{},{},{},{},{}",
                    case.name, w.event.name, w.event_tick, w.source_tick, w.start, tick
                )?;
                report.flush()?;
            } else {
                index += 1;
            }
        }
        if let Some(finish_tick) = finish {
            let absent: Vec<_> = required(case)
                .into_iter()
                .filter(|name| !selected.contains(name))
                .collect();
            let mandatory_absent: Vec<_> = absent
                .iter()
                .copied()
                .filter(|name| !observed_stochastic(name))
                .collect();
            if !mandatory_absent.is_empty() {
                writeln!(
                    report,
                    "missing-rule-events,{finish_tick},{}",
                    mandatory_absent.join("|")
                )?;
                report.flush()?;
                return Err(format!(
                    "{}: mandatory rule event(s) absent by endpoint {finish_tick}: {}; not a pass",
                    case.name,
                    mandatory_absent.join(", ")
                )
                .into());
            }
            if digest_ok && active.is_empty() {
                // A full successful actual baseline and product digest qualify
                // unobserved stochastic events as explicitly N/A. Their event
                // types must be proven elsewhere in the seven-case gate.
                for name in &absent {
                    writeln!(
                        report,
                        "not-applicable,{name},{finish_tick},actual_occurrences=0"
                    )?;
                }
                if case.name == "gt3_8" && tick + 1 < prior.prefix.len() as u64 {
                    return Err(
                        "representative did not reproduce entire previously observed prefix".into(),
                    );
                }
                writeln!(report, "baseline,{tick},{finish_tick},{peak}")?;
                writeln!(
                    report,
                    "unique_construction_binding_bytes,{}",
                    registry.borrow().bytes_retained()
                )?;
                writeln!(report, "coverage,raw_A_ticks={captured_ticks},historical_A_ticks={history_ticks},live_B_comparison_A_ticks={live_compared_ticks}")?;
                report.flush()?;
                return Ok(());
            }
            if case.laps.is_none() {
                return Err(format!("{}: a requested bounded window does not end by the approved {finish_tick}-tick legacy endpoint", case.name).into());
            }
        }
        race.step(1);
    }
    Err(format!(
        "{}: true checker result or all required endpoint windows not found before {MAX_TICKS}",
        case.name
    )
    .into())
}

enum BaselineBody<'a> {
    Live(&'a [u8]),
    Historical(&'a History, u64),
}

impl BaselineBody<'_> {
    fn matches(&self, bytes: &[u8]) -> bool {
        match self {
            Self::Live(baseline) => *baseline == bytes,
            Self::Historical(history, tick) => history.matches(*tick, bytes),
        }
    }

    fn digest(&self, meta: &Meta) -> Option<[u8; 32]> {
        match self {
            Self::Live(body) => Some(meta.digest(body)),
            Self::Historical(history, tick) => history.exact(*tick).map(|body| meta.digest(&body)),
        }
    }

    fn exact(&self) -> Option<Vec<u8>> {
        match self {
            Self::Live(baseline) => Some(baseline.to_vec()),
            Self::Historical(history, tick) => history.exact(*tick),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compare_point(
    race: &RaceSession,
    want: &ObservedTick,
    expected: BaselineBody<'_>,
    body: &mut Vec<u8>,
    output: &mut impl Write,
    phase: &str,
    name: &str,
    out: &Path,
    registry: &RefCell<Registry>,
) -> Result<()> {
    let tick = race.sim_tick();
    let b_meta = registry
        .borrow_mut()
        .bind(race.write_proof_continuation(body)?)?;
    // Both the entire dynamic stream and the exact-validated immutable
    // bindings must match. A token is only evidence inside this case.
    let exact_equal = expected.matches(body) && want.meta.equivalent(&b_meta);
    let baseline_fingerprint = want.fingerprint(&expected)?;
    let got = Fingerprint {
        external: race.snapshot_observation_digest(),
        internal: if exact_equal {
            baseline_fingerprint.internal
        } else {
            b_meta.digest(body)
        },
    };
    writeln!(
        output,
        "{phase},{tick},{:016x},{},{:016x},{}",
        baseline_fingerprint.external,
        hex(&baseline_fingerprint.internal),
        got.external,
        hex(&got.internal)
    )?;
    if baseline_fingerprint == got && exact_equal {
        return Ok(());
    }
    output.flush()?;
    let baseline = expected
        .exact()
        .ok_or_else(|| format!("first different tick {tick}: exact baseline projection missing"))?;
    let baseline = want.meta.reconstruct(&baseline)?;
    let actual_full = b_meta.reconstruct(body)?;
    let label = format!("{name}-{phase}-first-difference-{tick}");
    fs::write(out.join(format!("{label}-A.state")), &baseline)?;
    fs::write(out.join(format!("{label}-B.state")), &actual_full)?;
    let field = if baseline == actual_full {
        let mut actual = Vec::with_capacity(OBSERVATION_WORDS);
        race.snapshot_observation_bits(&mut actual);
        if baseline_fingerprint.external != got.external {
            format!(
                "canonical bodies equal; {}",
                describe_observation_difference(race.cars(), &want.words, &actual)
            )
        } else {
            "full bodies unexpectedly equal despite different proof projection".into()
        }
    } else {
        first_difference(&baseline, &actual_full)
    };
    Err(format!(
        "first different tick {tick} ({name}/{phase}): {field}; baseline {:?}, branch {got:?}",
        baseline_fingerprint
    )
    .into())
}

fn describe_observation_difference(cars: usize, expected: &[u64], actual: &[u64]) -> String {
    const POSE: [&str; 7] = [
        "position.x",
        "position.y",
        "position.z",
        "orientation.x",
        "orientation.y",
        "orientation.z",
        "orientation.w",
    ];
    const TELEMETRY: [&str; 9] = [
        "s",
        "t",
        "laps_completed",
        "speed_mps",
        "engine_rpm",
        "gear",
        "steer",
        "throttle",
        "brake",
    ];
    const WHEEL: [&str; 4] = ["load", "slip_ratio", "slip_angle", "grip_usage"];
    const STATUS: [&str; 19] = [
        "car",
        "position",
        "laps",
        "s",
        "t",
        "speed_mps",
        "pit_phase",
        "stops",
        "compound_id",
        "stint_laps",
        "fuel_kg",
        "tyre_temp_front_c",
        "tyre_temp_rear_c",
        "pace_mode",
        "run_state",
        "dnf_reason",
        "gap_to_leader_s",
        "interval_s",
        "last_lap_s",
    ];
    fn label(cars: usize, word: usize) -> String {
        if word == 0 {
            return "sim_tick".into();
        }
        let mut k = word - 1;
        for (name, width) in [
            ("body", 7),
            ("wheel_pose", 28),
            ("telemetry", 25),
            ("status", 19),
        ] {
            let n = width * cars;
            if k < n {
                let car = k / width;
                let field = k % width;
                let label = match name {
                    "body" => POSE[field].into(),
                    "wheel_pose" => format!("wheel[{}].{}", field / 7, POSE[field % 7]),
                    "telemetry" if field < 9 => TELEMETRY[field].into(),
                    "telemetry" => format!("wheel[{}].{}", (field - 9) / 4, WHEEL[(field - 9) % 4]),
                    "status" => STATUS[field].into(),
                    _ => unreachable!(),
                };
                return format!("{name}.car[{car}].{label}");
            }
            k -= n;
        }
        format!("word[{word}]")
    }
    let first = expected.iter().zip(actual).position(|(a, b)| a != b);
    if let Some(index) = first
        .or_else(|| (expected.len() != actual.len()).then_some(expected.len().min(actual.len())))
    {
        let bits = |words: &[u64]| {
            words
                .get(index)
                .map_or_else(|| "EOF".into(), |word| format!("0x{word:016x}"))
        };
        format!(
            "external {}: A={}, B={}",
            label(cars, index),
            bits(expected),
            bits(actual)
        )
    } else {
        "external words equal despite different reported digest".into()
    }
}

fn compare_endpoint(
    label: &str,
    tick: u64,
    expected: &[u8],
    actual: &[u8],
    out: &Path,
) -> Result<()> {
    fs::write(out.join(format!("{label}-A.state")), expected)?;
    fs::write(out.join(format!("{label}-B.state")), actual)?;
    if expected != actual {
        return Err(format!(
            "{label} checkpoint mismatch at {tick}: {}",
            first_difference(expected, actual)
        )
        .into());
    }
    Ok(())
}

fn output() -> Result<PathBuf> {
    let tag = std::env::var("RACING_SNAPSHOT_GATE_TAG")?;
    if tag.is_empty()
        || tag.len() > 64
        || !tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(
            "use a unique ASCII RACING_SNAPSHOT_GATE_TAG (max 64 letters/digits/underscore/dash)"
                .into(),
        );
    }
    let parent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/snapshot-20261228/runs");
    fs::create_dir_all(&parent)?;
    let root = parent.join(tag);
    fs::create_dir(&root)?; // Refuse to overwrite evidence.
    Ok(root)
}

#[test]
#[ignore = "Stage 2 final gate: one baseline per product preset, only after independent approval"]
fn same_execution_long_continuations() -> Result<()> {
    let output = output()?;
    let exe = std::env::current_exe()?;
    let mut manifest = File::create(output.join("gate.txt"))?;
    writeln!(
        manifest,
        "sha256_x86_accelerated={}",
        proof_sha256::accelerated()
    )?;
    writeln!(manifest, "seed={SEED:x}\nexe={}\nexe_sha256={}\ntrack_sha256={}\nspec_sha256={}\npit_sha256={}\nlong_window_ticks={WINDOW}\nlegacy_endpoint=9000\nsparse_interval_ticks={STRIDE}\n", exe.display(), hex(&sha256(&fs::read(&exe)?)), hex(&sha256(TRACK.as_bytes())), hex(&sha256(SPEC.as_bytes())), hex(&sha256(PIT.as_bytes())))?;
    writeln!(
        manifest,
        "scope=KJ targeted 600-tick windows; dynamic full bytes + exact construction bindings + domain-separated proof SHA; representative gt3_8 through finish; seven original product digests; retained Formula witness requalified"
    )?;
    let jobs = std::env::var("RACING_SNAPSHOT_GATE_JOBS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(1);
    if !(1..=2).contains(&jobs) {
        return Err("only one or two independent cases may run concurrently".into());
    }
    writeln!(
        manifest,
        "max_workers={jobs}\nwall_limit_seconds={}",
        HARD_LIMIT.as_secs()
    )?;
    manifest.flush()?;
    let control = GateControl::new();
    // The ignored test is run in its own test executable. This hard ceiling
    // exits that process only, even if a simulation step or disk I/O stalls.
    // Cooperative checks below preserve evidence on ordinary timeouts.
    let timeout_log = output.join("hard-timeout.txt");
    std::thread::spawn(move || {
        std::thread::sleep(HARD_LIMIT);
        eprintln!("20-minute wall-clock hard limit; terminating this proof executable");
        let _ = std::fs::write(
            timeout_log,
            "hard timeout after 1200 seconds; partial evidence is not a pass\n",
        );
        std::process::exit(124);
    });

    let wall_out = output.join("formula-wall-world-fixture");
    fs::create_dir(&wall_out)?;
    formula_wall::reuse_retained(&wall_out)?;
    let prior = Prior::read()?;
    fs::write(output.join("prior-case-reuse-receipt.txt"), &prior.receipt)?;
    writeln!(manifest, "reused_completed={}", prior.completed.join("|"))?;
    manifest.flush()?;
    // Only unfinished product cases. The longest representative runs first
    // alongside the shortest legacy case. Prior completed windows will be
    // confirmed by their actual event tick, not replayed.
    let all = cases();
    let queue = Mutex::new(VecDeque::from([all[3], all[4], all[0], all[5], all[6]]));
    let done = Mutex::new(prior.completed.clone());
    std::thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| loop {
                if control.check().is_err() {
                    break;
                }
                let Some(case) = queue.lock().unwrap().pop_front() else {
                    break;
                };
                if control.check().is_err() {
                    break;
                }
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    run_case(case, &output, &control, &prior)
                }));
                match result {
                    Ok(Ok(())) => done.lock().unwrap().push(case.name),
                    Ok(Err(error)) => {
                        control.fail(&format!("{}: {error}", case.name));
                        break;
                    }
                    Err(payload) => {
                        let detail = payload
                            .downcast_ref::<String>()
                            .map(String::as_str)
                            .or_else(|| payload.downcast_ref::<&str>().copied())
                            .unwrap_or("unknown panic");
                        control.fail(&format!("{} panicked: {detail}", case.name));
                        break;
                    }
                }
            });
        }
    });
    let completed = done.into_inner().unwrap();
    writeln!(manifest, "completed={}", completed.join("|"))?;
    manifest.flush()?;
    if let Some(failure) = control.first_error.into_inner().unwrap() {
        return Err(failure.into());
    }
    if completed.len() != 7 {
        return Err(format!("incomplete product gate: {} of 7 cases", completed.len()).into());
    }
    let mut coverage = prior.scenarios.clone();
    for name in &completed {
        if prior.completed.contains(name) {
            continue;
        }
        let report = fs::read_to_string(output.join(name).join("report.csv"))?;
        for row in report.lines() {
            let fields: Vec<_> = row.split(',').collect();
            if matches!(
                fields.first().copied(),
                Some("pass") | Some("reused-window-confirmed")
            ) && fields.len() >= 3
            {
                coverage.insert(fields[2].to_owned());
            }
        }
    }
    for scenario in [
        "first-contact",
        "overtake",
        "rejoin",
        "pre-green",
        "pre-pit-entry",
        "pit-service",
        "wet-midrace",
        "last-lap",
        "post-checker",
    ] {
        if !coverage.contains(scenario) {
            return Err(format!("no physically observed proof for required event type {scenario} anywhere in the seven cases").into());
        }
    }
    writeln!(
        manifest,
        "actual_cross_case_coverage={}",
        coverage.into_iter().collect::<Vec<_>>().join("|")
    )?;
    manifest.flush()?;
    Ok(())
}

fn run_case(case: Case, output: &Path, control: &GateControl, prior: &Prior) -> Result<()> {
    let out = output.join(case.name);
    fs::create_dir(&out)?;
    let mut report = BufWriter::new(File::create(out.join("report.csv"))?);
    let timer = Instant::now();
    let result = uninterrupted(case, &out, &mut report, control, prior);
    if let Err(error) = &result {
        control.fail(&format!("{}: {error}", case.name));
        writeln!(report, "FAIL,{error}")?;
    }
    writeln!(report, "elapsed_s,{:.3}", timer.elapsed().as_secs_f64())?;
    report.flush()?;
    result
}

#[test]
fn stochastic_absence_does_not_waive_rule_events() {
    for name in ["first-contact", "overtake", "rejoin"] {
        assert!(observed_stochastic(name));
    }
    for name in [
        "pre-green",
        "pre-pit-entry",
        "pit-service",
        "wet-midrace",
        "last-lap",
        "post-checker",
    ] {
        assert!(!observed_stochastic(name));
    }
}

#[test]
fn delayed_overtake_at_stride_boundary_retains_exact_anchor() -> Result<()> {
    let detected = 10 * STRIDE + 1;
    let observed_pass = detected - 1;
    let target = observed_pass - 1;
    let anchor = target / STRIDE * STRIDE;
    assert_eq!(
        (detected, observed_pass, target, anchor),
        (301, 300, 299, 270)
    );

    // Native-pool None, an eleven-byte Session containing field 1 (an
    // empty four-byte sized World). Only the exact tick retention is tested.
    const BODY: [u8; 16] = [0, 11, 0, 0, 0, 1, 0, 6, 4, 0, 0, 0, 0, 0, 0, 0];
    let retention = 2 + STRIDE - 1;
    let mut history = History::new(REPLAY_HISTORY, OBSERVATION_RESERVE);
    history.shrink_lookback(retention)?;
    for tick in anchor - 1..=detected {
        history.keep(tick, &BODY)?;
    }
    assert_eq!(detected.saturating_sub(retention), anchor);
    assert!(history.exact(anchor - 1).is_none());
    assert!(history.matches(anchor, &BODY));
    assert!(history.matches(target, &BODY));
    Ok(())
}

#[test]
fn short_harness_compares_sparse_exact_and_live_branches() -> Result<()> {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../target/snapshot-20261228/harness-smoke-{}",
        std::process::id()
    ));
    fs::create_dir_all(&out)?;
    let mut a = cases()[1].build()?; // real GT3, not the smaller legacy configuration
    let inputs = a.resume_inputs()?;
    let control = GateControl::new();
    let registry = RefCell::new(Registry::new());
    let mut exact = History::new(REPLAY_HISTORY, OBSERVATION_RESERVE);
    let mut points = VecDeque::new();
    let mut sparse = VecDeque::<SessionState>::new();
    let mut bytes = Vec::new();
    let mut peak = 0usize;
    // One A-only bounded reproduction of the old 340-tick capacity failure.
    // Stress the maximum new horizon instead of relying on early event
    // discovery. No second full baseline and no wall/product gate.
    let last = 340;
    for tick in 0..=last {
        let observed = ObservedTick::capture(&a, &mut bytes, &registry)?;
        if tick == 0 || tick >= last - 13 || tick == 120 || tick == 180 {
            let full = a.save_state()?.canonical_bytes()?;
            assert!(
                observed.meta.reconstruct(&bytes)? == full,
                "projected World differs from independent full body at {tick}"
            );
            if tick == 0 {
                let prior = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/snapshot-20261228/runs/focused-20261228-155524/gt3_5/pre-green-T-A.state");
                assert!(
                    fs::read(prior)? == full,
                    "actual GT3 T=0 raw changed against failed gate"
                );
            }
        }
        exact.keep(tick, &bytes)?;
        peak = peak.max(exact.bytes_retained() + OBSERVATION_RESERVE);
        let cutoff = tick.saturating_sub(REPLAY_HISTORY);
        while points
            .front()
            .is_some_and(|point: &ObservedTick| point.tick < cutoff)
        {
            points.pop_front();
        }
        points.push_back(observed);
        while sparse.len() > 1
            && sparse
                .get(1)
                .is_some_and(|s| s.tick() <= tick.saturating_sub(LOOKBACK))
        {
            sparse.pop_front();
        }
        if tick % STRIDE == 0 {
            sparse.push_back(a.save_state()?);
        }
        if tick < last {
            a.step(1);
        }
    }
    eprintln!("projected_history_capacity,old_failure_tick=340,retained_peak_bytes={peak},unique_static_binding_bytes={}", registry.borrow().bytes_retained());
    assert!(peak <= 512 * 1024 * 1024);
    assert!(points.iter().all(|point| point.canonical.get().is_none()));
    let first = last - 13;
    let history = HistoricalReplay {
        inputs: &inputs,
        exact: &exact,
        points: &points,
        sparse: &sparse,
        out: &out,
        control: &control,
        registry: &registry,
    };
    let event = Event {
        name: "smoke",
        lookback: 3,
        through_finish: false,
    };
    let mut branch = ActiveWindow::start(event, first + 12, first + 13, &history)?;
    assert_eq!(branch.start, first + 9);
    assert_eq!(branch.resumed.sim_tick(), first + 13);
    let at_t = history.at(first + 9)?;
    assert_eq!(
        *at_t.canonical.get().unwrap(),
        sim_snapshot::sha256(&at_t.meta.stream(&exact.exact(first + 9).unwrap()))
    );
    assert!(fs::read(out.join("smoke-T-A.state"))? == fs::read(out.join("smoke-T-B.state"))?);
    let trace = fs::read_to_string(out.join("smoke-continuation.csv"))?;
    assert!(trace.contains(&format!("anchor-to-T,{},", first + 9)));
    assert!(trace.contains(&format!("resumed,{},", first + 9)));
    assert!(trace.contains(&format!("resumed,{},", first + 13)));

    a.step(1);
    let mut observed = ObservedTick::capture(&a, &mut bytes, &registry)?;
    let p = observed.fingerprint(&BaselineBody::Live(&bytes))?;
    assert_eq!(p.external, a.snapshot_observation_digest());
    let raw = a.save_state()?.canonical_bytes()?;
    assert!(observed.meta.reconstruct(&bytes)? == raw);
    assert_eq!(sha256(&raw), sim_snapshot::sha256(&raw));
    let mut perturbed = raw.clone();
    perturbed[raw.len() / 2] ^= 1;
    assert_ne!(sha256(&perturbed), sha256(&raw));
    assert_eq!(sha256(&perturbed), sim_snapshot::sha256(&perturbed));
    branch.advance(first + 14, &observed, &bytes, &out, &registry)?;
    assert!(branch.body == bytes);

    let mut direct_exact = History::new(REPLAY_HISTORY, 0);
    direct_exact.keep(first + 14, &bytes)?;
    let direct_points = VecDeque::from([ObservedTick::capture(&a, &mut bytes, &registry)?]);
    let direct_sparse = VecDeque::from([a.save_state()?]);
    let current = HistoricalReplay {
        inputs: &inputs,
        exact: &direct_exact,
        points: &direct_points,
        sparse: &direct_sparse,
        out: &out,
        control: &control,
        registry: &registry,
    };
    let direct = ActiveWindow::start(
        Event {
            name: "current-smoke",
            lookback: 0,
            through_finish: false,
        },
        first + 14,
        first + 14,
        &current,
    )?;
    assert_eq!(direct.resumed.sim_tick(), first + 14);
    assert_eq!(direct.body, bytes);

    let throttle = 1 + a.cars() * (7 + 28) + 7;
    observed.external ^= 1;
    observed.words[throttle] ^= 1;
    let err = compare_point(
        &a,
        &observed,
        BaselineBody::Live(&bytes),
        &mut Vec::new(),
        &mut Vec::new(),
        "external-negative",
        "smoke",
        &out,
        &registry,
    )
    .expect_err("external-only negative control differs")
    .to_string();
    assert!(
        err.contains("canonical bodies equal; external telemetry.car[0].throttle: A=0x")
            && err.contains(" B=0x"),
        "{err}"
    );

    let err = compare_point(
        &a,
        history.at(first + 13)?,
        BaselineBody::Historical(&exact, first + 13),
        &mut Vec::new(),
        &mut Vec::new(),
        "negative",
        "smoke",
        &out,
        &registry,
    )
    .expect_err("negative control differs");
    let msg = err.to_string();
    assert!(
        msg.contains(&format!("first different tick {}", first + 14))
            && msg.contains("Session.World(field#")
            && msg.contains("A=0x")
            && msg.contains("B=0x"),
        "{msg}"
    );
    assert!(
        fs::read(out.join(format!(
            "smoke-negative-first-difference-{}-B.state",
            first + 14
        )))? == raw
    );

    if std::env::var_os("RACING_SNAPSHOT_SHORT_TIMING").is_some() {
        measure_short_cost(&a, &raw, &bytes, &registry)?;
    }
    Ok(())
}

fn measure_short_cost(
    race: &RaceSession,
    raw: &[u8],
    projected: &[u8],
    registry: &RefCell<Registry>,
) -> Result<()> {
    use std::hint::black_box;
    fn elapsed(mut step: impl FnMut() -> Result<()>, n: u32) -> Result<f64> {
        let timer = Instant::now();
        for _ in 0..n {
            step()?;
        }
        Ok(timer.elapsed().as_secs_f64() / f64::from(n))
    }

    let full_sha = elapsed(
        || {
            black_box(sha256(black_box(raw)));
            Ok(())
        },
        5,
    )?;
    let mut buf = Vec::with_capacity(raw.len());
    let full_encode = elapsed(
        || {
            race.write_continuation(&mut buf)?;
            black_box(&buf);
            Ok(())
        },
        5,
    )?;

    let mut proof = Vec::with_capacity(projected.len());
    let meta = registry
        .borrow_mut()
        .bind(race.write_proof_continuation(&mut proof)?)?;
    let reduced_encode = elapsed(
        || {
            let value = registry
                .borrow_mut()
                .bind(race.write_proof_continuation(&mut proof)?)?;
            assert!(value.equivalent(&meta));
            black_box(&proof);
            Ok(())
        },
        24,
    )?;
    let reduced_sha = elapsed(
        || {
            black_box(meta.digest(&proof));
            Ok(())
        },
        24,
    )?;
    let equality = elapsed(
        || {
            assert!(black_box(&proof).as_slice() == black_box(projected));
            Ok(())
        },
        24,
    )?;
    eprintln!("short_proof_timing,full_bytes={},projection_bytes={},sha_accelerated={},full_sha_ms={:.3},full_encode_ms={:.3},proof_sha_ms={:.3},proof_encode_bind_ms={:.3},proof_equality_ms={:.3}",
        raw.len(), projected.len(), proof_sha256::accelerated(), full_sha*1e3, full_encode*1e3, reduced_sha*1e3, reduced_encode*1e3, equality*1e3);
    Ok(())
}
