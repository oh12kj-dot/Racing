//! Bakes candidate dive limits for every heavy braking zone (`docs/overtaking-v3-g2.md`, Amendment 2) for a selected circuit.
//!
//! One car alone, no mistakes, the S1-S4 foundation (similarity tyre, line tracking, the baked optimal
//! line, flat-out straights), 3 m inside the corner from 180 m before the braking point to 10 m past the
//! apex, the planner's braking scale `f` (the `mistake_brake_scale` path, as the dive uses it) from 60 m
//! before the braking point to the apex. `f` runs from 1.00 to 1.30 in steps of 0.01. The limit is the
//! last `f` of the run upward from 1.00 for which every step up to it
//!
//! * adds no excursion: every wheel is at most [`BEYOND_TOL_M`] further beyond the track limits than at
//!   `f = 1.00` (the 3 m inside line itself puts a wheel over the inside edge at T2 and T3: 0.66 / 0.35 m), and
//! * loses no time 300 m after the apex against `f = 1.00` (at most [`TIME_TOL_S`]).
//!
//! The tolerances are the noise of the measurement: over `f` = 1.00 to 1.13 at T2, where nothing changes the
//! line, the time varies by 0.03 s and the excursion by 0.2 m.
//!
//! The car is the strongest braker of the demo range (`braking_skill` 0.9: the trail-brake derate of the
//! deliverable decel is the smallest), so a driver of the range plans at most this decel at the same `f`.
//! Reference: `docs/evidence/overtaking-v3/overtaking_proto.rs` `fn limit`.
//!
//! `cargo test --release -p sim-core --test bake_dive_limits -- --ignored --nocapture bake`
//! Optional BAKE_TRACK_ID, BAKE_SPEC_FILES and BAKE_SPECS choose inputs.
//! BAKE_POLISHED=1 uses the matching candidate produced by the selected-circuit polish.
//! With BAKE_WRITE=1 it exports a new candidate below target/circuit-bakes.
//! BAKE_RUN_ID keeps that run's candidates together and checks their circuit geometry.
//! BAKE_DIVE_GRIP_PERCENT measures a reserved dry profile (1?99) with BAKE_POLISHED and BAKE_RUN_ID.

use sim_core::{
    course_dive_spec_hash, dive_limits, line_hash, spec_hash, track_hash, tyre_hash, DriverModel,
    RacingLine, VehicleId, World,
};
use sim_driver::{heavy_braking_zones, HeavyZone};
use sim_math::Rng;
use sim_track::{load_track, Track, TrackCoord};
use sim_vehicle::CombinedSlip;
use std::path::PathBuf;

const DT: f64 = 1.0 / 60.0;
const INSIDE_M: f64 = 3.0;
const F_FIRST: u32 = 100;
const F_LAST: u32 = 130;
/// The excursion added to that of `f = 1.00` that still counts as none [m].
const BEYOND_TOL_M: f64 = 0.25;
/// The time lost against `f = 1.00` that still counts as none [s].
const TIME_TOL_S: f64 = 0.05;
const AFTER_APEX_M: f64 = 300.0;

mod circuit_bake;

fn track() -> Track {
    load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads")
}

fn model() -> DriverModel {
    DriverModel {
        pace: 0.65,
        braking_skill: 0.9,
        cornering_skill: 0.65,
        error_rate: 0.0,
        reaction_time: 0.25,
        consistency: 0.75,
        spatial_awareness: 0.8,
        ..DriverModel::balanced()
    }
}

/// A world as the races have it for one spec.
fn world(
    input: &circuit_bake::BakeInput,
    spec: &sim_vehicle::VehicleParams,
    candidate: Option<&circuit_bake::LineCandidate>,
    planning_grip: Option<f64>,
) -> World {
    let mut w = World::new(input.track());
    w.enable_overtaking_foundation();
    if let Some(candidate) = candidate {
        let mut plan = spec.clone();
        if let Some(grip) = planning_grip {
            plan.tyre.mu0 *= grip;
        }
        let line = candidate.line(w.track(), &plan);
        w.attach_racing_line(line);
    } else {
        w.attach_field_racing_lines(std::slice::from_ref(spec), RacingLine::DEFAULT_STEP_M);
    }
    w.set_planning_grip(planning_grip);
    w.set_corner_mistakes_enabled(false);
    w
}

/// How far the car's wheel contact points are beyond the track limits [m] (0 inside).
fn beyond_limits(w: &World) -> f64 {
    let track = w.track();
    let e = &w.vehicles()[0];
    let st = e.vehicle.state();
    let params = e.vehicle.params();
    let mut worst = 0.0f64;
    for wh in sim_vehicle::WheelIndex::ALL {
        let (centre, _) = e.vehicle.wheel_world_transform(wh);
        let contact = centre - st.up() * params.tyre_radius(wh);
        let (coord, _, _) = track.world_to_track_checked(contact, Some(e.coord.s));
        if track.is_within_limits(coord) {
            continue;
        }
        let sign = if coord.t >= 0.0 { 1.0 } else { -1.0 };
        let (mut lo, mut hi) = (0.0f64, coord.t.abs());
        for _ in 0..30 {
            let mid = 0.5 * (lo + hi);
            if track.is_within_limits(TrackCoord::new(coord.s, sign * mid)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        worst = worst.max(coord.t.abs() - lo);
    }
    worst
}

#[derive(Clone, Copy, Debug)]
struct Run {
    /// Time from the start to 300 m after the apex [s] (`NaN` when not reached).
    t_end: f64,
    /// The furthest any wheel is beyond the limits from 180 m before the braking point to the end [m].
    beyond: f64,
    /// The planned speed's time over the same distance [s]: a run far above it has spun.
    planned_s: f64,
}

/// Run-in before the braking point.
const RUN_IN_M: f64 = 700.0;

impl Run {
    /// No spin between the rolling start and the end.
    fn clean(&self) -> bool {
        self.t_end <= 1.25 * self.planned_s
    }
}

/// The run-in of a zone. With `BAKE_DIVE_SPAWN_SEARCH=1` a course whose corners are close together
/// moves the rolling start back until the reference run is clean: a start inside a corner or a
/// braking zone spins the new driver, and that run measures nothing. Courses baked without it keep
/// the fixed run-in.
fn run_in(
    input: &circuit_bake::BakeInput,
    spec: &sim_vehicle::VehicleParams,
    candidate: Option<&circuit_bake::LineCandidate>,
    z: &HeavyZone,
    sign: f64,
    planning_grip: Option<f64>,
) -> f64 {
    if std::env::var("BAKE_DIVE_SPAWN_SEARCH").as_deref() != Ok("1") {
        return RUN_IN_M;
    }
    for k in 0..16 {
        let run_in = RUN_IN_M + 60.0 * f64::from(k);
        if run(input, spec, candidate, z, sign, 1.0, planning_grip, run_in).clean() {
            return run_in;
        }
    }
    panic!("no clean rolling start for zone {}", z.key);
}

/// One lap segment alone: 700 m before the braking point to 300 m after the apex.
fn run(
    input: &circuit_bake::BakeInput,
    spec: &sim_vehicle::VehicleParams,
    candidate: Option<&circuit_bake::LineCandidate>,
    z: &HeavyZone,
    sign: f64,
    f: f64,
    planning_grip: Option<f64>,
    run_in: f64,
) -> Run {
    let mut w = world(input, spec, candidate, planning_grip);
    let len = w.track().length();
    let reach = w.track().signed_delta_s(z.start, z.apex).rem_euclid(len);
    let s0 = w.track().wrap_s(z.start - run_in);
    let (t0, v0) = {
        let l = w.racing_line().unwrap();
        (l.trajectory().t_at(s0), l.speed_profile().v_at(s0) * 0.97)
    };
    let id = VehicleId(0);
    w.spawn_with_driver_rolling(
        spec.clone(),
        s0,
        t0,
        model(),
        sim_core::rng::driver_rng(&Rng::from_seed(0xA1), id),
        v0,
    )
    .expect("spawn");
    let (mut prog, mut last) = (-run_in, s0);
    let end = reach + AFTER_APEX_M;
    let planned_s = {
        let l = w.racing_line().unwrap();
        let mut x = 0.0;
        let mut sum = 0.0;
        while x < run_in + end {
            sum += 1.0 / l.speed_profile().v_at(w.track().wrap_s(s0 + x));
            x += 1.0;
        }
        sum
    };
    let mut beyond = 0.0f64;
    for tick in 1..=60 * 120u64 {
        let off = if prog > -180.0 && prog < reach + 10.0 {
            INSIDE_M * sign
        } else {
            0.0
        };
        let scale = (prog > -60.0 && prog < reach).then_some(f);
        w.set_lateral_offset_target(id, off);
        w.driver_mut_for_tests(id)
            .unwrap()
            .set_brake_scale_for_tests(scale);
        w.step_sim_tick();
        let s = w.vehicles()[0].coord.s;
        let d = w.track().signed_delta_s(last, s);
        let before = prog;
        prog += d;
        last = s;
        if prog > -180.0 {
            beyond = beyond.max(beyond_limits(&w));
        }
        if prog >= end {
            let frac = ((end - before) / (prog - before)).clamp(0.0, 1.0);
            return Run {
                t_end: (tick as f64 - 1.0 + frac) * DT,
                beyond,
                planned_s,
            };
        }
    }
    Run {
        t_end: f64::NAN,
        beyond,
        planned_s,
    }
}

/// The limit of a zone from its runs (`f` in hundredths from [`F_FIRST`]): the last `f` of the run upward
/// from 1.00 whose every step passes. 1.00 when 1.00 itself does not.
fn limit(runs: &[Run]) -> f64 {
    let base = runs[0];
    let mut best = 1.00;
    for (j, r) in runs.iter().enumerate() {
        let ok = r.t_end.is_finite()
            && r.beyond <= base.beyond + BEYOND_TOL_M
            && r.t_end - base.t_end <= TIME_TOL_S;
        if !ok {
            break;
        }
        best = (F_FIRST + j as u32) as f64 / 100.0;
    }
    best
}

/// Runs `f` over `items` on the available threads, results in order.
fn parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(Vec::new());
    let n = std::env::var("BAKE_THREADS")
        .ok()
        .and_then(|t| t.parse::<usize>().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get()));
    std::thread::scope(|sc| {
        for _ in 0..n.min(items.len().max(1)) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if i >= items.len() {
                    break;
                }
                let r = f(&items[i]);
                out.lock().unwrap().push((i, r));
            });
        }
    });
    let mut v = out.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

#[test]
#[ignore = "G2 amendment 2 bake tool: exports under target/circuit-bakes"]
fn bake() {
    let input = circuit_bake::BakeInput::from_env();
    let track = input.track();
    let use_polished = std::env::var("BAKE_POLISHED").as_deref() == Ok("1");
    let percent = std::env::var("BAKE_DIVE_GRIP_PERCENT").ok().map(|value| {
        let percent: u8 = value.parse().expect("whole planning grip percent");
        assert!(
            (1..100).contains(&percent),
            "planning grip must be 1?99 percent"
        );
        assert!(
            use_polished && std::env::var_os("BAKE_RUN_ID").is_some(),
            "a reserved profile requires BAKE_POLISHED and BAKE_RUN_ID"
        );
        percent
    });
    let planning_grip = percent.map(|p| f64::from(p) / 100.0);
    let mut out = String::new();
    let selected_course = input.id != sim_track::catalog::DEFAULT_TRACK_ID;
    for (k, p) in input.specs.iter().enumerate() {
        let elapsed = std::time::Instant::now();
        let candidate = use_polished.then(|| input.candidate("polished_lines", &track, p));
        let w = world(&input, p, candidate.as_ref(), planning_grip);
        let line = w.racing_line().unwrap();
        let (tr, prof) = (line.trajectory(), line.speed_profile());
        let zones = heavy_braking_zones(&track, prof);
        // One run set per apex: two falling runs of one corner share it.
        let mut groups: Vec<(HeavyZone, f64, Vec<i64>)> = Vec::new();
        for z in &zones {
            if let Some(g) = groups.iter_mut().find(|g| (g.0.apex - z.apex).abs() < 1.0) {
                g.2.push(z.key);
                continue;
            }
            let (mut b, mut x) = (0.0f64, z.start);
            // A zone may cross the start/finish line (apex station below the start).
            let apex = if z.apex < z.start {
                z.apex + track.length()
            } else {
                z.apex
            };
            while x < apex + 60.0 {
                let c = tr.curvature_at(x % track.length());
                if c.abs() > b.abs() {
                    b = c;
                }
                x += 1.0;
            }
            groups.push((*z, if b < 0.0 { -1.0 } else { 1.0 }, vec![z.key]));
        }
        println!(
            "BAKE spec {k} {}: {} heavy zones, {} corners",
            p.name,
            zones.len(),
            groups.len()
        );
        if use_polished && planning_grip.is_none() {
            assert!(!groups.is_empty(), "candidate has no heavy braking zones");
        }
        let tasks: Vec<(usize, u32)> = (0..groups.len())
            .flat_map(|g| (F_FIRST..=F_LAST).map(move |f| (g, f)))
            .collect();
        let run_ins = parallel(&groups, |g| {
            run_in(&input, p, candidate.as_ref(), &g.0, g.1, planning_grip)
        });
        for ((z, _, _), r) in groups.iter().zip(&run_ins) {
            println!("BAKE spec {k} zone key {} run-in {r:.0}", z.key);
        }
        let runs = parallel(&tasks, |&(g, f)| {
            run(
                &input,
                p,
                candidate.as_ref(),
                &groups[g].0,
                groups[g].1,
                f64::from(f) / 100.0,
                planning_grip,
                run_ins[g],
            )
        });
        let mut entries: Vec<(i64, f64)> = Vec::new();
        for (g, (z, _, keys)) in groups.iter().enumerate() {
            let rs = &runs
                [g * (F_LAST - F_FIRST + 1) as usize..(g + 1) * (F_LAST - F_FIRST + 1) as usize];
            if use_polished {
                assert!(
                    rs[0].t_end.is_finite(),
                    "reference run at zone {} did not reach its endpoint",
                    z.key
                );
            }
            let f_lim = limit(rs);
            println!(
                "BAKE spec {k} zone key {} (keys {:?}) start {:.0} apex {:.0} v_in {:.1} v_apex {:.1}: limit {f_lim:.2}",
                z.key,
                keys,
                z.start,
                z.apex,
                prof.v_at(z.start),
                prof.v_at(z.apex)
            );
            for (j, r) in rs.iter().enumerate() {
                println!(
                    "BAKE   f {:.2} dt {:+.3} beyond {:.2} t_end {:.3}",
                    (F_FIRST + j as u32) as f64 / 100.0,
                    r.t_end - rs[0].t_end,
                    r.beyond,
                    r.t_end
                );
            }
            entries.extend(keys.iter().map(|&key| (key, f_lim)));
        }
        entries.sort_by_key(|e| e.0);
        out += &format!(
            "    // {}: {}\n    BakedDiveLimits {{\n        track: {:#018x},\n        spec: {:#018x},\n        tyre: {:#018x},\n        line: {:#018x},\n        zones: &[{}],\n    }},\n",
            p.name,
            groups
                .iter()
                .map(|g| format!("key {} start {:.0} apex {:.0} -> {:.2}", g.0.key, g.0.start, g.0.apex, entries.iter().find(|e| e.0 == g.0.key).unwrap().1))
                .collect::<Vec<_>>()
                .join("; "),
            track_hash(&track),
            if selected_course { course_dive_spec_hash(p) } else { spec_hash(p) },
            tyre_hash(CombinedSlip::Similarity),
            line_hash(line, &track),
            entries.iter().map(|e| format!("({}, {:.2})", e.0, e.1)).collect::<Vec<_>>().join(", ")
        );
        println!(
            "BAKE track {} spec {} elapsed {:.2}s",
            input.id,
            p.name,
            elapsed.elapsed().as_secs_f64()
        );
    }
    let stem = match (selected_course, percent) {
        (true, Some(p)) => format!("baked_course_dive_limits_grip_{p}"),
        (true, None) => "baked_course_dive_limits".to_string(),
        (false, Some(p)) => format!("baked_dive_limits_grip_{p}"),
        (false, None) => "baked_dive_limits".to_string(),
    };
    input.export(&stem, &format!(
        "use crate::baked_dive_limits::BakedDiveLimits;\npub(crate) const LIMITS: &[BakedDiveLimits] = &[\n{out}];\n"
    ));
}

/// The baked data are read back: every spec's table is found by its hashes (the unit test of the module
/// checks the same from inside; this one goes through the public function).
#[test]
fn the_baked_tables_are_found() {
    let track = track();
    for k in 0..sim_core::variants::VARIANT_COUNT {
        let p = sim_core::variants::variant_params(k);
        let line = RacingLine::generate_optimal(&track, &p, RacingLine::DEFAULT_STEP_M).unwrap();
        let l = dive_limits(&track, &p, CombinedSlip::Similarity, &line)
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(!l.entries().is_empty());
    }
}
