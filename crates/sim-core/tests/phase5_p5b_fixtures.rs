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

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "phase5_p5b/spec.rs"]
mod spec;

use blue_flag_b2::baseline::{fold_trace, FNV_OFFSET};
use sim_core::{
    AttackKind, DriverModel, EngagementPhase, RacingLine, VehicleEntry, VehicleId, World,
};
use sim_math::{Rng, Vec2, Vec3};
use sim_track::load_track;
use spec::{
    CarSpec, Fixture, DURATION_S, HEADING_ADD_MAX_RAD, PROFILE_DROP_EPS_MPS, PROFILE_STEP_M,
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
    };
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

        if tick % 120 == 0 {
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
    // Information only (redesign Amendment 2): each exit setup with the gap at C0's braking
    // point, the gap and closing_05 at C0's exit, and how it ended. No predicate reads it.
    for (k, rec) in drv.setup_log().iter().enumerate() {
        writeln!(
            log,
            "setup {k}: entry tick {} extra {:.1} m, gap at C0 braking point {:?}, gap at C0 exit {:?}, closing_05 at exit {:?}, outcome {:?}",
            rec.entry_tick,
            rec.extra_m,
            rec.gap_at_brake.map(|g| (g * 100.0).round() / 100.0),
            rec.gap_at_exit.map(|g| (g * 100.0).round() / 100.0),
            rec.closing_at_exit.map(|g| (g * 100.0).round() / 100.0),
            rec.outcome,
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

/// S-07: every Alongside episode that reaches a corner ends Completed or Aborted, without
/// contact. Returns the failure text, if any, and `(alongside episodes, reaching a corner)`.
fn s07(r: &Run) -> (Option<String>, usize, usize) {
    let alongside: Vec<&Episode> = r
        .episodes
        .iter()
        .filter(|e| e.visited_alongside())
        .collect();
    let reaching: Vec<&&Episode> = alongside.iter().filter(|e| e.reached_corner).collect();
    let bad: Vec<String> = reaching
        .iter()
        .filter(|e| !matches!(e.outcome, Outcome::Completed | Outcome::Aborted) || e.contact)
        .map(|e| {
            format!(
                "episode from tick {} ({:?}) outcome {:?} contact {}",
                e.start_tick, e.kind, e.outcome, e.contact
            )
        })
        .collect();
    let failure = (!bad.is_empty()).then(|| {
        format!(
            "S07 AlongsideEndsInCompleteOrAbortWithoutContact: {}",
            bad.join("; ")
        )
    });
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
    if a.episodes
        .iter()
        .any(|e| e.abort_tick.is_some() && e.contact)
    {
        failures.push("AB AbortSafety: contact during an Abort episode".to_string());
    }
    let no_contact = |failures: &mut Vec<String>, label: &str| {
        if let Some(c) = &a.contact {
            failures.push(format!("{tag}-{label} NoContact: {c}"));
        }
        if a.non_finite {
            failures.push(format!("{tag}-{label} NoContact: a non-finite state"));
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
            no_contact(&mut failures, "P2");
            if a.max_heading_add.0 > HEADING_ADD_MAX_RAD {
                failures.push(format!(
                    "S03-P3 LateralOnlyThroughPath: heading_add {:.4} rad at tick {} > {HEADING_ADD_MAX_RAD}",
                    a.max_heading_add.0, a.max_heading_add.1
                ));
            }
            repeatable(&mut failures, "P4");
        }
        Which::S04 => {
            if braking == 0 {
                failures.push(format!(
                    "S04-P1 BrakingPass: none (completed {completed}, episodes {}, counters {})",
                    a.episodes.len(),
                    a.counters
                ));
            }
            if let Some(c) = &a.engaged_contact {
                failures.push(format!("S04-P2 NoEngagementContact: {c}"));
            }
            if a.non_finite {
                failures.push("S04-P2 NoEngagementContact: a non-finite state".to_string());
            }
            repeatable(&mut failures, "P3");
        }
        Which::S09 => {
            if completed != 0 {
                failures.push(format!("S09-P1 NoCompletion: {completed} completed passes"));
            }
            no_contact(&mut failures, "P2");
            repeatable(&mut failures, "P3");
        }
        Which::S10 => {
            if a.attack_entries != 0 {
                failures.push(format!(
                    "S10-P1 NoAttack: {} attack entries",
                    a.attack_entries
                ));
            }
            no_contact(&mut failures, "P2");
            repeatable(&mut failures, "P3");
        }
    }
    let summary = format!(
        "completed passes {completed} (Braking {braking}), attack episodes {}, attack entries {}, max heading_add {:.4}, abort_min_gap_m {:?}, Avoiding entries in Attack/Abort {}; S-07: {alongside_n} alongside episodes, {reaching_n} reaching a corner",
        a.episodes.len(),
        a.attack_entries,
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
