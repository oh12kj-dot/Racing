//! Phase 6A acceptance fixtures F1-F7 and A6 (`docs/phase-6-tyres-fuel.md` section 5,
//! `docs/phase-6a-fixtures.md`).
//!
//! The fixtures (seeds, specs, durations, bands, predicates and where an amendment changes the
//! meaning of a band) are preregistered in `phase6a/spec.rs`, committed before any run of this
//! file. This file only interprets that spec: it builds the World, steps it, evaluates every
//! predicate (all of them, even after one fails), prints and stores the evidence under
//! `docs/evidence/phase-6a/fixtures/`, and asserts at the end.
//!
//! Every fixture is `#[ignore]`: run each once, explicitly (see the preregistration document).
//! The evaluator functions are pure and are checked by ordinary (non-ignored) tests on synthetic
//! data; those tests run no fixture.

#[path = "phase6a/spec.rs"]
mod spec;

use std::fmt::Write as _;
use std::path::PathBuf;

use sim_core::rng::driver_rng;
use sim_core::variants::variant_params;
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;

// ---------------------------------------------------------------------------------------
// Pure evaluators
// ---------------------------------------------------------------------------------------

#[derive(Default, Clone, Debug)]
struct Lap {
    time_s: f64,
    ticks: u32,
    t_sum: [f64; 4],
    t_max: [f64; 4],
    wear_end: [f64; 4],
    g_sum: [f64; 4],
    gplan_sum: f64,
    gplan_n: u32,
    cfeel_sum: f64,
    slides: u32,
    off_ticks: u32,
    /// `NaN` when the fuel model is off.
    fuel_end: f64,
}

fn mean(xs: &[f64]) -> f64 {
    xs.iter().sum::<f64>() / xs.len() as f64
}

/// Least-squares slope of `y` against `x`.
fn slope(x: &[f64], y: &[f64]) -> f64 {
    let mx = mean(x);
    let my = mean(y);
    let num: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
    let den: f64 = x.iter().map(|a| (a - mx) * (a - mx)).sum();
    num / den
}

/// Slope of lap time against lap number over laps `3..N` (index 2..). `None` below
/// `MIN_LAPS_FOR_SLOPE` laps.
fn lap_slope(laps: &[Lap]) -> Option<f64> {
    if laps.len() < spec::MIN_LAPS_FOR_SLOPE {
        return None;
    }
    let x: Vec<f64> = (2..laps.len()).map(|k| (k + 1) as f64).collect();
    let y: Vec<f64> = laps[2..].iter().map(|l| l.time_s).collect();
    Some(slope(&x, &y))
}

/// Per-wheel lap-mean temperature of lap `l`.
fn lap_t_mean(l: &Lap) -> [f64; 4] {
    std::array::from_fn(|i| l.t_sum[i] / f64::from(l.ticks))
}

/// Per-wheel mean of the lap-means over laps `3..N`.
fn wheel_lap_means(laps: &[Lap]) -> [f64; 4] {
    std::array::from_fn(|i| {
        mean(
            &laps[2..]
                .iter()
                .map(|l| lap_t_mean(l)[i])
                .collect::<Vec<_>>(),
        )
    })
}

/// Axle lap-means `(front, rear)` over laps `3..N`: the mean of the two wheels' lap-means.
fn axle_lap_means(laps: &[Lap]) -> (f64, f64) {
    let w = wheel_lap_means(laps);
    (0.5 * (w[0] + w[1]), 0.5 * (w[2] + w[3]))
}

/// Largest wheel temperature of any tick of laps `3..N`.
fn wheel_lap_max(laps: &[Lap]) -> f64 {
    laps[2..]
        .iter()
        .flat_map(|l| l.t_max.iter().copied())
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Fuel consumption [kg/lap]: (fuel at the end of lap 2 - fuel at the end of lap N) / (N - 2).
fn consumption_kg_per_lap(laps: &[Lap]) -> f64 {
    let n = laps.len();
    (laps[1].fuel_end - laps[n - 1].fuel_end) / (n - 2) as f64
}

/// F4 probe: updated every tick of the cold-start run.
#[derive(Default, Clone, Debug)]
struct F4Probe {
    /// Distance driven in lap-equivalents.
    dist_laps: f64,
    /// First tick (1-based) at which both axle means are >= the threshold, and the distance then.
    axles_first: Option<(u64, f64)>,
    /// First tick at which each wheel is >= the threshold (information).
    wheel_first: [Option<(u64, f64)>; 4],
    /// First tick at which `laps_completed` reached the deadline lap.
    deadline_tick: Option<u64>,
}

impl F4Probe {
    fn update(&mut self, tick: u64, temps: [f64; 4], laps_completed: u32, step_laps: f64) {
        self.dist_laps += step_laps;
        let front = 0.5 * (temps[0] + temps[1]);
        let rear = 0.5 * (temps[2] + temps[3]);
        if self.axles_first.is_none() && front >= spec::F4_AXLE_MIN_C && rear >= spec::F4_AXLE_MIN_C
        {
            self.axles_first = Some((tick, self.dist_laps));
        }
        for (i, t) in temps.iter().enumerate() {
            if self.wheel_first[i].is_none() && *t >= spec::F4_AXLE_MIN_C {
                self.wheel_first[i] = Some((tick, self.dist_laps));
            }
        }
        if self.deadline_tick.is_none() && laps_completed >= spec::F4_DEADLINE_LAPS {
            self.deadline_tick = Some(tick);
        }
    }

    /// F4.axles_75: reached, not before `F4_MIN_LAP_FRACTION` laps, not after the end of lap 3.
    fn passes(&self) -> bool {
        match (self.axles_first, self.deadline_tick) {
            (Some((t, d)), Some(dl)) => d >= spec::F4_MIN_LAP_FRACTION && t <= dl,
            _ => false,
        }
    }
}

// ---------------------------------------------------------------------------------------
// Predicate bookkeeping
// ---------------------------------------------------------------------------------------

struct Pred {
    id: String,
    pass: bool,
    detail: String,
}

struct Report {
    fixture: String,
    preds: Vec<Pred>,
    info: String,
}

impl Report {
    fn new(fixture: &str) -> Report {
        Report {
            fixture: fixture.to_string(),
            preds: Vec::new(),
            info: String::new(),
        }
    }
    fn check(&mut self, id: &str, pass: bool, detail: String) {
        self.preds.push(Pred {
            id: id.to_string(),
            pass,
            detail,
        });
    }
    fn band(&mut self, id: &str, value: Option<f64>, lo: f64, hi: f64, unit: &str) {
        match value {
            Some(v) => self.check(
                id,
                v.is_finite() && (lo..=hi).contains(&v),
                format!("{v:.5} {unit} in [{lo}, {hi}]"),
            ),
            None => self.check(id, false, "not computable (too few laps)".to_string()),
        }
    }
    fn info(&mut self, line: &str) {
        self.info.push_str(line);
        self.info.push('\n');
    }
    /// Prints and stores everything, then asserts that every predicate passed.
    fn finish(self) {
        let mut out = String::new();
        writeln!(out, "FIXTURE {}", self.fixture).unwrap();
        for p in &self.preds {
            writeln!(
                out,
                "PREDICATE {} {}: {}",
                p.id,
                if p.pass { "PASS" } else { "FAIL" },
                p.detail
            )
            .unwrap();
        }
        out.push_str(&self.info);
        let failing: Vec<&str> = self
            .preds
            .iter()
            .filter(|p| !p.pass)
            .map(|p| p.id.as_str())
            .collect();
        writeln!(
            out,
            "VERDICT {}: {}",
            self.fixture,
            if failing.is_empty() { "PASS" } else { "FAIL" }
        )
        .unwrap();
        print!("{out}");
        write_evidence(&format!("{}.verdict.txt", self.fixture), &out);
        assert!(failing.is_empty(), "{}: failing {failing:?}", self.fixture);
    }
}

fn evidence_path(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(spec::EVIDENCE_DIR);
    std::fs::create_dir_all(&dir).expect("evidence directory");
    dir.join(name)
}

fn write_evidence(name: &str, text: &str) {
    std::fs::write(evidence_path(name), text).expect("evidence file");
}

// ---------------------------------------------------------------------------------------
// The solo run
// ---------------------------------------------------------------------------------------

struct SoloCfg {
    /// 0..=3 = gt_proto_a..d.
    variant: usize,
    cfg: ConsumablesConfig,
    seed: u64,
    max_ticks: u64,
    /// A6' discriminating variant: `Driver::force_g_plan(Some(g))` after the spawn.
    force_g_plan: Option<f64>,
    /// Stop as soon as `laps_completed` reaches this (A6': 3).
    stop_laps: Option<u32>,
}

struct SoloRun {
    laps: Vec<Lap>,
    ticks_run: u64,
    off_total: u64,
    recovered_delta: u64,
    wear_end: [f64; 4],
    g_end: [f64; 4],
    fuel_end: Option<f64>,
    slides_total: u32,
    digest: u64,
    f4: F4Probe,
}

fn fnv(h: &mut u64, x: u64) {
    *h = (*h ^ x).wrapping_mul(0x100_0000_01b3);
}

fn solo(c: &SoloCfg) -> SoloRun {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/tracks/aoyama_ring.track.json");
    let mut w = World::new(load_track(path).expect("track loads"));
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w.set_consumables(Some(c.cfg));
    let params = variant_params(c.variant);
    let t = RacingLine::generate(w.track(), &params, RacingLine::DEFAULT_STEP_M)
        .trajectory()
        .t_at(spec::GRID_S);
    let rng = driver_rng(&Rng::from_seed(c.seed), VehicleId(0));
    let id = w
        .spawn_with_driver_rolling(
            params,
            spec::GRID_S,
            t,
            DriverModel::balanced(),
            rng,
            spec::ROLLING_SPEED_MPS,
        )
        .expect("spawn");
    if let Some(g) = c.force_g_plan {
        w.driver_mut_for_tests(id)
            .expect("driver")
            .force_g_plan(Some(g));
    }
    let length = w.track().length();

    let mut laps: Vec<Lap> = Vec::new();
    let mut cur = Lap::default();
    let mut prev_laps = w.vehicles()[id.0].laps_completed;
    let mut prev_events = 0u32;
    let mut lap_start_tick = 0u64;
    let mut off_total = 0u64;
    let mut recovered0 = None;
    let mut recovered_last = 0u64;
    let mut slides_total = 0u32;
    let mut digest = 0xcbf2_9ce4_8422_2325u64;
    let mut f4 = F4Probe::default();
    let mut ticks_done = c.max_ticks;

    for k in 0..c.max_ticks {
        w.step_sim_tick();
        let e = &w.vehicles()[id.0];
        let st = e.vehicle.state();
        let cs = st.consumables.expect("consumables on");
        recovered0.get_or_insert(st.recovered_steps);
        recovered_last = st.recovered_steps;
        cur.ticks += 1;
        let temps: [f64; 4] = std::array::from_fn(|i| cs.tyres[i].temp_c);
        for (i, &temp) in temps.iter().enumerate() {
            cur.t_sum[i] += temp;
            cur.t_max[i] = cur.t_max[i].max(temp);
            cur.g_sum[i] += cs.tyres[i].grip_factor;
            fnv(&mut digest, temp.to_bits());
        }
        for x in [st.position.x, st.position.z, st.velocity.x] {
            fnv(&mut digest, x.to_bits());
        }
        fnv(&mut digest, cs.fuel_kg.unwrap_or(-1.0).to_bits());
        let d = w.driver(id).unwrap();
        if let Some(g) = d.perceived_grip() {
            cur.gplan_sum += g;
            cur.gplan_n += 1;
            fnv(&mut digest, g.to_bits());
        }
        cur.cfeel_sum += d.grip_feel();
        let ev = d.slide_events();
        cur.slides += ev - prev_events;
        slides_total += ev - prev_events;
        prev_events = ev;
        if !w.track().is_within_limits(e.coord) {
            cur.off_ticks += 1;
            off_total += 1;
        }
        f4.update(
            k + 1,
            temps,
            e.laps_completed,
            st.forward_speed() * sim_core::SIM_DT / length,
        );

        if e.laps_completed != prev_laps {
            prev_laps = e.laps_completed;
            cur.time_s = (k + 1 - lap_start_tick) as f64 / spec::TICKS_PER_S as f64;
            lap_start_tick = k + 1;
            for i in 0..4 {
                cur.wear_end[i] = cs.tyres[i].wear;
            }
            cur.fuel_end = cs.fuel_kg.unwrap_or(f64::NAN);
            laps.push(std::mem::take(&mut cur));
            if c.stop_laps.is_some_and(|n| e.laps_completed >= n) {
                ticks_done = k + 1;
                break;
            }
        }
    }

    let e = &w.vehicles()[id.0];
    let c_end = e.vehicle.state().consumables.unwrap();
    SoloRun {
        laps,
        ticks_run: ticks_done,
        off_total,
        recovered_delta: recovered_last - recovered0.unwrap_or(0),
        wear_end: std::array::from_fn(|i| c_end.tyres[i].wear),
        g_end: std::array::from_fn(|i| c_end.tyres[i].grip_factor),
        fuel_end: c_end.fuel_kg,
        slides_total,
        digest,
        f4,
    }
}

/// Per-lap table of a run as JSON (hand-formatted, no dependency): lap time, fuel, per-wheel
/// temperature mean / max, wear, grip, `g_plan`, `c_feel`, slide events (section 3.7).
fn laps_json(label: &str, run: &SoloRun) -> String {
    let arr = |a: [f64; 4]| format!("[{:.3},{:.3},{:.3},{:.3}]", a[0], a[1], a[2], a[3]);
    let mut s = String::new();
    writeln!(
        s,
        "{{\"run\":\"{label}\",\"ticks\":{},\"laps\":{},\"digest\":\"{:#018x}\",\"laps_detail\":[",
        run.ticks_run,
        run.laps.len(),
        run.digest
    )
    .unwrap();
    for (n, l) in run.laps.iter().enumerate() {
        let tm = lap_t_mean(l);
        let gm = std::array::from_fn(|i| l.g_sum[i] / f64::from(l.ticks));
        let fuel_per_lap =
            if n >= 1 && l.fuel_end.is_finite() && run.laps[n - 1].fuel_end.is_finite() {
                run.laps[n - 1].fuel_end - l.fuel_end
            } else {
                f64::NAN
            };
        writeln!(
            s,
            "{{\"lap\":{},\"time_s\":{:.3},\"fuel_kg\":{:.3},\"fuel_per_lap_kg\":{:.3},\"t_mean\":{},\"t_max\":{},\"wear\":{},\"g\":{},\"g_plan\":{:.4},\"c_feel\":{:.4},\"slides\":{},\"off_ticks\":{}}}{}",
            n + 1,
            l.time_s,
            l.fuel_end,
            fuel_per_lap,
            arr(tm),
            arr(l.t_max),
            arr(l.wear_end),
            arr(gm),
            if l.gplan_n > 0 { l.gplan_sum / f64::from(l.gplan_n) } else { f64::NAN },
            l.cfeel_sum / f64::from(l.ticks),
            l.slides,
            l.off_ticks,
            if n + 1 < run.laps.len() { "," } else { "" }
        )
        .unwrap();
    }
    writeln!(
        s,
        "],\"wear_end\":{},\"g_end\":{},\"fuel_end\":{:.3},\"off_ticks\":{},\"recovered_delta\":{},\"slide_events\":{}}}",
        arr(run.wear_end),
        arr(run.g_end),
        run.fuel_end.unwrap_or(f64::NAN),
        run.off_total,
        run.recovered_delta,
        run.slides_total
    )
    .unwrap();
    s
}

fn describe(run: &SoloRun) -> String {
    let slope_s = lap_slope(&run.laps);
    let mut s = format!(
        "laps {} ticks {} lap-time slope {} off-track ticks {} recovered delta {} fuel end {:?} wear end {:?} g end {:?} slide events {} digest {:#018x}",
        run.laps.len(),
        run.ticks_run,
        slope_s.map_or("n/a".to_string(), |x| format!("{x:.5}")),
        run.off_total,
        run.recovered_delta,
        run.fuel_end,
        run.wear_end,
        run.g_end,
        run.slides_total,
        run.digest
    );
    if run.laps.len() > 2 {
        write!(
            s,
            " wheel lap-means {:.2?} axle lap-means {:.2?}",
            wheel_lap_means(&run.laps),
            axle_lap_means(&run.laps)
        )
        .unwrap();
    }
    s
}

fn full_ticks() -> u64 {
    (spec::DURATION_S * spec::TICKS_PER_S as f64) as u64
}

fn config_both() -> ConsumablesConfig {
    ConsumablesConfig::race_default()
}

// ---------------------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------------------

#[test]
#[ignore = "Phase 6A F1 (tyre on, fuel off): preregistered, run once explicitly (docs/phase-6a-fixtures.md)"]
fn f1_tyre_only() {
    let cfg = ConsumablesConfig {
        start_fuel_kg: None,
        ..config_both()
    };
    let run = solo(&SoloCfg {
        variant: 0,
        cfg,
        seed: spec::SEED_F1,
        max_ticks: full_ticks(),
        force_g_plan: None,
        stop_laps: None,
    });
    write_evidence("f1.json", &laps_json("f1", &run));
    let mut r = Report::new("F1");
    r.band(
        "F1.slope",
        lap_slope(&run.laps),
        spec::F1_SLOPE_LO,
        spec::F1_SLOPE_HI,
        "s/lap",
    );
    r.info(&format!("INFO {}", describe(&run)));
    r.finish();
}

#[test]
#[ignore = "Phase 6A F2 (fuel on, tyre off): preregistered, run once explicitly (docs/phase-6a-fixtures.md)"]
fn f2_fuel_only() {
    let cfg = ConsumablesConfig {
        compound: None,
        ..config_both()
    };
    let run = solo(&SoloCfg {
        variant: 0,
        cfg,
        seed: spec::SEED_F2,
        max_ticks: full_ticks(),
        force_g_plan: None,
        stop_laps: None,
    });
    write_evidence("f2.json", &laps_json("f2", &run));
    let mut r = Report::new("F2");
    let consumption =
        (run.laps.len() > spec::MIN_LAPS_FOR_SLOPE).then(|| consumption_kg_per_lap(&run.laps));
    r.band(
        "F2.consumption",
        consumption,
        spec::F2_CONSUMPTION_LO_KG,
        spec::F2_CONSUMPTION_HI_KG,
        "kg/lap",
    );
    r.band(
        "F2.slope",
        lap_slope(&run.laps),
        spec::F2_SLOPE_LO,
        spec::F2_SLOPE_HI,
        "s/lap",
    );
    r.info(&format!("INFO {}", describe(&run)));
    r.finish();
}

#[test]
#[ignore = "Phase 6A F3/F5/F6/F-REP (both on, 60 min, run twice): preregistered, run once explicitly (docs/phase-6a-fixtures.md)"]
fn f3_f5_f6_both_on() {
    let c = SoloCfg {
        variant: 0,
        cfg: config_both(),
        seed: spec::SEED_BOTH,
        max_ticks: full_ticks(),
        force_g_plan: None,
        stop_laps: None,
    };
    let run = solo(&c);
    write_evidence("both.json", &laps_json("both", &run));
    let again = solo(&c);
    let mut r = Report::new("F3_F5_F6");
    r.band(
        "F3.slope",
        lap_slope(&run.laps),
        spec::F3_SLOPE_LO,
        spec::F3_SLOPE_HI,
        "s/lap",
    );
    if run.laps.len() > 2 {
        let (front, rear) = axle_lap_means(&run.laps);
        r.band(
            "F5.front_axle",
            Some(front),
            spec::F5_AXLE_MEAN_LO_C,
            spec::F5_AXLE_MEAN_HI_C,
            "C",
        );
        r.band(
            "F5.rear_axle",
            Some(rear),
            spec::F5_AXLE_MEAN_LO_C,
            spec::F5_AXLE_MEAN_HI_C,
            "C",
        );
        r.check(
            "F5.axle_spread",
            (front - rear).abs() <= spec::F5_AXLE_SPREAD_MAX_C,
            format!(
                "{:.2} C <= {}",
                (front - rear).abs(),
                spec::F5_AXLE_SPREAD_MAX_C
            ),
        );
        let m = wheel_lap_max(&run.laps);
        r.check(
            "F5.wheel_lap_max",
            m <= spec::F5_WHEEL_LAP_MAX_C,
            format!("{m:.1} C <= {}", spec::F5_WHEEL_LAP_MAX_C),
        );
        r.info(&format!(
            "INFO per-wheel lap-mean T (laps 3.., FL FR RL RR; not gated, section 'F5 axle reading'): {:.2?}",
            wheel_lap_means(&run.laps)
        ));
    } else {
        for id in [
            "F5.front_axle",
            "F5.rear_axle",
            "F5.axle_spread",
            "F5.wheel_lap_max",
        ] {
            r.check(id, false, "fewer than 3 laps".to_string());
        }
    }
    r.check(
        "F6.off_track",
        run.off_total == 0,
        format!("{} off-track ticks", run.off_total),
    );
    r.check(
        "F6.recovered",
        run.recovered_delta == 0,
        format!("recovered_steps delta {}", run.recovered_delta),
    );
    r.check(
        "F6.fuel",
        run.fuel_end.is_some_and(|f| f > 0.0),
        format!("fuel at the end {:?} kg", run.fuel_end),
    );
    r.check(
        "F-REP",
        run.digest == again.digest,
        format!("digests {:#018x} vs {:#018x}", run.digest, again.digest),
    );
    r.info(&format!("INFO {}", describe(&run)));
    r.finish();
}

#[test]
#[ignore = "Phase 6A F4 (30 C start): preregistered, run once explicitly (docs/phase-6a-fixtures.md)"]
fn f4_cold_start() {
    let cfg = ConsumablesConfig {
        start_tyre_temp_c: spec::F4_START_TEMP_C,
        ..config_both()
    };
    let run = solo(&SoloCfg {
        variant: 0,
        cfg,
        seed: spec::SEED_F4,
        max_ticks: (spec::F4_MAX_S * spec::TICKS_PER_S as f64) as u64,
        force_g_plan: None,
        stop_laps: None,
    });
    write_evidence("f4.json", &laps_json("f4", &run));
    let mut r = Report::new("F4");
    // F4' (Amendment 3 (E)): the safety content of a cold start. The 75 C timing is information.
    r.check(
        "F4p.off_track",
        run.off_total == 0,
        format!(
            "{} off-track ticks over the 600 s cold start",
            run.off_total
        ),
    );
    r.check(
        "F4p.recovered",
        run.recovered_delta == 0,
        format!("recovered_steps delta {}", run.recovered_delta),
    );
    r.info(&format!(
        "INFO (information only, lumped-model limit) F4.axles_75 would be {}: first tick with both axle means >= {} C: {:?} (tick, laps driven); deadline tick (laps_completed = {}): {:?}",
        if run.f4.passes() { "PASS" } else { "FAIL" },
        spec::F4_AXLE_MIN_C,
        run.f4.axles_first,
        spec::F4_DEADLINE_LAPS,
        run.f4.deadline_tick,
    ));
    r.info(&format!(
        "INFO first tick/laps with each wheel >= {} C (FL FR RL RR; not gated): {:?}",
        spec::F4_AXLE_MIN_C,
        run.f4.wheel_first
    ));
    r.info(&format!("INFO {}", describe(&run)));
    r.finish();
}

#[test]
#[ignore = "Phase 6A F7 (gt_proto_b/c/d, both on): preregistered, run once explicitly (docs/phase-6a-fixtures.md)"]
fn f7_other_specs() {
    let mut r = Report::new("F7");
    for (k, name) in [(1usize, "b"), (2, "c"), (3, "d")] {
        let run = solo(&SoloCfg {
            variant: k,
            cfg: config_both(),
            seed: spec::SEED_F7[k - 1],
            max_ticks: full_ticks(),
            force_g_plan: None,
            stop_laps: None,
        });
        write_evidence(
            &format!("f7_{name}.json"),
            &laps_json(&format!("f7_{name}"), &run),
        );
        r.band(
            &format!("F7.{name}.slope"),
            lap_slope(&run.laps),
            spec::F3_SLOPE_LO,
            spec::F3_SLOPE_HI,
            "s/lap",
        );
        let wmean = mean(&run.wear_end);
        let wmax = run.wear_end.iter().copied().fold(0.0f64, f64::max);
        r.check(
            &format!("F7.{name}.wear"),
            wmean >= spec::F7_WEAR_MEAN_MIN && wmax <= spec::F7_WEAR_MAX_MAX,
            format!(
                "wear mean {wmean:.4} >= {} and wear max {wmax:.4} <= {} (per wheel {:.3?})",
                spec::F7_WEAR_MEAN_MIN,
                spec::F7_WEAR_MAX_MAX,
                run.wear_end
            ),
        );
        r.info(&format!("INFO gt_proto_{name}: {}", describe(&run)));
    }
    r.finish();
}

/// A6' constant-grip compound: `eta_heat = c_flex = k_wear = 0`, `T_env = T0 = 90 C`, fuel off,
/// worn to `A6_START_WEAR` (true grip `g = f_w(0.55) = 0.89`, pre-cliff) and `A6_START_STINT_LAPS`
/// laps on the dash (`g_plan = 1 - 0.00133 * 83 - 0.01 = 0.880`).
fn a6_config() -> ConsumablesConfig {
    let base = ConsumablesConfig::race_default();
    let mut c = base.compound.expect("tyre model on");
    c.eta_heat = 0.0;
    c.c_flex = 0.0;
    c.k_wear_per_j = 0.0;
    c.t_env_c = spec::A6_TEMP_C;
    ConsumablesConfig {
        compound: Some(c),
        start_fuel_kg: None,
        start_tyre_temp_c: spec::A6_TEMP_C,
        start_tyre_wear: spec::A6_START_WEAR,
        start_stint_laps: spec::A6_START_STINT_LAPS,
        ..base
    }
}

#[test]
#[ignore = "Phase 6A A6' (grip-perception robustness, 3 laps x 2 variants): preregistered, run once explicitly (docs/phase-6a-fixtures.md)"]
fn a6_grip_perception_robustness() {
    let run_a6 = |force: Option<f64>| {
        solo(&SoloCfg {
            variant: 0,
            cfg: a6_config(),
            seed: spec::SEED_A6,
            max_ticks: (spec::A6_MAX_S * spec::TICKS_PER_S as f64) as u64,
            force_g_plan: force,
            stop_laps: Some(spec::A6_LAPS),
        })
    };
    let perception = run_a6(None);
    let forced = run_a6(Some(spec::A6_FORCED_G_PLAN));
    write_evidence(
        "a6_perception.json",
        &laps_json("a6_perception", &perception),
    );
    write_evidence("a6_forced.json", &laps_json("a6_forced", &forced));
    let mut r = Report::new("A6");
    r.check(
        "A6.laps",
        perception.laps.len() as u32 >= spec::A6_LAPS,
        format!(
            "perception run completed {} laps (needs {})",
            perception.laps.len(),
            spec::A6_LAPS
        ),
    );
    r.check(
        "A6.hard.off_track",
        perception.off_total == 0,
        format!("{} off-track ticks (perception on)", perception.off_total),
    );
    r.check(
        "A6.hard.recovered",
        perception.recovered_delta == 0,
        format!("recovered_steps delta {}", perception.recovered_delta),
    );
    r.check(
        "A6.discriminating",
        forced.off_total >= spec::A6_DISCRIMINATING_MIN_TICKS,
        format!(
            "{} off-track ticks in laps 1-{} with g_plan forced to {} (needs at least {}; else A6 INVALID: redesign, not a pass)",
            forced.off_total,
            spec::A6_LAPS,
            spec::A6_FORCED_G_PLAN,
            spec::A6_DISCRIMINATING_MIN_TICKS
        ),
    );
    r.info(&format!("INFO perception: {}", describe(&perception)));
    r.info(&format!("INFO forced: {}", describe(&forced)));
    r.finish();
}

// ---------------------------------------------------------------------------------------
// Ordinary tests of the pure evaluators (synthetic data; no fixture is run)
// ---------------------------------------------------------------------------------------

fn synthetic(n: usize, f: impl Fn(usize) -> f64) -> Vec<Lap> {
    (0..n)
        .map(|k| Lap {
            time_s: f(k),
            ticks: 10,
            t_sum: [10.0 * 80.0, 10.0 * 90.0, 10.0 * 95.0, 10.0 * 105.0],
            t_max: [81.0, 91.0, 96.0, 106.0],
            fuel_end: 70.0 - 1.5 * (k + 1) as f64,
            ..Lap::default()
        })
        .collect()
}

#[test]
fn lap_slope_uses_laps_3_onwards_and_needs_ten_laps() {
    // Lap 1 and 2 are wild; they must not enter the slope.
    let laps = synthetic(20, |k| match k {
        0 => 500.0,
        1 => -300.0,
        _ => 90.0 + 0.05 * (k + 1) as f64,
    });
    assert!((lap_slope(&laps).unwrap() - 0.05).abs() < 1e-12);
    assert!(lap_slope(&laps[..spec::MIN_LAPS_FOR_SLOPE - 1]).is_none());
}

#[test]
fn axle_means_wheel_max_and_consumption() {
    let laps = synthetic(12, |_| 90.0);
    let (f, r) = axle_lap_means(&laps);
    assert!((f - 85.0).abs() < 1e-12 && (r - 100.0).abs() < 1e-12);
    assert_eq!(wheel_lap_max(&laps), 106.0);
    assert!((consumption_kg_per_lap(&laps) - 1.5).abs() < 1e-12);
}

#[test]
fn bands_are_inclusive_and_reject_nan() {
    let mut r = Report::new("t");
    r.band("a", Some(0.04), 0.04, 0.12, "");
    r.band("b", Some(0.12), 0.04, 0.12, "");
    r.band("c", Some(0.1201), 0.04, 0.12, "");
    r.band("d", Some(f64::NAN), 0.04, 0.12, "");
    r.band("e", None, 0.04, 0.12, "");
    let pass: Vec<bool> = r.preds.iter().map(|p| p.pass).collect();
    assert_eq!(pass, [true, true, false, false, false]);
}

#[test]
fn f4_needs_both_axles_after_the_minimum_distance_and_by_the_deadline() {
    let mut ok = F4Probe::default();
    // 0.05 laps per tick: both axles reach 75 C at tick 10 (0.5 laps), lap 3 completes at tick 50.
    for t in 1..=60u64 {
        let hot = if t >= 10 { 76.0 } else { 40.0 };
        ok.update(t, [hot, hot, hot, hot], u32::from(t >= 50) * 3, 0.05);
    }
    assert!(ok.passes());
    // Too early (before 0.3 laps).
    let mut early = F4Probe::default();
    for t in 1..=60u64 {
        early.update(t, [76.0; 4], u32::from(t >= 50) * 3, 0.01);
    }
    assert!(!early.passes());
    // Front axle only one wheel hot: the axle mean 75.5 still counts, both at 70 does not.
    let mut mean_ok = F4Probe::default();
    for t in 1..=60u64 {
        let w = if t >= 10 {
            [71.0, 80.0, 76.0, 76.0]
        } else {
            [40.0; 4]
        };
        mean_ok.update(t, w, u32::from(t >= 50) * 3, 0.05);
    }
    assert!(mean_ok.passes());
    let mut late = F4Probe::default();
    for t in 1..=60u64 {
        let hot = if t >= 55 { 76.0 } else { 40.0 };
        late.update(t, [hot; 4], u32::from(t >= 50) * 3, 0.05);
    }
    assert!(!late.passes(), "reached after the end of lap 3");
}
