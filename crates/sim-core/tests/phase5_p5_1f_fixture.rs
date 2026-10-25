//! Phase 5 fixture P5-1f: unscripted two-car Setup opponent run
//! (`docs/phase-5-engagement.md`, Amendment 5, items 4 and 5; ADR-0009).
//!
//! The fixture itself (seed, cars, duration, definitions, predicates, instrumentation) is
//! preregistered in `phase5_p5_1f/spec.rs` and committed before this runner. This file only interprets it:
//! it builds the World, steps it without any scripted event or override, reads the
//! attacker's `Driver::engagement_status()` after every decision tick and evaluates the
//! predicates. Nothing here tunes a behaviour and nothing is written into a Driver.
//!
//! Evidence goes to `target/phase5-p5-1f/` when `P5_WRITE_EVIDENCE` is set.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "phase5_p5_1f/spec.rs"]
mod spec;

use blue_flag_b2::baseline::{fold_trace, FNV_OFFSET};
use sim_core::{
    DriverMode, DriverModel, EngagementPhase, RacingLine, VehicleEntry, VehicleId, World,
};
use sim_math::{Rng, Vec2, Vec3};
use sim_track::load_track;
use sim_vehicle::VehicleParams;
use spec::{
    CarSpec, ATTACKER, DURATION_S, GAP_SLACK_M, LEAD, MIN_GAP_M, PROFILE_DROP_EPS_MPS,
    PROFILE_STEP_M, SETUP_GAP_TIME_S,
};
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

/// The free-air speed of one car by station (spec, "Instrumentation"): the true forward speed
/// of its second lap past the start/finish line, alone in the World.
struct FreeAir {
    /// Station past the start/finish line, wrapped to `[0, length)` [m], increasing.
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
        let p = params();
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
        // Station past the start/finish line, unwrapped; the car starts at `s_from_sf_m`.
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

    /// The free-air speed at the (wrapped) station `s`, linearly interpolated.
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

/// Speed ratios to the own free-air speed over the Setup ticks of one section of one phase.
#[derive(Clone, Copy, Debug)]
struct RatioAcc {
    n: u32,
    sum_att: f64,
    min_att: f64,
    max_att: f64,
    sum_lead: f64,
    min_lead: f64,
    max_lead: f64,
    sum_rel: f64,
}

impl RatioAcc {
    const fn new() -> RatioAcc {
        RatioAcc {
            n: 0,
            sum_att: 0.0,
            min_att: f64::INFINITY,
            max_att: f64::NEG_INFINITY,
            sum_lead: 0.0,
            min_lead: f64::INFINITY,
            max_lead: f64::NEG_INFINITY,
            sum_rel: 0.0,
        }
    }

    fn add(&mut self, att: f64, lead: f64) {
        self.n += 1;
        self.sum_att += att;
        self.min_att = self.min_att.min(att);
        self.max_att = self.max_att.max(att);
        self.sum_lead += lead;
        self.min_lead = self.min_lead.min(lead);
        self.max_lead = self.max_lead.max(lead);
        self.sum_rel += att / lead;
    }

    fn merge(&mut self, o: &RatioAcc) {
        self.n += o.n;
        self.sum_att += o.sum_att;
        self.min_att = self.min_att.min(o.min_att);
        self.max_att = self.max_att.max(o.max_att);
        self.sum_lead += o.sum_lead;
        self.min_lead = self.min_lead.min(o.min_lead);
        self.max_lead = self.max_lead.max(o.max_lead);
        self.sum_rel += o.sum_rel;
    }

    fn line(&self) -> String {
        if self.n == 0 {
            return "n=0".to_string();
        }
        let n = f64::from(self.n);
        format!(
            "n={} attacker mean {:.4} (min {:.4} max {:.4}) lead mean {:.4} (min {:.4} max \
             {:.4}) mean att/lead {:.4}",
            self.n,
            self.sum_att / n,
            self.min_att,
            self.max_att,
            self.sum_lead / n,
            self.min_lead,
            self.max_lead,
            self.sum_rel / n
        )
    }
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

/// The gap and targets at one tick. The fields are evidence printed through `Debug`.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
struct Sample {
    tick: u64,
    gap: f64,
    normal_target: f64,
    g_setup: f64,
    v: f64,
    straight: bool,
}

/// One Setup phase (a maximal run of Setup ticks).
#[derive(Clone, Debug)]
struct SetupPhase {
    first_tick: u64,
    last_tick: u64,
    entry: Sample,
    /// The closing term (held-up mean) at the entry tick.
    entry_closing: f64,
    /// Setup ticks of the phase in section `corner` (profile decreasing) and `straight`.
    corner_ticks: u32,
    straight_ticks: u32,
    ticks: u32,
    min_gap: f64,
    exit_sample: Option<Sample>,
    /// How the phase ended: the phase after it, the Decision mode and the true gap.
    ended: Option<String>,
    /// Free-air speed ratios over the phase: `[straight, corner]`.
    ratios: [RatioAcc; 2],
}

struct Run {
    digest: u64,
    log: String,
    ticks_run: u64,
    phases: Vec<SetupPhase>,
    setup_ticks: u32,
    /// The latched straight starts: straight starts at which the phase is still in Setup
    /// (this tick and the previous one are Setup ticks) (P3).
    latched_starts: Vec<Sample>,
    /// First Setup tick with `gap <= g_setup + GAP_SLACK_M` (P2).
    p2_tick: Option<u64>,
    /// Minimum true centre gap over the Setup ticks, overall and per section.
    min_gap: Option<Sample>,
    min_gap_straight: Option<Sample>,
    min_gap_corner: Option<Sample>,
    setup_ticks_straight: u32,
    setup_ticks_corner: u32,
    cd_setup_sum: f64,
    cd_setup_min: f64,
    cd_setup_lt1: u32,
    cd_assess_sum: f64,
    cd_assess_n: u32,
    contact: Option<String>,
    non_finite: bool,
    counters: String,
}

impl Run {
    /// P3: the first latched straight start with `gap < normal_target`.
    fn p3_start(&self) -> Option<Sample> {
        self.latched_starts
            .iter()
            .copied()
            .find(|s| s.gap < s.normal_target)
    }

    /// P7: the number of Setup phases that contain corner ticks.
    fn phases_with_corner(&self) -> usize {
        self.phases.iter().filter(|p| p.corner_ticks > 0).count()
    }
}

fn run(fa_lead: &FreeAir, fa_att: &FreeAir) -> Run {
    let mut world = build_world();
    let total = (DURATION_S * 60.0).round() as u64;
    let mut log = String::new();
    let mut hash = FNV_OFFSET;
    let mut r = Run {
        digest: 0,
        log: String::new(),
        ticks_run: total,
        phases: Vec::new(),
        setup_ticks: 0,
        latched_starts: Vec::new(),
        p2_tick: None,
        min_gap: None,
        min_gap_straight: None,
        min_gap_corner: None,
        setup_ticks_straight: 0,
        setup_ticks_corner: 0,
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
    // Section of the previous tick (`true` is straight) from the reference speed profile.
    let mut prev_section: Option<bool> = None;
    writeln!(
        log,
        "fixture p5_1f_unscripted_setup_opponent seed {:#x} duration {DURATION_S}s {} {:?} {} {:?}",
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
        // Section from the reference speed profile at the attacker's true station (spec).
        let section = {
            let track = world.track();
            let profile = world.racing_line().expect("racing line").speed_profile();
            let s0 = att.coord.s;
            let corner = profile.v_at(track.wrap_s(s0 + PROFILE_STEP_M))
                < profile.v_at(track.wrap_s(s0)) - PROFILE_DROP_EPS_MPS;
            Some(!corner)
        };
        let sample = Sample {
            tick,
            gap,
            normal_target,
            g_setup,
            v,
            straight: section == Some(true),
        };
        // Straight start: straight now, corner on the previous tick.
        let straight_start = section == Some(true) && prev_section == Some(false);
        prev_section = section;
        let (v_free, v_used) = drv.target_speeds();

        // Phase timeline.
        if phase != prev_phase || opponent != prev_opponent {
            let est = status.estimate;
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): attacker {:?} opponent {:?} mode {:?} gap(true) {gap:.2} \
                 normal_target {normal_target:.2} g_setup {g_setup:.2} gain {:?} closing {:?} \
                 wake_factor {:?} benefit {:?} straight {:?}/{:?} |dt|={dt_abs:.2} cd={cd:.4} \
                 v_free={v_free:.2} v_used={v_used:.2} \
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
                r.phases.push(SetupPhase {
                    first_tick: tick,
                    last_tick: tick,
                    entry: sample,
                    entry_closing: status.estimate.map_or(f64::NAN, |e| e.closing),
                    corner_ticks: 0,
                    straight_ticks: 0,
                    ticks: 0,
                    min_gap: f64::INFINITY,
                    exit_sample: None,
                    ended: None,
                    ratios: [RatioAcc::new(); 2],
                });
            }
            let ph = r.phases.last_mut().expect("phase");
            ph.last_tick = tick;
            ph.ticks += 1;
            if section == Some(true) {
                ph.straight_ticks += 1;
            } else {
                ph.corner_ticks += 1;
            }
            if straight_start && prev_in_setup {
                r.latched_starts.push(sample);
            }
            ph.min_gap = ph.min_gap.min(gap);
            // Speed relative to each car's own free-air speed at its own station.
            let att_ratio = att.vehicle.state().forward_speed() / fa_att.at(att.coord.s);
            let lead_ratio = lead.vehicle.state().forward_speed() / fa_lead.at(lead.coord.s);
            ph.ratios[usize::from(section != Some(true))].add(att_ratio, lead_ratio);
            r.setup_ticks += 1;
            r.cd_setup_sum += cd;
            r.cd_setup_min = r.cd_setup_min.min(cd);
            if cd < 1.0 {
                r.cd_setup_lt1 += 1;
            }
            if gap <= g_setup + GAP_SLACK_M {
                r.p2_tick.get_or_insert(tick);
            }
            if r.min_gap.is_none_or(|m| gap < m.gap) {
                r.min_gap = Some(sample);
            }
            if section == Some(true) {
                r.setup_ticks_straight += 1;
                if r.min_gap_straight.is_none_or(|m| gap < m.gap) {
                    r.min_gap_straight = Some(sample);
                }
            } else {
                r.setup_ticks_corner += 1;
                if r.min_gap_corner.is_none_or(|m| gap < m.gap) {
                    r.min_gap_corner = Some(sample);
                }
            }
            // Setup timeline: every half second.
            if (tick - r.phases.last().expect("phase").first_tick) % 30 == 0 {
                writeln!(
                    log,
                    "  setup tick {tick:5}: section {} gap {gap:6.2} normal {normal_target:6.2} \
                     g_setup {g_setup:6.2} v={v:5.1} lead_v={:5.1} cd={cd:.4} v_free={v_free:6.2} \
                     v_used={v_used:6.2} closing {:?} gain {:?} straight_m {:?}",
                    if section == Some(true) {
                        "straight"
                    } else {
                        "corner  "
                    },
                    lead.vehicle.state().forward_speed(),
                    status.estimate.map(|e| (e.closing * 100.0).round() / 100.0),
                    status.estimate.map(|e| (e.gain * 10.0).round() / 10.0),
                    status.estimate.map(|e| e.straight_m),
                )
                .unwrap();
            }
        } else {
            if prev_in_setup {
                if let Some(ph) = r.phases.last_mut() {
                    ph.exit_sample = Some(sample);
                    ph.ended = Some(format!(
                        "tick {tick}: phase {phase:?} opponent {opponent:?} mode {:?} gap(true) \
                         {gap:.2} suppressed-by-avoidance {}",
                        drv.intent().mode,
                        drv.intent().avoidance.is_some()
                    ));
                }
            }
            if phase == Some(EngagementPhase::Assess) && drv.intent().mode == DriverMode::Following
            {
                r.cd_assess_sum += cd;
                r.cd_assess_n += 1;
            }
        }
        prev_in_setup = in_setup;

        if tick % 120 == 0 {
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): lead[s={:7.1} v={:5.1}] attacker[s={:7.1} t={:+6.2} v={:5.1}] \
                 gap {gap:6.2} normal {normal_target:6.2} g_setup {g_setup:6.2} cd={cd:.4} \
                 v_free={v_free:6.2} v_used={v_used:6.2} phase {:?} mode {:?}",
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
            "P2 ReachesSetupGap: no Setup tick with gap <= g_setup + {GAP_SLACK_M} (Setup ticks \
             {}, min gap {:?})",
            a.setup_ticks, a.min_gap
        ));
    }
    if a.p3_start().is_none() {
        failures.push(format!(
            "P3 StraightStartBelowNormal: no latched straight start with gap < normal target \
             (Setup phases {}, latched straight starts {:?})",
            a.phases.len(),
            a.latched_starts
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
    if a.phases_with_corner() == 0 {
        failures.push(format!(
            "P7 SetupSpansCorner: no Setup phase contains corner ticks (Setup phases {}, Setup \
             ticks {}, corner ticks {})",
            a.phases.len(),
            a.setup_ticks,
            a.setup_ticks_corner
        ));
    }
    if a.digest != b.digest || a.ticks_run != b.ticks_run {
        failures.push(format!(
            "P6 Repeatable: digests {:#018x} vs {:#018x}",
            a.digest, b.digest
        ));
    }
    if failures.is_empty() {
        Ok(format!(
            "Setup phases {}, Setup ticks {}, min gap {:?}",
            a.phases.len(),
            a.setup_ticks,
            a.min_gap
        ))
    } else {
        Err(failures.join("; "))
    }
}

fn write_log(r: &Run, verdict_line: &str) {
    if std::env::var_os("P5_WRITE_EVIDENCE").is_none() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/phase5-p5-1f");
    std::fs::create_dir_all(&dir).expect("evidence dir");
    let mut text = r.log.clone();
    writeln!(text, "verdict: {verdict_line}").unwrap();
    writeln!(
        text,
        "Setup phases {} ticks {} (straight {}, corner {}); P2 first tick {:?}; P3 start {:?}; \
         latched straight starts {}; P7 phases with corner ticks {}",
        r.phases.len(),
        r.setup_ticks,
        r.setup_ticks_straight,
        r.setup_ticks_corner,
        r.p2_tick,
        r.p3_start(),
        r.latched_starts.len(),
        r.phases_with_corner()
    )
    .unwrap();
    writeln!(
        text,
        "min gap in Setup: overall {:?}; straight {:?}; corner {:?}",
        r.min_gap, r.min_gap_straight, r.min_gap_corner
    )
    .unwrap();
    for (i, p) in r.phases.iter().enumerate() {
        writeln!(
            text,
            "setup phase {i}: ticks {}..{} ({} ticks: straight {}, corner {}) entry {:?} \
             entry_closing {:.3} min_gap {:.2} exit {:?}",
            p.first_tick,
            p.last_tick,
            p.ticks,
            p.straight_ticks,
            p.corner_ticks,
            p.entry,
            p.entry_closing,
            p.min_gap,
            p.exit_sample
        )
        .unwrap();
    }
    for (i, s) in r.latched_starts.iter().enumerate() {
        writeln!(text, "latched straight start {i}: {s:?}").unwrap();
    }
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
    writeln!(
        text,
        "free-air speed ratios (speed / own free-air speed at the same station):"
    )
    .unwrap();
    let mut all = [RatioAcc::new(); 2];
    for (i, p) in r.phases.iter().enumerate() {
        writeln!(
            text,
            "setup phase {i} ended: {}",
            p.ended.as_deref().unwrap_or("not ended (end of run)")
        )
        .unwrap();
        for (k, name) in ["straight", "corner"].into_iter().enumerate() {
            writeln!(text, "  phase {i} {name}: {}", p.ratios[k].line()).unwrap();
            all[k].merge(&p.ratios[k]);
        }
    }
    for (k, name) in ["straight", "corner"].into_iter().enumerate() {
        writeln!(text, "  all phases {name}: {}", all[k].line()).unwrap();
    }
    std::fs::write(dir.join("fixture.log"), text).expect("write log");
}

// The preregistered run is executed once, explicitly (`--ignored`, with
// `P5_WRITE_EVIDENCE`), after the implementation commit; its result is in
// `docs/phase-5-p5-1f-results.md`. The attribute below records that state.
#[test]
#[ignore = "preregistered P5-1f fixture: run once explicitly, see docs/phase-5-p5-1f-results.md"]
fn p5_1f_unscripted_setup_opponent() {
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
    eprintln!("p5_1f_unscripted_setup_opponent {line}");
    assert!(result.is_ok(), "{line}");
}
