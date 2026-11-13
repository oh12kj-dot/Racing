//! PB-2 acceptance runs (scratch; deleted before commit): the TASK-4-9 runner copy with the
//! mixed option and the PB-2 extras. Observation only.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "blue_flag_stage_c/mod.rs"]
mod blue_flag_stage_c;
#[path = "pb2_scratch/mod.rs"]
mod pb2_scratch;
#[path = "phase5_incidents/mod.rs"]
mod phase5_incidents;
#[path = "phase6b/mod.rs"]
mod phase6b;

use pb2_scratch::{identity, runner};

fn go(label: &'static str, seed: u64, require_exposure: bool, mixed: bool) {
    let ticks = std::env::var("PB2_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(identity::DURATION_SIM_TICKS);
    let result = runner::run(&runner::RunOptions {
        seed,
        ticks,
        dir: "pb2-accept",
        label,
        require_exposure,
        mixed,
        consumables: None,
        pits: false,
        strategy: crate::phase6b::StrategyArm::None,
    });
    println!("{}", result.summary);
    for c in &result.criteria {
        println!(
            "CRITERION {} {}: {}",
            c.number,
            c.name,
            if c.pass { "PASS" } else { "FAIL" }
        );
    }
}

#[test]
#[ignore = "PB-2 acceptance R1"]
fn pb2_r1() {
    go("r1", identity::SEED_R1, false, false);
}

#[test]
#[ignore = "PB-2 acceptance R2"]
fn pb2_r2() {
    go("r2", identity::SEED_R2, false, false);
}

#[test]
#[ignore = "PB-2 acceptance mixed"]
fn pb2_mixed() {
    go("mixed", identity::SEED_R2, false, true);
}

// ---------------------------------------------------------------------------------------
// Phase 6A races (`docs/phase-6a-fixtures.md`, `docs/phase-6-tyres-fuel.md` section 5 "Race"):
// the same three runs (same seeds, field, duration and thresholds) with
// `ConsumablesConfig::race_default()`. Criteria 1-4 are the unchanged preregistered ones;
// Amendment 3d: criterion 1 is judged as 1a (integrity, zero tolerance) and 1b (excursion
// episodes <= 6 per race, each ended within 60 s, none open at the finish; runner number 11).
// criterion 5 (fuel > 0 at the finish, every wheel T in [T_env - 1, 150] C, wear monotone) is
// added by the runner when consumables are on. The pooled R.1a verdict is NOT part of the 6A
// race acceptance (it is the off-path overtaking gate). Evidence: `target/pb2-accept-6a/`.
// ---------------------------------------------------------------------------------------

const SIX_A_DIR: &str = "pb2-accept-6a";

fn go_6a(label: &'static str, seed: u64, mixed: bool) {
    // Amendment 3c dev checks: `PB2_6A_SEED` (hex) selects a held-out seed. Unset = the
    // preregistered seed.
    let seed = std::env::var("PB2_6A_SEED")
        .ok()
        .and_then(|v| {
            u64::from_str_radix(v.trim_start_matches("0x").replace('_', "").as_str(), 16).ok()
        })
        .unwrap_or(seed);
    let ticks = std::env::var("PB2_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(identity::DURATION_SIM_TICKS);
    // Phase 6A D3 diagnostics (docs/phase-6-tyres-fuel.md 13b): `PB2_6A_CFG` selects the
    // consumables configuration (default = run 1) and `PB2_6A_DIR` the evidence directory.
    // With neither set this is the unchanged run-1 configuration.
    let mut cfg = Some(sim_core::ConsumablesConfig::race_default());
    match std::env::var("PB2_6A_CFG").as_deref() {
        Ok("tyre") => cfg.as_mut().unwrap().start_fuel_kg = None,
        Ok("fuel") => cfg.as_mut().unwrap().compound = None,
        Ok("hot90") => cfg.as_mut().unwrap().start_tyre_temp_c = 90.0,
        Ok("off") => cfg = None,
        _ => {}
    }
    let dir: &'static str = match std::env::var("PB2_6A_DIR") {
        Ok(d) => Box::leak(d.into_boxed_str()),
        Err(_) => SIX_A_DIR,
    };
    let result = runner::run(&runner::RunOptions {
        seed,
        ticks,
        dir,
        label,
        require_exposure: false,
        mixed,
        consumables: cfg,
        pits: false,
        strategy: crate::phase6b::StrategyArm::None,
    });
    println!("{}", result.summary);
    // Every criterion is printed before any assertion (all are evaluated even if one fails).
    let mut failing: Vec<u32> = Vec::new();
    for c in &result.criteria {
        println!(
            "CRITERION {} {}: {} -- {}",
            c.number,
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.detail
        );
        if !c.pass {
            failing.push(c.number);
        }
    }
    assert_eq!(
        result.criteria.iter().map(|c| c.number).collect::<Vec<_>>(),
        vec![1, 11, 12, 2, 3, 4, 5],
        "criteria 1a, 1b (numbered 11 in the runner), the REJOIN rows (12), 2-5 are evaluated"
    );
    assert!(
        failing.is_empty(),
        "Phase 6A race {label}: criteria failing {failing:?}"
    );
}

#[test]
#[ignore = "Phase 6A race R1 (consumables on): preregistered, run once explicitly (docs/phase-6a-fixtures.md)"]
fn pb2_6a_r1() {
    go_6a("6a_r1", identity::SEED_R1, false);
}

#[test]
#[ignore = "Phase 6A race R2 (consumables on): preregistered, run once explicitly (docs/phase-6a-fixtures.md)"]
fn pb2_6a_r2() {
    go_6a("6a_r2", identity::SEED_R2, false);
}

#[test]
#[ignore = "Phase 6A mixed race (consumables on): preregistered, run once explicitly (docs/phase-6a-fixtures.md)"]
fn pb2_6a_mixed() {
    go_6a("6a_mixed", identity::SEED_R2, true);
}

// ---------------------------------------------------------------------------------------
// Phase 6B races (`docs/phase-6b-pits.md` section 7): the same three runs with pits and DNF.
// Criteria 6 and 7 are added; every earlier threshold is unchanged. Evidence: target/pb2-accept-6b.
// ---------------------------------------------------------------------------------------

fn go_6b(label: &'static str, seed: u64, mixed: bool) {
    go_6b_ticks(label, seed, mixed, identity::DURATION_SIM_TICKS);
}

fn go_6b_ticks(label: &'static str, seed: u64, mixed: bool, ticks: u64) {
    let result = runner::run(&runner::RunOptions {
        seed,
        ticks,
        dir: "pb2-accept-6b",
        label,
        require_exposure: false,
        mixed,
        consumables: Some(sim_core::ConsumablesConfig::race_default()),
        pits: true,
        strategy: crate::phase6b::StrategyArm::None,
    });
    println!("{}", result.summary);
    let mut failing = Vec::new();
    for c in &result.criteria {
        println!(
            "CRITERION {} {}: {} -- {}",
            c.number,
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.detail
        );
        if !c.pass {
            failing.push(c.number);
        }
    }
    assert!(
        failing.is_empty(),
        "Phase 6B race {label}: criteria failing {failing:?}"
    );
}

/// Not preregistered: a run on an exploration seed, through the pit window. `PB2_EXPLORE_SEED` is
/// hex, `PB2_EXPLORE_MIXED` = 1 for the mixed field.
#[test]
#[ignore = "exploration, not an acceptance run"]
fn pb2_6b_explore() {
    let seed = std::env::var("PB2_EXPLORE_SEED").expect("PB2_EXPLORE_SEED");
    let arm = std::env::var("PB2_EXPLORE_ARM").unwrap_or_default();
    let label: &'static str = Box::leak(format!("x{seed}{arm}").into_boxed_str());
    let result = runner::run(&runner::RunOptions {
        seed: u64::from_str_radix(&seed, 16).unwrap(),
        ticks: std::env::var("PB2_EXPLORE_TICKS").map_or(126_000, |t| t.parse().unwrap()),
        dir: "pb2-explore-6b",
        label,
        require_exposure: false,
        mixed: std::env::var("PB2_EXPLORE_MIXED").is_ok(),
        consumables: Some(sim_core::ConsumablesConfig::race_default()),
        pits: true,
        strategy: match std::env::var("PB2_EXPLORE_ARM").as_deref() {
            Ok("all") => crate::phase6b::StrategyArm::All,
            Ok("odd") => crate::phase6b::StrategyArm::Odd,
            Ok("even") => crate::phase6b::StrategyArm::Even,
            _ => crate::phase6b::StrategyArm::None,
        },
    });
    println!("{}", result.summary);
    for c in &result.criteria {
        println!(
            "CRITERION {} {}: {} -- {}",
            c.number,
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.detail
        );
    }
}

/// Read-only diagnostics (procedure contract 10.1): PB2_DIAG_RUN = "seed_hex,ticks,mixed01".
#[test]
#[ignore = "diagnostic"]
fn pb2_6b_diag() {
    let spec = std::env::var("PB2_DIAG_RUN").expect("PB2_DIAG_RUN");
    let v: Vec<&str> = spec.split(',').collect();
    let _ = runner::run(&runner::RunOptions {
        seed: u64::from_str_radix(v[0], 16).unwrap(),
        ticks: v[1].parse().unwrap(),
        dir: "pb2-diag-6b",
        label: "diag",
        require_exposure: false,
        mixed: v[2] == "1",
        consumables: Some(sim_core::ConsumablesConfig::race_default()),
        pits: true,
        strategy: crate::phase6b::StrategyArm::None,
    });
}

/// Speed bench (docs/sim-speedup.md), not an acceptance run: the 6B R2 race set-up for
/// `PB2_TICKS` ticks (default 36 000) under the label `PB2_BENCH_LABEL` (default `bench`) in
/// `target/pb2-bench`, so that two binaries can run side by side. Prints wall time and digest.
#[test]
#[ignore = "speed bench, not an acceptance run"]
fn pb2_6b_bench() {
    let ticks = std::env::var("PB2_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(36_000);
    let label: &'static str = match std::env::var("PB2_BENCH_LABEL") {
        Ok(l) => Box::leak(l.into_boxed_str()),
        Err(_) => "bench",
    };
    let start = std::time::Instant::now();
    let result = runner::run(&runner::RunOptions {
        seed: identity::SEED_R2,
        ticks,
        dir: "pb2-bench",
        label,
        require_exposure: false,
        mixed: false,
        consumables: Some(sim_core::ConsumablesConfig::race_default()),
        pits: true,
        strategy: crate::phase6b::StrategyArm::None,
    });
    let wall = start.elapsed().as_secs_f64();
    println!(
        "BENCH {label} ticks {ticks} wall {wall:.2} s ({:.3} ms/tick) digest {:#018x}",
        wall * 1e3 / ticks as f64,
        result.digest
    );
}

/// The perf row (contract section 7): R2 with and without pits, one after the other. Run alone.
#[test]
#[ignore = "perf row, run alone"]
fn pb2_6b_perf() {
    let mut wall = Vec::new();
    for pits in [false, true] {
        let start = std::time::Instant::now();
        let _ = runner::run(&runner::RunOptions {
            seed: identity::SEED_R2,
            ticks: identity::DURATION_SIM_TICKS,
            dir: "pb2-perf-6b",
            label: if pits { "perf_on" } else { "perf_off" },
            require_exposure: false,
            mixed: false,
            consumables: Some(sim_core::ConsumablesConfig::race_default()),
            pits,
            strategy: crate::phase6b::StrategyArm::None,
        });
        wall.push(start.elapsed().as_secs_f64());
    }
    println!(
        "PERF pits off {:.1} s, pits on {:.1} s, ratio {:.3} (gate <= 1.10)",
        wall[0],
        wall[1],
        wall[1] / wall[0]
    );
}

// Procedure contract 10.5: T1-T4 with the R2 field, T5-T6 mixed, REG the named check.
const PROC_TICKS: u64 = 126_000;

#[test]
#[ignore = "procedure acceptance T1"]
fn pb2_6b_t1() {
    go_6b_ticks("6b_t1", 0x6B0A_0001, false, PROC_TICKS);
}
#[test]
#[ignore = "procedure acceptance T2"]
fn pb2_6b_t2() {
    go_6b_ticks("6b_t2", 0x6B0A_0002, false, PROC_TICKS);
}
#[test]
#[ignore = "procedure acceptance T3"]
fn pb2_6b_t3() {
    go_6b_ticks("6b_t3", 0x6B0A_0003, false, PROC_TICKS);
}
#[test]
#[ignore = "procedure acceptance T4"]
fn pb2_6b_t4() {
    go_6b_ticks("6b_t4", 0x6B0A_0004, false, PROC_TICKS);
}
#[test]
#[ignore = "procedure acceptance T5"]
fn pb2_6b_t5() {
    go_6b_ticks("6b_t5", 0x6B0A_0005, true, PROC_TICKS);
}
#[test]
#[ignore = "procedure acceptance T6"]
fn pb2_6b_t6() {
    go_6b_ticks("6b_t6", 0x6B0A_0006, true, PROC_TICKS);
}
// Amendment 1 of the procedure contract: two further unseen seeds.
#[test]
#[ignore = "procedure acceptance T7, run 2"]
fn pb2_6b_t7() {
    go_6b_ticks("6b_t7", 0x6B0A_0007, false, PROC_TICKS);
}
#[test]
#[ignore = "procedure acceptance T8, run 2"]
fn pb2_6b_t8() {
    go_6b_ticks("6b_t8", 0x6B0A_0008, true, PROC_TICKS);
}
// Amendment 2 of the procedure contract: two further unseen seeds.
#[test]
#[ignore = "procedure acceptance T9, run 3"]
fn pb2_6b_t9() {
    go_6b_ticks("6b_t9", 0x6B0A_0009, false, PROC_TICKS);
}
#[test]
#[ignore = "procedure acceptance T10, run 3"]
fn pb2_6b_t10() {
    go_6b_ticks("6b_t10", 0x6B0A_000A, true, PROC_TICKS);
}
// Section 16 of the procedure contract: two further unseen seeds.
#[test]
#[ignore = "procedure acceptance T11, run 4"]
fn pb2_6b_t11() {
    go_6b_ticks("6b_t11", 0x6B0A_000B, false, PROC_TICKS);
}
#[test]
#[ignore = "procedure acceptance T12, run 4"]
fn pb2_6b_t12() {
    go_6b_ticks("6b_t12", 0x6B0A_000C, true, PROC_TICKS);
}
/// F4: T1 a second time in its own directory; the digests are compared by `pb2_6b_pool`.
#[test]
#[ignore = "procedure acceptance F4, T1 rerun"]
fn pb2_6b_t1_again() {
    go_6b_ticks("6b_t1_again", 0x6B0A_0001, false, PROC_TICKS);
}
#[test]
#[ignore = "procedure acceptance REG, the named regression check"]
fn pb2_6b_reg() {
    go_6b_ticks("6b_reg", 0x6B0E_0021, false, PROC_TICKS);
}

/// The pool's rated rows (contract 10.5) over T1-T6, R1, R2, mixed, and F4.
#[test]
#[ignore = "procedure acceptance verdict: after the races"]
fn pb2_6b_pool() {
    let dir =
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/pb2-accept-6b");
    let read = |label: &str| -> Vec<u32> {
        std::fs::read_to_string(dir.join(format!("{label}.pitrow")))
            .unwrap_or_else(|_| panic!("{label}.pitrow"))
            .split_whitespace()
            .map(|x| x.parse().unwrap())
            .collect()
    };
    let sum = |labels: &[&str]| {
        let mut t = vec![0u32; 6];
        for l in labels {
            for (a, b) in t.iter_mut().zip(read(l)) {
                *a += b;
            }
        }
        t
    };
    let ts = [
        "6b_t1", "6b_t2", "6b_t3", "6b_t4", "6b_t5", "6b_t6", "6b_t7", "6b_t8", "6b_t9", "6b_t10",
        "6b_t11", "6b_t12",
    ];
    let all = [
        "6b_t1", "6b_t2", "6b_t3", "6b_t4", "6b_t5", "6b_t6", "6b_t7", "6b_t8", "6b_t9", "6b_t10",
        "6b_t11", "6b_t12", "6b_r1", "6b_r2", "6b_mixed",
    ];
    let names = [
        "ServedOffMark",
        "Unserved",
        "UnsafeRelease",
        "pit contact",
        "forced",
        "ended stops",
    ];
    let limits = [16u32, 3, 3, 6, 2];
    let (p, t) = (sum(&all), sum(&ts));
    let mut ok = true;
    for k in 0..5 {
        let pass = p[k] <= limits[k];
        ok &= pass;
        println!(
            "POOL {}: {} of {} stops (limit {}), T only {} of {}: {}",
            names[k],
            p[k],
            p[5],
            limits[k],
            t[k],
            t[5],
            if pass { "PASS" } else { "FAIL" }
        );
    }
    let digest = |l: &str| std::fs::read_to_string(dir.join(format!("{l}.digest"))).unwrap();
    let same = digest("6b_t1") == digest("6b_t1_again");
    println!("F4 T1 rerun digest equal: {same}");
    assert!(ok && same);
}

#[test]
#[ignore = "Phase 6B race R1: preregistered, run once"]
fn pb2_6b_r1() {
    go_6b("6b_r1", identity::SEED_R1, false);
}

#[test]
#[ignore = "Phase 6B race R2: preregistered, run once"]
fn pb2_6b_r2() {
    go_6b("6b_r2", identity::SEED_R2, false);
}

#[test]
#[ignore = "Phase 6B mixed race: preregistered, run once"]
fn pb2_6b_mixed() {
    go_6b("6b_mixed", identity::SEED_R2, true);
}

// ---------------------------------------------------------------------------------------
// The pooled A+B+R verdict (Amendment R.1a): reads the `<label>.abr` files that the three
// races (`pb2_r1`, `pb2_r2`, `pb2_mixed`) wrote to `target/pb2-accept/`.
// ---------------------------------------------------------------------------------------

use phase5_incidents::{clopper_pearson_95, garwood_95};

#[derive(Debug, Default, Clone)]
struct RaceNumbers {
    label: String,
    race_hours: f64,
    attack_entries: u64,
    completions: u64,
    overtakes: u64,
    max_pair_swaps: u64,
    q_reached: u64,
    mirror_pair_ticks: u64,
    pair_close_episodes: u64,
    pair_close_ticks: u64,
    pair_min_centre: f64,
    pair_incidents: u64,
    pair_minor: u64,
    pair_major: u64,
    episodes_with_incident: u64,
    nonpair_outside_excluded: u64,
    stranded: u64,
    criteria_failing: String,
    deadlock_events: u64,
}

fn read_race(label: &str) -> RaceNumbers {
    let text = pb2_scratch::runner::read_text("pb2-accept", &format!("{label}.abr"))
        .unwrap_or_else(|| panic!("{label}.abr not found: run pb2_{label} first"));
    let mut r = RaceNumbers::default();
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let n = || v.parse::<u64>().unwrap_or(0);
        match k {
            "label" => r.label = v.to_string(),
            "race_hours" => r.race_hours = v.parse().unwrap_or(0.0),
            "attack_entries" => r.attack_entries = n(),
            "completions" => r.completions = n(),
            "overtakes" => r.overtakes = n(),
            "max_pair_swaps" => r.max_pair_swaps = n(),
            "q_reached" => r.q_reached = n(),
            "mirror_pair_ticks" => r.mirror_pair_ticks = n(),
            "pair_close_episodes" => r.pair_close_episodes = n(),
            "pair_close_ticks" => r.pair_close_ticks = n(),
            "pair_min_centre" => r.pair_min_centre = v.parse().unwrap_or(f64::INFINITY),
            "pair_incidents" => r.pair_incidents = n(),
            "pair_minor" => r.pair_minor = n(),
            "pair_major" => r.pair_major = n(),
            "episodes_with_incident" => r.episodes_with_incident = n(),
            "nonpair_outside_excluded" => r.nonpair_outside_excluded = n(),
            "stranded" => r.stranded = n(),
            "criteria_failing" => r.criteria_failing = v.to_string(),
            "deadlock_events" => r.deadlock_events = n(),
            _ => {}
        }
    }
    r
}

/// The pooled R.1a verdict over the three races. Gates are point estimates; the 95 % intervals
/// are information only.
#[test]
#[ignore = "A+B+R pooled verdict: run after pb2_r1, pb2_r2 and pb2_mixed (R.1a)"]
fn pb2_pooled() {
    let races: Vec<RaceNumbers> = ["r1", "r2", "mixed"].into_iter().map(read_race).collect();
    let hours: f64 = races.iter().map(|r| r.race_hours).sum();
    let sum = |f: &dyn Fn(&RaceNumbers) -> u64| races.iter().map(f).sum::<u64>();
    let attacks = sum(&|r| r.attack_entries);
    let episodes = sum(&|r| r.episodes_with_incident);
    let incidents = sum(&|r| r.pair_incidents);
    let major = sum(&|r| r.pair_major);
    let stranded = sum(&|r| r.stranded);
    let mut failures: Vec<String> = Vec::new();
    println!("== A+B+R pooled verdict (Amendment R.1a), {hours:.2} race-hours ==");
    for r in &races {
        println!(
            "race {:<6}: attack entries {:4}, pair incidents {} (minor {}, major {}), episodes with an incident {}, non-pair incidents outside the excluded windows {}, stranded {}, completions {}, overtakes {} (most swaps of a pair in two laps {}), Q reached {}, mirror-pair ticks {}, pair centre gap below 6 m: {} episodes over 1 s ({} ticks, minimum {:.2} m), criteria failing [{}], deadlock events {}",
            r.label,
            r.attack_entries,
            r.pair_incidents,
            r.pair_minor,
            r.pair_major,
            r.episodes_with_incident,
            r.nonpair_outside_excluded,
            r.stranded,
            r.completions,
            r.overtakes,
            r.max_pair_swaps,
            r.q_reached,
            r.mirror_pair_ticks,
            r.pair_close_episodes,
            r.pair_close_ticks,
            r.pair_min_centre,
            r.criteria_failing,
            r.deadlock_events
        );
    }
    // Gates (point estimates, pooled over the three races).
    let p = if attacks > 0 {
        episodes as f64 / attacks as f64
    } else {
        f64::NAN
    };
    let lambda = incidents as f64 / hours;
    let q = if incidents > 0 {
        major as f64 / incidents as f64
    } else {
        0.0
    };
    let mut gate = |name: &str, ok: bool, text: String| {
        println!("GATE {name}: {} ({text})", if ok { "PASS" } else { "FAIL" });
        if !ok {
            failures.push(format!("{name}: {text}"));
        }
    };
    gate(
        "p (per-attack contact probability) in [0.02, 0.25]",
        (0.02..=0.25).contains(&p),
        format!("{episodes}/{attacks} = {p:.4}"),
    );
    gate(
        "lambda (pair incidents per race-hour) in [0.33, 8.0]",
        (0.33..=8.0).contains(&lambda),
        format!("{incidents} / {hours:.2} h = {lambda:.3}"),
    );
    gate(
        "major share q <= 0.25 (n >= 4), else at most 1 major in total",
        if incidents >= 4 {
            q <= 0.25
        } else {
            major <= 1
        },
        format!("{major} major of {incidents} incidents, q = {q:.3}"),
    );
    gate(
        "stranded cars over the 3 races <= 1",
        stranded <= 1,
        format!("{stranded}"),
    );
    for r in &races {
        gate(
            &format!("{}: at least 8 completions and 8 overtakes", r.label),
            r.completions >= 8 && r.overtakes >= 8,
            format!("completions {}, overtakes {}", r.completions, r.overtakes),
        );
        gate(
            &format!(
                "{}: at most 120 overtakes and no ping-pong (<= 3 swaps of a pair in 2 laps)",
                r.label
            ),
            r.overtakes <= 120 && r.max_pair_swaps <= 3,
            format!(
                "overtakes {}, most swaps of one pair in two laps {}",
                r.overtakes, r.max_pair_swaps
            ),
        );
        gate(
            &format!(
                "{}: 0 contacts that involve no engagement pair (outside the excluded windows)",
                r.label
            ),
            r.nonpair_outside_excluded == 0,
            format!("{}", r.nonpair_outside_excluded),
        );
        gate(
            &format!("{}: criteria 1-4 and no deadlock", r.label),
            r.criteria_failing.is_empty() && r.deadlock_events == 0,
            format!(
                "failing [{}], deadlock events {}",
                r.criteria_failing, r.deadlock_events
            ),
        );
    }
    // Information only: 95 % intervals and the per-race counts.
    let (plo, phi) = clopper_pearson_95(episodes, attacks);
    let (llo, lhi) = garwood_95(incidents, hours);
    let (slo, shi) = garwood_95(stranded, hours);
    println!("INFO p = {p:.4}, Clopper-Pearson 95 % [{plo:.4}, {phi:.4}]");
    println!("INFO lambda = {lambda:.3} per race-hour, Garwood 95 % [{llo:.3}, {lhi:.3}]");
    println!(
        "INFO stranded rate = {:.3} per race-hour, Garwood 95 % [{slo:.3}, {shi:.3}]",
        stranded as f64 / hours
    );
    if incidents >= 1 {
        let (qlo, qhi) = clopper_pearson_95(major, incidents);
        println!("INFO major share q = {q:.3}, Clopper-Pearson 95 % [{qlo:.3}, {qhi:.3}]");
    }
    println!(
        "R.1a VERDICT: {}",
        if failures.is_empty() { "PASS" } else { "FAIL" }
    );
    assert!(
        failures.is_empty(),
        "R.1a pooled gates failed: {failures:?}"
    );
}

// ---------------------------------------------------------------------------------------
// Phase 6C (`docs/phase-6c-strategy.md` section 10). Evidence: target/pb2-accept-6c.
// ---------------------------------------------------------------------------------------

const C6_DIR: &str = "pb2-accept-6c6";

fn c6_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(C6_DIR)
}

fn c6_mixed(n: u64) -> bool {
    n >= 7
}

/// One acceptance race: `PB2_6C_RUN` = "<n>,<arm>", n in 1..=12 selects seed 0x6C0A_0050 + n
/// (contract section 15).
#[test]
#[ignore = "Phase 6C acceptance race, preregistered in section 10"]
fn pb2_6c_run() {
    let spec = std::env::var("PB2_6C_RUN").expect("PB2_6C_RUN");
    let (n, arm) = spec.split_once(',').unwrap();
    let n: u64 = n.parse().unwrap();
    let label: &'static str = Box::leak(format!("6c_{n:02}_{arm}").into_boxed_str());
    let strategy = match arm {
        "all" | "again" => crate::phase6b::StrategyArm::All,
        "odd" => crate::phase6b::StrategyArm::Odd,
        "even" => crate::phase6b::StrategyArm::Even,
        "none" => crate::phase6b::StrategyArm::None,
        _ => panic!("arm"),
    };
    let result = runner::run(&runner::RunOptions {
        seed: 0x6C0A_0050 + n,
        ticks: identity::DURATION_SIM_TICKS,
        dir: C6_DIR,
        label,
        require_exposure: false,
        mixed: c6_mixed(n),
        consumables: Some(sim_core::ConsumablesConfig::race_default()),
        pits: true,
        strategy,
    });
    println!("{}", result.summary);
    for c in &result.criteria {
        println!(
            "CRITERION {} {}: {} -- {}",
            c.number,
            c.name,
            if c.pass { "PASS" } else { "FAIL" },
            c.detail
        );
    }
}

/// Fail-fast check of one finished 6C race (docs/sim-speedup-proposals.md (a); used only when
/// an acceptance preregisters it). `PB2_6C_RUN = "n,arm"`. Reads the race through `c6_read`, the
/// pool's own reader, and applies the pool's zero-tolerance rows to a strategy arm (`all`, `odd`,
/// `even`): `10.3 hard criteria` (any of 1, 3, 5, 6, 7, 13, 14 failing) and `Beached, episodes
/// over 60 s or open (zero)`; for `again`, the `rerun digest` row against `all` once both exist.
/// A control race (`none`) is never fail-fast. Prints `FAILFAST yes -- row: detail` or
/// `FAILFAST no`; it never fails itself and changes nothing.
#[test]
#[ignore = "acceptance fail-fast check, run by tools/accept-6c.sh"]
fn pb2_6c_failfast() {
    let spec = std::env::var("PB2_6C_RUN").expect("PB2_6C_RUN");
    let (n, arm) = spec.split_once(',').unwrap();
    let n: u64 = n.parse().unwrap();
    let mut hits: Vec<String> = Vec::new();
    match arm {
        "all" | "odd" | "even" => {
            // The same lists and sums as pb2_6c_pool's rows.
            let hard = [1u32, 3, 5, 6, 7, 13, 14];
            let r = c6_read(n, arm);
            let bad: Vec<u32> = r.failing.iter().copied().filter(|c| hard.contains(c)).collect();
            if !bad.is_empty() {
                hits.push(format!("10.3 hard criteria: {n} {arm} {bad:?}"));
            }
            let zero = r.beached + r.long_or_open;
            if zero != 0.0 {
                hits.push(format!(
                    "Beached, episodes over 60 s or open (zero): {n} {arm} {zero} (Beached {}, over 60 s or open {})",
                    r.beached, r.long_or_open
                ));
            }
        }
        _ => {}
    }
    // The rerun row, whichever of `1,all` and `1,again` finishes second.
    if n == 1 && (arm == "again" || arm == "all") {
        let d = |l: &str| std::fs::read_to_string(c6_dir().join(format!("{l}.digest"))).ok();
        if let (Some(a), Some(b)) = (d("6c_01_all"), d("6c_01_again")) {
            if a != b {
                hits.push(format!("rerun digest: {} vs {}", a.trim(), b.trim()));
            }
        }
    }
    if hits.is_empty() {
        println!("FAILFAST no");
    } else {
        println!("FAILFAST yes -- {}", hits.join("; "));
    }
}

/// Perf: R2 with strategists against none (section 10.3).
#[test]
#[ignore = "Phase 6C perf"]
fn pb2_6c_perf() {
    let mut wall = Vec::new();
    for strategy in [
        crate::phase6b::StrategyArm::None,
        crate::phase6b::StrategyArm::All,
    ] {
        let start = std::time::Instant::now();
        let _ = runner::run(&runner::RunOptions {
            seed: identity::SEED_R2,
            ticks: identity::DURATION_SIM_TICKS,
            dir: "pb2-perf-6c",
            label: "perf",
            require_exposure: false,
            mixed: false,
            consumables: Some(sim_core::ConsumablesConfig::race_default()),
            pits: true,
            strategy,
        });
        wall.push(start.elapsed().as_secs_f64());
    }
    let ratio = wall[1] / wall[0];
    println!(
        "PERF none {:.1} s, strategy {:.1} s, ratio {ratio:.3} (gate <= 1.10)",
        wall[0], wall[1]
    );
    assert!(ratio <= 1.10);
}

/// The number right after `key` in `text`.
fn c6_num_after(text: &str, key: &str) -> Option<f64> {
    let rest = &text[text.find(key)? + key.len()..];
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

#[derive(Default)]
struct C6Race {
    /// (arm, pre, final, call to zone, modes)
    cars: Vec<(bool, i64, i64, f64, [f64; 3])>,
    /// Stop lap of each box decision.
    stop_laps: Vec<u32>,
    undercuts: Vec<bool>,
    undercut_attempts: u32,
    merge_contact: bool,
    failing: Vec<u32>,
    episodes: f64,
    big: f64,
    contact_runs: f64,
    pit: Vec<u32>,
    /// Contacts after tick 1000 as (tick, s), for counting incidents.
    contacts: Vec<(u64, f64)>,
    /// Criterion 11's episodes as (s, duration [s]).
    excursions: Vec<(f64, f64)>,
    /// Episodes over 60 s plus those open at the finish.
    long_or_open: f64,
    beached: f64,
}

fn c6_read(n: u64, arm: &str) -> C6Race {
    let dir = c6_dir();
    let label = format!("6c_{n:02}_{arm}");
    let read = |ext: &str| {
        std::fs::read_to_string(dir.join(format!("{label}.{ext}")))
            .unwrap_or_else(|_| panic!("{label}.{ext}"))
    };
    let mut r = C6Race::default();
    for l in read("strat").lines() {
        if l.starts_with("CAR ") {
            let a = c6_num_after(l, " arm ").unwrap() == 1.0;
            let pre = c6_num_after(l, " pre ").unwrap() as i64;
            let fin = c6_num_after(l, " final ").unwrap() as i64;
            let cz = c6_num_after(l, " call_zone ").unwrap();
            let m = &l[l.find("modes [").unwrap() + 7..l.len() - 1];
            let v: Vec<f64> = m.split(", ").map(|x| x.parse().unwrap()).collect();
            r.cars.push((a, pre, fin, cz, [v[0], v[1], v[2]]));
        } else if l.starts_with("BOX ") {
            r.stop_laps.push(c6_num_after(l, " lap ").unwrap() as u32);
            if l.contains("Undercut") {
                r.undercut_attempts += 1;
            }
        } else if l.starts_with("UNDERCUT ") {
            r.undercuts.push(l.ends_with("true"));
        }
    }
    let sum = read("summary.txt");
    for l in sum.lines() {
        if let Some(rest) = l.strip_prefix("criterion ") {
            let num: u32 = rest.split_whitespace().next().unwrap().parse().unwrap();
            if l.contains("): FAIL") {
                r.failing.push(num);
            }
            if num == 11 {
                r.episodes = c6_num_after(l, "-- episodes ").unwrap_or(0.0);
                r.long_or_open = c6_num_after(l, "(120 s after a Crawl) ").unwrap_or(0.0)
                    + c6_num_after(l, "open at the finish ").unwrap_or(0.0);
                for part in l.split("; ") {
                    if let (Some(s), Some(d)) = (c6_num_after(part, " s "), c6_num_after(part, " dur ")) {
                        if part.contains("car ") && part.contains(" tick ") {
                            r.excursions.push((s, d));
                        }
                    }
                }
            }
            if num == 12 {
                r.big = c6_num_after(l, "episodes with a peak > 8 m ").unwrap_or(0.0);
                r.beached = c6_num_after(l, "Beached cars ").unwrap_or(0.0);
            }
        }
        if let Some(t) = l.strip_prefix("  tick ").filter(|t| t.contains(" depth ") && !t.contains("attributable contact")) {
            let tick: u64 = t.split(':').next().unwrap().parse().unwrap_or(0);
            let s_at = c6_num_after(t, " at s=").unwrap_or(0.0);
            if tick > 1000 {
                r.contact_runs += 1.0;
                r.contacts.push((tick, s_at));
            }
            if tick > 90_000 && (1040.0..=1110.0).contains(&s_at) {
                r.merge_contact = true;
            }
        }
    }
    r.pit = read("pitrow")
        .split_whitespace()
        .map(|x| x.parse().unwrap())
        .collect();
    r
}

/// The pool of section 10: reads what the races wrote.
#[test]
#[ignore = "Phase 6C pool, after the races"]
fn pb2_6c_pool() {
    let mut ok = true;
    let mut row = |name: &str, pass: bool, detail: String| {
        ok &= pass;
        println!("POOL {name}: {} -- {detail}", if pass { "PASS" } else { "FAIL" });
    };
    let seeds: Vec<u64> = (1..=12).collect();
    let all: Vec<C6Race> = seeds.iter().map(|&n| c6_read(n, "all")).collect();
    let none: Vec<C6Race> = seeds.iter().map(|&n| c6_read(n, "none")).collect();
    // 10.3 per race.
    // Section 13: criteria 2, 11, 12 become a rate; these stay per-race gates.
    let hard = [1u32, 3, 5, 6, 7, 13, 14];
    let bad: Vec<(u64, Vec<u32>)> = seeds
        .iter()
        .zip(&all)
        .map(|(&n, r)| {
            (
                n,
                r.failing.iter().copied().filter(|c| hard.contains(c)).collect(),
            )
        })
        .filter(|x: &(u64, Vec<u32>)| !x.1.is_empty())
        .collect();
    row("10.3 hard criteria, every strategy race", bad.is_empty(), format!("{bad:?}"));
    let half: Vec<(u64, &str, Vec<u32>)> = seeds
        .iter()
        .flat_map(|&n| [(n, "odd"), (n, "even")])
        .map(|(n, a)| {
            let f = c6_read(n, a).failing;
            (n, a, f.into_iter().filter(|c| hard.contains(c)).collect())
        })
        .filter(|x: &(u64, &str, Vec<u32>)| !x.2.is_empty())
        .collect();
    row("10.3 hard criteria, half-field races", half.is_empty(), format!("{half:?}"));
    let arms: Vec<C6Race> = seeds
        .iter()
        .flat_map(|&n| ["all", "odd", "even"].map(|a| c6_read(n, a)))
        .collect();
    let merges = arms.iter().filter(|r| r.merge_contact).count();
    let merges_ctl = none.iter().filter(|r| r.merge_contact).count();
    let (sa, sc) = (merges as f64 / arms.len() as f64, merges_ctl as f64 / none.len() as f64);
    row(
        "pit-merge contact races (relaxed, 13.1 item 4)",
        sa <= sc + 0.10,
        format!("strategy {merges} of {}, control {merges_ctl} of {}", arms.len(), none.len()),
    );
    // 13.1 items 1 and 2.
    let in_entry = |s: f64| (3660.0..=3830.0).contains(&s);
    let rate_fail = |r: &C6Race| {
        let others = r.excursions.iter().filter(|e| !in_entry(e.0)).count();
        r.failing.contains(&2) || r.failing.contains(&12) || others > 6
    };
    let zero = |r: &C6Race| r.beached + r.long_or_open;
    let z: f64 = arms.iter().map(zero).sum();
    row("Beached, episodes over 60 s or open (zero)", z == 0.0, format!("{z}"));
    let fa_r = all.iter().filter(|r| rate_fail(r)).count();
    let fn_r = none.iter().filter(|r| rate_fail(r)).count();
    row(
        "criteria 2, 11, 12 on the pairs (relaxed, 13.1 item 1)",
        fa_r <= fn_r + 1,
        format!("strategy {fa_r}, control {fn_r}"),
    );
    let farms = arms.iter().filter(|r| rate_fail(r)).count();
    row(
        "criteria 2, 11, 12, all strategy arms (relaxed, 13.1 item 1)",
        farms <= 4,
        format!("{farms} of {}", arms.len()),
    );
    let entries: Vec<usize> = arms
        .iter()
        .map(|r| r.excursions.iter().filter(|e| in_entry(e.0)).count())
        .collect();
    let worst_entry = entries.iter().copied().max().unwrap_or(0);
    let mean_entry = entries.iter().sum::<usize>() as f64 / entries.len() as f64;
    let longest_entry = arms
        .iter()
        .flat_map(|r| r.excursions.iter().filter(|e| in_entry(e.0)).map(|e| e.1))
        .fold(0.0f64, f64::max);
    row(
        "pit-entry excursions (13.1 item 2): per race <= 7, mean <= 4.0, each <= 7.0 s",
        worst_entry <= 7 && mean_entry <= 4.0 && longest_entry <= 7.0,
        format!("worst {worst_entry}, mean {mean_entry:.2}, longest {longest_entry:.1} s"),
    );
    let mut no_box = 0;
    for r in &arms {
        let strat = r.cars.iter().filter(|c| c.0).count();
        no_box += strat.saturating_sub(r.stop_laps.len());
    }
    row("strategy cars at the backstop", no_box == 0, format!("{no_box}"));
    let fail4 = arms.iter().filter(|r| r.failing.contains(&4)).count();
    row(
        "criterion 4, all strategy arms (relaxed, 12.2)",
        fail4 as f64 <= 0.25 * arms.len() as f64,
        format!("{fail4} of {}", arms.len()),
    );
    let mut pit = vec![0u32; 6];
    for r in &all {
        for (a, b) in pit.iter_mut().zip(&r.pit) {
            *a += b;
        }
    }
    let limits = [13u32, 2, 2, 5, 2];
    let names = ["ServedOffMark", "Unserved", "UnsafeRelease", "pit contact", "forced"];
    for k in 0..5 {
        row(
            names[k],
            pit[k] <= limits[k],
            format!("{} of {} stops (limit {})", pit[k], pit[5], limits[k]),
        );
    }
    row("ended stops", pit[5] == 288, format!("{}", pit[5]));
    let cz = all
        .iter()
        .flat_map(|r| r.cars.iter().map(|c| c.3))
        .fold(0.0f64, f64::max);
    row("call to zone <= 120 s", cz <= 120.0, format!("largest {cz:.1} s"));
    let digest = |l: &str| {
        std::fs::read_to_string(c6_dir().join(format!("{l}.digest")))
            .unwrap()
    };
    row(
        "rerun digest",
        digest("6c_01_all") == digest("6c_01_again"),
        digest("6c_01_again").trim().to_string(),
    );
    // 10.4.
    let fails = |v: &[C6Race]| {
        v.iter()
            .filter(|r| r.failing.contains(&4))
            .count()
    };
    let total = |v: &[C6Race], f: &dyn Fn(&C6Race) -> f64| v.iter().map(f).sum::<f64>();
    let (fa, fn_) = (fails(&all), fails(&none));
    row("races failing 4 (relaxed, 12.2)", fa <= fn_ + 2, format!("strategy {fa}, control {fn_}"));
    let (a, b) = (total(&all, &|r| r.episodes), total(&none, &|r| r.episodes));
    row("1b episodes", a <= b * 1.25 + 6.0, format!("strategy {a}, control {b}"));
    let (a, b) = (total(&all, &|r| r.big), total(&none, &|r| r.big));
    row("peaks > 8 m", a <= b + 3.0, format!("strategy {a}, control {b}"));
    // 13.1 item 3: contact lines within 10 s and 100 m are one incident.
    let incidents = |r: &C6Race| {
        let mut n = 0.0;
        let mut last: Option<(u64, f64)> = None;
        for &(tick, s) in &r.contacts {
            let same = last.is_some_and(|(t0, s0)| tick - t0 <= 600 && (s - s0).abs() <= 100.0);
            if !same {
                n += 1.0;
            }
            last = Some((tick, s));
        }
        n
    };
    let (a, b) = (total(&all, &incidents), total(&none, &incidents));
    row(
        "contact incidents after tick 1000 (relaxed, 13.1 item 3)",
        a <= b * 1.5 + 3.0,
        format!("strategy {a}, control {b}"),
    );
    // 10.5.
    let mut laps: Vec<u32> = Vec::new();
    let mut distinct_min = u32::MAX;
    let (mut first_two, mut largest, mut stops) = (0.0, 0.0f64, 0.0);
    for r in &all {
        let mut d: Vec<u32> = r.stop_laps.clone();
        d.sort_unstable();
        let first = d.first().copied().unwrap_or(0);
        first_two += d.iter().filter(|&&l| l <= first + 1).count() as f64;
        stops += d.len() as f64;
        let mut u = d.clone();
        u.dedup();
        distinct_min = distinct_min.min(u.len() as u32);
        for x in &u {
            let n = d.iter().filter(|l| *l == x).count() as f64 / d.len().max(1) as f64;
            largest = largest.max(n);
        }
        laps.extend(d);
    }
    let share = first_two / stops;
    row("first two window laps", (0.30..=0.85).contains(&share), format!("{:.1} %", share * 100.0));
    row("largest share on a lap", largest <= 0.60, format!("{:.1} %", largest * 100.0));
    row("distinct stop laps", distinct_min >= 4, format!("least {distinct_min}"));
    let att: u32 = all.iter().map(|r| r.undercut_attempts).sum();
    row("undercut attempts", att >= 30, format!("{att}"));
    let scored: Vec<bool> = all.iter().flat_map(|r| r.undercuts.iter().copied()).collect();
    let worked = scored.iter().filter(|x| **x).count() as f64 / scored.len().max(1) as f64;
    row(
        "undercuts that worked",
        (0.05..=0.70).contains(&worked),
        format!("{:.1} % of {}", worked * 100.0, scored.len()),
    );
    let rank = |v: &[C6Race]| {
        let (mut t, mut n) = (0.0, 0.0);
        for r in v {
            for c in &r.cars {
                t += (c.1 - c.2).abs() as f64;
                n += 1.0;
            }
        }
        t / n
    };
    let (ra, rn) = (rank(&all), rank(&none));
    row("mean |rank change|", (0.5..=4.0).contains(&ra), format!("strategy {ra:.2}, control {rn:.2}"));
    let mut m = [0.0; 3];
    for c in all.iter().flat_map(|r| &r.cars) {
        for k in 0..3 {
            m[k] += c.4[k];
        }
    }
    let t: f64 = m.iter().sum();
    row("Push share", m[0] / t <= 0.45, format!("{:.1} %", m[0] / t * 100.0));
    row("Normal share", m[1] / t >= 0.40, format!("{:.1} %", m[1] / t * 100.0));
    row("Save share", m[2] / t >= 0.01, format!("{:.1} %", m[2] / t * 100.0));
    let mut diffs: Vec<f64> = Vec::new();
    let mut seed_means: Vec<f64> = Vec::new();
    for &n in &seeds {
        let first = diffs.len();
        let (o, e) = (c6_read(n, "odd"), c6_read(n, "even"));
        for i in 0..o.cars.len() {
            let (on, off) = if o.cars[i].0 { (o.cars[i], e.cars[i]) } else { (e.cars[i], o.cars[i]) };
            diffs.push(((off.2 - off.1) - (on.2 - on.1)) as f64);
        }
        let v = &diffs[first..];
        seed_means.push(v.iter().sum::<f64>() / v.len().max(1) as f64);
    }
    let k = seed_means.len() as f64;
    let m_seed = seed_means.iter().sum::<f64>() / k;
    let se = (seed_means.iter().map(|d| (d - m_seed).powi(2)).sum::<f64>() / (k - 1.0)).sqrt() / k.sqrt();
    row(
        "does it pay: small edge, not shown (relaxed, 12.2)",
        (0.2..=3.0).contains(&m_seed) && m_seed - 2.0 * se >= -0.2,
        format!("{m_seed:+.3} places, se {se:.3}, seeds {seed_means:.2?}"),
    );
    let mean = diffs.iter().sum::<f64>() / diffs.len().max(1) as f64;
    let sd = (diffs.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / diffs.len().max(1) as f64).sqrt();
    println!("INFO per car: {mean:+.3} places, n {}, sd {sd:.2}", diffs.len());
    assert!(ok, "Phase 6C pool failed");
}
