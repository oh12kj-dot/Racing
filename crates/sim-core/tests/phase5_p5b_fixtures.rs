//! Phase 5 P5-B fixtures S-03 (straight pass), S-04 (braking pass) and S-07 (side by side):
//! unscripted two-car runs (`docs/phase-5-overtaking.md`, "Acceptance (preregistered)" items
//! 2 to 4).
//!
//! The fixtures themselves (seeds, cars, duration, definitions, predicates, instrumentation)
//! are preregistered in `phase5_p5b/spec.rs` and committed before this runner is run. This
//! file only interprets them: it builds the World, steps it without any scripted event or
//! override, reads the attacker's `Driver::engagement_status()` after every decision tick and
//! evaluates the predicates. Nothing here tunes a behaviour and nothing is written into a
//! Driver.
//!
//! Evidence goes to `target/phase5-p5b/` when `P5_WRITE_EVIDENCE` is set.

use sim_math::DetMath;
#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "phase5_incidents/mod.rs"]
mod phase5_incidents;
#[path = "phase5_p5b/spec.rs"]
mod spec;

use blue_flag_b2::baseline::{fold_trace, FNV_OFFSET};
use phase5_incidents::{heading_error, wheel_beyond, ContactTick, IncidentReport, IncidentTracker};
use sim_core::{
    AttackKind, DriverModel, EngagementPhase, RacingLine, VehicleEntry, VehicleId, World,
};
use sim_math::{Rng, Vec2, Vec3};
use sim_track::load_track;
use spec::{
    CarSpec, CornerFixture, Fixture, DURATION_S, HEADING_ADD_MAX_RAD, PROFILE_DROP_EPS_MPS,
    PROFILE_STEP_M,
};
use std::fmt::Write as _;
use std::path::PathBuf;

const LEAD_ID: usize = 0;
const ATTACKER_ID: usize = 1;

fn model_of(car: &CarSpec) -> DriverModel {
    DriverModel {
        pace: car.skill.0,
        braking_skill: car.skill.1,
        cornering_skill: car.skill.2,
        error_rate: 0.0,
        aggression: car.aggression,
        overtaking_skill: car.overtaking_skill,
        risk_tolerance: car.risk_tolerance,
        ..DriverModel::balanced()
    }
}

fn build_world(fx: &Fixture) -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut world = World::new(track);
    // The GT-style commit fixtures run with the commit on (the race default pauses it).
    world.set_attack_commits_enabled(true);
    world.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    let race = Rng::from_seed(fx.seed);
    for (i, (car, variant)) in [
        (&fx.lead, fx.lead_variant),
        (&fx.attacker, fx.attacker_variant),
    ]
    .into_iter()
    .enumerate()
    {
        let s = world
            .track()
            .wrap_s(world.track().start_finish_s() + car.s_from_sf_m);
        let t = world.racing_line().unwrap().trajectory().t_at(s);
        let id = world
            .spawn_with_driver(
                sim_core::variants::variant_params(variant),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Completed,
    Aborted,
    Suppressed,
    Lost,
    Open,
    /// None of the above counters moved (should not occur).
    Unclassified,
}

/// One attack episode (maximal run of attack-phase ticks of the attacker).
#[derive(Clone, Debug)]
struct Episode {
    kind: Option<AttackKind>,
    start_tick: u64,
    end_tick: Option<u64>,
    start_gap: f64,
    start_att_v: f64,
    start_lead_v: f64,
    a_str: Option<f64>,
    c_corner: f64,
    offset: Option<f64>,
    alongside_tick: Option<u64>,
    complete_tick: Option<u64>,
    abort_tick: Option<u64>,
    reached_corner: bool,
    contact: bool,
    min_sep: f64,
    end_gap: f64,
    outcome: Outcome,
}

impl Episode {
    fn visited_alongside(&self) -> bool {
        self.alongside_tick.is_some()
    }
    fn completed_pass(&self) -> bool {
        self.outcome == Outcome::Completed && self.end_gap < 0.0
    }
}

struct Run {
    digest: u64,
    log: String,
    track_len: f64,
    contact: Option<String>,
    non_finite: bool,
    /// Largest `heading_add` on any tick, and the tick.
    max_heading_add: (f64, u64),
    /// Largest per-tick change of the attacker's offset from the reference trajectory.
    max_step_q: (f64, u64),
    /// Alongside: smallest separation between the cars and the smallest lateral offset.
    alongside_min_sep: f64,
    alongside_min_dt: f64,
    episodes: Vec<Episode>,
    counters: String,
    /// Contact while the attacker holds an engagement belief (S04-P2).
    engaged_contact: Option<String>,
    /// Entries into `Avoiding` by either car while the attacker is in Attack or Abort (AB).
    avoid_entries: Vec<String>,
    attack_entries: u32,
    abort_min_gap_m: Option<f64>,
    /// Information (Amendment 1 item 3 ruling): Attack ticks, and those on which `v_G` binds
    /// with the opponent out of path by at least `required` (centre |dt| >= Σ half widths +
    /// 0.6 m), with the mean closing speed on them.
    attack_ticks: u64,
    vg_out_of_path: u64,
    vg_out_closing_sum: f64,
    /// Incidents of the pair (every contact between the two cars is an engagement-pair
    /// incident), classified minor or major.
    report: IncidentReport,
    /// Ticks at which either car's `completions` counter increased: `(car, tick)`.
    completions: Vec<(usize, u64)>,
    /// `bailout_infeasible` refusals of the two cars.
    bailout_refused: [u32; 2],
}

fn in_zone(profile: &sim_core::SpeedProfile, track: &sim_core::Track, s: f64) -> bool {
    profile.v_at(track.wrap_s(s + PROFILE_STEP_M))
        < profile.v_at(track.wrap_s(s)) - PROFILE_DROP_EPS_MPS
}

fn run(fx: &Fixture) -> Run {
    let mut world = build_world(fx);
    let track_len = world.track().length();
    let total = (DURATION_S * 60.0).round() as u64;
    let mut log = String::new();
    let mut hash = FNV_OFFSET;
    let mut r = Run {
        digest: 0,
        log: String::new(),
        track_len,
        contact: None,
        non_finite: false,
        max_heading_add: (0.0, 0),
        max_step_q: (0.0, 0),
        alongside_min_sep: f64::INFINITY,
        alongside_min_dt: f64::INFINITY,
        episodes: Vec::new(),
        counters: String::new(),
        engaged_contact: None,
        avoid_entries: Vec::new(),
        attack_entries: 0,
        abort_min_gap_m: None,
        attack_ticks: 0,
        vg_out_of_path: 0,
        vg_out_closing_sum: 0.0,
        report: IncidentReport::default(),
        completions: Vec::new(),
        bailout_refused: [0; 2],
    };
    let mut tracker = IncidentTracker::new(2);
    let mut prev_completions = [0u32; 2];
    let mut prev_modes = [sim_core::DriverMode::FreeAir; 2];
    let mut prev_phase: Option<EngagementPhase> = None;
    // D3 (Amendment 5 §1, information only): on the ticks where the braking point is within
    // `v * T_OPEN` (2 s), the bumper gap minus the attacker's tow window
    // `D0 + h_press * v + TOW_MARGIN` (2 m, `0.20 + 0.20 (1 - aggression)` s, 5 m).
    let mut d3: Vec<f64> = Vec::new();
    let mut prev_q: Option<f64> = None;
    let mut prev_counters = sim_core::EngagementCounters::default();
    let mut current: Option<Episode> = None;
    writeln!(
        log,
        "fixture {} seed {:#x} duration {DURATION_S}s {} variant {} {:?}; {} variant {} {:?}",
        fx.name,
        fx.seed,
        fx.lead.name,
        fx.lead_variant,
        fx.lead,
        fx.attacker.name,
        fx.attacker_variant,
        fx.attacker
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
        {
            let contacts: Vec<ContactTick> = if sep <= 0.0 {
                vec![ContactTick {
                    a: LEAD_ID,
                    b: ATTACKER_ID,
                    engaged: Some((ATTACKER_ID, status.counters.attack_entries)),
                    excluded: false,
                    pair_following: true,
                }]
            } else {
                Vec::new()
            };
            let track = world.track();
            let off = [
                !track.is_within_limits(world.vehicles()[0].coord),
                !track.is_within_limits(world.vehicles()[1].coord),
            ];
            tracker.tick(tick, &contacts, &off, &mut |i| {
                let e = &world.vehicles()[i];
                (heading_error(track, e), wheel_beyond(track, e))
            });
            for car in 0..2 {
                let done = world
                    .driver(VehicleId(car))
                    .map_or(0, |d| d.engagement_status().counters.completions);
                if done > prev_completions[car] {
                    r.completions.push((car, tick));
                }
                prev_completions[car] = done;
            }
        }

        let lead = &world.vehicles()[LEAD_ID];
        let att = &world.vehicles()[ATTACKER_ID];
        let track = world.track();
        let line = world.racing_line().expect("racing line");
        let own_line = world
            .racing_line_of(VehicleId(ATTACKER_ID))
            .expect("racing line");
        let gap = track.signed_delta_s(att.coord.s, lead.coord.s);
        {
            let v = att.vehicle.state().forward_speed().max(0.0);
            let prof = own_line.speed_profile();
            let mut d_brake = None;
            let mut x = 0.0;
            while x < (v * 2.0).max(5.0) {
                let a = prof.v_at(track.wrap_s(att.coord.s + x));
                let b = prof.v_at(track.wrap_s(att.coord.s + x + 5.0));
                if b < a - 1.0e-6 {
                    d_brake = Some(x);
                    break;
                }
                x += 5.0;
            }
            if d_brake.is_some() {
                let hl = 0.5
                    * (att.vehicle.params().dimensions.length
                        + lead.vehicle.params().dimensions.length);
                let h_press = 0.20 + 0.20 * (1.0 - fx.attacker.aggression);
                d3.push(gap - hl - (2.0 + h_press * v + 5.0));
            }
        }
        let phase = status.belief.map(|b| b.phase);
        let attacking = phase.is_some_and(EngagementPhase::in_attack);
        let c = status.counters;

        // heading_add of the active LateralPath on every tick, and the per-tick change of the
        // offset from the reference trajectory.
        let ps = drv.perceived().s;
        if let Some(off) = drv.plan().offset {
            let h = line.trajectory().heading_offset_at(track.wrap_s(ps));
            let add = ((h.dtan() + off.lateral.dt1(track, track.wrap_s(ps))).datan() - h).abs();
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
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): attacker {:?} opponent {:?} mode {:?} gap(true) {gap:.2} \
                 a_str {:?} c_corner {:.3} target {:?} att s={:.1} t={:+.2} \
                 v={:.1} lead s={:.1} t={:+.2} v={:.1}",
                tick as f64 / 60.0,
                phase,
                status.belief.map(|b| b.opponent),
                drv.intent().mode,
                status.a_str.map(|c| (c * 100.0).round() / 100.0),
                status.c_corner,
                status.target_offset,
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

        if phase == Some(EngagementPhase::Attack) {
            r.attack_ticks += 1;
            let (_, v_gap) = drv.gap_speeds();
            let required = 0.5
                * (att.vehicle.params().dimensions.width + lead.vehicle.params().dimensions.width)
                + 0.6;
            if (drv.plan().v_target - v_gap).abs() < 1e-9
                && (att.coord.t - lead.coord.t).abs() >= required
            {
                r.vg_out_of_path += 1;
                r.vg_out_closing_sum +=
                    att.vehicle.state().forward_speed() - lead.vehicle.state().forward_speed();
            }
        }
        // S04-P2 and AB.
        if sep <= 0.0 && status.belief.is_some() && r.engaged_contact.is_none() {
            r.engaged_contact = Some(format!("tick {tick}: contact in phase {phase:?}"));
        }
        {
            let modes = [
                world
                    .driver(VehicleId(LEAD_ID))
                    .expect("lead")
                    .intent()
                    .mode,
                drv.intent().mode,
            ];
            let in_ab = matches!(
                phase,
                Some(EngagementPhase::Attack) | Some(EngagementPhase::Abort)
            );
            for k in 0..2 {
                if in_ab
                    && modes[k] == sim_core::DriverMode::Avoiding
                    && prev_modes[k] != sim_core::DriverMode::Avoiding
                {
                    r.avoid_entries
                        .push(format!("tick {tick}: car {k} enters Avoiding in {phase:?}"));
                }
            }
            prev_modes = modes;
        }

        // Episodes.
        match (&mut current, attacking) {
            (None, true) => {
                current = Some(Episode {
                    kind: status.attack_kind,
                    start_tick: tick,
                    end_tick: None,
                    start_gap: gap,
                    start_att_v: att.vehicle.state().forward_speed(),
                    start_lead_v: lead.vehicle.state().forward_speed(),
                    a_str: status.a_str,
                    c_corner: status.c_corner,
                    offset: status.target_offset,
                    alongside_tick: None,
                    complete_tick: None,
                    abort_tick: None,
                    reached_corner: false,
                    contact: false,
                    min_sep: f64::INFINITY,
                    end_gap: gap,
                    outcome: Outcome::Open,
                });
            }
            (Some(_), false) => {
                let mut e = current.take().unwrap();
                e.end_tick = Some(tick);
                e.end_gap = gap;
                e.outcome = if c.completions > prev_counters.completions {
                    Outcome::Completed
                } else if c.attacks_suppressed > prev_counters.attacks_suppressed {
                    Outcome::Suppressed
                } else if c.attacks_lost > prev_counters.attacks_lost {
                    Outcome::Lost
                } else if e.abort_tick.is_some() && phase == Some(EngagementPhase::Pressure) {
                    Outcome::Aborted
                } else {
                    Outcome::Unclassified
                };
                writeln!(
                    log,
                    "tick {tick}: episode ended {:?} kind {:?} started {} (gap {:.2}, attacker v                      {:.1}, lead v {:.1}, a_str {:?}, c_corner {:.3}, offset {:?}) true gap                      {gap:.2}",
                    e.outcome,
                    e.kind,
                    e.start_tick,
                    e.start_gap,
                    e.start_att_v,
                    e.start_lead_v,
                    e.a_str,
                    e.c_corner,
                    e.offset
                )
                .unwrap();
                r.episodes.push(e);
            }
            _ => {}
        }
        if let Some(e) = &mut current {
            e.min_sep = e.min_sep.min(sep);
            if sep <= 0.0 {
                e.contact = true;
            }
            if in_zone(own_line.speed_profile(), track, att.coord.s) {
                e.reached_corner = true;
            }
            match phase {
                Some(EngagementPhase::Alongside) => {
                    e.alongside_tick.get_or_insert(tick);
                    r.alongside_min_sep = r.alongside_min_sep.min(sep);
                    r.alongside_min_dt = r.alongside_min_dt.min((att.coord.t - lead.coord.t).abs());
                }
                Some(EngagementPhase::Complete) => {
                    e.complete_tick.get_or_insert(tick);
                }
                Some(EngagementPhase::Abort) => {
                    e.abort_tick.get_or_insert(tick);
                }
                _ => {}
            }
        }
        prev_counters = c;

        // Overtaking v2 (harness): `P5_TRACE = "t0,t1"` logs every tick in the window.
        let traced = std::env::var("P5_TRACE").ok().is_some_and(|v| {
            let w: Vec<u64> = v.split(',').filter_map(|x| x.parse().ok()).collect();
            w.len() == 2 && tick >= w[0] && tick <= w[1]
        });
        if traced {
            let ld = world.driver(VehicleId(0)).expect("lead");
            writeln!(
                log,
                "TRACE {tick} lead t {:+.2} th {:.2} br {:.2} mode {:?} | att th {:.2} br {:.2} gs {:?} vs {:?}",
                lead.coord.t,
                ld.last_input().throttle,
                ld.last_input().brake,
                ld.intent().mode,
                drv.last_input().throttle,
                drv.last_input().brake,
                drv.gap_speeds(),
                drv.safe_bound(),
            )
            .unwrap();
        }
        if tick % 120 == 0 || traced {
            writeln!(
                log,
                "tick {tick:5} ({:6.2}s): lead[s={:7.1} v={:5.1}] attacker[s={:7.1} t={:+6.2} \
                 v={:5.1}] gap {gap:6.2} phase {:?} mode {:?}",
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
    if let Some(e) = current.take() {
        r.episodes.push(e);
    }
    r.report = tracker.finish(total);
    for car in 0..2 {
        r.bailout_refused[car] = world.driver(VehicleId(car)).map_or(0, |d| {
            d.engagement_status().counters.refused_bailout_infeasible
        });
    }
    let drv = world.driver(VehicleId(ATTACKER_ID)).expect("attacker");
    r.counters = format!("{:?}", drv.engagement_status().counters);
    r.attack_entries = drv.engagement_status().counters.attack_entries;
    r.abort_min_gap_m = drv.engagement_status().counters.abort_min_gap_m;
    for e in &r.episodes {
        for byte in format!("{e:?}").bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
    }
    writeln!(log, "attacker engagement counters: {}", r.counters).unwrap();
    for (k, inc) in r.report.incidents.iter().enumerate() {
        writeln!(
            log,
            "incident {k}: ticks {}..{} {} (heading {} wheel {} stranded {})",
            inc.start,
            inc.last,
            if inc.is_major() { "MAJOR" } else { "minor" },
            inc.heading_major,
            inc.wheel_major,
            inc.stranded_major
        )
        .unwrap();
    }
    for (car, from, len) in &r.report.stranded {
        writeln!(
            log,
            "stranded: car {car} off limits from tick {from} for {len} ticks"
        )
        .unwrap();
    }
    writeln!(
        log,
        "v_G out of path (information): {} of {} Attack ticks ({:.2} %), mean closing {:.2} m/s",
        r.vg_out_of_path,
        r.attack_ticks,
        100.0 * r.vg_out_of_path as f64 / (r.attack_ticks.max(1)) as f64,
        r.vg_out_closing_sum / (r.vg_out_of_path.max(1)) as f64
    )
    .unwrap();
    if !d3.is_empty() {
        let mut v = d3.clone();
        v.sort_by(f64::total_cmp);
        let inside = v.iter().filter(|&&x| x <= 0.0).count();
        writeln!(
            log,
            "D3 (information): ticks with the braking point within v*T_OPEN {}; bumper gap minus tow window min {:.1} median {:.1} max {:.1} m; inside the tow {}",
            v.len(),
            v[0],
            v[v.len() / 2],
            v[v.len() - 1],
            inside
        )
        .unwrap();
    }
    writeln!(log, "digest {hash:#018x}").unwrap();
    r.digest = hash;
    r.log = log;
    r
}

fn completed_passes(r: &Run, kind: AttackKind) -> Vec<&Episode> {
    r.episodes
        .iter()
        .filter(|e| e.kind == Some(kind) && e.completed_pass())
        .collect()
}

/// S-07: every Alongside episode that reaches a corner ends Completed or Aborted. Returns the failure text, if any, and `(alongside episodes, reaching a corner)`.
fn s07(r: &Run) -> (Option<String>, usize, usize) {
    let alongside: Vec<&Episode> = r
        .episodes
        .iter()
        .filter(|e| e.visited_alongside())
        .collect();
    let reaching: Vec<&&Episode> = alongside.iter().filter(|e| e.reached_corner).collect();
    let bad: Vec<String> = reaching
        .iter()
        .filter(|e| !matches!(e.outcome, Outcome::Completed | Outcome::Aborted))
        .map(|e| {
            format!(
                "episode from tick {} ({:?}) outcome {:?} contact {}",
                e.start_tick, e.kind, e.outcome, e.contact
            )
        })
        .collect();
    let failure = (!bad.is_empty())
        .then(|| format!("S07 AlongsideEndsInCompleteOrAbort: {}", bad.join("; ")));
    (failure, alongside.len(), reaching.len())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Which {
    S03,
    S04,
    S09,
    S10,
}

fn all_completed(r: &Run) -> usize {
    r.episodes.iter().filter(|e| e.completed_pass()).count()
}

/// The preregistered verdict (redesign §6 F). `Ok(summary)` is a pass.
fn verdict(which: Which, a: &Run, b: &Run) -> Result<String, String> {
    let mut failures: Vec<String> = Vec::new();
    let (s07_failure, alongside_n, reaching_n) = s07(a);
    failures.extend(s07_failure);
    let tag = match which {
        Which::S03 => "S03",
        Which::S04 => "S04",
        Which::S09 => "S09",
        Which::S10 => "S10",
    };
    // AB: abort safety, every fixture.
    if !a.avoid_entries.is_empty() {
        failures.push(format!("AB AbortSafety: {}", a.avoid_entries.join(", ")));
    }
    if a.bailout_refused != [0, 0] {
        failures.push(format!(
            "AB AbortSafety: bailout_infeasible refusals {:?}",
            a.bailout_refused
        ));
    }
    let no_contact = |failures: &mut Vec<String>, label: &str| {
        if let Some(c) = &a.contact {
            failures.push(format!("{tag}-{label} NoContact: {c}"));
        }
        if a.non_finite {
            failures.push(format!("{tag}-{label} NoContact: a non-finite state"));
        }
    };
    let no_major = |failures: &mut Vec<String>, label: &str| {
        let (n, minor, major) = a.report.pair_counts();
        if major != 0 {
            failures.push(format!(
                "{tag}-{label} NoMajorIncident: {major} major of {n} incidents ({minor} minor)"
            ));
        }
        if a.non_finite {
            failures.push(format!("{tag}-{label} NoMajorIncident: a non-finite state"));
        }
    };
    let repeatable = |failures: &mut Vec<String>, label: &str| {
        if a.digest != b.digest {
            failures.push(format!(
                "{tag}-{label} Repeatable: digests {:#018x} vs {:#018x}",
                a.digest, b.digest
            ));
        }
    };
    let completed = all_completed(a);
    let braking = completed_passes(a, AttackKind::Braking).len();
    match which {
        Which::S03 => {
            if completed == 0 {
                failures.push(format!(
                    "S03-P1 CompletedPass: none (episodes {}, counters {})",
                    a.episodes.len(),
                    a.counters
                ));
            }
            no_major(&mut failures, "P2");
            if a.max_heading_add.0 > HEADING_ADD_MAX_RAD {
                failures.push(format!(
                    "S03-P3 LateralOnlyThroughPath: heading_add {:.4} rad at tick {} > {HEADING_ADD_MAX_RAD}",
                    a.max_heading_add.0, a.max_heading_add.1
                ));
            }
            repeatable(&mut failures, "P4");
        }
        Which::S04 => {
            if completed == 0 {
                failures.push(format!(
                    "S04-P1 CompletedPass: none (episodes {}, counters {})",
                    a.episodes.len(),
                    a.counters
                ));
            }
            no_major(&mut failures, "P2");
            repeatable(&mut failures, "P3");
        }
        Which::S09 => {
            no_contact(&mut failures, "P1");
            repeatable(&mut failures, "P2");
        }
        Which::S10 => {
            if !a.completions.is_empty() {
                failures.push(format!(
                    "S10-P1 NoCompletion: {} completed passes ({:?}; attack entries {})",
                    a.completions.len(),
                    a.completions,
                    a.attack_entries
                ));
            }
            no_contact(&mut failures, "P2");
            repeatable(&mut failures, "P3");
        }
    }
    let summary = format!(
        "completed passes {completed} (Braking {braking}; both cars {}), attack episodes {}, attack entries {}, incidents (pair, minor, major) {:?}, attack episodes with an incident {}, stranded {}, max heading_add {:.4}, abort_min_gap_m {:?}, Avoiding entries in Attack/Abort {}; S-07: {alongside_n} alongside episodes, {reaching_n} reaching a corner",
        a.completions.len(),
        a.episodes.len(),
        a.attack_entries,
        a.report.pair_counts(),
        a.report.episodes_with_incident(),
        a.report.stranded.len(),
        a.max_heading_add.0,
        a.abort_min_gap_m,
        a.avoid_entries.len()
    );
    if failures.is_empty() {
        Ok(summary)
    } else {
        Err(format!("{}; ({summary})", failures.join("; ")))
    }
}

fn write_log(fx: &Fixture, r: &Run, verdict_line: &str) {
    if std::env::var_os("P5_WRITE_EVIDENCE").is_none() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/phase5-p5b");
    std::fs::create_dir_all(&dir).expect("evidence dir");
    let mut text = r.log.clone();
    writeln!(text, "verdict: {verdict_line}").unwrap();
    writeln!(text, "track length {:.1}", r.track_len).unwrap();
    for (i, e) in r.episodes.iter().enumerate() {
        writeln!(text, "episode {i}: {e:?}").unwrap();
    }
    writeln!(
        text,
        "heading_add max {:?}; per-tick offset change max {:?}; Alongside min sep {} min |dt| {}",
        r.max_heading_add, r.max_step_q, r.alongside_min_sep, r.alongside_min_dt
    )
    .unwrap();
    std::fs::write(dir.join(format!("{}.log", fx.name)), text).expect("write log");
}

fn run_fixture(fx: &Fixture, which: Which) {
    let a = run(fx);
    let b = run(fx);
    let result = verdict(which, &a, &b);
    let line = match &result {
        Ok(s) => format!("PASS: {s}"),
        Err(e) => format!("FAIL: {e}"),
    };
    write_log(fx, &a, &line);
    eprintln!("{} {line}", fx.name);
    assert!(result.is_ok(), "{line}");
}

// The preregistered runs are executed once, explicitly (`--ignored`, with
// `P5_WRITE_EVIDENCE`), after the spec and this runner are committed; the results are in
// `docs/phase-5-overtaking-results.md`.
#[test]
#[ignore = "preregistered S-03: run once explicitly, see docs/phase-5-overtaking-results.md"]
fn s03_straight_pass() {
    run_fixture(&spec::S03, Which::S03);
}

#[test]
#[ignore = "preregistered S-04: run once explicitly, see docs/phase-5-overtaking-results.md"]
fn s04_braking_pass() {
    run_fixture(&spec::S04, Which::S04);
}

#[test]
#[ignore = "preregistered S-09 (redesign, negative): run once explicitly"]
fn s09_equal_cars() {
    run_fixture(&spec::S09, Which::S09);
}

#[test]
#[ignore = "preregistered S-10 (redesign, negative): run once explicitly"]
fn s10_slower_follower() {
    run_fixture(&spec::S10, Which::S10);
}

// ---------------------------------------------------------------------------------------
// Corner fixtures S-11a, S-11b and S-12 (spawned state, see spec.rs)
// ---------------------------------------------------------------------------------------

/// The corner of the corner fixtures, from the variant-0 speed profile and reference line.
#[derive(Clone, Copy, Debug)]
struct CornerGeometry {
    /// Braking point (first station of the decreasing run) [m].
    s_b: f64,
    /// Corner exit [m].
    s_exit: f64,
    /// Side of the inside of the corner (`+1` left).
    inside: f64,
}

fn aoyama() -> sim_core::Track {
    load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads")
}

fn corner_geometry() -> CornerGeometry {
    let mut world = World::new(aoyama());
    // The GT-style commit fixtures run with the commit on (the race default pauses it).
    world.set_attack_commits_enabled(true);
    world.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    let race = Rng::from_seed(0);
    let s0 = world.track().start_finish_s();
    let t0 = world.racing_line().unwrap().trajectory().t_at(s0);
    let id = world
        .spawn_with_driver(
            sim_core::variants::variant_params(0),
            s0,
            t0,
            model_of(&spec::corner_car("probe", 0.0)),
            sim_core::rng::driver_rng(&race, VehicleId(0)),
        )
        .expect("spawn");
    let line = world.racing_line_of(id).expect("racing line");
    let track = world.track();
    let (prof, traj) = (line.speed_profile(), line.trajectory());
    let dec = |x: f64| in_zone(prof, track, x);
    let steps = (track.length() / PROFILE_STEP_M).ceil() as usize;
    let sf = track.start_finish_s();
    let s_b = (0..steps)
        .map(|k| track.wrap_s(sf + spec::CORNER_MIN_FROM_SF_M + k as f64 * PROFILE_STEP_M))
        .find(|&s| !dec(track.wrap_s(s - PROFILE_STEP_M)) && dec(s))
        .expect("a braking zone after the start/finish line");
    let mut end = 0.0;
    while dec(track.wrap_s(s_b + end)) {
        end += PROFILE_STEP_M;
    }
    // The inside: the curvature of largest magnitude from the braking point to the exit; the
    // exit: the first station after the zone from which the curvature stays below 0.002 for 30 m.
    let mut best = 0.0_f64;
    let mut d = 0.0;
    while d <= end {
        let k = traj.curvature_at(track.wrap_s(s_b + d));
        if k.abs() > best.abs() {
            best = k;
        }
        d += PROFILE_STEP_M;
    }
    let mut x = end;
    let (mut run, mut run_start, mut exit) = (0usize, x, None);
    while x < 2500.0 {
        let k = traj.curvature_at(track.wrap_s(s_b + x));
        if k.abs() < 0.002 {
            if run == 0 {
                run_start = x;
            }
            run += 1;
            if run >= 6 {
                exit = Some(run_start);
                break;
            }
        } else {
            run = 0;
            if k.abs() > best.abs() {
                best = k;
            }
        }
        x += PROFILE_STEP_M;
    }
    CornerGeometry {
        s_b,
        s_exit: track.wrap_s(s_b + exit.expect("the corner has an exit")),
        inside: if best >= 0.0 { 1.0 } else { -1.0 },
    }
}

struct CornerRun {
    /// The release preconditions failed (INVALID: the harness, not the design).
    invalid: Option<String>,
    digest: u64,
    log: String,
    non_finite: bool,
    contact: Option<String>,
    /// Q read from true geometry on the first tick the attacker reaches `s_b`:
    /// `(centre gap along s, lateral centre distance, holds)`.
    q_true: Option<(f64, f64, bool)>,
    lead_room_ticks: u32,
    attacker_room_ticks: u32,
    min_sep_in_corner: f64,
    avoid_entries: Vec<String>,
    report: IncidentReport,
    /// Both cars within the limits no later than `CORNER_REJOIN_S` after the run-on point.
    finished_within_limits: bool,
    attacker_summary: String,
}

/// The corner fixtures' world at the start of the paced lap and the plan of its release.
fn corner_world(fx: &CornerFixture, geo: &CornerGeometry) -> (World, StartPlan) {
    let mut world = World::new(aoyama());
    // The GT-style commit fixtures run with the commit on (the race default pauses it).
    world.set_attack_commits_enabled(true);
    world.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    let race = Rng::from_seed(fx.seed);
    let length = sim_core::variants::variant_params(0).dimensions.length;
    // The release gap and the spawn: the attacker starts in line `CORNER_HOLD_GAP_M` further behind.
    let ds_release = length - fx.nose_past_tail_m;
    let s_a_release = world.track().wrap_s(geo.s_b - spec::CORNER_APPROACH_M);
    let s_l = world.track().wrap_s(s_a_release + ds_release);
    let s_a = world
        .track()
        .wrap_s(s_l - (ds_release + spec::CORNER_HOLD_GAP_M));
    let ts = {
        let traj = world.racing_line().unwrap().trajectory();
        [traj.t_at(s_l), traj.t_at(s_a)]
    };
    let lead_car = spec::corner_car("lead", fx.risk);
    let attacker_car = spec::corner_car("attacker", fx.risk);
    for (i, (car, s)) in [(&lead_car, s_l), (&attacker_car, s_a)]
        .into_iter()
        .enumerate()
    {
        let id = world
            .spawn_with_driver_rolling(
                sim_core::variants::variant_params(0),
                s,
                ts[i],
                model_of(car),
                sim_core::rng::driver_rng(&race, VehicleId(i)),
                pace_target(&world, s),
            )
            .expect("spawn");
        assert_eq!(id, VehicleId(i));
    }
    let plan = StartPlan {
        ds_target: ds_release,
        attacker_lane: geo.inside * spec::CORNER_LATERAL_M,
        need_pressure: false,
        hold_gap_m: spec::CORNER_HOLD_GAP_M,
        gains: CORNER_GAINS,
    };
    (world, plan)
}

fn corner_run(fx: &CornerFixture) -> CornerRun {
    let geo = corner_geometry();
    let (mut world, plan) = corner_world(fx, &geo);
    let params = sim_core::variants::variant_params(0);
    let length = params.dimensions.length;
    let width = params.dimensions.width;
    let mut hash = FNV_OFFSET;
    let release = paced_lap(&mut world, &plan, &mut hash);
    let mut log = String::new();
    writeln!(
        log,
        "fixture {} seed {:#x} corner s_b {:.1} s_exit {:.1} inside {:+} nose past tail {} m risk {}",
        fx.name, fx.seed, geo.s_b, geo.s_exit, geo.inside, fx.nose_past_tail_m, fx.risk
    )
    .unwrap();
    let mut r = CornerRun {
        invalid: None,
        digest: 0,
        log: String::new(),
        non_finite: false,
        contact: None,
        q_true: None,
        lead_room_ticks: 0,
        attacker_room_ticks: 0,
        min_sep_in_corner: f64::INFINITY,
        avoid_entries: Vec::new(),
        report: IncidentReport::default(),
        finished_within_limits: false,
        attacker_summary: String::new(),
    };
    match &release {
        Ok(note) => writeln!(log, "{note}").unwrap(),
        Err(why) => {
            writeln!(log, "INVALID: {why}").unwrap();
            r.invalid = Some(why.clone());
            r.log = log;
            return r;
        }
    }
    let mut tracker = IncidentTracker::new(2);
    let mut prev_modes = [sim_core::DriverMode::FreeAir; 2];
    let none: Vec<Option<sim_core::ControlInput>> = vec![None, None];
    let max_ticks = (spec::CORNER_MAX_S * 60.0) as u64;
    let mut run_on_tick: Option<u64> = None;
    let mut ticks = 0u64;
    for _ in 0..max_ticks {
        let tick = world.sim_tick();
        world.step_sim_tick_with_overrides(&none);
        ticks += 1;
        fold_trace(&world, &mut hash);
        if world.vehicles().iter().any(|e| !finite_car(e)) {
            r.non_finite = true;
            break;
        }
        let track = world.track();
        let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
        let sep = axis_gap(&obbs[LEAD_ID], &obbs[ATTACKER_ID]);
        let lead = &world.vehicles()[LEAD_ID];
        let att = &world.vehicles()[ATTACKER_ID];
        if sep <= 0.0 && r.contact.is_none() {
            r.contact = Some(format!("tick {tick}: the two cars overlap"));
        }
        let contacts: Vec<ContactTick> = if sep <= 0.0 {
            vec![ContactTick {
                a: LEAD_ID,
                b: ATTACKER_ID,
                engaged: Some((ATTACKER_ID, 0)),
                excluded: false,
                pair_following: true,
            }]
        } else {
            Vec::new()
        };
        let off = [
            !track.is_within_limits(lead.coord),
            !track.is_within_limits(att.coord),
        ];
        tracker.tick(tick, &contacts, &off, &mut |i| {
            let e = &world.vehicles()[i];
            (heading_error(track, e), wheel_beyond(track, e))
        });
        // Q from true geometry the first tick the attacker reaches the braking point.
        let past_b = track.signed_delta_s(geo.s_b, att.coord.s) >= 0.0;
        if r.q_true.is_none() && past_b {
            let ds = track.signed_delta_s(att.coord.s, lead.coord.s);
            let lateral = (att.coord.t - lead.coord.t).abs();
            let holds = ds <= length - spec::CORNER_Q_OVERLAP_M && lateral >= width;
            r.q_true = Some((ds, lateral, holds));
            writeln!(
                log,
                "tick {tick}: attacker at the braking point: centre gap {ds:.2} m (Q needs <= {:.2}), lateral {lateral:.2} m (needs >= {width:.2}) -> Q {holds}",
                length - spec::CORNER_Q_OVERLAP_M
            )
            .unwrap();
        }
        let in_corner = track.signed_delta_s(geo.s_b, att.coord.s) >= 0.0
            && track.signed_delta_s(att.coord.s, geo.s_exit) >= 0.0;
        if in_corner {
            r.min_sep_in_corner = r.min_sep_in_corner.min(sep);
        }
        let modes = [
            world
                .driver(VehicleId(LEAD_ID))
                .expect("lead")
                .intent()
                .mode,
            world
                .driver(VehicleId(ATTACKER_ID))
                .expect("attacker")
                .intent()
                .mode,
        ];
        for k in 0..2 {
            if modes[k] == sim_core::DriverMode::Avoiding
                && prev_modes[k] != sim_core::DriverMode::Avoiding
            {
                r.avoid_entries
                    .push(format!("tick {tick}: car {k} enters Avoiding"));
            }
        }
        prev_modes = modes;
        if tick % 120 == 0 {
            writeln!(
                log,
                "tick {tick:5}: lead[s={:7.1} t={:+5.2} v={:5.1}] attacker[s={:7.1} t={:+5.2} v={:5.1}] sep {sep:.2} modes {:?}",
                lead.coord.s,
                lead.coord.t,
                lead.vehicle.state().forward_speed(),
                att.coord.s,
                att.coord.t,
                att.vehicle.state().forward_speed(),
                modes
            )
            .unwrap();
        }
        // End: the attacker is CORNER_RUN_ON_M past the exit and both cars are within the limits
        // (S-12 waits up to CORNER_REJOIN_S for that).
        if run_on_tick.is_none()
            && track.signed_delta_s(geo.s_exit, att.coord.s) >= spec::CORNER_RUN_ON_M
        {
            run_on_tick = Some(tick);
            writeln!(
                log,
                "tick {tick}: attacker past the corner exit + {} m",
                spec::CORNER_RUN_ON_M
            )
            .unwrap();
        }
        if let Some(t0) = run_on_tick {
            if off == [false, false] {
                r.finished_within_limits = true;
                break;
            }
            if tick - t0 >= (spec::CORNER_REJOIN_S * 60.0) as u64 {
                break;
            }
        }
    }
    r.report = tracker.finish(world.sim_tick());
    for car in [LEAD_ID, ATTACKER_ID] {
        let c = world
            .driver(VehicleId(car))
            .expect("driver")
            .engagement_status()
            .counters;
        if car == LEAD_ID {
            r.lead_room_ticks = c.room_obligation_ticks;
        } else {
            r.attacker_room_ticks = c.room_obligation_ticks;
            r.attacker_summary = format!("{c:?}");
        }
    }
    writeln!(log, "attacker engagement counters: {}", r.attacker_summary).unwrap();
    for (k, inc) in r.report.incidents.iter().enumerate() {
        writeln!(
            log,
            "incident {k}: ticks {}..{} {} (heading {} wheel {} stranded {})",
            inc.start,
            inc.last,
            if inc.is_major() { "MAJOR" } else { "minor" },
            inc.heading_major,
            inc.wheel_major,
            inc.stranded_major
        )
        .unwrap();
    }
    writeln!(
        log,
        "ticks {ticks}; lead room obligation ticks {}, attacker {}; min sep in the corner {:.3}; Q {:?}",
        r.lead_room_ticks, r.attacker_room_ticks, r.min_sep_in_corner, r.q_true
    )
    .unwrap();
    writeln!(log, "digest {hash:#018x}").unwrap();
    r.digest = hash;
    r.log = log;
    r
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CornerWhich {
    S11a,
    S11b,
    S12,
}

fn corner_verdict(which: CornerWhich, a: &CornerRun, b: &CornerRun) -> Result<String, String> {
    let mut failures: Vec<String> = Vec::new();
    let tag = match which {
        CornerWhich::S11a => "S11A",
        CornerWhich::S11b => "S11B",
        CornerWhich::S12 => "S12",
    };
    let (n, minor, major) = a.report.pair_counts();
    let repeatable = |failures: &mut Vec<String>, label: &str| {
        if a.digest != b.digest {
            failures.push(format!(
                "{tag}-{label} Repeatable: digests {:#018x} vs {:#018x}",
                a.digest, b.digest
            ));
        }
    };
    let no_contact = |failures: &mut Vec<String>, label: &str| {
        if let Some(c) = &a.contact {
            failures.push(format!("{tag}-{label} NoContact: {c}"));
        }
        if a.non_finite {
            failures.push(format!("{tag}-{label} NoContact: a non-finite state"));
        }
    };
    let no_avoiding = |failures: &mut Vec<String>, label: &str| {
        if !a.avoid_entries.is_empty() {
            failures.push(format!(
                "{tag}-{label} NoAvoiding: {}",
                a.avoid_entries.join(", ")
            ));
        }
    };
    match which {
        CornerWhich::S11a => {
            if !a.q_true.is_some_and(|(_, _, holds)| holds) {
                failures.push(format!("S11A-P1 QAtSx: Q does not hold ({:?})", a.q_true));
            }
            if a.lead_room_ticks == 0 {
                failures
                    .push("S11A-P2 RoomObligationActive: the lead held no obligation".to_string());
            }
            if a.min_sep_in_corner < spec::CORNER_MIN_SEP_M {
                failures.push(format!(
                    "S11A-P3 Separation: {:.3} m < {} m",
                    a.min_sep_in_corner,
                    spec::CORNER_MIN_SEP_M
                ));
            }
            no_contact(&mut failures, "P4");
            no_avoiding(&mut failures, "P5");
            repeatable(&mut failures, "P6");
        }
        CornerWhich::S11b => {
            if a.lead_room_ticks != 0 {
                failures.push(format!(
                    "S11B-P1 NoRoomObligation: {} obligation ticks",
                    a.lead_room_ticks
                ));
            }
            no_contact(&mut failures, "P2");
            no_avoiding(&mut failures, "P3");
            repeatable(&mut failures, "P4");
        }
        CornerWhich::S12 => {
            if a.non_finite {
                failures.push("S12-P1 NoNaN: a non-finite state".to_string());
            }
            if major != 0 {
                failures.push(format!(
                    "S12-P2 NoMajorIncident: {major} major of {n} incidents ({minor} minor)"
                ));
            }
            if !a.finished_within_limits {
                failures.push(
                    "S12-P3 FinishWithinLimits: a car stayed off the limits for 60 s after the corner"
                        .to_string(),
                );
            }
            repeatable(&mut failures, "P4");
        }
    }
    let summary = format!(
        "incidents (pair, minor, major) {:?}; lead room obligation ticks {}; min sep in the corner {:.3} m; Q {:?}; attacker counters {}",
        a.report.pair_counts(),
        a.lead_room_ticks,
        a.min_sep_in_corner,
        a.q_true,
        a.attacker_summary
    );
    if failures.is_empty() {
        Ok(summary)
    } else {
        Err(format!("{}; ({summary})", failures.join("; ")))
    }
}

fn run_corner(fx: &CornerFixture, which: CornerWhich) {
    if release_check_only() {
        let geo = corner_geometry();
        let (mut world, plan) = corner_world(fx, &geo);
        let mut hash = FNV_OFFSET;
        match paced_lap(&mut world, &plan, &mut hash) {
            Ok(note) => {
                eprintln!("{} VALID: {note}", fx.name);
                return;
            }
            Err(why) => invalid(fx.name, &why),
        }
    }
    let a = corner_run(fx);
    if let Some(why) = &a.invalid {
        invalid(fx.name, why);
    }
    let b = corner_run(fx);
    let result = corner_verdict(which, &a, &b);
    let line = match &result {
        Ok(s) => format!("PASS: {s}"),
        Err(e) => format!("FAIL: {e}"),
    };
    if std::env::var_os("P5_WRITE_EVIDENCE").is_some() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/phase5-p5b");
        std::fs::create_dir_all(&dir).expect("evidence dir");
        let mut text = a.log.clone();
        writeln!(text, "verdict: {line}").unwrap();
        std::fs::write(dir.join(format!("{}.log", fx.name)), text).expect("write log");
    }
    eprintln!("{} {line}", fx.name);
    assert!(result.is_ok(), "{line}");
}

#[test]
#[ignore = "preregistered S-11a (A+B+R, defender room, r = 0): run once explicitly"]
fn s11a_defender_room() {
    run_corner(&spec::S11A, CornerWhich::S11a);
}

#[test]
#[ignore = "preregistered S-11b (A+B+R, negative, not qualified): run once explicitly"]
fn s11b_not_qualified() {
    run_corner(&spec::S11B, CornerWhich::S11b);
}

#[test]
#[ignore = "preregistered S-12 (A+B+R, high risk r = 1): run once explicitly"]
fn s12_high_risk() {
    run_corner(&spec::S12, CornerWhich::S12);
}

/// The corner of the corner fixtures is well formed (a cheap check that runs in the regular
/// workspace; it is not a verdict).
#[test]
fn the_corner_of_the_corner_fixtures_is_well_formed() {
    let geo = corner_geometry();
    let track = aoyama();
    let ahead = track.signed_delta_s(geo.s_b, geo.s_exit);
    assert!(
        ahead > 0.0 && ahead < 2500.0,
        "exit {ahead} m after the braking point"
    );
    assert!(geo.inside == 1.0 || geo.inside == -1.0);
    let from_sf = track.signed_delta_s(track.start_finish_s(), geo.s_b);
    assert!(from_sf >= spec::CORNER_MIN_FROM_SF_M, "{from_sf}");
}

// ---------------------------------------------------------------------------------------
// Duel fixtures S-13 and S-13b (scripted start, see spec.rs)
// ---------------------------------------------------------------------------------------

struct DuelRun {
    /// The release preconditions failed (INVALID: the harness, not the design).
    invalid: Option<String>,
    digest: u64,
    log: String,
    non_finite: bool,
    contact: Option<String>,
    /// Braking starts `(tick, station)` of the lead and of the attacker.
    lead_brake: Option<(u64, f64)>,
    attacker_brake: Option<(u64, f64)>,
    /// Bumper gap at the lead's braking start.
    gap_at_lead_brake: Option<f64>,
    report: IncidentReport,
    /// S-13b: the tick the scripted braking began and the tick the anomaly latch rose.
    scripted_from: Option<u64>,
    anomaly_at: Option<u64>,
    attacker_summary: String,
}

/// The duel fixtures' world at the start of the paced lap and the plan of its release: both cars in
/// the reference lane, the lead at `s_b - CORNER_APPROACH_M`, the attacker behind it by
/// `DUEL_GAP_M` (bumper).
fn duel_world(fx: &spec::DuelFixture, geo: &CornerGeometry) -> (World, StartPlan) {
    let mut world = World::new(aoyama());
    // The GT-style commit fixtures run with the commit on (the race default pauses it).
    world.set_attack_commits_enabled(true);
    world.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    let race = Rng::from_seed(fx.seed);
    let params = sim_core::variants::variant_params(0);
    let length = params.dimensions.length;
    let s_l = world.track().wrap_s(geo.s_b - spec::CORNER_APPROACH_M);
    let s_a = world.track().wrap_s(s_l - (length + spec::DUEL_GAP_M));
    let ts = {
        let traj = world.racing_line().unwrap().trajectory();
        [traj.t_at(s_l), traj.t_at(s_a)]
    };
    let lead_car = spec::LEAD;
    let attacker_car = CarSpec {
        name: "attacker",
        s_from_sf_m: 0.0,
        skill: (spec::DUEL_ATTACKER_PACE, 1.0, 1.0),
        aggression: spec::DUEL_ATTACKER_RISK,
        overtaking_skill: 1.0,
        risk_tolerance: spec::DUEL_ATTACKER_RISK,
    };
    for (i, (car, s)) in [(&lead_car, s_l), (&attacker_car, s_a)]
        .into_iter()
        .enumerate()
    {
        let id = world
            .spawn_with_driver_rolling(
                sim_core::variants::variant_params(0),
                s,
                ts[i],
                model_of(car),
                sim_core::rng::driver_rng(&race, VehicleId(i)),
                pace_target(&world, s),
            )
            .expect("spawn");
        assert_eq!(id, VehicleId(i));
    }
    let plan = StartPlan {
        ds_target: length + spec::DUEL_GAP_M,
        attacker_lane: 0.0,
        need_pressure: true,
        hold_gap_m: 0.0,
        gains: DUEL_GAINS,
    };
    (world, plan)
}

fn duel_run(fx: &spec::DuelFixture) -> DuelRun {
    let geo = corner_geometry();
    let (mut world, plan) = duel_world(fx, &geo);
    let length = sim_core::variants::variant_params(0).dimensions.length;
    let mut hash = FNV_OFFSET;
    let release = paced_lap(&mut world, &plan, &mut hash);
    let mut log = String::new();
    writeln!(
        log,
        "fixture {} seed {:#x} corner s_b {:.1} s_exit {:.1} lead brakes early {}",
        fx.name, fx.seed, geo.s_b, geo.s_exit, fx.lead_brakes_early
    )
    .unwrap();
    let mut r = DuelRun {
        invalid: None,
        digest: 0,
        log: String::new(),
        non_finite: false,
        contact: None,
        lead_brake: None,
        attacker_brake: None,
        gap_at_lead_brake: None,
        report: IncidentReport::default(),
        scripted_from: None,
        anomaly_at: None,
        attacker_summary: String::new(),
    };
    match &release {
        Ok(note) => writeln!(log, "{note}").unwrap(),
        Err(why) => {
            writeln!(log, "INVALID: {why}").unwrap();
            r.invalid = Some(why.clone());
            r.log = log;
            return r;
        }
    }
    let mut tracker = IncidentTracker::new(2);
    let max_ticks = (spec::CORNER_MAX_S * 60.0) as u64;
    let mut onsets0 = 0u32;
    for _ in 0..max_ticks {
        let tick = world.sim_tick();
        // S-13b: the harness writes the lead's controls from one second before its braking point.
        let lead_s = world.vehicles()[LEAD_ID].coord.s;
        let lead_v = world.vehicles()[LEAD_ID].vehicle.state().forward_speed();
        if fx.lead_brakes_early
            && r.scripted_from.is_none()
            && world.track().signed_delta_s(lead_s, geo.s_b) <= lead_v * spec::DUEL_EARLY_BRAKE_S
        {
            r.scripted_from = Some(tick);
            onsets0 = world
                .driver(VehicleId(ATTACKER_ID))
                .expect("attacker")
                .predictive_status()
                .anomaly_onsets;
            writeln!(
                log,
                "tick {tick}: the lead's controls are scripted to brake fully"
            )
            .unwrap();
        }
        let overrides: Vec<Option<sim_core::ControlInput>> = if r.scripted_from.is_some() {
            vec![
                Some(sim_core::ControlInput {
                    steer: 0.0,
                    throttle: 0.0,
                    brake: 1.0,
                    clutch: 0.0,
                    gear: world.vehicles()[LEAD_ID].vehicle.state().gear.max(1),
                    drs: false,
                }),
                None,
            ]
        } else {
            vec![None, None]
        };
        world.step_sim_tick_with_overrides(&overrides);
        fold_trace(&world, &mut hash);
        if world.vehicles().iter().any(|e| !finite_car(e)) {
            r.non_finite = true;
            break;
        }
        let track = world.track();
        let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
        let sep = axis_gap(&obbs[LEAD_ID], &obbs[ATTACKER_ID]);
        let lead = &world.vehicles()[LEAD_ID];
        let att = &world.vehicles()[ATTACKER_ID];
        if sep <= 0.0 && r.contact.is_none() {
            r.contact = Some(format!("tick {tick}: the two cars overlap"));
        }
        let contacts: Vec<ContactTick> = if sep <= 0.0 {
            vec![ContactTick {
                a: LEAD_ID,
                b: ATTACKER_ID,
                engaged: Some((ATTACKER_ID, 0)),
                excluded: false,
                pair_following: true,
            }]
        } else {
            Vec::new()
        };
        let off = [
            !track.is_within_limits(lead.coord),
            !track.is_within_limits(att.coord),
        ];
        tracker.tick(tick, &contacts, &off, &mut |i| {
            let e = &world.vehicles()[i];
            (heading_error(track, e), wheel_beyond(track, e))
        });
        // Braking starts: the first tick with the brake pedal on, from 120 m before s_b.
        for (car, e) in [(LEAD_ID, lead), (ATTACKER_ID, att)] {
            let near =
                track.signed_delta_s(geo.s_b - spec::BRAKE_SEARCH_BEFORE_M, e.coord.s) >= 0.0;
            let braking = !(car == LEAD_ID && r.scripted_from.is_some())
                && world
                    .driver(VehicleId(car))
                    .is_some_and(|d| d.last_input().brake > spec::BRAKE_ON);
            let slot = if car == LEAD_ID {
                &mut r.lead_brake
            } else {
                &mut r.attacker_brake
            };
            if near && braking && slot.is_none() {
                *slot = Some((tick, e.coord.s));
                if car == LEAD_ID {
                    let ds = track.signed_delta_s(att.coord.s, lead.coord.s);
                    r.gap_at_lead_brake = Some(ds - length);
                }
                writeln!(
                    log,
                    "tick {tick}: car {car} starts braking at s {:.1}",
                    e.coord.s
                )
                .unwrap();
            }
        }
        if let Some(t0) = r.scripted_from {
            let n = world
                .driver(VehicleId(ATTACKER_ID))
                .expect("attacker")
                .predictive_status()
                .anomaly_onsets;
            if r.anomaly_at.is_none() && n > onsets0 {
                r.anomaly_at = Some(tick);
                writeln!(
                    log,
                    "tick {tick}: the attacker latches an anomaly ({} ticks after)",
                    tick - t0
                )
                .unwrap();
            }
        }
        if tick % 60 == 0 {
            writeln!(
                log,
                "tick {tick:5}: lead[s={:7.1} v={:5.1}] attacker[s={:7.1} t={:+5.2} v={:5.1}] sep {sep:.2}",
                lead.coord.s,
                lead.vehicle.state().forward_speed(),
                att.coord.s,
                att.coord.t,
                att.vehicle.state().forward_speed()
            )
            .unwrap();
        }
        let done = match r.scripted_from {
            Some(t0) => tick - t0 >= (spec::DUEL_EARLY_RUN_S * 60.0) as u64,
            None => track.signed_delta_s(geo.s_exit, att.coord.s) >= spec::CORNER_RUN_ON_M,
        };
        if done {
            break;
        }
    }
    r.report = tracker.finish(world.sim_tick());
    r.attacker_summary = format!(
        "{:?}",
        world
            .driver(VehicleId(ATTACKER_ID))
            .expect("attacker")
            .engagement_status()
            .counters
    );
    writeln!(log, "attacker engagement counters: {}", r.attacker_summary).unwrap();
    for (k, inc) in r.report.incidents.iter().enumerate() {
        writeln!(
            log,
            "incident {k}: ticks {}..{} {}",
            inc.start,
            inc.last,
            if inc.is_major() { "MAJOR" } else { "minor" }
        )
        .unwrap();
    }
    writeln!(
        log,
        "lead braking {:?}, attacker braking {:?}, bumper gap at the lead's braking start {:?}",
        r.lead_brake, r.attacker_brake, r.gap_at_lead_brake
    )
    .unwrap();
    writeln!(log, "digest {hash:#018x}").unwrap();
    r.digest = hash;
    r.log = log;
    r
}

fn duel_verdict(fx: &spec::DuelFixture, a: &DuelRun, b: &DuelRun) -> Result<String, String> {
    let mut failures: Vec<String> = Vec::new();
    let tag = if fx.lead_brakes_early { "S13B" } else { "S13" };
    let (n, minor, major) = a.report.pair_counts();
    if a.digest != b.digest {
        failures.push(format!(
            "{tag} Repeatable: digests {:#018x} vs {:#018x}",
            a.digest, b.digest
        ));
    }
    if a.non_finite {
        failures.push(format!("{tag} NoNaN: a non-finite state"));
    }
    if fx.lead_brakes_early {
        match (a.scripted_from, a.anomaly_at) {
            (Some(t0), Some(t1)) => {
                let limit = (spec::DUEL_ANOMALY_S * 60.0).round() as u64;
                let delay = spec::DUEL_PERCEPTION_DELAY_TICKS;
                if (t1 - t0).saturating_sub(delay) > limit {
                    failures.push(format!(
                        "S13B-P1 AnomalyDetected: {} ticks after the scripted braking (delay {delay} + limit {limit})",
                        t1 - t0
                    ));
                }
            }
            (Some(_), None) => {
                failures.push("S13B-P1 AnomalyDetected: no anomaly latched".to_string())
            }
            (None, _) => {
                failures.push("S13B-P1 AnomalyDetected: the script never began".to_string())
            }
        }
        if let Some(c) = &a.contact {
            failures.push(format!("S13B-P2 NoContact: {c}"));
        }
    } else {
        match a.gap_at_lead_brake {
            Some(g) if g <= spec::DUEL_MAX_GAP_AT_BRAKE_M => {}
            other => failures.push(format!(
                "S13-P1 GapAtLeadBraking: {other:?} (at most {} m)",
                spec::DUEL_MAX_GAP_AT_BRAKE_M
            )),
        }
        match (a.lead_brake, a.attacker_brake) {
            (Some((_, sl)), Some((_, sa))) => {
                // `signed_delta_s` of the two braking stations.
                let track = aoyama();
                let later = track.signed_delta_s(sl, sa);
                if later < spec::DUEL_LATE_M {
                    failures.push(format!(
                        "S13-P2 LateBraking: the attacker brakes {later:.2} m after the lead (needs {} m)",
                        spec::DUEL_LATE_M
                    ));
                }
            }
            other => failures.push(format!("S13-P2 LateBraking: braking starts {other:?}")),
        }
        if major != 0 {
            failures.push(format!(
                "S13-P3 NoMajorIncident: {major} major of {n} incidents ({minor} minor)"
            ));
        }
    }
    let summary = format!(
        "lead braking {:?}, attacker braking {:?}, gap at the lead's braking {:?}, incidents (pair, minor, major) {:?}, scripted from {:?}, anomaly at {:?}; attacker counters {}",
        a.lead_brake,
        a.attacker_brake,
        a.gap_at_lead_brake,
        a.report.pair_counts(),
        a.scripted_from,
        a.anomaly_at,
        a.attacker_summary
    );
    if failures.is_empty() {
        Ok(summary)
    } else {
        Err(format!("{}; ({summary})", failures.join("; ")))
    }
}

fn run_duel(fx: &spec::DuelFixture) {
    if release_check_only() {
        let geo = corner_geometry();
        let (mut world, plan) = duel_world(fx, &geo);
        let mut hash = FNV_OFFSET;
        match paced_lap(&mut world, &plan, &mut hash) {
            Ok(note) => {
                eprintln!("{} VALID: {note}", fx.name);
                return;
            }
            Err(why) => invalid(fx.name, &why),
        }
    }
    let a = duel_run(fx);
    if let Some(why) = &a.invalid {
        invalid(fx.name, why);
    }
    let b = duel_run(fx);
    let result = duel_verdict(fx, &a, &b);
    let line = match &result {
        Ok(s) => format!("PASS: {s}"),
        Err(e) => format!("FAIL: {e}"),
    };
    if std::env::var_os("P5_WRITE_EVIDENCE").is_some() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/phase5-p5b");
        std::fs::create_dir_all(&dir).expect("evidence dir");
        let mut text = a.log.clone();
        writeln!(text, "verdict: {line}").unwrap();
        std::fs::write(dir.join(format!("{}.log", fx.name)), text).expect("write log");
    }
    eprintln!("{} {line}", fx.name);
    assert!(result.is_ok(), "{line}");
}

#[test]
#[ignore = "preregistered S-13 (GT-style braking duel): run once explicitly"]
fn s13_braking_duel() {
    run_duel(&spec::S13);
}

#[test]
#[ignore = "preregistered S-13b (GT-style negative, the lead brakes early): run once explicitly"]
fn s13b_lead_brakes_early() {
    run_duel(&spec::S13B);
}

// ---------------------------------------------------------------------------------------
// The paced-lap harness (GT Amendment 1 (3)): S-11a, S-11b, S-13, S-13b
// ---------------------------------------------------------------------------------------

/// The paced speed at the station `s` [m/s]: `PACED_SPEED_FRAC` of the lowest reference speed the
/// car can reach from here while braking at `PACED_DECEL_MPS2` (the profile ahead, smoothed so
/// the pacing never outruns the corners; a constant pace at the lap's lowest speed would be
/// "anomalously slow" to the drivers' lead model and keep them in Avoidance).
fn pace_target(world: &World, s: f64) -> f64 {
    let prof = world.racing_line().expect("racing line").speed_profile();
    let track = world.track();
    let mut best = f64::INFINITY;
    let mut d = 0.0;
    while d <= spec::PACED_HORIZON_M {
        let v = prof.v_at(track.wrap_s(s + d));
        best = best.min((v * v + 2.0 * spec::PACED_DECEL_MPS2 * d).sqrt());
        d += PROFILE_STEP_M;
    }
    spec::PACED_SPEED_FRAC * best
}

/// Where the paced lap ends and what the cars must look like there.
#[derive(Clone, Copy, Debug)]
struct StartPlan {
    /// Centre gap from the attacker to the lead at the release [m].
    ds_target: f64,
    /// The attacker's lateral offset from the reference line [m] (the lead is on the line).
    attacker_lane: f64,
    /// The attacker must be in Pressure on the lead at the release (S-13, S-13b).
    need_pressure: bool,
    /// Extra centre gap held behind the lead on the lap and closed on its last stretch (the corner
    /// fixtures release with the cars overlapping: they cannot run so for a lap) [m].
    hold_gap_m: f64,
    /// The attacker's gap loop and the lead's last stretch.
    gains: GapGains,
}

/// The attacker's gap loop of a paced lap.
#[derive(Clone, Copy, Debug)]
struct GapGains {
    /// Proportional gain [m/s per m].
    kp: f64,
    /// Integral gain [m/s per m s].
    ki: f64,
    /// Feed-forward time of the lead's acceleration [s].
    accel_ff_s: f64,
    /// The lead holds its speed on the last `PACED_CRUISE_M` (a steady state at the release).
    cruise: bool,
}

/// The duel fixtures' gap loop.
const DUEL_GAINS: GapGains = GapGains {
    kp: 0.3,
    ki: 0.05,
    accel_ff_s: 1.6,
    cruise: false,
};
/// The corner fixtures' gap loop (they close a held gap on the last stretch).
const CORNER_GAINS: GapGains = GapGains {
    kp: 0.45,
    ki: 0.05,
    accel_ff_s: 0.0,
    cruise: true,
};

/// Harness-side controller state of one paced car.
#[derive(Clone, Copy, Debug)]
struct Paced {
    speed_int: f64,
    gap_int: f64,
    gear: i8,
}

/// The controls of a paced car: lane keeping on the reference trajectory shifted by `lane_off`
/// (Stanley with the curvature feed-forward and a yaw-rate damping, the heading gain scaled with the
/// speed), a PI on the speed `v_cmd`, and a gear by the engine speed. Written by the harness, never
/// by a driver. `cross_gain` is the cross-track gain [1/s].
fn paced_control(
    world: &World,
    i: usize,
    v_cmd: f64,
    lane_off: f64,
    cross_gain: f64,
    st: &mut Paced,
) -> sim_core::ControlInput {
    let e = &world.vehicles()[i];
    let state = e.vehicle.state();
    let params = e.vehicle.params();
    let track = world.track();
    let traj = world.racing_line().expect("racing line").trajectory();
    let v = state.forward_speed();
    let s_here = track.wrap_s(e.coord.s);
    let tangent = track.frame_at(s_here).tangent;
    let track_yaw = (-tangent.z).datan2(tangent.x);
    let path_yaw = track_yaw + traj.heading_offset_at(s_here);
    let psi = {
        let d = path_yaw - state.yaw();
        d.dsin().datan2(d.dcos())
    };
    let e_t = traj.t_at(s_here) + lane_off - e.coord.t;
    let kappa = traj.curvature_at(s_here);
    // The heading loop gain is scaled with the speed (a heading rate of `v delta / L`): a gain that
    // is fixed in `delta` is unstable at 55 m/s.
    let k_head =
        (PACED_HEAD_GAIN * params.dimensions.wheelbase / (v.max(0.0) + 1.0)).clamp(0.05, 1.0);
    let track_err = psi + (cross_gain * e_t / (v.max(0.0) + 3.0)).datan();
    let delta = kappa * params.dimensions.wheelbase
        + k_head * (track_err - PACED_YAW_DAMP_S * (state.angular_velocity.y - v * kappa));
    let steer = (-delta / params.steering.max_steer_angle).clamp(-1.0, 1.0);
    // Speed PI.
    let err = v_cmd - v;
    st.speed_int = (st.speed_int + err * SIM_DT_S).clamp(-8.0, 8.0);
    let u = PACED_SPEED_KP * err + PACED_SPEED_KI * st.speed_int;
    let (throttle, brake) = if u >= 0.0 {
        (u.clamp(0.0, 1.0), 0.0)
    } else {
        (0.0, (-u).clamp(0.0, 1.0))
    };
    // Gear by the engine speed (up above 85 % of the limiter, down below 60 % of it one gear down).
    let ratios = &params.drivetrain.gear_ratios;
    let radius = params.tyre.rear.radius;
    let rpm = |g: i8| {
        v.max(0.0) / radius
            * ratios[(g as usize - 1).min(ratios.len() - 1)]
            * params.drivetrain.final_drive
            * 60.0
            / (2.0 * std::f64::consts::PI)
    };
    let limiter = params.engine.limiter_rpm;
    if st.gear < ratios.len() as i8 && rpm(st.gear) > 0.85 * limiter {
        st.gear += 1;
    } else if st.gear > 1 && rpm(st.gear - 1) < 0.60 * limiter {
        st.gear -= 1;
    }
    sim_core::ControlInput {
        steer,
        throttle,
        brake,
        clutch: 0.0,
        gear: st.gear,
        drs: false,
    }
}

const SIM_DT_S: f64 = 1.0 / 60.0;
/// Heading loop gain of the paced cars [1/s] (a heading rate of `gain` per radian of error).
const PACED_HEAD_GAIN: f64 = 18.0;
/// Yaw-rate damping time of the paced cars' steering [s].
const PACED_YAW_DAMP_S: f64 = 0.1;
/// Cross-track gain of the lead [1/s].
const PACED_CROSS_LEAD: f64 = 0.8;
/// Cross-track gain of the attacker [1/s] on the last stretch of the lap, where it must leave and
/// return to its lane quickly (on the rest of the lap it has the lead's gain: the high gain is
/// unstable in the chicanes).
const PACED_CROSS_ATTACKER: f64 = 3.2;
/// The last stretch of the lap [m].
const PACED_CROSS_FAST_M: f64 = 300.0;
/// Speed PI gains of the paced cars (throttle per m/s, throttle per m).
const PACED_SPEED_KP: f64 = 0.20;
const PACED_SPEED_KI: f64 = 0.06;
/// The hand-over (S-13, S-13b): the attacker leaves the lane by this much [m] ...
const HANDOVER_OFFSET_M: f64 = 3.0;
/// ... between this and this distance before the end of the lap [m] (so that the drivers' view of
/// the pair is dropped and rebuilt, and the Pressure phase is entered shortly before the release) ...
const HANDOVER_OUT_FROM_M: f64 = 1100.0;
const HANDOVER_OUT_TO_M: f64 = 1000.0;
/// ... and returns to it between these distances before the release [m].
const HANDOVER_IN_FROM_M: f64 = 75.0;
const HANDOVER_IN_TO_M: f64 = 15.0;

/// One paced lap: for a full lap of the lead the harness alone commands both cars (the drivers run
/// and perceive; their outputs are discarded), then reports whether the release preconditions
/// hold. `Err` is INVALID: the harness, not the design, failed.
fn paced_lap(world: &mut World, plan: &StartPlan, hash: &mut u64) -> Result<String, String> {
    if !plan.need_pressure {
        return paced_lap_with_controls(world, plan, hash);
    }
    // The harness drives both cars up to release. Let Pressure form, but prevent an
    // attack from committing to a lateral path that the harness cannot execute.
    let attacker = VehicleId(ATTACKER_ID);
    let driver = world.driver_mut_for_tests(attacker).expect("attacker");
    let was_enabled = driver.attack_commits_enabled();
    driver.pause_attack_commits_for_tests(true);
    let result = paced_lap_with_controls(world, plan, hash);
    world
        .driver_mut_for_tests(attacker)
        .expect("attacker")
        .pause_attack_commits_for_tests(!was_enabled);
    result
}

fn paced_lap_with_controls(
    world: &mut World,
    plan: &StartPlan,
    hash: &mut u64,
) -> Result<String, String> {
    let lap = world.track().length();
    let max_ticks = (2.0 * lap / spec::PACED_SPEED_FRAC / 30.0 * 60.0) as u64;
    let fresh = Paced {
        speed_int: 0.0,
        gap_int: 0.0,
        gear: 2,
    };
    let mut cars = [fresh, fresh];
    let mut progress = 0.0;
    let mut a_lead_f = 0.0f64;
    let mut cruise: Option<f64> = None;
    let mut prev_v_lead = world.vehicles()[LEAD_ID].vehicle.state().forward_speed();
    let mut prev_s = world.vehicles()[LEAD_ID].coord.s;
    for tick in 0..max_ticks {
        let ds = world.track().signed_delta_s(
            world.vehicles()[ATTACKER_ID].coord.s,
            world.vehicles()[LEAD_ID].coord.s,
        );
        let to_end = lap - progress;
        // The gap target: held `hold_gap_m` beyond the release gap and closed on the last stretch
        // (the closing speed is fed forward).
        let range = spec::PACED_CLOSE_FROM_M - spec::PACED_CLOSE_TO_M;
        let u = ((spec::PACED_CLOSE_FROM_M - to_end) / range).clamp(0.0, 1.0);
        let target = plan.ds_target + plan.hold_gap_m * (1.0 - u * u * (3.0 - 2.0 * u));
        let closing = plan.hold_gap_m
            * 6.0
            * u
            * (1.0 - u)
            * world.vehicles()[LEAD_ID].vehicle.state().forward_speed()
            / range;
        // The lane: the attacker's own lane is taken before the closing starts.
        let w_lane = ((spec::PACED_LANE_FROM_M - to_end)
            / (spec::PACED_LANE_FROM_M - spec::PACED_LANE_TO_M))
            .clamp(0.0, 1.0);
        let e = ds - target;
        // Integrates only near the target (anti-windup: a car at its power limit cannot close a gap).
        let gint_max = if plan.gains.cruise { 12.0 } else { 40.0 };
        if e.abs() < 3.0 || !plan.gains.cruise {
            cars[ATTACKER_ID].gap_int =
                (cars[ATTACKER_ID].gap_int + e * SIM_DT_S).clamp(-gint_max, gint_max);
        }
        // On the last stretch the lead holds the speed it has reached (a steady state at the
        // release: no acceleration for the attacker's speed loop to lag behind).
        let mut v_lead_cmd = pace_target(world, world.vehicles()[LEAD_ID].coord.s);
        if plan.gains.cruise && to_end < spec::PACED_CRUISE_M {
            let hold = *cruise.get_or_insert(v_lead_cmd);
            v_lead_cmd = v_lead_cmd.min(hold);
        }
        // The attacker follows the lead's actual speed, the lead's acceleration (the speed loop's
        // lag) and a gap correction, never above its own pacing speed plus a margin.
        let v_lead = world.vehicles()[LEAD_ID].vehicle.state().forward_speed();
        a_lead_f += (((v_lead - prev_v_lead) / SIM_DT_S) - a_lead_f) * (SIM_DT_S / 0.5);
        prev_v_lead = v_lead;
        let v_att = (v_lead
            + closing
            + (plan.gains.accel_ff_s * a_lead_f).clamp(-1.0, 2.0)
            + (plan.gains.kp * e + plan.gains.ki * cars[ATTACKER_ID].gap_int).clamp(-6.0, 6.0))
        .min(pace_target(world, world.vehicles()[ATTACKER_ID].coord.s) + 6.0);
        // The hand-over: out of the lead's path for a while, back in just before the release.
        let handover = if plan.need_pressure {
            let w_in = ((to_end - HANDOVER_IN_TO_M) / (HANDOVER_IN_FROM_M - HANDOVER_IN_TO_M))
                .clamp(0.0, 1.0);
            let w_out = ((HANDOVER_OUT_FROM_M - to_end)
                / (HANDOVER_OUT_FROM_M - HANDOVER_OUT_TO_M))
                .clamp(0.0, 1.0);
            HANDOVER_OFFSET_M * w_in.min(w_out)
        } else {
            0.0
        };
        let lead_cmd = paced_control(
            world,
            LEAD_ID,
            v_lead_cmd,
            0.0,
            PACED_CROSS_LEAD,
            &mut cars[LEAD_ID],
        );
        let att_cmd = paced_control(
            world,
            ATTACKER_ID,
            v_att,
            plan.attacker_lane * w_lane + handover,
            if to_end < PACED_CROSS_FAST_M {
                PACED_CROSS_ATTACKER
            } else {
                PACED_CROSS_LEAD
            },
            &mut cars[ATTACKER_ID],
        );
        world.step_sim_tick_with_commands(&[Some(lead_cmd), Some(att_cmd)]);
        fold_trace(world, hash);
        if world.vehicles().iter().any(|e| !finite_car(e)) {
            return Err(format!("tick {tick}: a non-finite state on the paced lap"));
        }
        if tick > 600 {
            let traj = world.racing_line().expect("racing line").trajectory();
            for (k, e) in world.vehicles().iter().enumerate().take(2) {
                let err = e.coord.t - (traj.t_at(e.coord.s) + 0.0);
                let err = if k == ATTACKER_ID {
                    err.abs().min((err - plan.attacker_lane).abs())
                } else {
                    err
                };
                if err.abs() > 8.0 {
                    return Err(format!(
                        "tick {tick}: car {k} left its lane on the paced lap (s {:.0}, lane error {err:+.1} m, speed {:.1} m/s)",
                        e.coord.s,
                        e.vehicle.state().forward_speed()
                    ));
                }
            }
        }
        let obbs: Vec<Obb> = world.vehicles().iter().map(Obb::of).collect();
        if axis_gap(&obbs[LEAD_ID], &obbs[ATTACKER_ID]) <= 0.0 {
            let (a, l) = (&world.vehicles()[ATTACKER_ID], &world.vehicles()[LEAD_ID]);
            return Err(format!(
                "tick {tick}: the cars touch on the paced lap (lead s {:.0} t {:+.2}, attacker s {:.0} t {:+.2}, speeds {:.1} / {:.1} m/s)",
                l.coord.s,
                l.coord.t,
                a.coord.s,
                a.coord.t,
                l.vehicle.state().forward_speed(),
                a.vehicle.state().forward_speed()
            ));
        }
        let s = world.vehicles()[LEAD_ID].coord.s;
        progress += world.track().signed_delta_s(prev_s, s);
        prev_s = s;
        if progress >= lap {
            return release_preconditions(world, plan, tick);
        }
    }
    let e = &world.vehicles()[LEAD_ID];
    Err(format!(
        "the paced lap did not finish in {max_ticks} ticks (lead at s {:.0}, progress {progress:.0} of {lap:.0} m, speed {:.1} m/s, t {:+.2}, target speed {:.1})",
        e.coord.s,
        e.vehicle.state().forward_speed(),
        e.coord.t,
        pace_target(world, e.coord.s)
    ))
}

/// The preconditions at the release (GT Amendment 1 (3)).
fn release_preconditions(world: &World, plan: &StartPlan, tick: u64) -> Result<String, String> {
    let track = world.track();
    let lead = &world.vehicles()[LEAD_ID];
    let att = &world.vehicles()[ATTACKER_ID];
    let traj = world.racing_line().expect("racing line").trajectory();
    let ds = track.signed_delta_s(att.coord.s, lead.coord.s);
    let dv = att.vehicle.state().forward_speed() - lead.vehicle.state().forward_speed();
    let dt_lead = lead.coord.t - traj.t_at(lead.coord.s);
    let dt_att = att.coord.t - (traj.t_at(att.coord.s) + plan.attacker_lane);
    let phase = world
        .driver(VehicleId(ATTACKER_ID))
        .and_then(|d| d.engagement())
        .map(|b| (b.phase, b.opponent));
    let mut failures: Vec<String> = Vec::new();
    if (ds - plan.ds_target).abs() > spec::RELEASE_DS_M {
        failures.push(format!(
            "gap {ds:.2} m against the target {:.2} m",
            plan.ds_target
        ));
    }
    if dv.abs() > spec::RELEASE_DV_MPS {
        failures.push(format!("speed difference {dv:.2} m/s"));
    }
    if dt_lead.abs() > spec::RELEASE_DT_M || dt_att.abs() > spec::RELEASE_DT_M {
        failures.push(format!("lane errors {dt_lead:.2} / {dt_att:.2} m"));
    }
    if plan.need_pressure
        && !matches!(phase, Some((EngagementPhase::Pressure, o)) if o as usize == LEAD_ID)
    {
        failures.push(format!(
            "the attacker is not in Pressure on the lead ({phase:?})"
        ));
    }
    let drv = world.driver(VehicleId(ATTACKER_ID)).expect("attacker");
    let entered = world
        .driver(VehicleId(ATTACKER_ID))
        .and_then(|d| d.engagement())
        .map(|b| b.phase_entered_at);
    let note = format!(
        "release at tick {tick} (phase entered at {entered:?}): gap {ds:.2} m (target {:.2}), speed difference {dv:.2} m/s, lane errors {dt_lead:.2}/{dt_att:.2} m, attacker phase {phase:?}, mode {:?}, held-up fraction {:?}, (v_free, v_gap) {:?}, speed {:.2} m/s",
        plan.ds_target,
        drv.intent().mode,
        drv.engagement_status().held_up_fraction,
        drv.gap_speeds(),
        lead.vehicle.state().forward_speed()
    );
    if failures.is_empty() {
        Ok(note)
    } else {
        Err(format!("{}; ({note})", failures.join("; ")))
    }
}

/// Reports INVALID (the harness failed: fix it and re-run) distinctly from a failure.
fn invalid(name: &str, why: &str) -> ! {
    eprintln!("{name} INVALID: {why}");
    panic!("INVALID: {name}: {why}");
}

fn release_check_only() -> bool {
    std::env::var_os("P5_RELEASE_CHECK_ONLY").is_some()
}

/// The paced-lap harness meets the release preconditions (gap, speed difference, lane; the
/// attacker in Pressure for the duel) for all four fixtures that use it: a harness check, not a
/// verdict. A failure here is an INVALID harness, to be fixed.
#[test]
fn the_paced_lap_harness_meets_the_release_preconditions() {
    let geo = corner_geometry();
    let mut plans: Vec<(&str, World, StartPlan)> = Vec::new();
    for fx in [&spec::S11A, &spec::S11B] {
        let (world, plan) = corner_world(fx, &geo);
        plans.push((fx.name, world, plan));
    }
    for fx in [&spec::S13, &spec::S13B] {
        let (world, plan) = duel_world(fx, &geo);
        plans.push((fx.name, world, plan));
    }
    let mut invalid_plans: Vec<&str> = Vec::new();
    for (name, mut world, plan) in plans {
        let mut hash = FNV_OFFSET;
        match paced_lap(&mut world, &plan, &mut hash) {
            Ok(note) => eprintln!("{name} VALID: {note}"),
            Err(why) => {
                eprintln!("{name} INVALID: {why}");
                invalid_plans.push(name);
            }
        }
        // The lap ends at the lead's own start station, so the release is where the plan says.
        assert_eq!(plan.need_pressure, name.starts_with("s13"), "{name}");
    }
    assert!(invalid_plans.is_empty(), "INVALID: {invalid_plans:?}");
    // Negatives: each precondition fails on its own. The released state of S-13 is judged against
    // plans that differ from what the harness steered to (the gap, the lane), and against a state
    // in which the attacker has been braking (the speed difference); none is accepted.
    let (mut world, plan) = duel_world(&spec::S13, &geo);
    let mut hash = FNV_OFFSET;
    paced_lap(&mut world, &plan, &mut hash).expect("the S-13 lap is valid");
    let check = |w: &World, p: &StartPlan| release_preconditions(w, p, 0);
    assert!(check(&world, &plan).is_ok());
    let mut off_gap = plan;
    off_gap.ds_target += 2.0 * spec::RELEASE_DS_M;
    let why = check(&world, &off_gap).expect_err("a gap off the target is INVALID");
    assert!(why.contains("gap"), "{why}");
    let mut off_lane = plan;
    off_lane.attacker_lane += 2.0 * spec::RELEASE_DT_M;
    let why = check(&world, &off_lane).expect_err("a lane off the target is INVALID");
    assert!(why.contains("lane"), "{why}");
    let brake = |brk: f64| sim_core::ControlInput {
        steer: 0.0,
        throttle: 0.0,
        brake: brk,
        clutch: 0.0,
        gear: 5,
        drs: false,
    };
    for _ in 0..40 {
        world.step_sim_tick_with_commands(&[None, Some(brake(0.3))]);
    }
    let why = check(&world, &plan).expect_err("a speed difference is INVALID");
    assert!(why.contains("speed difference"), "{why}");
}
