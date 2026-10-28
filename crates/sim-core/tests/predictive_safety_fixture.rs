//! ADR-0012 acceptance item 3: the two-car anomaly fixture
//! (`docs/predictive-safety.md`).
//!
//! The fixture (seed, cars, trigger, scripted brake, thresholds, predicates) is preregistered
//! in `predictive_safety/spec.rs` and committed before this runner is run. This file only
//! interprets it: it builds the World, steps it with the single scripted override of the
//! lead, reads the follower's `Driver::predictive_status()` after every decision tick and
//! evaluates the predicates. Nothing here tunes a behaviour and nothing is written into a
//! Driver.
//!
//! Evidence goes to `target/predictive-safety/` when `PB_WRITE_EVIDENCE` is set.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "predictive_safety/spec.rs"]
mod spec;

use blue_flag_b2::baseline::{fold_trace, FNV_OFFSET};
use sim_core::{
    ControlInput, DriverModel, EngagementPhase, RacingLine, VehicleEntry, VehicleId, World,
};
use sim_math::{Rng, Vec2, Vec3};
use sim_track::load_track;
use std::fmt::Write as _;
use std::path::PathBuf;

const LEAD_ID: usize = 0;
const FOLLOWER_ID: usize = 1;

fn model_of(skill: (f64, f64, f64), aggression: f64) -> DriverModel {
    DriverModel {
        pace: skill.0,
        braking_skill: skill.1,
        cornering_skill: skill.2,
        error_rate: 0.0,
        aggression,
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
    let race = Rng::from_seed(spec::SEED);
    let cars = [
        (
            spec::LEAD_S_FROM_SF_M,
            model_of(spec::LEAD_SKILL, spec::LEAD_AGGRESSION),
        ),
        (
            spec::FOLLOWER_S_FROM_SF_M,
            model_of(spec::FOLLOWER_SKILL, spec::FOLLOWER_AGGRESSION),
        ),
    ];
    for (i, (s_from_sf, model)) in cars.into_iter().enumerate() {
        let s = world
            .track()
            .wrap_s(world.track().start_finish_s() + s_from_sf);
        let t = world.racing_line().unwrap().trajectory().t_at(s);
        let id = world
            .spawn_with_driver(
                sim_core::variants::variant_params(0),
                s,
                t,
                model,
                sim_core::rng::driver_rng(&race, VehicleId(i)),
            )
            .expect("spawn");
        assert_eq!(id, VehicleId(i));
    }
    world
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

/// The largest separation along the four box axes (positive: the boxes are apart).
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

/// E4: no decreasing run of the lead's own reference profile on `[s, s + STRAIGHT_AHEAD_M]`.
fn straight_ahead(world: &World, s: f64) -> bool {
    let track = world.track();
    let profile = world
        .racing_line_of(VehicleId(LEAD_ID))
        .expect("racing line")
        .speed_profile();
    let n = (spec::STRAIGHT_AHEAD_M / spec::PROFILE_STEP_M).floor() as usize;
    (0..n).all(|k| {
        let x = s + k as f64 * spec::PROFILE_STEP_M;
        !(profile.v_at(track.wrap_s(x + spec::PROFILE_STEP_M))
            < profile.v_at(track.wrap_s(x)) - spec::PROFILE_DROP_EPS_MPS)
    })
}

struct Run {
    digest: u64,
    log: String,
    non_finite: bool,
    contact: Option<String>,
    t0: Option<u64>,
    /// The lead was already latched anomalous in the follower's view at `T0 - 1`.
    anomalous_at_trigger: bool,
    detect: Option<u64>,
    min_sep_before: f64,
    min_sep_after: f64,
    onsets_before_t0: u32,
    final_status: String,
}

fn run() -> Run {
    let mut world = build_world();
    let total = (spec::DURATION_S * 60.0).round() as u64;
    let mut hash = FNV_OFFSET;
    let mut log = String::new();
    let mut r = Run {
        digest: 0,
        log: String::new(),
        non_finite: false,
        contact: None,
        t0: None,
        anomalous_at_trigger: false,
        detect: None,
        min_sep_before: f64::INFINITY,
        min_sep_after: f64::INFINITY,
        onsets_before_t0: 0,
        final_status: String::new(),
    };
    let mut pressure_run: u64 = 0;
    let mut prev_phase: Option<EngagementPhase> = None;
    let mut onsets_at_trigger = 0u32;
    let mut lead_brake_input = ControlInput::default();
    let mut max_follower_brake = 0.0_f64;
    let mut lead_stopped_tick: Option<u64> = None;
    writeln!(
        log,
        "fixture predictive_safety_anomaly seed {:#x} duration {}s",
        spec::SEED,
        spec::DURATION_S
    )
    .unwrap();

    for _ in 0..total {
        let tick = world.sim_tick();

        // The trigger, on the state after the previous tick.
        if r.t0.is_none() && tick > 0 {
            let lead = &world.vehicles()[LEAD_ID];
            let fol = &world.vehicles()[FOLLOWER_ID];
            let centre = world.track().signed_delta_s(fol.coord.s, lead.coord.s);
            let lead_v = lead.vehicle.state().forward_speed();
            if pressure_run >= spec::PRESSURE_DWELL_TICKS
                && centre <= spec::TRIGGER_MAX_CENTRE_GAP_M
                && lead_v >= spec::TRIGGER_MIN_LEAD_SPEED_MPS
                && straight_ahead(&world, lead.coord.s)
            {
                let drv = world.driver(VehicleId(LEAD_ID)).expect("lead");
                let last = drv.last_input();
                lead_brake_input = ControlInput {
                    steer: last.steer,
                    throttle: 0.0,
                    brake: 1.0,
                    clutch: 0.0,
                    gear: last.gear,
                    drs: false,
                };
                let status = world
                    .driver(VehicleId(FOLLOWER_ID))
                    .expect("follower")
                    .predictive_status();
                onsets_at_trigger = status.anomaly_onsets;
                r.onsets_before_t0 = status.anomaly_onsets;
                r.anomalous_at_trigger = status.anomalous_now != 0;
                r.t0 = Some(tick);
                let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
                writeln!(
                    log,
                    "TRIGGER T0 = tick {tick} ({:.2}s): centre gap {centre:.2} sep {:.2} lead v {lead_v:.2} \
                     follower v {:.2} pressure dwell {pressure_run} lead s {:.1} follower s {:.1} \
                     anomaly onsets so far {} anomalous_now {}",
                    tick as f64 / 60.0,
                    axis_gap(&obbs[LEAD_ID], &obbs[FOLLOWER_ID]),
                    fol.vehicle.state().forward_speed(),
                    lead.coord.s,
                    fol.coord.s,
                    status.anomaly_onsets,
                    status.anomalous_now,
                )
                .unwrap();
            }
        }

        let over = match r.t0 {
            Some(t0) if tick < t0 + spec::OVERRIDE_TICKS => Some(lead_brake_input),
            _ => None,
        };
        world.step_sim_tick_with_overrides(&[over, None]);
        fold_trace(&world, &mut hash);
        let fol_drv = world.driver(VehicleId(FOLLOWER_ID)).expect("follower");
        let status = fol_drv.predictive_status();
        for byte in format!("{status:?}").bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }

        if world.vehicles().iter().any(|e| !finite_car(e)) {
            r.non_finite = true;
            writeln!(log, "tick {tick}: non-finite state").unwrap();
            break;
        }
        let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
        let sep = axis_gap(&obbs[LEAD_ID], &obbs[FOLLOWER_ID]);
        if r.contact.is_none() && sep <= 0.0 {
            r.contact = Some(format!("tick {tick}: the two cars overlap (sep {sep:.3})"));
        }

        let phase = fol_drv.engagement().map(|b| b.phase);
        if phase == Some(EngagementPhase::Pressure) {
            pressure_run += 1;
            if r.t0.is_none() {
                r.min_sep_before = r.min_sep_before.min(sep);
            }
        } else {
            pressure_run = 0;
        }
        if phase != prev_phase {
            let lead = &world.vehicles()[LEAD_ID];
            let fol = &world.vehicles()[FOLLOWER_ID];
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): follower phase {phase:?} mode {:?} sep {sep:.2} \
                 follower s={:.1} v={:.1} lead s={:.1} v={:.1}",
                tick as f64 / 60.0,
                fol_drv.intent().mode,
                fol.coord.s,
                fol.vehicle.state().forward_speed(),
                lead.coord.s,
                lead.vehicle.state().forward_speed(),
            )
            .unwrap();
            prev_phase = phase;
        }
        if let Some(t0) = r.t0 {
            r.min_sep_after = r.min_sep_after.min(sep);
            max_follower_brake = max_follower_brake.max(fol_drv.last_input().brake);
            if r.detect.is_none() && status.anomaly_onsets > onsets_at_trigger {
                if let Some((id, t)) = status.last_onset {
                    if id as usize == LEAD_ID {
                        r.detect = Some(t);
                        writeln!(
                            log,
                            "DETECTED lead anomalous at tick {t} (T0 + {})",
                            t.saturating_sub(t0)
                        )
                        .unwrap();
                    }
                }
            }
            if lead_stopped_tick.is_none()
                && world.vehicles()[LEAD_ID].vehicle.state().forward_speed() < 0.5
            {
                lead_stopped_tick = Some(tick);
            }
            // Periodic trace during the event.
            let k = tick - t0;
            if k % 30 == 0 || k < 12 {
                let lead = &world.vehicles()[LEAD_ID];
                let fol = &world.vehicles()[FOLLOWER_ID];
                writeln!(
                    log,
                    "  T0+{k:3}: sep {sep:7.2} lead v {:6.2} follower v {:6.2} follower brake {:.2} \
                     anomalous_now {}",
                    lead.vehicle.state().forward_speed(),
                    fol.vehicle.state().forward_speed(),
                    fol_drv.last_input().brake,
                    status.anomalous_now,
                )
                .unwrap();
            }
            if tick + 1 >= t0 + spec::OVERRIDE_TICKS {
                break;
            }
        }
    }

    let fol = &world.vehicles()[FOLLOWER_ID];
    writeln!(
        log,
        "end tick {}: follower v {:.2}, max follower brake {max_follower_brake:.2}, lead stopped at {:?}",
        world.sim_tick(),
        fol.vehicle.state().forward_speed(),
        lead_stopped_tick,
    )
    .unwrap();
    r.final_status = format!(
        "{:?}",
        world
            .driver(VehicleId(FOLLOWER_ID))
            .unwrap()
            .predictive_status()
    );
    r.digest = hash;
    r.log = log;
    r
}

#[test]
#[ignore = "preregistered fixture: run once (cargo test --release --test predictive_safety_fixture -- --ignored --nocapture)"]
fn anomaly_fixture() {
    let a = run();
    let b = run();
    let mut report = String::new();
    writeln!(report, "{}", a.log).unwrap();

    let p0 = a.t0.is_some() && !a.anomalous_at_trigger;
    let p1 = a.contact.is_none() && !a.non_finite;
    let detect_ticks = match (a.detect, a.t0) {
        (Some(d), Some(t0)) => Some(d.saturating_sub(t0)),
        _ => None,
    };
    let p2 = detect_ticks
        .is_some_and(|k| k.saturating_sub(spec::PERCEPTION_DELAY_TICKS) <= spec::DETECT_MAX_TICKS);
    let p3 = a.digest == b.digest;

    writeln!(
        report,
        "F-P0 Triggered (T0 = {:?}, anomalous at trigger = {}): {}",
        a.t0,
        a.anomalous_at_trigger,
        pf(p0)
    )
    .unwrap();
    writeln!(
        report,
        "F-P1 NoContact ({:?}, non_finite {}): {}",
        a.contact,
        a.non_finite,
        pf(p1)
    )
    .unwrap();
    writeln!(
        report,
        "F-P2 DetectedWithinTwoTenths (T_d - T0 = {:?} ticks, delay {} + limit {}): {}",
        detect_ticks,
        spec::PERCEPTION_DELAY_TICKS,
        spec::DETECT_MAX_TICKS,
        pf(p2)
    )
    .unwrap();
    writeln!(
        report,
        "F-P3 Repeatable ({:#018x} vs {:#018x}): {}",
        a.digest,
        b.digest,
        pf(p3)
    )
    .unwrap();
    writeln!(
        report,
        "evidence: min sep before T0 (Pressure) {:.3} m, min sep after T0 {:.3} m, \
         anomaly onsets before T0 {}, final status {}",
        a.min_sep_before, a.min_sep_after, a.onsets_before_t0, a.final_status
    )
    .unwrap();
    println!("{report}");
    if std::env::var_os("PB_WRITE_EVIDENCE").is_some() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/predictive-safety");
        std::fs::create_dir_all(&dir).expect("evidence dir");
        std::fs::write(dir.join("anomaly_fixture.log"), &report).expect("evidence file");
    }
    assert!(
        p0 && p1 && p2 && p3,
        "anomaly fixture FAILED; see the report above"
    );
}

fn pf(ok: bool) -> &'static str {
    if ok {
        "PASS"
    } else {
        "FAIL"
    }
}
