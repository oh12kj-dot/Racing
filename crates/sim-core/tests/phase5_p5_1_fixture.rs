//! Phase 5 slice P5-1 two-car straight fixture (`docs/phase-5-engagement.md`, ADR-0009).
//!
//! The fixture itself (seed, cars, event window, tolerances, predicates) is preregistered
//! in `phase5_p5_1/spec.rs` and committed before this runner. This file only interprets
//! it: it builds the World, scripts the one lead slowdown event, reads the attacker's
//! `Driver::engagement()` after every decision tick and evaluates the predicates. Nothing
//! here tunes a behaviour and nothing is written into the attacker's Driver.
//!
//! Evidence goes to `target/phase5-p5-1/` when `P5_WRITE_EVIDENCE` is set.
//!
//! **SUPERSEDED HISTORY (Amendment 2).** This scripted fixture was run once in P5-1 and its
//! evidence is kept. Since Amendment 1/2 changed Assess and Setup it is retired: it stays
//! `#[ignore]`d and is not re-registered. The unscripted fixtures P5-1b and P5-1c replace
//! it.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "phase5_p5_1/spec.rs"]
mod spec;

use blue_flag_b2::baseline::{fold_trace, FNV_OFFSET};
use sim_core::{
    ControlInput, DriverMode, DriverModel, EngagementPhase, RacingLine, VehicleEntry, VehicleId,
    World,
};
use sim_math::{Rng, Vec2, Vec3};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use spec::{CarSpec, ALIGN_TOL_M, ALIGN_WITHIN_S, ATTACKER, DURATION_S, LEAD};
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
    world.set_lateral_offset_target(VehicleId(LEAD_ID), spec::LEAD_LATERAL_OFFSET_M);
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

/// One Setup phase of the attacker (first tick, last tick if it ended, `|Delta t|`).
#[derive(Clone, Debug)]
struct SetupPhase {
    first_tick: u64,
    last_tick: u64,
    ended: bool,
    dt_entry: f64,
    dt_after_1s: Option<f64>,
    dt_min: f64,
    /// First tick in the phase with `|Delta t| <= ALIGN_TOL_M`.
    aligned_tick: Option<u64>,
    cd_aligned_sum: f64,
    cd_aligned_n: u32,
}

struct Run {
    digest: u64,
    log: String,
    phases: Vec<SetupPhase>,
    contact: Option<String>,
    non_finite: bool,
    event_tick: Option<u64>,
    cd_following_sum: f64,
    cd_following_n: u32,
    counters: String,
    ticks_run: u64,
}

fn run() -> Run {
    let mut world = build_world();
    let total = (DURATION_S * 60.0).round() as u64;
    let mut log = String::new();
    let mut hash = FNV_OFFSET;
    let mut phases: Vec<SetupPhase> = Vec::new();
    let mut contact = None;
    let mut non_finite = false;
    let mut event_tick: Option<u64> = None;
    let mut event_done = false;
    let (mut cd_following_sum, mut cd_following_n) = (0.0, 0u32);
    let mut prev_phase: Option<EngagementPhase> = None;
    let mut prev_opponent: Option<u32> = None;
    writeln!(
        log,
        "fixture p5_1_slow_car_straight seed {:#x} duration {DURATION_S}s {} {:?} {} {:?} \
         event s in [{}, {}) {} ticks brake {} lead offset {}",
        spec::RACE_SEED,
        LEAD.name,
        LEAD,
        ATTACKER.name,
        ATTACKER,
        spec::EVENT_FROM_S_M,
        spec::EVENT_TO_S_M,
        spec::EVENT_TICKS,
        spec::EVENT_BRAKE,
        spec::LEAD_LATERAL_OFFSET_M
    )
    .unwrap();

    for _ in 0..total {
        let tick = world.sim_tick();
        // The scripted event on the lead.
        let lead_s = world.vehicles()[LEAD_ID].coord.s;
        if event_tick.is_none()
            && !event_done
            && (spec::EVENT_FROM_S_M..spec::EVENT_TO_S_M).contains(&lead_s)
        {
            event_tick = Some(tick);
            writeln!(
                log,
                "tick {tick}: lead slowdown event begins (lead s={lead_s:.1} v={:.1}, attacker s={:.1} v={:.1})",
                world.vehicles()[LEAD_ID].vehicle.state().forward_speed(),
                world.vehicles()[ATTACKER_ID].coord.s,
                world.vehicles()[ATTACKER_ID].vehicle.state().forward_speed()
            )
            .unwrap();
        }
        let mut overrides: Vec<Option<ControlInput>> = vec![None, None];
        if let Some(from) = event_tick {
            if tick < from + spec::EVENT_TICKS {
                let mut input = world
                    .driver(VehicleId(LEAD_ID))
                    .expect("lead driver")
                    .last_input();
                input.throttle = 0.0;
                input.brake = spec::EVENT_BRAKE;
                overrides[LEAD_ID] = Some(input);
            } else if !event_done {
                event_done = true;
                event_tick = Some(from);
                writeln!(log, "tick {tick}: lead slowdown event ends").unwrap();
            }
        }
        world.step_sim_tick_with_overrides(&overrides);
        fold_trace(&world, &mut hash);
        let drv = world.driver(VehicleId(ATTACKER_ID)).expect("attacker");
        let status = drv.engagement_status();
        for byte in format!("{status:?}").bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }

        if world.vehicles().iter().any(|e| !finite_car(e)) {
            non_finite = true;
            writeln!(log, "tick {tick}: non-finite state").unwrap();
            break;
        }
        let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
        if contact.is_none() && overlaps(&obbs[LEAD_ID], &obbs[ATTACKER_ID]) {
            contact = Some(format!("tick {tick}: the two cars overlap"));
        }

        let lead = &world.vehicles()[LEAD_ID];
        let att = &world.vehicles()[ATTACKER_ID];
        let dt_abs = (lead.coord.t - att.coord.t).abs();
        let cd = world
            .aero_wake(VehicleId(ATTACKER_ID))
            .map_or(1.0, |w| w.cd_mult);
        let phase = status.belief.map(|b| b.phase);
        let opponent = status.belief.map(|b| b.opponent);

        // Phase timeline.
        if phase != prev_phase || opponent != prev_opponent {
            let est = status.estimate;
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): attacker {:?} opponent {:?} mode {:?} gap {:?} \
                 gain {:?} closing {:?} wake_factor {:?} benefit {:?} straight {:?}/{:?} \
                 requested {:?} |dt|={dt_abs:.2} cd={cd:.4} att s={:.1} v={:.1} lead s={:.1} v={:.1}",
                tick as f64 / 60.0,
                phase,
                opponent,
                drv.intent().mode,
                drv.gap().map(|g| (g.gap_s * 100.0).round() / 100.0),
                est.map(|e| (e.gain * 100.0).round() / 100.0),
                est.map(|e| (e.closing * 100.0).round() / 100.0),
                est.map(|e| (e.wake_factor * 1000.0).round() / 1000.0),
                est.map(|e| (e.benefit * 1000.0).round() / 1000.0),
                est.map(|e| e.straight_m),
                est.map(|e| (e.straight_s * 100.0).round() / 100.0),
                status.requested_offset,
                att.coord.s,
                att.vehicle.state().forward_speed(),
                lead.coord.s,
                lead.vehicle.state().forward_speed(),
            )
            .unwrap();
            prev_phase = phase;
            prev_opponent = opponent;
        }

        // Setup phases and the alignment evidence.
        let in_setup = phase == Some(EngagementPhase::Setup);
        if in_setup {
            match phases.last_mut() {
                Some(p) if !p.ended => {
                    p.last_tick = tick;
                    p.dt_min = p.dt_min.min(dt_abs);
                    if tick == p.first_tick + 60 {
                        p.dt_after_1s = Some(dt_abs);
                    }
                    if dt_abs <= ALIGN_TOL_M {
                        p.aligned_tick.get_or_insert(tick);
                        p.cd_aligned_sum += cd;
                        p.cd_aligned_n += 1;
                    }
                }
                _ => phases.push(SetupPhase {
                    first_tick: tick,
                    last_tick: tick,
                    ended: false,
                    dt_entry: dt_abs,
                    dt_after_1s: None,
                    dt_min: dt_abs,
                    aligned_tick: (dt_abs <= ALIGN_TOL_M).then_some(tick),
                    cd_aligned_sum: if dt_abs <= ALIGN_TOL_M { cd } else { 0.0 },
                    cd_aligned_n: u32::from(dt_abs <= ALIGN_TOL_M),
                }),
            }
        } else if let Some(p) = phases.last_mut() {
            p.ended = true;
        }
        // Following ticks before the first Setup (belief exists, phase Assess).
        if phases.is_empty()
            && phase == Some(EngagementPhase::Assess)
            && drv.intent().mode == DriverMode::Following
        {
            cd_following_sum += cd;
            cd_following_n += 1;
        }
        if tick % 120 == 0 {
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): lead[s={:7.1} t={:+6.2} v={:5.1}] attacker[s={:7.1} t={:+6.2} v={:5.1}] \
                 |dt|={dt_abs:.2} cd={cd:.4} phase {:?} mode {:?}",
                tick as f64 / 60.0,
                lead.coord.s,
                lead.coord.t,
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
    let counters = format!(
        "{:?}",
        world
            .driver(VehicleId(ATTACKER_ID))
            .map(|d| d.engagement_status().counters)
    );
    writeln!(log, "attacker engagement counters: {counters}").unwrap();
    for p in &phases {
        writeln!(log, "setup phase: {p:?}").unwrap();
    }
    writeln!(log, "digest {hash:#018x}").unwrap();
    Run {
        digest: hash,
        log,
        phases,
        contact,
        non_finite,
        event_tick,
        cd_following_sum,
        cd_following_n,
        counters,
        ticks_run: total,
    }
}

/// The preregistered verdict. `Ok(summary)` is a pass.
fn verdict(a: &Run, b: &Run) -> Result<String, String> {
    let first = a.phases.first();
    let mut failures: Vec<String> = Vec::new();
    // P1.
    if first.is_none() {
        failures.push(format!(
            "P1 SetupEntered: the attacker never entered Setup (counters {})",
            a.counters
        ));
    }
    if let Some(p) = first {
        // P2.
        if p.dt_entry <= ALIGN_TOL_M {
            failures.push(format!(
                "P2 MisalignedAtEntry: |dt| at Setup entry was {:.3} m (<= {ALIGN_TOL_M})",
                p.dt_entry
            ));
        }
        // P3.
        let limit = p.first_tick + (ALIGN_WITHIN_S * 60.0).round() as u64;
        match p.aligned_tick {
            Some(t) if t <= limit => {}
            other => failures.push(format!(
                "P3 Aligned: no tick with |dt| <= {ALIGN_TOL_M} within {ALIGN_WITHIN_S} s of Setup \
                 entry in the first Setup phase (aligned tick {other:?}, min |dt| {:.3}, phase ticks \
                 {}..{})",
                p.dt_min, p.first_tick, p.last_tick
            )),
        }
    }
    // P4.
    if let Some(c) = &a.contact {
        failures.push(format!("P4 NoContact: {c}"));
    }
    if a.non_finite {
        failures.push("P4 NoContact: a non-finite state".to_string());
    }
    // P5.
    if a.digest != b.digest || a.ticks_run != b.ticks_run {
        failures.push(format!(
            "P5 Repeatable: digests {:#018x} vs {:#018x}",
            a.digest, b.digest
        ));
    }
    if failures.is_empty() {
        Ok(format!(
            "Setup phases {}, first {:?}",
            a.phases.len(),
            a.phases.first()
        ))
    } else {
        Err(failures.join("; "))
    }
}

fn write_log(r: &Run, verdict_line: &str) {
    if std::env::var_os("P5_WRITE_EVIDENCE").is_none() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/phase5-p5-1");
    std::fs::create_dir_all(&dir).expect("evidence dir");
    let mut text = r.log.clone();
    writeln!(text, "verdict: {verdict_line}").unwrap();
    writeln!(
        text,
        "event tick {:?}; cd_mult following (Assess, before Setup): n={} mean={:?}",
        r.event_tick,
        r.cd_following_n,
        (r.cd_following_n > 0).then(|| r.cd_following_sum / f64::from(r.cd_following_n))
    )
    .unwrap();
    std::fs::write(dir.join("fixture.log"), text).expect("write log");
}

// The preregistered run is executed once, explicitly (`--ignored`, with
// `P5_WRITE_EVIDENCE`), after the implementation commit; its result is in
// `docs/phase-5-p5-1-results.md`. The attribute below records that state.
#[test]
#[ignore = "SUPERSEDED history (Phase 5 Amendment 2): scripted P5-1 fixture, run once, see docs/phase-5-p5-1-results.md; replaced by P5-1c"]
fn p5_1_slow_car_straight() {
    let a = run();
    let b = run();
    let result = verdict(&a, &b);
    let line = match &result {
        Ok(s) => format!("PASS: {s}"),
        Err(e) => format!("FAIL: {e}"),
    };
    write_log(&a, &line);
    eprintln!("p5_1_slow_car_straight {line}");
    assert!(result.is_ok(), "{line}");
}
