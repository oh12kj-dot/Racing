//! Phase 5 fixture P5-2c: unscripted two-car straight-line pass run
//! (`docs/phase-5-engagement.md`, "P5-2 contract" and "P5-2 Amendment 1"; ADR-0009; ADR-0010
//! `docs/phase-5-car-variation.md`; S-03). The attacker is a `gt_proto_b`, the lead a
//! `gt_proto_c`; every car uses its own spec's racing line.
//!
//! The fixture itself (seed, cars, duration, definitions, predicates, instrumentation) is
//! preregistered in `phase5_p5_2c/spec.rs` and committed before this runner. This file only
//! interprets it: it builds the World, steps it without any scripted event or override, reads
//! the attacker's `Driver::engagement_status()` and `Driver::pass_attempts()` after every
//! decision tick and evaluates the predicates. Nothing here tunes a behaviour and nothing is
//! written into a Driver.
//!
//! Evidence goes to `target/phase5-p5-2c/` when `P5_WRITE_EVIDENCE` is set.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "phase5_p5_2c/spec.rs"]
mod spec;

use blue_flag_b2::baseline::{fold_trace, FNV_OFFSET};
use sim_core::{
    DriverModel, EngagementPhase, PassOutcome, RacingLine, VehicleEntry, VehicleId, World,
};
use sim_math::{Rng, Vec2, Vec3};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use spec::{
    CarSpec, ATTACKER, CD_MULT_COMMIT_MAX, DURATION_S, HEADING_ADD_MAX_RAD, LEAD,
    PROFILE_DROP_EPS_MPS, PROFILE_STEP_M,
};
use std::fmt::Write as _;
use std::path::PathBuf;

const LEAD_ID: usize = 0;
const ATTACKER_ID: usize = 1;

fn params_of(car: &CarSpec) -> VehicleParams {
    sim_core::variants::variant_params(car.variant)
}

fn model_of(car: &CarSpec) -> DriverModel {
    DriverModel {
        pace: car.skill.0,
        braking_skill: car.skill.1,
        cornering_skill: car.skill.2,
        error_rate: 0.0,
        aggression: car.aggression,
        overtaking_skill: car.overtaking_skill,
        ..DriverModel::balanced()
    }
}

fn build_world() -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut world = World::new(track);
    world.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    let race = Rng::from_seed(spec::RACE_SEED);
    for (i, car) in [&LEAD, &ATTACKER].into_iter().enumerate() {
        let s = world
            .track()
            .wrap_s(world.track().start_finish_s() + car.s_from_sf_m);
        let t = world.racing_line().unwrap().trajectory().t_at(s);
        let id = world
            .spawn_with_driver(
                params_of(car),
                s,
                t,
                model_of(car),
                sim_core::rng::driver_rng(&race, VehicleId(i)),
            )
            .expect("spawn");
        assert_eq!(id, VehicleId(i));
    }
    world
}

/// The free-air speed of one car by station (P5-1g instrumentation): the true forward speed of
/// its second lap past the start/finish line, alone in the World.
struct FreeAir {
    rel: Vec<f64>,
    v: Vec<f64>,
    sf: f64,
    len: f64,
}

impl FreeAir {
    fn run(car: &CarSpec, id: usize) -> FreeAir {
        let track = load_track(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tracks/aoyama_ring.track.json"),
        )
        .expect("Aoyama loads");
        let p = params_of(car);
        let mut world = World::new(track);
        world.attach_racing_line(RacingLine::generate(
            world.track(),
            &p,
            RacingLine::DEFAULT_STEP_M,
        ));
        let sf = world.track().start_finish_s();
        let len = world.track().length();
        let race = Rng::from_seed(spec::RACE_SEED);
        let s0 = world.track().wrap_s(sf + car.s_from_sf_m);
        let t0 = world.racing_line().unwrap().trajectory().t_at(s0);
        world
            .spawn_with_driver(
                p.clone(),
                s0,
                t0,
                model_of(car),
                sim_core::rng::driver_rng(&race, VehicleId(id)),
            )
            .expect("spawn");
        let mut unw = car.s_from_sf_m;
        let mut prev = world.vehicles()[0].coord.s;
        let none: Vec<Option<sim_core::ControlInput>> = vec![None];
        let (mut rel, mut v) = (Vec::new(), Vec::new());
        for _ in 0..(60 * 900) {
            world.step_sim_tick_with_overrides(&none);
            let e = &world.vehicles()[0];
            unw += world.track().signed_delta_s(prev, e.coord.s);
            prev = e.coord.s;
            if unw >= len && unw < 2.0 * len {
                rel.push(unw - len);
                v.push(e.vehicle.state().forward_speed());
            }
            if unw >= 2.0 * len {
                break;
            }
        }
        assert!(
            rel.len() > 1000 && rel.windows(2).all(|w| w[1] > w[0]),
            "the free-air second lap of {} was not recorded",
            car.name
        );
        FreeAir { rel, v, sf, len }
    }

    fn at(&self, s: f64) -> f64 {
        let r = (s - self.sf).rem_euclid(self.len);
        let k = self.rel.partition_point(|&x| x < r);
        if k == 0 {
            return self.v[0];
        }
        if k >= self.rel.len() {
            return self.v[self.rel.len() - 1];
        }
        let (r0, r1) = (self.rel[k - 1], self.rel[k]);
        let w = (r - r0) / (r1 - r0);
        self.v[k - 1] + w * (self.v[k] - self.v[k - 1])
    }
}

/// Speed ratios to the own free-air speed over the Pressure ticks of one section.
#[derive(Clone, Copy, Debug)]
struct RatioAcc {
    n: u32,
    sum_att: f64,
    sum_lead: f64,
}

impl RatioAcc {
    const fn new() -> RatioAcc {
        RatioAcc {
            n: 0,
            sum_att: 0.0,
            sum_lead: 0.0,
        }
    }
    fn line(&self) -> String {
        if self.n == 0 {
            return "n=0".to_string();
        }
        let n = f64::from(self.n);
        format!(
            "n={} attacker mean {:.4} lead mean {:.4}",
            self.n,
            self.sum_att / n,
            self.sum_lead / n
        )
    }
}

/// OBB on the ground plane, as `contact.rs` defines it.
struct Obb {
    c: Vec2,
    f: Vec2,
    r: Vec2,
    hl: f64,
    hw: f64,
}

impl Obb {
    fn of(e: &VehicleEntry) -> Obb {
        let st = e.vehicle.state();
        let f = (st.orientation * Vec3::X)
            .xz()
            .try_normalize()
            .unwrap_or(Vec2::X);
        let d = e.vehicle.params().dimensions;
        Obb {
            c: st.position.xz(),
            f,
            r: f.perp(),
            hl: d.length * 0.5,
            hw: d.width * 0.5,
        }
    }
    fn radius(&self, axis: Vec2) -> f64 {
        self.f.dot(axis).abs() * self.hl + self.r.dot(axis).abs() * self.hw
    }
}

/// The largest separation along the four box axes (positive: the boxes are apart; a lower
/// bound of the distance between them, exact for face-to-face closest features).
fn axis_gap(a: &Obb, b: &Obb) -> f64 {
    let delta = b.c - a.c;
    [a.f, a.r, b.f, b.r]
        .iter()
        .map(|&axis| delta.dot(axis).abs() - a.radius(axis) - b.radius(axis))
        .fold(f64::NEG_INFINITY, f64::max)
}

fn finite_car(e: &VehicleEntry) -> bool {
    let st = e.vehicle.state();
    let v = |p: Vec3| p.x.is_finite() && p.y.is_finite() && p.z.is_finite();
    v(st.position)
        && v(st.velocity)
        && v(st.angular_velocity)
        && st.orientation.x.is_finite()
        && st.orientation.y.is_finite()
        && st.orientation.z.is_finite()
        && st.orientation.w.is_finite()
        && e.coord.s.is_finite()
        && e.coord.t.is_finite()
}

struct Run {
    digest: u64,
    log: String,
    ticks_run: u64,
    track_len: f64,
    /// Belief phases of the run in order (maximal runs), with the first tick of each.
    phase_runs: Vec<(u64, Option<EngagementPhase>)>,
    contact: Option<String>,
    non_finite: bool,
    /// Largest `heading_add` on any tick, and the tick.
    max_heading_add: (f64, u64),
    /// Largest per-tick change of the attacker's offset from the reference trajectory.
    max_step_q: (f64, u64),
    /// Smallest `cd_mult` over the Commit ticks (and their number).
    commit_cd_min: f64,
    commit_ticks: u32,
    alongside_ticks: u32,
    /// Alongside: smallest axis gap between the cars and the smallest lateral offset.
    alongside_min_gap: f64,
    alongside_min_dt: f64,
    /// Ticks at which `passes_completed` increased, with the true centre gap at that tick.
    completions: Vec<(u64, f64)>,
    pressure_ticks: u32,
    cd_min_pressure: f64,
    /// Pressure ticks by section: `[straight, corner]`.
    ratios: [RatioAcc; 2],
    counters: String,
    aborts_late: u32,
    passes_completed: u32,
    attempts: Vec<sim_core::PassAttempt>,
}

fn run(fa_lead: &FreeAir, fa_att: &FreeAir) -> Run {
    let mut world = build_world();
    let track_len = world.track().length();
    let total = (DURATION_S * 60.0).round() as u64;
    let mut log = String::new();
    let mut hash = FNV_OFFSET;
    let mut r = Run {
        digest: 0,
        log: String::new(),
        ticks_run: total,
        track_len,
        phase_runs: Vec::new(),
        contact: None,
        non_finite: false,
        max_heading_add: (0.0, 0),
        max_step_q: (0.0, 0),
        commit_cd_min: f64::INFINITY,
        commit_ticks: 0,
        alongside_ticks: 0,
        alongside_min_gap: f64::INFINITY,
        alongside_min_dt: f64::INFINITY,
        completions: Vec::new(),
        pressure_ticks: 0,
        cd_min_pressure: f64::INFINITY,
        ratios: [RatioAcc::new(); 2],
        counters: String::new(),
        aborts_late: 0,
        passes_completed: 0,
        attempts: Vec::new(),
    };
    let mut prev_phase: Option<EngagementPhase> = None;
    let mut prev_q: Option<f64> = None;
    let mut prev_completed = 0u32;
    writeln!(
        log,
        "fixture p5_2c_unscripted_straight_pass seed {:#x} duration {DURATION_S}s {} {:?} {} {:?}",
        spec::RACE_SEED,
        LEAD.name,
        LEAD,
        ATTACKER.name,
        ATTACKER,
    )
    .unwrap();

    let none: Vec<Option<sim_core::ControlInput>> = vec![None, None];
    for _ in 0..total {
        let tick = world.sim_tick();
        world.step_sim_tick_with_overrides(&none);
        fold_trace(&world, &mut hash);
        let drv = world.driver(VehicleId(ATTACKER_ID)).expect("attacker");
        let status = drv.engagement_status();
        for byte in format!("{status:?}").bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }

        if world.vehicles().iter().any(|e| !finite_car(e)) {
            r.non_finite = true;
            writeln!(log, "tick {tick}: non-finite state").unwrap();
            break;
        }
        let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
        let sep = axis_gap(&obbs[LEAD_ID], &obbs[ATTACKER_ID]);
        if r.contact.is_none() && sep <= 0.0 {
            r.contact = Some(format!("tick {tick}: the two cars overlap"));
        }

        let lead = &world.vehicles()[LEAD_ID];
        let att = &world.vehicles()[ATTACKER_ID];
        let track = world.track();
        let line = world.racing_line().expect("racing line");
        let own_line = world
            .racing_line_of(VehicleId(ATTACKER_ID))
            .expect("racing line");
        let gap = track.signed_delta_s(att.coord.s, lead.coord.s);
        let cd = world
            .aero_wake(VehicleId(ATTACKER_ID))
            .map_or(1.0, |w| w.cd_mult);
        let phase = status.belief.map(|b| b.phase);
        let in_pressure = phase.is_some_and(EngagementPhase::in_pressure);

        // P3 instrumentation: heading_add of the active LateralPath on every tick, and the
        // per-tick change of the offset from the reference trajectory.
        let ps = drv.perceived().s;
        if let Some(off) = drv.plan().offset {
            let h = line.trajectory().heading_offset_at(track.wrap_s(ps));
            let add = ((h.tan() + off.lateral.dt1(track, track.wrap_s(ps))).atan() - h).abs();
            if add > r.max_heading_add.0 {
                r.max_heading_add = (add, tick);
            }
        }
        let q = att.coord.t - line.trajectory().t_at(att.coord.s);
        if let Some(p) = prev_q {
            let d = (q - p).abs();
            if d > r.max_step_q.0 {
                r.max_step_q = (d, tick);
            }
        }
        prev_q = Some(q);

        // Phase timeline.
        if phase != prev_phase {
            r.phase_runs.push((tick, phase));
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): attacker {:?} opponent {:?} side {:?} mode {:?} gap(true) \
                 {gap:.2} cd={cd:.4} closing_1s {:?} c_corner {:.3} extra {:.2} att s={:.1} t={:+.2} \
                 v={:.1} lead s={:.1} t={:+.2} v={:.1}",
                tick as f64 / 60.0,
                phase,
                status.belief.map(|b| b.opponent),
                status.belief.and_then(|b| b.side),
                drv.intent().mode,
                status.closing_1s.map(|c| (c * 100.0).round() / 100.0),
                status.c_corner,
                status.g_exit_extra,
                att.coord.s,
                att.coord.t,
                att.vehicle.state().forward_speed(),
                lead.coord.s,
                lead.coord.t,
                lead.vehicle.state().forward_speed(),
            )
            .unwrap();
            prev_phase = phase;
        }

        match phase {
            Some(EngagementPhase::Commit) => {
                r.commit_ticks += 1;
                r.commit_cd_min = r.commit_cd_min.min(cd);
            }
            Some(EngagementPhase::Alongside) => {
                r.alongside_ticks += 1;
                r.alongside_min_gap = r.alongside_min_gap.min(sep);
                r.alongside_min_dt = r.alongside_min_dt.min((att.coord.t - lead.coord.t).abs());
            }
            _ => {}
        }
        if in_pressure {
            r.pressure_ticks += 1;
            r.cd_min_pressure = r.cd_min_pressure.min(cd);
            let corner = {
                let s0 = att.coord.s;
                let p = own_line.speed_profile();
                p.v_at(track.wrap_s(s0 + PROFILE_STEP_M))
                    < p.v_at(track.wrap_s(s0)) - PROFILE_DROP_EPS_MPS
            };
            let k = usize::from(corner);
            r.ratios[k].n += 1;
            r.ratios[k].sum_att += att.vehicle.state().forward_speed() / fa_att.at(att.coord.s);
            r.ratios[k].sum_lead += lead.vehicle.state().forward_speed() / fa_lead.at(lead.coord.s);
        }
        if status.counters.passes_completed > prev_completed {
            r.completions.push((tick, gap));
            writeln!(
                log,
                "tick {tick}: pass completed, true gap {gap:.2} (attacker {})",
                if gap < 0.0 { "ahead" } else { "behind" }
            )
            .unwrap();
        }
        prev_completed = status.counters.passes_completed;

        if tick % 120 == 0 {
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): lead[s={:7.1} v={:5.1}] attacker[s={:7.1} t={:+6.2} v={:5.1}] \
                 gap {gap:6.2} cd={cd:.4} phase {:?} mode {:?}",
                tick as f64 / 60.0,
                lead.coord.s,
                lead.vehicle.state().forward_speed(),
                att.coord.s,
                att.coord.t,
                att.vehicle.state().forward_speed(),
                phase,
                drv.intent().mode,
            )
            .unwrap();
        }
    }
    let drv = world.driver(VehicleId(ATTACKER_ID)).expect("attacker");
    let c = drv.engagement_status().counters;
    r.counters = format!("{c:?}");
    r.aborts_late = c.aborts_late;
    r.passes_completed = c.passes_completed;
    r.attempts = drv.pass_attempts().to_vec();
    for a in &r.attempts {
        for byte in format!("{a:?}").bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    writeln!(log, "attacker engagement counters: {}", r.counters).unwrap();
    writeln!(log, "digest {hash:#018x}").unwrap();
    r.digest = hash;
    r.log = log;
    r
}

/// A pass attempt that visited Commit, Alongside and Resolve in that order and completed
/// (P1), with the attacker ahead of the lead at its completion tick.
fn completed_passes(r: &Run) -> Vec<(usize, u64, f64)> {
    let mut out = Vec::new();
    for (k, a) in r.attempts.iter().enumerate() {
        let ordered = matches!(
            (a.alongside_tick, a.resolve_tick),
            (Some(al), Some(rs)) if a.commit_tick < al && al <= rs
        );
        if a.outcome == Some(PassOutcome::Completed) && ordered {
            if let Some(end) = a.end_tick {
                if let Some(&(t, gap)) = r.completions.iter().find(|&&(t, _)| t >= end) {
                    if gap < 0.0 {
                        out.push((k, t, gap));
                    }
                }
            }
        }
    }
    out
}

/// The preregistered verdict. `Ok(summary)` is a pass.
fn verdict(a: &Run, b: &Run) -> Result<String, String> {
    let mut failures: Vec<String> = Vec::new();
    let passes = completed_passes(a);
    if passes.is_empty() {
        failures.push(format!(
            "P1 PassCompleted: no completed Pressure -> Commit -> Alongside -> Resolve pass \
             (attempts {}, completions {:?}, counters {})",
            a.attempts.len(),
            a.completions,
            a.counters
        ));
    }
    if a.commit_cd_min.partial_cmp(&CD_MULT_COMMIT_MAX) != Some(std::cmp::Ordering::Less) {
        failures.push(format!(
            "P2 SlipstreamAtCommit: cd_mult over {} Commit ticks has minimum {} (needs < \
             {CD_MULT_COMMIT_MAX})",
            a.commit_ticks, a.commit_cd_min
        ));
    }
    if a.max_heading_add.0 > HEADING_ADD_MAX_RAD {
        failures.push(format!(
            "P3 LateralOnlyThroughPath: heading_add {:.4} rad at tick {} > {HEADING_ADD_MAX_RAD}",
            a.max_heading_add.0, a.max_heading_add.1
        ));
    }
    if let Some(c) = &a.contact {
        failures.push(format!("P4 NoContact: {c}"));
    }
    if a.non_finite {
        failures.push("P4 NoContact: a non-finite state".to_string());
    }
    if a.aborts_late != 0 {
        failures.push(format!("P5 NoAbortLate: aborts_late {}", a.aborts_late));
    }
    if a.digest != b.digest || a.ticks_run != b.ticks_run {
        failures.push(format!(
            "P6 Repeatable: digests {:#018x} vs {:#018x}",
            a.digest, b.digest
        ));
    }
    if failures.is_empty() {
        Ok(format!(
            "completed passes {}, commits {}, min Commit cd_mult {:.4}, max heading_add {:.4}",
            passes.len(),
            a.attempts.len(),
            a.commit_cd_min,
            a.max_heading_add.0
        ))
    } else {
        Err(failures.join("; "))
    }
}

fn write_log(r: &Run, verdict_line: &str) {
    if std::env::var_os("P5_WRITE_EVIDENCE").is_none() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/phase5-p5-2c");
    std::fs::create_dir_all(&dir).expect("evidence dir");
    let mut text = r.log.clone();
    writeln!(text, "verdict: {verdict_line}").unwrap();
    writeln!(text, "track length {:.1}", r.track_len).unwrap();
    writeln!(text, "phase runs of the attacker: {}", r.phase_runs.len()).unwrap();
    for (i, a) in r.attempts.iter().enumerate() {
        writeln!(text, "attempt {i}: {a:?}").unwrap();
    }
    writeln!(
        text,
        "completed passes {:?}; heading_add max {:?}; per-tick offset change max {:?}",
        completed_passes(r),
        r.max_heading_add,
        r.max_step_q
    )
    .unwrap();
    writeln!(
        text,
        "Commit ticks {} min cd_mult {}; Alongside ticks {} min axis gap {} min |dt| {}",
        r.commit_ticks, r.commit_cd_min, r.alongside_ticks, r.alongside_min_gap, r.alongside_min_dt
    )
    .unwrap();
    writeln!(
        text,
        "Pressure ticks {} min cd_mult {}; free-air ratios straight: {}; corner: {}",
        r.pressure_ticks,
        r.cd_min_pressure,
        r.ratios[0].line(),
        r.ratios[1].line()
    )
    .unwrap();
    std::fs::write(dir.join("fixture.log"), text).expect("write log");
}

// The preregistered run is executed once, explicitly (`--ignored`, with
// `P5_WRITE_EVIDENCE`), after the implementation commit; its result is in
// `docs/phase-5-car-variation-results.md`. The attribute below records that state.
#[test]
#[ignore = "preregistered P5-2c fixture: run once explicitly, see docs/phase-5-car-variation-results.md"]
fn p5_2c_unscripted_straight_pass() {
    let fa_lead = FreeAir::run(&LEAD, LEAD_ID);
    let fa_att = FreeAir::run(&ATTACKER, ATTACKER_ID);
    let a = run(&fa_lead, &fa_att);
    let b = run(&fa_lead, &fa_att);
    let result = verdict(&a, &b);
    let line = match &result {
        Ok(s) => format!("PASS: {s}"),
        Err(e) => format!("FAIL: {e}"),
    };
    write_log(&a, &line);
    eprintln!("p5_2c_unscripted_straight_pass {line}");
    assert!(result.is_ok(), "{line}");
}
