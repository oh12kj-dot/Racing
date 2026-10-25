//! Phase 5 fixture P5-1b: unscripted two-car slipstream run
//! (`docs/phase-5-engagement.md`, Amendment 1, item 4; ADR-0009).
//!
//! The fixture itself (seed, cars, duration, definitions, predicates) is preregistered in
//! `phase5_p5_1b/spec.rs` and committed before this runner. This file only interprets it: it
//! builds the World, steps it without any scripted event or override, reads the attacker's
//! `Driver::engagement_status()` after every decision tick and evaluates the predicates.
//! Nothing here tunes a behaviour and nothing is written into a Driver.
//!
//! Evidence goes to `target/phase5-p5-1b/` when `P5_WRITE_EVIDENCE` is set.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "phase5_p5_1b/spec.rs"]
mod spec;

use blue_flag_b2::baseline::{fold_trace, FNV_OFFSET};
use sim_core::{
    DriverMode, DriverModel, EngagementPhase, RacingLine, VehicleEntry, VehicleId, World,
};
use sim_math::{Rng, Vec2, Vec3};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use spec::{CarSpec, ATTACKER, DURATION_S, GAP_SLACK_M, LEAD, MIN_GAP_M, SETUP_GAP_TIME_S};
use std::fmt::Write as _;
use std::path::PathBuf;

const LEAD_ID: usize = 0;
const ATTACKER_ID: usize = 1;

fn params() -> VehicleParams {
    VehicleParams::from_json_str(include_str!(
        "../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("gt_proto_a loads")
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
    let p = params();
    let mut world = World::new(track);
    world.attach_racing_line(RacingLine::generate(
        world.track(),
        &p,
        RacingLine::DEFAULT_STEP_M,
    ));
    let race = Rng::from_seed(spec::RACE_SEED);
    for (i, car) in [&LEAD, &ATTACKER].into_iter().enumerate() {
        let s = world
            .track()
            .wrap_s(world.track().start_finish_s() + car.s_from_sf_m);
        let t = world.racing_line().unwrap().trajectory().t_at(s);
        let id = world
            .spawn_with_driver(
                p.clone(),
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

/// OBB on the ground plane, as `contact.rs` defines it (see the B2 fixture runners).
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

fn overlaps(a: &Obb, b: &Obb) -> bool {
    let delta = b.c - a.c;
    [a.f, a.r, b.f, b.r]
        .iter()
        .all(|&axis| a.radius(axis) + b.radius(axis) - delta.dot(axis).abs() > 0.0)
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
    /// Number of distinct Setup phases (maximal runs of Setup ticks).
    setup_phases: u32,
    setup_ticks: u32,
    setup_straight_ticks: u32,
    /// First Setup straight tick with `gap < normal_target` (P2).
    p2_tick: Option<u64>,
    /// First Setup straight tick with `gap <= g_setup + GAP_SLACK_M` (P3).
    p3_tick: Option<u64>,
    /// Minimum true centre gap over the Setup straight ticks, with the tick and the
    /// attacker's `g_setup` and `normal_target` there.
    min_gap: Option<(f64, u64, f64, f64)>,
    cd_setup_sum: f64,
    cd_setup_min: f64,
    cd_setup_lt1: u32,
    cd_assess_sum: f64,
    cd_assess_n: u32,
    contact: Option<String>,
    non_finite: bool,
    counters: String,
}

fn run() -> Run {
    let mut world = build_world();
    let total = (DURATION_S * 60.0).round() as u64;
    let mut log = String::new();
    let mut hash = FNV_OFFSET;
    let mut r = Run {
        digest: 0,
        log: String::new(),
        ticks_run: total,
        setup_phases: 0,
        setup_ticks: 0,
        setup_straight_ticks: 0,
        p2_tick: None,
        p3_tick: None,
        min_gap: None,
        cd_setup_sum: 0.0,
        cd_setup_min: f64::INFINITY,
        cd_setup_lt1: 0,
        cd_assess_sum: 0.0,
        cd_assess_n: 0,
        contact: None,
        non_finite: false,
        counters: String::new(),
    };
    let mut prev_phase: Option<EngagementPhase> = None;
    let mut prev_opponent: Option<u32> = None;
    let mut prev_in_setup = false;
    writeln!(
        log,
        "fixture p5_1b_unscripted_slipstream seed {:#x} duration {DURATION_S}s {} {:?} {} {:?}",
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
        if r.contact.is_none() && overlaps(&obbs[LEAD_ID], &obbs[ATTACKER_ID]) {
            r.contact = Some(format!("tick {tick}: the two cars overlap"));
        }

        let lead = &world.vehicles()[LEAD_ID];
        let att = &world.vehicles()[ATTACKER_ID];
        let gap = world.track().signed_delta_s(att.coord.s, lead.coord.s);
        let v = drv.perceived().speed;
        let normal_target = MIN_GAP_M + drv.intent().target_gap * v;
        let g_setup = MIN_GAP_M + SETUP_GAP_TIME_S * v;
        let cd = world
            .aero_wake(VehicleId(ATTACKER_ID))
            .map_or(1.0, |w| w.cd_mult);
        let phase = status.belief.map(|b| b.phase);
        let opponent = status.belief.map(|b| b.opponent);
        let dt_abs = (lead.coord.t - att.coord.t).abs();

        // Phase timeline.
        if phase != prev_phase || opponent != prev_opponent {
            let est = status.estimate;
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): attacker {:?} opponent {:?} mode {:?} gap(true) {gap:.2} \
                 normal_target {normal_target:.2} g_setup {g_setup:.2} gain {:?} closing {:?} \
                 wake_factor {:?} benefit {:?} straight {:?}/{:?} |dt|={dt_abs:.2} cd={cd:.4} \
                 att s={:.1} v={:.1} lead s={:.1} v={:.1}",
                tick as f64 / 60.0,
                phase,
                opponent,
                drv.intent().mode,
                est.map(|e| (e.gain * 100.0).round() / 100.0),
                est.map(|e| (e.closing * 100.0).round() / 100.0),
                est.map(|e| (e.wake_factor * 1000.0).round() / 1000.0),
                est.map(|e| (e.benefit * 1000.0).round() / 1000.0),
                est.map(|e| e.straight_m),
                est.map(|e| (e.straight_s * 100.0).round() / 100.0),
                att.coord.s,
                att.vehicle.state().forward_speed(),
                lead.coord.s,
                lead.vehicle.state().forward_speed(),
            )
            .unwrap();
            prev_phase = phase;
            prev_opponent = opponent;
        }

        let in_setup = phase == Some(EngagementPhase::Setup);
        if in_setup {
            if !prev_in_setup {
                r.setup_phases += 1;
            }
            r.setup_ticks += 1;
            r.cd_setup_sum += cd;
            r.cd_setup_min = r.cd_setup_min.min(cd);
            if cd < 1.0 {
                r.cd_setup_lt1 += 1;
            }
            let on_straight = status.estimate.is_some_and(|e| e.straight_m > 0.0);
            if on_straight {
                r.setup_straight_ticks += 1;
                if gap < normal_target {
                    r.p2_tick.get_or_insert(tick);
                }
                if gap <= g_setup + GAP_SLACK_M {
                    r.p3_tick.get_or_insert(tick);
                }
                if r.min_gap.is_none_or(|(g, ..)| gap < g) {
                    r.min_gap = Some((gap, tick, g_setup, normal_target));
                }
            }
        } else if phase == Some(EngagementPhase::Assess)
            && drv.intent().mode == DriverMode::Following
        {
            r.cd_assess_sum += cd;
            r.cd_assess_n += 1;
        }
        prev_in_setup = in_setup;

        if tick % 120 == 0 {
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): lead[s={:7.1} v={:5.1}] attacker[s={:7.1} t={:+6.2} v={:5.1}] \
                 gap {gap:6.2} normal {normal_target:6.2} g_setup {g_setup:6.2} cd={cd:.4} phase {:?} mode {:?}",
                tick as f64 / 60.0,
                lead.coord.s,
                lead.vehicle.state().forward_speed(),
                att.coord.s,
                att.coord.t,
                att.vehicle.state().forward_speed(),
                phase,
                drv.intent().mode
            )
            .unwrap();
        }
    }
    r.counters = format!(
        "{:?}",
        world
            .driver(VehicleId(ATTACKER_ID))
            .map(|d| d.engagement_status().counters)
    );
    writeln!(log, "attacker engagement counters: {}", r.counters).unwrap();
    writeln!(log, "digest {hash:#018x}").unwrap();
    r.digest = hash;
    r.log = log;
    r
}

/// The preregistered verdict. `Ok(summary)` is a pass.
fn verdict(a: &Run, b: &Run) -> Result<String, String> {
    let mut failures: Vec<String> = Vec::new();
    if a.setup_ticks == 0 {
        failures.push(format!(
            "P1 SetupEntered: the attacker never entered Setup (counters {})",
            a.counters
        ));
    }
    if a.p2_tick.is_none() {
        failures.push(format!(
            "P2 ClosesBelowNormal: no Setup straight tick with gap < normal target (Setup straight \
             ticks {}, min gap {:?})",
            a.setup_straight_ticks, a.min_gap
        ));
    }
    if a.p3_tick.is_none() {
        failures.push(format!(
            "P3 ReachesSetupGap: no Setup straight tick with gap <= g_setup + {GAP_SLACK_M} \
             (Setup straight ticks {}, min gap {:?})",
            a.setup_straight_ticks, a.min_gap
        ));
    }
    if a.cd_setup_lt1 == 0 {
        failures.push(format!(
            "P4 InSlipstream: no Setup tick with cd_mult < 1.0 (Setup ticks {})",
            a.setup_ticks
        ));
    }
    if let Some(c) = &a.contact {
        failures.push(format!("P5 NoContact: {c}"));
    }
    if a.non_finite {
        failures.push("P5 NoContact: a non-finite state".to_string());
    }
    if a.digest != b.digest || a.ticks_run != b.ticks_run {
        failures.push(format!(
            "P6 Repeatable: digests {:#018x} vs {:#018x}",
            a.digest, b.digest
        ));
    }
    if failures.is_empty() {
        Ok(format!(
            "Setup phases {}, Setup ticks {}, Setup straight ticks {}, min gap {:?}",
            a.setup_phases, a.setup_ticks, a.setup_straight_ticks, a.min_gap
        ))
    } else {
        Err(failures.join("; "))
    }
}

fn write_log(r: &Run, verdict_line: &str) {
    if std::env::var_os("P5_WRITE_EVIDENCE").is_none() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/phase5-p5-1b");
    std::fs::create_dir_all(&dir).expect("evidence dir");
    let mut text = r.log.clone();
    writeln!(text, "verdict: {verdict_line}").unwrap();
    writeln!(
        text,
        "Setup phases {} ticks {} straight ticks {}; P2 first tick {:?}; P3 first tick {:?}; \
         min gap (gap, tick, g_setup, normal) {:?}",
        r.setup_phases, r.setup_ticks, r.setup_straight_ticks, r.p2_tick, r.p3_tick, r.min_gap
    )
    .unwrap();
    writeln!(
        text,
        "cd_mult Setup: mean {:?} min {:?} ticks<1.0 {}; Assess in Following: n={} mean={:?}",
        (r.setup_ticks > 0).then(|| r.cd_setup_sum / f64::from(r.setup_ticks)),
        r.cd_setup_min,
        r.cd_setup_lt1,
        r.cd_assess_n,
        (r.cd_assess_n > 0).then(|| r.cd_assess_sum / f64::from(r.cd_assess_n))
    )
    .unwrap();
    std::fs::write(dir.join("fixture.log"), text).expect("write log");
}

// The preregistered run is executed once, explicitly (`--ignored`, with
// `P5_WRITE_EVIDENCE`), after the implementation commit; its result is in
// `docs/phase-5-p5-1b-results.md`. The attribute below records that state.
#[test]
#[ignore = "preregistered P5-1b fixture: run once explicitly, see docs/phase-5-p5-1b-results.md"]
fn p5_1b_unscripted_slipstream() {
    let a = run();
    let b = run();
    let result = verdict(&a, &b);
    let line = match &result {
        Ok(s) => format!("PASS: {s}"),
        Err(e) => format!("FAIL: {e}"),
    };
    write_log(&a, &line);
    eprintln!("p5_1b_unscripted_slipstream {line}");
    assert!(result.is_ok(), "{line}");
}
