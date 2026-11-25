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
    let tag = std::env::var("PB2_EXPLORE_TAG").unwrap_or_default();
    let label: &'static str = Box::leak(format!("x{seed}{arm}{tag}").into_boxed_str());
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
// Acceptance option 2 (docs/acceptance-review.md, chosen by the user on 2026-11-13; contract text
// docs/acceptance-option-2.md): REG judged on the hard rows, and C8 from two short R2 runs.
// ---------------------------------------------------------------------------------------

/// The per-race hard rows (1a, 3, 5, pit stops 6, DNF 7, forbidden F1 F2 F5 F6 13, rated rows per
/// run 14), the rows every race of option 2 must pass.
const HARD_ROWS: [u32; 7] = [1, 3, 5, 6, 7, 13, 14];

/// REG (`0x6B0E_0021`, 126 000 ticks, R2 field) judged on the hard rows only: its named check (no
/// stall retirements, every car an outcome) is criteria 6, 7 and 13; the incident criteria are
/// printed and not judged (option 2).
#[test]
#[ignore = "acceptance option 2: REG on the hard rows"]
fn pb2_6b_reg_hard() {
    let result = runner::run(&runner::RunOptions {
        seed: 0x6B0E_0021,
        ticks: PROC_TICKS,
        dir: "pb2-accept-6b",
        label: "6b_reg",
        require_exposure: false,
        mixed: false,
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
        if !c.pass && HARD_ROWS.contains(&c.number) {
            failing.push(c.number);
        }
    }
    assert!(failing.is_empty(), "REG hard rows failing {failing:?}");
}

/// Ticks of the two C8 runs: past R2's first call (tick 92 456 on the code of the eighth
/// acceptance). `pb2_c8_check` fails when the first call is not before this tick.
const C8_TICKS: u64 = 93_000;

/// One half of C8: R2 (seed, field and consumables of 6B R2) to `C8_TICKS`, pits on
/// (`PB2_C8=on`) or off (`off`, as 6A R2). Writes the isolation hashes to `PB2_ISO_FILE`; the
/// pits-on half also writes its first call tick to `<PB2_ISO_FILE>.call`. No criterion is judged
/// (the run stops mid-race).
#[test]
#[ignore = "acceptance option 2: one C8 half"]
fn pb2_c8_run() {
    let on = match std::env::var("PB2_C8").as_deref() {
        Ok("on") => true,
        Ok("off") => false,
        _ => panic!("PB2_C8=on|off"),
    };
    let iso = std::env::var("PB2_ISO_FILE").expect("PB2_ISO_FILE");
    let result = runner::run(&runner::RunOptions {
        seed: identity::SEED_R2,
        ticks: C8_TICKS,
        dir: "pb2-c8",
        label: if on { "c8_on" } else { "c8_off" },
        require_exposure: false,
        mixed: false,
        consumables: Some(sim_core::ConsumablesConfig::race_default()),
        pits: on,
        strategy: crate::phase6b::StrategyArm::None,
    });
    if on {
        let c6 = result.criteria.iter().find(|c| c.number == 6).expect("criterion 6");
        let call = c6_num_after(&c6.detail, "first call tick Some(").map(|x| x as u64);
        let text = call.map_or("none".to_string(), |t| t.to_string());
        std::fs::write(format!("{iso}.call"), format!("{text}\n")).expect("call file");
        println!("C8 first call tick {call:?}");
    }
}

/// C8 (6B contract: R2 car-state hashes with pits on equal those with pits off at every sample
/// before the first call), from the two halves: `PB2_C8_ON`, `PB2_C8_OFF` = the isolation files.
/// Fails when a sample before the first call differs, when the first call is missing or not
/// before `C8_TICKS`, or when the halves do not have the same samples before the call.
#[test]
#[ignore = "acceptance option 2: C8 from the two halves"]
fn pb2_c8_check() {
    let on = std::env::var("PB2_C8_ON").expect("PB2_C8_ON");
    let off = std::env::var("PB2_C8_OFF").expect("PB2_C8_OFF");
    let call: u64 = std::fs::read_to_string(format!("{on}.call"))
        .expect("call file")
        .trim()
        .parse()
        .expect("C8: no first call before C8_TICKS");
    assert!(call < C8_TICKS, "C8: first call {call} not before {C8_TICKS}");
    let samples = |p: &str| -> Vec<(u64, String)> {
        std::fs::read_to_string(p)
            .unwrap_or_else(|_| panic!("{p}"))
            .lines()
            .filter_map(|l| l.strip_prefix("S "))
            .map(|l| {
                let (t, rest) = l.split_once(' ').unwrap_or((l, ""));
                (t.parse::<u64>().unwrap(), rest.to_string())
            })
            .filter(|(t, _)| *t < call)
            .collect()
    };
    let (a, b) = (samples(&on), samples(&off));
    assert!(
        !a.is_empty() && a.len() == b.len(),
        "C8: samples before the call {} vs {}",
        a.len(),
        b.len()
    );
    let diff = a.iter().zip(&b).find(|(x, y)| x != y).map(|(x, _)| x.0);
    println!(
        "C8 {}: {} samples before the first call (tick {call}) compared, first difference {diff:?}",
        if diff.is_none() { "PASS" } else { "FAIL" },
        a.len()
    );
    assert!(diff.is_none(), "C8 failed");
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

const C6_DIR: &str = "pb2-accept-ov9";

fn c6_dir() -> std::path::PathBuf {
    // `PB2_6C_DIR` reads a recorded run elsewhere (the interim check and its back-test; races
    // always write to C6_DIR).
    if let Ok(d) = std::env::var("PB2_6C_DIR") {
        return std::path::PathBuf::from(d);
    }
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .join(C6_DIR)
}

fn c6_mixed(n: u64) -> bool {
    n >= 7
}

/// One acceptance race: `PB2_6C_RUN` = "<n>,<arm>", n in 1..=12 selects seed 0x6C0A_0080 + n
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
        seed: 0x6C0A_0080 + n,
        ticks: identity::DURATION_SIM_TICKS,
        // `PB2_6C_OUT`: another directory under `target/` (exploration runs side by side).
        dir: std::env::var("PB2_6C_OUT").map_or(C6_DIR, |d| &*Box::leak(d.into_boxed_str())),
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

/// Launch orders for the interim check (docs/sim-speedup.md section 10). Every order holds the
/// same 49 races; `1,again` goes first so that the rerun row is judged with `1,all`.
fn c6_order(kind: &str) -> Vec<(u64, &'static str)> {
    let mut v: Vec<(u64, &'static str)> = vec![(1, "again")];
    let arms = ["all", "odd", "even"];
    match kind {
        "arms-first" => {
            v.extend((1..=12).flat_map(|n| arms.map(|a| (n, a))));
            v.extend((1..=12).map(|n| (n, "none")));
        }
        "control-first" => {
            v.extend((1..=12).map(|n| (n, "none")));
            v.extend((1..=12).flat_map(|n| arms.map(|a| (n, a))));
        }
        "seed" => v.extend((1..=12).flat_map(|n| ["all", "odd", "even", "none"].map(|a| (n, a)))),
        // Design A (section 14): the 25 races, strategy races first.
        "a" => {
            v.extend((1..=12).map(|n| (n, "all")));
            v.extend((1..=12).map(|n| (n, "none")));
        }
        _ => panic!("order {kind}"),
    }
    v
}

/// An acceptance design (docs/sim-speedup.md section 14). `NOW`: the 49 races (12 seeds x all,
/// odd, even, none, plus the rerun). `A` (user's decision 2026-11-13): 25 races, 12 seeds x
/// (all, none) plus the rerun, 60 min; no half-field races, so no half-field hard row and no
/// "does it pay" (measured once by `pb2_6c_pay`). Count bounds over strategy arms scale by `ea`,
/// the allowed excess of the pair rows by `ep` (`docs/evidence/sim-speedup/
/// design-options-calibrated.py`: `ea = m * arms / 36`, `ep = m * seeds / 12`, `m = 1.25` for A,
/// calibrated so that correct code passes about 0.6). Rates and per-race rows keep their bounds.
/// `ctl` (option 2, docs/acceptance-review.md): the controls are judged too: the hard rows on
/// every control race, the pit pool over strategy and control races (rates of 6B's pool), and at
/// most 2 of the 12 controls failing an incident criterion (2, 4, 11, 12 or the rate rule).
#[derive(Clone, Copy)]
struct C6Design {
    half: bool,
    ea: f64,
    ep: f64,
    ctl: bool,
}
const C6_NOW: C6Design = C6Design { half: true, ea: 1.0, ep: 1.0, ctl: false };
const C6_A: C6Design = C6Design { half: false, ea: 1.25 * 12.0 / 36.0, ep: 1.25, ctl: false };
const C6_O2: C6Design = C6Design { ctl: true, ..C6_A };

/// Pool limits of the pit rows (ServedOffMark, Unserved, UnsafeRelease, pit contact, forced) for
/// `stops`: 6B's rates per 360 stops (16, 3, 3, 6), rounded as the 6C pool's 288-stop limits
/// (13, 2, 2, 5) are, and forced at most 2.
fn c6_pit_limits(stops: u32) -> [u32; 5] {
    let r = |per360: f64| (stops as f64 * per360 / 360.0).round() as u32;
    [r(16.0), r(3.0), r(3.0), r(6.0), 2]
}


// Stage C (user's decision 2026-11-21: "Use real rates"): with the controls (option 2) the
// incident rows are judged against real GT3 sprint races instead of near zero. Source: the
// official stewards' decisions and final classifications of the ten 60-minute races of the 2026
// GT World Challenge Europe Sprint Cup (Brands Hatch, Misano, Magny-Cours, Zandvoort, Barcelona;
// 41.7 starters on average), scaled to the simulator's 24 cars (x 24 / 41.7; first written for
// 22 cars by mistake, corrected 2026-11-22):
// - at-fault contacts (collisions and forcing off penalised by the stewards, a lower bound of
//   all contacts): 38 in 10 races, 1 to 8 a race -> mean 2.19, worst 4.6;
// - safety-car and full-course-yellow periods (a car stopped, crashed or beached): 18 in 9 races,
//   0 to 3 a race -> mean 1.15, worst 1.7;
// - retirements: 38 of 417 starters (9.1 %) -> 2.19 a race, worst 6 -> 3.5 (criterion 7, at most 3,
//   is inside it and stays a hard row).
// The simulator's at-fault contacts are the rear-end runs (criterion 2) plus one for a race with
// attributable blue-flag contact (criterion 4); its stopped or crashed cars are the excursion
// episodes with a peak beyond 8 m (criterion 12). Wide runs (criterion 11, at most 6 outside the
// pit entry) are far fewer than the real track-limit breaches and keep their bound.
const C6_REAL_CONTACT_RACE_MAX: f64 = 4.0;
const C6_REAL_CONTACT_MEAN_MAX: f64 = 2.19;
const C6_REAL_DEEP_RACE_MAX: f64 = 2.0;
const C6_REAL_DEEP_MEAN_MAX: f64 = 1.15;
const C6_WIDE_RACE_MAX: usize = 6;
/// Stage C: retirements (each a Beached car, criterion 7: at most 3 a race) [a race].
const C6_REAL_RETIRE_MEAN_MAX: f64 = 2.19;

/// Stage C: the simulator's at-fault contacts in a race (see `C6_REAL_CONTACT_RACE_MAX`).
fn c6_at_fault(r: &C6Race) -> f64 {
    r.rear_runs + if r.bf_contact_ticks > 0.0 { 1.0 } else { 0.0 }
}

/// Stage C: wide runs outside the pit entry.
fn c6_wide(r: &C6Race) -> usize {
    r.excursions.iter().filter(|e| !(3660.0..=3830.0).contains(&e.0)).count()
}

/// Stage C rows over every race of the pool (strategy and control): (name, pass, detail).
/// `complete` is false while races are missing (the interim check): the means are then judged
/// only on their certain part, the sums so far over every planned race (they only grow).
fn c6_real_rows(races: &[&C6Race], planned: usize, complete: bool) -> Vec<(String, bool, String)> {
    let mut out = Vec::new();
    let worst = |f: &dyn Fn(&C6Race) -> f64| races.iter().map(|r| f(r)).fold(0.0f64, f64::max);
    let sum = |f: &dyn Fn(&C6Race) -> f64| races.iter().map(|r| f(r)).sum::<f64>();
    let n = planned as f64;
    let (wc, sc) = (worst(&c6_at_fault), sum(&c6_at_fault));
    out.push((
        format!("at-fault contacts in a race <= {C6_REAL_CONTACT_RACE_MAX} (real, stage C)"),
        wc <= C6_REAL_CONTACT_RACE_MAX,
        format!("worst {wc}"),
    ));
    out.push((
        format!("at-fault contacts a race, mean <= {C6_REAL_CONTACT_MEAN_MAX} (real, stage C)"),
        sc / n <= C6_REAL_CONTACT_MEAN_MAX,
        format!("{sc} in {} races{}", races.len(), if complete { "" } else { " so far" }),
    ));
    let (wd, sd) = (worst(&|r| r.big), sum(&|r| r.big));
    out.push((
        format!("stopped or crashed cars (peak > 8 m) in a race <= {C6_REAL_DEEP_RACE_MAX} (real, stage C)"),
        wd <= C6_REAL_DEEP_RACE_MAX,
        format!("worst {wd}"),
    ));
    out.push((
        format!("stopped or crashed cars (peak > 8 m) a race, mean <= {C6_REAL_DEEP_MEAN_MAX} (real, stage C)"),
        sd / n <= C6_REAL_DEEP_MEAN_MAX,
        format!("{sd} in {} races{}", races.len(), if complete { "" } else { " so far" }),
    ));
    let sr = sum(&|r| r.retired);
    out.push((
        format!("retirements a race, mean <= {C6_REAL_RETIRE_MEAN_MAX} (real, stage C)"),
        sr / n <= C6_REAL_RETIRE_MEAN_MAX,
        format!("{sr} in {} races{}", races.len(), if complete { "" } else { " so far" }),
    ));
    let ww = races.iter().map(|r| c6_wide(r)).max().unwrap_or(0);
    out.push((
        format!("wide runs outside the pit entry in a race <= {C6_WIDE_RACE_MAX} (stage C)"),
        ww <= C6_WIDE_RACE_MAX,
        format!("worst {ww}"),
    ));
    out
}

/// Stage C information (not gates): the simulator's rates beside the real ones.
fn c6_real_info(races: &[&C6Race]) -> String {
    let n = races.len().max(1) as f64;
    let ret: f64 = races.iter().map(|r| r.retired).sum();
    let inc: f64 = races.iter().map(|r| r.contact_incidents).sum();
    format!(
        "INFO stage C, a race (real GT3 sprint, 24 cars): retirements {:.2} (real 2.19); contact incidents of any size {:.2} (real penalised ones alone 2.19)",
        ret / n,
        inc / n
    )
}

fn c6_certain_fails(get: &dyn Fn(u64, &str) -> Option<C6Race>) -> Vec<String> {
    c6_certain_fails_d(&C6_NOW, get)
}

/// The pool rows (section 10, `c6_pool_rows`) that the finished races already decide as FAIL,
/// whatever the missing races give (docs/sim-speedup.md section 10, deterministic curtailment).
/// `get(n, arm)` is `None` for a race that has not finished. Only rows that a missing race can
/// move in one direction are judged:
/// - sums, counts and maxima over strategy arms that only grow with more arms, against fixed
///   bounds (hard criteria, zero, rate and criterion-4 counts, pit-entry worst/mean/longest,
///   backstop, pit counts, call to zone, largest share on a lap, distinct stop laps), and the
///   rerun digest once both races exist;
/// - arm-against-control rows with at most 1 per control race (merge contact, the two pair
///   counts): a missing control race is counted at its best for the row (1);
/// - arm-against-control rows with an unbounded control sum (1b episodes, peaks, incidents):
///   only once every control race has finished.
///
/// Rows a missing race can move either way (ended stops, shares and ranges, undercuts, rank
/// change, modes, does it pay) are never judged early. With every race finished the result is
/// exactly the FAIL rows of `c6_pool_rows` among the judged rows (checked by
/// `pb2_6c_interim_backtest`).
fn c6_certain_fails_d(d: &C6Design, get: &dyn Fn(u64, &str) -> Option<C6Race>) -> Vec<String> {
    let mut hits: Vec<String> = Vec::new();
    let seeds = 1..=12u64;
    let hard = [1u32, 3, 5, 6, 7, 13, 14];
    let all: Vec<(u64, C6Race)> = seeds.clone().filter_map(|n| get(n, "all").map(|r| (n, r))).collect();
    let half: Vec<(u64, &str, C6Race)> = seeds
        .clone()
        .flat_map(|n| [(n, "odd"), (n, "even")])
        .filter(|_| d.half)
        .filter_map(|(n, a)| get(n, a).map(|r| (n, a, r)))
        .collect();
    let none: Vec<C6Race> = seeds.clone().filter_map(|n| get(n, "none")).collect();
    let arms: Vec<&C6Race> = all.iter().map(|x| &x.1).chain(half.iter().map(|x| &x.2)).collect();
    let m_ctl = 12 - none.len();
    let n_arms = if d.half { 36.0f64 } else { 12.0 };
    let mut fail = |name: &str, detail: String| hits.push(format!("{name}: {detail}"));

    let bad: Vec<(u64, Vec<u32>)> = all
        .iter()
        .map(|(n, r)| (*n, r.failing.iter().copied().filter(|c| hard.contains(c)).collect::<Vec<u32>>()))
        .filter(|x| !x.1.is_empty())
        .collect();
    if !bad.is_empty() {
        fail("10.3 hard criteria, every strategy race", format!("{bad:?}"));
    }
    if d.ctl {
        let badc: Vec<Vec<u32>> = none
            .iter()
            .map(|r| r.failing.iter().copied().filter(|c| hard.contains(c)).collect::<Vec<u32>>())
            .filter(|x| !x.is_empty())
            .collect();
        if !badc.is_empty() {
            fail("hard criteria and F1-F6, every control race (option 2)", format!("{badc:?}"));
        }
        // Stage C: worst-race rows and the sums so far are certain (they only grow).
        let every: Vec<&C6Race> = all.iter().map(|x| &x.1).chain(none.iter()).collect();
        for (name, pass, detail) in c6_real_rows(&every, 24, every.len() == 24) {
            if !pass {
                fail(&name, detail);
            }
        }
    }
    let badh: Vec<(u64, &str, Vec<u32>)> = half
        .iter()
        .map(|(n, a, r)| (*n, *a, r.failing.iter().copied().filter(|c| hard.contains(c)).collect::<Vec<u32>>()))
        .filter(|x| !x.2.is_empty())
        .collect();
    if !badh.is_empty() {
        fail("10.3 hard criteria, half-field races", format!("{badh:?}"));
    }
    let merges = arms.iter().filter(|r| r.merge_contact).count();
    let merges_ctl = none.iter().filter(|r| r.merge_contact).count();
    let (sa, sc_best) = (merges as f64 / n_arms, (merges_ctl + m_ctl) as f64 / 12.0);
    if !(sa <= sc_best + 0.10) {
        fail(
            "pit-merge contact races (relaxed, 13.1 item 4)",
            format!("strategy {merges} of {n_arms}, control {merges_ctl} of {} ({m_ctl} to run)", none.len()),
        );
    }
    let in_entry = |s: f64| (3660.0..=3830.0).contains(&s);
    let rate_fail = |r: &C6Race| {
        let others = r.excursions.iter().filter(|e| !in_entry(e.0)).count();
        r.failing.contains(&2) || r.failing.contains(&12) || others > 6
    };
    let open: f64 = arms.iter().map(|r| r.open).sum();
    if open != 0.0 {
        fail("episodes open at the finish, not Beached (zero)", format!("{open}"));
    }
    // Stage C: with the controls a Beached car is a retirement (judged by criterion 7 and the
    // real retirement rate); only an episode over 60 s stays here.
    let serious = |r: &C6Race| if d.ctl { r.long > 0.0 } else { r.beached + r.long > 0.0 };
    let (n1, n2) = if d.ctl { ("races with an episode over 60 s (stage C: a Beached car is a retirement)", "over 60 s on the pairs (stage C)") } else { ("races with a Beached car or an episode over 60 s (relaxed, P1)", "Beached or over 60 s on the pairs (relaxed, P1)") };
    let zs = arms.iter().filter(|r| serious(r)).count();
    if zs as f64 > 2.0 * d.ea {
        fail(n1, format!("{zs} of {n_arms}"));
    }
    let zp = all.iter().filter(|x| serious(&x.1)).count();
    let zc = none.iter().filter(|r| serious(r)).count();
    if zp as f64 > (zc + m_ctl) as f64 + 1.0 * d.ep {
        fail(
            n2,
            format!("strategy {zp}, control {zc} ({m_ctl} to run)"),
        );
    }
    if !d.ctl {
        let fa_r = all.iter().filter(|x| rate_fail(&x.1)).count();
        let fn_r = none.iter().filter(|r| rate_fail(r)).count();
        if fa_r as f64 > (fn_r + m_ctl) as f64 + 1.0 * d.ep {
            fail(
                "criteria 2, 11, 12 on the pairs (relaxed, 13.1 item 1)",
                format!("strategy {fa_r}, control {fn_r} ({m_ctl} to run)"),
            );
        }
        let farms = arms.iter().filter(|r| rate_fail(r)).count();
        if farms as f64 > 4.0 * d.ea {
            fail("criteria 2, 11, 12, all strategy arms (relaxed, 13.1 item 1)", format!("{farms} of {n_arms}"));
        }
    }
    let entries: Vec<usize> = arms
        .iter()
        .map(|r| r.excursions.iter().filter(|e| in_entry(e.0)).count())
        .collect();
    let worst_entry = entries.iter().copied().max().unwrap_or(0);
    let mean_low = entries.iter().sum::<usize>() as f64 / n_arms;
    let longest_entry = arms
        .iter()
        .flat_map(|r| r.excursions.iter().filter(|e| in_entry(e.0)).map(|e| e.1))
        .fold(0.0f64, f64::max);
    if !(worst_entry <= 7 && mean_low <= 4.0 && longest_entry <= 7.0) {
        fail(
            "pit-entry excursions (13.1 item 2): per race <= 7, mean <= 4.0, each <= 7.0 s",
            format!("worst {worst_entry}, mean so far {mean_low:.2}, longest {longest_entry:.1} s"),
        );
    }
    let mut no_box = 0;
    for r in &arms {
        let strat = r.cars.iter().filter(|c| c.0).count();
        no_box += strat.saturating_sub(r.stop_laps.len() + r.retired_no_box as usize);
    }
    if no_box != 0 {
        fail("strategy cars at the backstop (running cars, P1)", format!("{no_box}"));
    }
    let fail4 = arms.iter().filter(|r| r.failing.contains(&4)).count();
    if !(fail4 as f64 <= 9.0 * d.ea) {
        fail("criterion 4, all strategy arms (relaxed, 12.2)", format!("{fail4} of {n_arms}"));
    }
    let mut pit = vec![0u32; 6];
    for (_, r) in &all {
        for (a, b) in pit.iter_mut().zip(&r.pit) {
            *a += b;
        }
    }
    if d.ctl {
        for r in &none {
            for (a, b) in pit.iter_mut().zip(&r.pit) {
                *a += b;
            }
        }
    }
    let limits = if d.ctl { c6_pit_limits(24 * 24) } else { [13u32, 2, 2, 5, 2] };
    let names = ["ServedOffMark", "Unserved", "UnsafeRelease", "pit contact", "forced"];
    for k in 0..5 {
        if pit[k] > limits[k] {
            fail(names[k], format!("{} so far (limit {})", pit[k], limits[k]));
        }
    }
    let cz = all
        .iter()
        .flat_map(|x| x.1.cars.iter().map(|c| c.3))
        .fold(0.0f64, f64::max);
    if !(cz <= 120.0) {
        fail("call to zone <= 120 s", format!("largest {cz:.1} s"));
    }
    if let (Some(a), Some(b)) = (
        all.iter().find(|x| x.0 == 1).and_then(|x| x.1.digest.clone()),
        get(1, "again").and_then(|r| r.digest),
    ) {
        if a != b {
            fail("rerun digest", format!("{} vs {}", a.trim(), b.trim()));
        }
    }
    let fa = all.iter().filter(|x| x.1.failing.contains(&4)).count();
    let fn_ = none.iter().filter(|r| r.failing.contains(&4)).count();
    if fa as f64 > (fn_ + m_ctl) as f64 + 2.0 * d.ep {
        fail(
            "races failing 4 (relaxed, 12.2)",
            format!("strategy {fa}, control {fn_} ({m_ctl} to run)"),
        );
    }
    if m_ctl == 0 {
        let total_a = |f: &dyn Fn(&C6Race) -> f64| all.iter().map(|x| f(&x.1)).sum::<f64>();
        let total_n = |f: &dyn Fn(&C6Race) -> f64| none.iter().map(f).sum::<f64>();
        let (a, b) = (total_a(&|r| r.episodes), total_n(&|r| r.episodes));
        if !(a <= b * 1.25 + 6.0 * d.ep) {
            fail("1b episodes", format!("strategy {a} so far, control {b}"));
        }
        let (a, b) = (total_a(&|r| r.big), total_n(&|r| r.big));
        if !(a <= b + 3.0 * d.ep) {
            fail("peaks > 8 m", format!("strategy {a} so far, control {b}"));
        }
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
        let (a, b) = (total_a(&incidents), total_n(&incidents));
        if !(a <= b * 1.5 + 3.0 * d.ep) {
            fail(
                "contact incidents after tick 1000 (relaxed, 13.1 item 3)",
                format!("strategy {a} so far, control {b}"),
            );
        }
    }
    let mut largest = 0.0f64;
    let mut distinct_min = u32::MAX;
    for (_, r) in &all {
        let mut d: Vec<u32> = r.stop_laps.clone();
        d.sort_unstable();
        let mut u = d.clone();
        u.dedup();
        distinct_min = distinct_min.min(u.len() as u32);
        for x in &u {
            let n = d.iter().filter(|l| *l == x).count() as f64 / d.len().max(1) as f64;
            largest = largest.max(n);
        }
    }
    if !(largest <= 0.60) {
        fail("largest share on a lap", format!("{:.1} %", largest * 100.0));
    }
    if !all.is_empty() && distinct_min < 4 {
        fail("distinct stop laps", format!("least {distinct_min}"));
    }
    drop(fail);
    hits
}

/// The rows `c6_certain_fails` judges (their pool names).
const C6_JUDGED: [&str; 34] = [
    "races with an episode over 60 s (stage C: a Beached car is a retirement)",
    "over 60 s on the pairs (stage C)",
    "retirements a race, mean <= 2.19 (real, stage C)",
    "at-fault contacts in a race <= 4 (real, stage C)",
    "at-fault contacts a race, mean <= 2.19 (real, stage C)",
    "stopped or crashed cars (peak > 8 m) in a race <= 2 (real, stage C)",
    "stopped or crashed cars (peak > 8 m) a race, mean <= 1.15 (real, stage C)",
    "wide runs outside the pit entry in a race <= 6 (stage C)",
    "10.3 hard criteria, every strategy race",
    "hard criteria and F1-F6, every control race (option 2)",
    "controls failing an incident criterion, at most 2 of 12 (option 2)",
    "10.3 hard criteria, half-field races",
    "pit-merge contact races (relaxed, 13.1 item 4)",
    "episodes open at the finish, not Beached (zero)",
    "races with a Beached car or an episode over 60 s (relaxed, P1)",
    "Beached or over 60 s on the pairs (relaxed, P1)",
    "criteria 2, 11, 12 on the pairs (relaxed, 13.1 item 1)",
    "criteria 2, 11, 12, all strategy arms (relaxed, 13.1 item 1)",
    "pit-entry excursions (13.1 item 2): per race <= 7, mean <= 4.0, each <= 7.0 s",
    "strategy cars at the backstop (running cars, P1)",
    "criterion 4, all strategy arms (relaxed, 12.2)",
    "ServedOffMark",
    "Unserved",
    "UnsafeRelease",
    "pit contact",
    "forced",
    "call to zone <= 120 s",
    "rerun digest",
    "races failing 4 (relaxed, 12.2)",
    "1b episodes",
    "peaks > 8 m",
    "contact incidents after tick 1000 (relaxed, 13.1 item 3)",
    "largest share on a lap",
    "distinct stop laps",
];

/// Interim check of a running 6C acceptance (docs/sim-speedup.md section 10; used only when an
/// acceptance preregisters it): reads every finished race in `c6_dir()` (`PB2_6C_DIR` for a
/// recorded run) and prints `FAILFAST yes -- row: detail; ...` when the finished races already
/// decide a pool row as FAIL whatever the other races give, else `FAILFAST no`. It never fails
/// itself and changes nothing. `PB2_6C_RUN` (the race that just finished) is not needed.
#[test]
#[ignore = "acceptance interim check, run by tools/accept-6c.sh"]
fn pb2_6c_failfast() {
    let dir = c6_dir();
    let hits = c6_certain_fails(&|n, a| c6_done_in(&dir, n, a).then(|| c6_read_in(&dir, n, a)));
    if hits.is_empty() {
        println!("FAILFAST no");
    } else {
        println!("FAILFAST yes -- {}", hits.join("; "));
    }
}

/// Interim check of design A (docs/sim-speedup.md section 14): as `pb2_6c_failfast`, with the
/// rows and bounds of `C6_A`. Run by `DESIGN=A tools/accept-run.sh`.
#[test]
#[ignore = "acceptance interim check, design A, run by tools/accept-run.sh"]
fn pb2_6c_failfast_a() {
    let dir = c6_dir();
    let hits = c6_certain_fails_d(&C6_A, &|n, a| c6_done_in(&dir, n, a).then(|| c6_read_in(&dir, n, a)));
    if hits.is_empty() {
        println!("FAILFAST no");
    } else {
        println!("FAILFAST yes -- {}", hits.join("; "));
    }
}

/// Interim check of option 2 (docs/acceptance-option-2.md): as `pb2_6c_failfast_a` with `C6_O2`.
#[test]
#[ignore = "acceptance interim check, option 2, run by tools/accept-run.sh"]
fn pb2_6c_failfast_o2() {
    let dir = c6_dir();
    let hits = c6_certain_fails_d(&C6_O2, &|n, a| c6_done_in(&dir, n, a).then(|| c6_read_in(&dir, n, a)));
    if hits.is_empty() {
        println!("FAILFAST no");
    } else {
        println!("FAILFAST yes -- {}", hits.join("; "));
    }
}

/// The pool of option 2 (docs/acceptance-option-2.md): design A's rows plus the control rows.
#[test]
#[ignore = "Phase 6C pool, option 2, after the races"]
fn pb2_6c_pool_o2() {
    let (rows, info) = c6_pool_rows_d(&C6_O2, &|n, a| c6_read(n, a));
    let mut ok = true;
    for (name, pass, detail) in &rows {
        ok &= pass;
        println!("POOL {name}: {} -- {detail}", if *pass { "PASS" } else { "FAIL" });
    }
    println!("{info}");
    assert!(ok, "Phase 6C pool (option 2) failed");
}

/// The pool of design A (docs/sim-speedup.md section 14): the 25 races in `c6_dir()`.
#[test]
#[ignore = "Phase 6C pool, design A, after the races"]
fn pb2_6c_pool_a() {
    let (rows, info) = c6_pool_rows_d(&C6_A, &|n, a| c6_read(n, a));
    let mut ok = true;
    for (name, pass, detail) in &rows {
        ok &= pass;
        println!("POOL {name}: {} -- {detail}", if *pass { "PASS" } else { "FAIL" });
    }
    println!("{info}");
    assert!(ok, "Phase 6C pool (design A) failed");
}

/// Past runs re-judged by the runner's own code (docs/sim-speedup.md section 14):
/// `PB2_6C_RUNS` = ';'-separated recorded run directories. For each, the FAIL rows of the pool
/// under the current design (P1) and under design A, and whether design A's interim check with
/// every race present gives exactly A's FAIL rows among `C6_JUDGED`. A run whose files are
/// incomplete for a design is reported as such.
#[test]
#[ignore = "re-judgement of recorded runs"]
fn pb2_6c_rejudge() {
    let runs = std::env::var("PB2_6C_RUNS").expect("PB2_6C_RUNS");
    for d in runs.split(';') {
        let dir = std::path::PathBuf::from(d);
        for (label, des) in [("now (P1)", C6_NOW), ("A", C6_A), ("option 2", C6_O2)] {
            let dir2 = dir.clone();
            let r = std::panic::catch_unwind(move || {
                let get = |n: u64, a: &str| c6_read_in(&dir2, n, a);
                let (rows, _) = c6_pool_rows_d(&des, &get);
                let fails: Vec<String> = rows.iter().filter(|r| !r.1).map(|r| r.0.clone()).collect();
                let mut judged: Vec<&str> = fails.iter().map(|x| x.as_str()).filter(|x| C6_JUDGED.contains(x)).collect();
                let interim: Vec<String> = c6_certain_fails_d(&des, &|n, a| Some(get(n, a)))
                    .iter()
                    .map(|h| h.split(": ").next().unwrap().to_string())
                    .collect();
                let mut inames: Vec<&str> = interim.iter().map(|x| x.as_str()).collect();
                judged.sort_unstable();
                inames.sort_unstable();
                inames.dedup();
                (fails.clone(), judged == inames)
            });
            match r {
                Ok((f, same)) => println!(
                    "REJUDGE {d} {label}: {} {f:?} (interim with all races equal: {same})",
                    if f.is_empty() { "PASS" } else { "FAIL" }
                ),
                Err(_) => println!("REJUDGE {d} {label}: incomplete race files"),
            }
        }
    }
}

/// Back-test of the interim check on recorded runs (docs/sim-speedup.md section 10).
/// `PB2_6C_RUNS` = ';'-separated run directories with all 49 races. For each run: (1) with every
/// race present, `c6_certain_fails` must give exactly the FAIL rows of `c6_pool_rows` among
/// `C6_JUDGED` (panics otherwise); (2) for each launch order, the first job after which the check
/// stops the run. Then a bootstrap of acceptances drawn from all those races (`same`: every race
/// whole recorded seeds of the same field (all four races of one seed, so pairs stay pairs); `bad`:
/// each strategy race the union of two such races (c6_union), `PB2_6C_TRIALS` (default 4000) each: P(pool fails),
/// and per order P(stopped early), mean races run at `-P 8`, and that no stopped run passes the
/// pool (panics otherwise).
#[test]
#[ignore = "back-test of the interim check on recorded runs"]
fn pb2_6c_interim_backtest() {
    use std::collections::HashMap;
    let runs: Vec<String> = std::env::var("PB2_6C_RUNS")
        .expect("PB2_6C_RUNS")
        .split(';')
        .map(|x| x.to_string())
        .collect();
    let trials: usize = std::env::var("PB2_6C_TRIALS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4000);
    let orders = ["arms-first", "seed", "control-first"];
    // Seed blocks: the four races of one recorded seed, with its field (mixed or not).
    let mut blocks: Vec<(bool, HashMap<&'static str, C6Race>)> = Vec::new();
    for d in &runs {
        let dir = std::path::PathBuf::from(d);
        let mut races: HashMap<(u64, &'static str), C6Race> = HashMap::new();
        for (n, a) in c6_order("seed") {
            races.insert((n, a), c6_read_in(&dir, n, a));
        }
        let get = |n: u64, a: &str| races[&(n, c6_static_arm(a))].clone();
        let (rows, _) = c6_pool_rows(&get);
        let mut pool_fail: Vec<&str> = rows
            .iter()
            .filter(|r| !r.1 && C6_JUDGED.contains(&r.0.as_str()))
            .map(|r| r.0.as_str())
            .collect();
        let full: Vec<String> = c6_certain_fails(&|n, a| Some(get(n, a)))
            .iter()
            .map(|h| h.split(": ").next().unwrap().to_string())
            .collect();
        let mut full_names: Vec<&str> = full.iter().map(|x| x.as_str()).collect();
        pool_fail.sort_unstable();
        full_names.sort_unstable();
        full_names.dedup();
        assert_eq!(pool_fail, full_names, "{d}: interim rows with all races differ from the pool");
        let all_fail: Vec<&str> = rows.iter().filter(|r| !r.1).map(|r| r.0.as_str()).collect();
        println!("RUN {d}: pool FAIL rows {all_fail:?}");
        for o in orders {
            let ord = c6_order(o);
            let mut stop = None;
            for j in 1..=ord.len() {
                let done = &ord[..j];
                let h = c6_certain_fails(&|n, a| done.contains(&(n, c6_static_arm(a))).then(|| get(n, a)));
                if !h.is_empty() {
                    stop = Some((j, ord[j - 1], h));
                    break;
                }
            }
            match stop {
                Some((j, (n, a), h)) => println!(
                    "  {o}: stop after job {j} of 49 ({n},{a}), races run {} -- {}",
                    (j + 7).min(49),
                    h.join("; ")
                ),
                None => println!("  {o}: no stop"),
            }
        }
        for n in 1..=12u64 {
            let block: HashMap<&'static str, C6Race> = ["all", "odd", "even", "none"]
                .into_iter()
                .map(|a| (a, races[&(n, a)].clone()))
                .collect();
            blocks.push((c6_mixed(n), block));
        }
    }
    let mut state = 0x6C0A_5EEDu64;
    let mut next = move || {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    };
    for world in ["observed", "bad"] {
        let mut fails = 0;
        let mut stopped = [0usize; 3];
        let mut run_sum = [0usize; 3];
        let mut run_sum_fail = [0usize; 3];
        for _ in 0..trials {
            let mut races: HashMap<(u64, &'static str), C6Race> = HashMap::new();
            for n in 1..=12u64 {
                let same_field: Vec<&HashMap<&'static str, C6Race>> =
                    blocks.iter().filter(|b| b.0 == c6_mixed(n)).map(|b| &b.1).collect();
                let b1 = same_field[(next() % same_field.len() as u64) as usize];
                let b2 = same_field[(next() % same_field.len() as u64) as usize];
                for a in ["all", "odd", "even", "none"] {
                    let r = if world == "bad" && a != "none" {
                        c6_union(&b1[a], &b2[a])
                    } else {
                        b1[a].clone()
                    };
                    races.insert((n, a), r);
                }
            }
            // The rerun of 1,all: the same race (every recorded rerun but one gave the same digest).
            let again = races[&(1, "all")].clone();
            races.insert((1, "again"), again);
            let get = |n: u64, a: &str| races[&(n, c6_static_arm(a))].clone();
            let (rows, _) = c6_pool_rows(&get);
            let pass = rows.iter().all(|r| r.1);
            if !pass {
                fails += 1;
            }
            for (k, o) in orders.iter().enumerate() {
                let ord = c6_order(o);
                let mut ran = 49;
                for j in 1..=ord.len() {
                    let done = &ord[..j];
                    let h = c6_certain_fails(&|n, a| done.contains(&(n, c6_static_arm(a))).then(|| get(n, a)));
                    if !h.is_empty() {
                        assert!(!pass, "interim stop on a run the pool passes ({world}, {o})");
                        stopped[k] += 1;
                        ran = (j + 7).min(49);
                        break;
                    }
                }
                run_sum[k] += ran;
                if !pass {
                    run_sum_fail[k] += ran;
                }
            }
        }
        println!("SIM {world}: {trials} runs, pool fails {:.3}", fails as f64 / trials as f64);
        for (k, o) in orders.iter().enumerate() {
            println!(
                "  {o}: stopped {:.3} of runs ({:.3} of failing runs), mean races run {:.1} of 49 (failing runs {:.1})",
                stopped[k] as f64 / trials as f64,
                stopped[k] as f64 / fails.max(1) as f64,
                run_sum[k] as f64 / trials as f64,
                run_sum_fail[k] as f64 / fails.max(1) as f64
            );
        }
    }
}

/// "Bad code" for the back-test (the model of docs/evidence/phase-6c/criteria-proposal): a
/// strategy race with the incidents of two recorded races (failures, episodes, contacts, pit
/// counts added); the stops and cars are the first race's.
fn c6_union(x: &C6Race, y: &C6Race) -> C6Race {
    let mut r = x.clone();
    for c in &y.failing {
        if !r.failing.contains(c) {
            r.failing.push(*c);
        }
    }
    r.episodes += y.episodes;
    r.big += y.big;
    r.contact_runs += y.contact_runs;
    r.beached += y.beached;
    r.long_or_open += y.long_or_open;
    r.long += y.long;
    r.open += y.open;
    r.merge_contact |= y.merge_contact;
    r.excursions.extend(y.excursions.iter().copied());
    r.contacts.extend(y.contacts.iter().copied());
    r.contacts.sort_by_key(|c| c.0);
    for (a, b) in r.pit.iter_mut().zip(&y.pit).take(5) {
        *a += b;
    }
    r
}

fn c6_static_arm(a: &str) -> &'static str {
    match a {
        "all" => "all",
        "odd" => "odd",
        "even" => "even",
        "none" => "none",
        "again" => "again",
        _ => panic!("arm {a}"),
    }
}

/// One half of the perf row (docs/sim-speedup.md section 11): `PB2_PERF_ARM` = `none` or
/// `all`, the same race `pb2_6c_perf` runs for that arm, in its own directory
/// (`pb2-perf-6c-<arm>`) so that both halves can run at once. Prints its wall time; the CPU time
/// is read by the launcher (tools/speedup/perf-cpu.py).
#[test]
#[ignore = "Phase 6C perf, one arm"]
fn pb2_6c_perf_arm() {
    let arm = std::env::var("PB2_PERF_ARM").expect("PB2_PERF_ARM");
    let (strategy, dir) = match arm.as_str() {
        "none" => (crate::phase6b::StrategyArm::None, "pb2-perf-6c-none"),
        "all" => (crate::phase6b::StrategyArm::All, "pb2-perf-6c-all"),
        _ => panic!("PB2_PERF_ARM"),
    };
    let start = std::time::Instant::now();
    let r = runner::run(&runner::RunOptions {
        seed: identity::SEED_R2,
        ticks: identity::DURATION_SIM_TICKS,
        dir,
        label: "perf",
        require_exposure: false,
        mixed: false,
        consumables: Some(sim_core::ConsumablesConfig::race_default()),
        pits: true,
        strategy,
    });
    println!(
        "PERFARM {arm} wall {:.1} s digest {:#018x}",
        start.elapsed().as_secs_f64(),
        r.digest
    );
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

#[derive(Default, Clone)]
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
    /// Episodes over 60 s only (proposal P1).
    long: f64,
    /// Episodes open at the finish, Beached cars excluded (proposal P1: stays zero).
    open: f64,
    beached: f64,
    /// Strategy cars retired without a box decision (proposal P1: not counted at the backstop
    /// or among the ended stops).
    retired_no_box: f64,
    /// The `.digest` file, when written.
    digest: Option<String>,
    /// Stage C: rear-end contact runs outside the excluded windows (criterion 2).
    rear_runs: f64,
    /// Stage C: attributable blue-flag contact ticks (criterion 4).
    bf_contact_ticks: f64,
    /// Stage C: retired cars (criterion 7).
    retired: f64,
    /// Stage C: contact incidents after tick 1000 (lines within 10 s and 100 m are one).
    contact_incidents: f64,
}

fn c6_read(n: u64, arm: &str) -> C6Race {
    c6_read_in(&c6_dir(), n, arm)
}

/// Whether race `n,arm` has finished in `dir`: its last file, the `.digest` (written after the
/// `.pitrow`, `.strat` and `.summary.txt` the reader needs), exists.
/// With `PB2_6C_SINCE` = a file (the launcher's start stamp), only a `.digest` modified after it
/// counts, so files of an earlier acceptance in the same directory are never read as finished.
fn c6_done_in(dir: &std::path::Path, n: u64, arm: &str) -> bool {
    let d = dir.join(format!("6c_{n:02}_{arm}.digest"));
    let Ok(meta) = std::fs::metadata(&d) else {
        return false;
    };
    match std::env::var("PB2_6C_SINCE") {
        Ok(stamp) => {
            let since = std::fs::metadata(&stamp)
                .and_then(|m| m.modified())
                .unwrap_or_else(|_| panic!("PB2_6C_SINCE {stamp}"));
            meta.modified().is_ok_and(|t| t >= since)
        }
        Err(_) => true,
    }
}

fn c6_read_in(dir: &std::path::Path, n: u64, arm: &str) -> C6Race {
    let label = format!("6c_{n:02}_{arm}");
    let read = |ext: &str| {
        std::fs::read_to_string(dir.join(format!("{label}.{ext}")))
            .unwrap_or_else(|_| panic!("{label}.{ext}"))
    };
    let mut r = C6Race::default();
    let mut strat_ids: Vec<u32> = Vec::new();
    let mut boxed: Vec<u32> = Vec::new();
    let mut retired: Vec<u32> = Vec::new();
    for l in read("strat").lines() {
        if l.starts_with("CAR ") {
            if c6_num_after(l, " arm ") == Some(1.0) {
                if let Some(id) = l[4..].split_whitespace().next().and_then(|x| x.parse().ok()) {
                    strat_ids.push(id);
                }
            }
            let a = c6_num_after(l, " arm ").unwrap() == 1.0;
            let pre = c6_num_after(l, " pre ").unwrap() as i64;
            let fin = c6_num_after(l, " final ").unwrap() as i64;
            let cz = c6_num_after(l, " call_zone ").unwrap();
            let m = &l[l.find("modes [").unwrap() + 7..l.len() - 1];
            let v: Vec<f64> = m.split(", ").map(|x| x.parse().unwrap()).collect();
            r.cars.push((a, pre, fin, cz, [v[0], v[1], v[2]]));
        } else if l.starts_with("BOX ") {
            r.stop_laps.push(c6_num_after(l, " lap ").unwrap() as u32);
            if let Some(id) = c6_num_after(l, "BOX car ") {
                boxed.push(id as u32);
            }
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
                r.long = c6_num_after(l, "(120 s after a Crawl) ").unwrap_or(0.0);
                r.open = c6_num_after(l, "open at the finish ").unwrap_or(0.0);
                r.long_or_open = r.long + r.open;
                for part in l.split("; ") {
                    if let (Some(s), Some(d)) = (c6_num_after(part, " s "), c6_num_after(part, " dur ")) {
                        if part.contains("car ") && part.contains(" tick ") {
                            r.excursions.push((s, d));
                        }
                    }
                }
            }
            if num == 2 {
                r.rear_runs = c6_num_after(l, "(runs ").unwrap_or(0.0);
            }
            if num == 4 {
                r.bf_contact_ticks = c6_num_after(l, "attributable contact ticks ").unwrap_or(0.0);
            }
            if num == 12 {
                r.big = c6_num_after(l, "episodes with a peak > 8 m ").unwrap_or(0.0);
                r.beached = c6_num_after(l, "Beached cars ").unwrap_or(0.0);
            }
            if num == 7 {
                if let Some(i) = l.find("-- retired [") {
                    let rest = &l[i + "-- retired [".len()..];
                    let list = &rest[..rest.find(']').unwrap_or(0)];
                    retired = list.split(", ").filter_map(|x| x.trim().parse().ok()).collect();
                }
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
    r.digest = std::fs::read_to_string(dir.join(format!("{label}.digest"))).ok();
    r.retired = retired.len() as f64;
    let mut last: Option<(u64, f64)> = None;
    for &(tick, s) in &r.contacts {
        if !last.is_some_and(|(t0, s0)| tick - t0 <= 600 && (s - s0).abs() <= 100.0) {
            r.contact_incidents += 1.0;
        }
        last = Some((tick, s));
    }
    r.retired_no_box = strat_ids
        .iter()
        .filter(|id| retired.contains(id) && !boxed.contains(id))
        .count() as f64;
    r
}

/// The pool of section 10: reads what the races wrote.
#[test]
#[ignore = "Phase 6C pool, after the races"]
fn pb2_6c_pool() {
    let (rows, info) = c6_pool_rows(&|n, a| c6_read(n, a));
    let mut ok = true;
    for (name, pass, detail) in &rows {
        ok &= pass;
        println!("POOL {name}: {} -- {detail}", if *pass { "PASS" } else { "FAIL" });
    }
    println!("{info}");
    assert!(ok, "Phase 6C pool failed");
}

/// The rows of the pool (section 10), in print order, from the races `get` returns, and the
/// INFO line. `pb2_6c_pool` prints them; the interim check and its back-test use the same rows.
fn c6_pool_rows(get: &dyn Fn(u64, &str) -> C6Race) -> (Vec<(String, bool, String)>, String) {
    c6_pool_rows_d(&C6_NOW, get)
}

/// The pool rows of design `d` (`C6Design`). With `C6_NOW` they are the rows and bounds of
/// section 10 with P1 (section 19); with `C6_A` the rows over the half-field races are left out
/// and the count bounds are scaled as `C6Design` says.
fn c6_pool_rows_d(d: &C6Design, get: &dyn Fn(u64, &str) -> C6Race) -> (Vec<(String, bool, String)>, String) {
    let c6_read = get;
    let mut rows: Vec<(String, bool, String)> = Vec::new();
    let mut row = |name: &str, pass: bool, detail: String| {
        rows.push((name.to_string(), pass, detail));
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
    if d.ctl {
        let badc: Vec<(u64, Vec<u32>)> = seeds
            .iter()
            .zip(&none)
            .map(|(&n, r)| (n, r.failing.iter().copied().filter(|c| hard.contains(c)).collect::<Vec<u32>>()))
            .filter(|x| !x.1.is_empty())
            .collect();
        row("hard criteria and F1-F6, every control race (option 2)", badc.is_empty(), format!("{badc:?}"));
        // Stage C replaces "controls failing an incident criterion, at most 2 of 12" and the
        // two rows of criteria 2, 11, 12 below.
        let every: Vec<&C6Race> = all.iter().chain(none.iter()).collect();
        for (name, pass, detail) in c6_real_rows(&every, every.len(), true) {
            row(&name, pass, detail);
        }
    }
    let half: Vec<(u64, &str, Vec<u32>)> = seeds
        .iter()
        .flat_map(|&n| [(n, "odd"), (n, "even")])
        .filter(|_| d.half)
        .map(|(n, a)| {
            let f = c6_read(n, a).failing;
            (n, a, f.into_iter().filter(|c| hard.contains(c)).collect())
        })
        .filter(|x: &(u64, &str, Vec<u32>)| !x.2.is_empty())
        .collect();
    if d.half {
        row("10.3 hard criteria, half-field races", half.is_empty(), format!("{half:?}"));
    }
    let arm_names: &[&str] = if d.half { &["all", "odd", "even"] } else { &["all"] };
    let arms: Vec<C6Race> = seeds
        .iter()
        .flat_map(|&n| arm_names.iter().map(move |a| (n, *a)))
        .map(|(n, a)| c6_read(n, a))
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
    // Proposal P1 (user's decision 2026-11-13, a relaxation chosen after seeing results; from
    // the seventh acceptance on): Beached and over-60 s become a race rate; open stays zero.
    let open: f64 = arms.iter().map(|r| r.open).sum();
    row("episodes open at the finish, not Beached (zero)", open == 0.0, format!("{open}"));
    // Stage C: see `c6_certain_fails_d`.
    let serious = |r: &C6Race| if d.ctl { r.long > 0.0 } else { r.beached + r.long > 0.0 };
    let (n1, n2) = if d.ctl { ("races with an episode over 60 s (stage C: a Beached car is a retirement)", "over 60 s on the pairs (stage C)") } else { ("races with a Beached car or an episode over 60 s (relaxed, P1)", "Beached or over 60 s on the pairs (relaxed, P1)") };
    let zs = arms.iter().filter(|r| serious(r)).count();
    row(
        n1,
        zs as f64 <= 2.0 * d.ea,
        format!("{zs} of {}", arms.len()),
    );
    let (zp, zc) = (all.iter().filter(|r| serious(r)).count(), none.iter().filter(|r| serious(r)).count());
    row(
        n2,
        zp as f64 <= zc as f64 + 1.0 * d.ep,
        format!("strategy {zp}, control {zc}"),
    );
    if !d.ctl {
        let fa_r = all.iter().filter(|r| rate_fail(r)).count();
        let fn_r = none.iter().filter(|r| rate_fail(r)).count();
        row(
            "criteria 2, 11, 12 on the pairs (relaxed, 13.1 item 1)",
            fa_r as f64 <= fn_r as f64 + 1.0 * d.ep,
            format!("strategy {fa_r}, control {fn_r}"),
        );
        let farms = arms.iter().filter(|r| rate_fail(r)).count();
        row(
            "criteria 2, 11, 12, all strategy arms (relaxed, 13.1 item 1)",
            farms as f64 <= 4.0 * d.ea,
            format!("{farms} of {}", arms.len()),
        );
    }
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
        no_box += strat.saturating_sub(r.stop_laps.len() + r.retired_no_box as usize);
    }
    row("strategy cars at the backstop (running cars, P1)", no_box == 0, format!("{no_box}"));
    let fail4 = arms.iter().filter(|r| r.failing.contains(&4)).count();
    row(
        "criterion 4, all strategy arms (relaxed, 12.2)",
        fail4 as f64 <= 9.0 * d.ea,
        format!("{fail4} of {}", arms.len()),
    );
    let mut pit = vec![0u32; 6];
    let pit_races: Vec<&C6Race> = if d.ctl { all.iter().chain(none.iter()).collect() } else { all.iter().collect() };
    for r in &pit_races {
        for (a, b) in pit.iter_mut().zip(&r.pit) {
            *a += b;
        }
    }
    let limits = if d.ctl { c6_pit_limits(24 * pit_races.len() as u32) } else { [13u32, 2, 2, 5, 2] };
    let names = ["ServedOffMark", "Unserved", "UnsafeRelease", "pit contact", "forced"];
    for k in 0..5 {
        row(
            names[k],
            pit[k] <= limits[k],
            format!("{} of {} stops (limit {})", pit[k], pit[5], limits[k]),
        );
    }
    let retired_all: f64 = all.iter().map(|r| r.retired_no_box).sum();
    let ended_all: u32 = all.iter().map(|r| r.pit.get(5).copied().unwrap_or(0)).sum();
    row(
        "ended stops (running cars, P1)",
        ended_all as f64 + retired_all == 288.0,
        format!("{ended_all} (+ {retired_all} retired before a stop)"),
    );
    let cz = all
        .iter()
        .flat_map(|r| r.cars.iter().map(|c| c.3))
        .fold(0.0f64, f64::max);
    row("call to zone <= 120 s", cz <= 120.0, format!("largest {cz:.1} s"));
    let (d_all, d_again) = (
        all[0].digest.clone().expect("6c_01_all.digest"),
        c6_read(1, "again").digest.expect("6c_01_again.digest"),
    );
    row("rerun digest", d_all == d_again, d_again.trim().to_string());
    // 10.4.
    let fails = |v: &[C6Race]| {
        v.iter()
            .filter(|r| r.failing.contains(&4))
            .count()
    };
    let total = |v: &[C6Race], f: &dyn Fn(&C6Race) -> f64| v.iter().map(f).sum::<f64>();
    let (fa, fn_) = (fails(&all), fails(&none));
    row("races failing 4 (relaxed, 12.2)", fa as f64 <= fn_ as f64 + 2.0 * d.ep, format!("strategy {fa}, control {fn_}"));
    let (a, b) = (total(&all, &|r| r.episodes), total(&none, &|r| r.episodes));
    row("1b episodes", a <= b * 1.25 + 6.0 * d.ep, format!("strategy {a}, control {b}"));
    let (a, b) = (total(&all, &|r| r.big), total(&none, &|r| r.big));
    row("peaks > 8 m", a <= b + 3.0 * d.ep, format!("strategy {a}, control {b}"));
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
        a <= b * 1.5 + 3.0 * d.ep,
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
    let info = if d.half {
        let ((name, pass, detail), info) = c6_pay_row(c6_read);
        row(&name, pass, detail);
        info
    } else {
        format!(
            "INFO design A: bounds over strategy arms x {:.4}, pair excess x {:.2}; does it pay by pb2_6c_pay",
            d.ea, d.ep
        )
    };
    let info = if d.ctl {
        let every: Vec<&C6Race> = all.iter().chain(none.iter()).collect();
        format!("{info}\n{}", c6_real_info(&every))
    } else {
        info
    };
    drop(row);
    (rows, info)
}

/// The "does it pay" row (12.2) and the per-car INFO line, from the half-field races `odd` and
/// `even` of seeds 1-12 only. The pool prints it among its rows; the one-off check
/// `pb2_6c_pay` (docs/sim-speedup.md section 13) prints it alone.
fn c6_pay_row(get: &dyn Fn(u64, &str) -> C6Race) -> ((String, bool, String), String) {
    let c6_read = get;
    let seeds: Vec<u64> = (1..=12).collect();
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
    let row = (
        "does it pay: small edge, not shown (relaxed, 12.2)".to_string(),
        (0.2..=3.0).contains(&m_seed) && m_seed - 2.0 * se >= -0.2,
        format!("{m_seed:+.3} places, se {se:.3}, seeds {seed_means:.2?}"),
    );
    let mean = diffs.iter().sum::<f64>() / diffs.len().max(1) as f64;
    let sd = (diffs.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / diffs.len().max(1) as f64).sqrt();
    let info = format!("INFO per car: {mean:+.3} places, n {}, sd {sd:.2}", diffs.len());
    (row, info)
}

/// One-off "does it pay" check (docs/sim-speedup.md section 13, opt-in until a contract
/// preregisters it): the row of 12.2 on the 24 half-field races (`odd`, `even`, seeds 1-12)
/// in `c6_dir()`, run by `SET=pay tools/accept-run.sh`. Prints the POOL line as the pool does.
#[test]
#[ignore = "one-off does-it-pay check, after the races"]
fn pb2_6c_pay() {
    let ((name, pass, detail), info) = c6_pay_row(&|n, a| c6_read(n, a));
    println!("POOL {name}: {} -- {detail}", if pass { "PASS" } else { "FAIL" });
    println!("{info}");
    assert!(pass, "does it pay failed");
}

// ---------------------------------------------------------------------------------------
// Phase 6D equivalence (docs/phase-6d-viewer-wiring.md 6.2): `sim_session::RaceSession` is a copy of
// the runner's race orchestration. Same seed, arm and tick count: the same digest, hashed by the
// runner's non-piped rule (`fold_trace`, then the blue-flag batch and the yield statuses).
// ---------------------------------------------------------------------------------------

#[test]
#[ignore = "Phase 6D: session wiring equals the pb2 runner (run once explicitly)"]
fn pb2_session_equivalence() {
    use std::fmt::Write as _;
    const SEED: u64 = 0x6C0A_0051;
    // 120 countdown ticks + 1900 s: past the first stops (window opens 1500 s after green).
    let ticks: u64 = 120 + 1900 * 60;
    let started = std::time::Instant::now();

    let result = runner::run(&runner::RunOptions {
        seed: SEED,
        ticks,
        dir: "pb2-session-eq",
        label: "runner",
        require_exposure: false,
        mixed: false,
        consumables: Some(sim_core::ConsumablesConfig::race_default()),
        pits: true,
        strategy: crate::phase6b::StrategyArm::All,
    });
    let runner_wall = started.elapsed().as_secs_f64();
    println!("runner digest {:#018x} ({} ticks, {runner_wall:.0} s)", result.digest, result.ticks_run);

    let started = std::time::Instant::now();
    let mut session = sim_session::RaceSession::new(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        SEED,
        sim_session::StrategyArm::All,
    )
    .expect("session builds");
    let pool = std::env::var("SIM_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 1)
        .map(|n| std::sync::Arc::new(sim_core::pool::StepPool::new(n)));
    session.set_step_pool(pool);
    let hash_every: Option<u64> = std::env::var("PB2_HASH_EVERY")
        .ok()
        .and_then(|v| v.parse().ok())
        .filter(|&n| n > 0);
    let mut hash = blue_flag_b2::baseline::FNV_OFFSET;
    for _ in 0..ticks {
        let tick = session.sim_tick();
        session.step(1);
        let batch = session.last_blue_flags().to_vec();
        let statuses: Vec<sim_core::YieldStatus> = (0..24)
            .map(|i| {
                session
                    .world()
                    .driver(sim_core::VehicleId(i))
                    .map(|d| d.blue_flag_status().yielding)
                    .unwrap_or_default()
            })
            .collect();
        blue_flag_b2::baseline::fold_trace(session.world(), &mut hash);
        write!(
            blue_flag_b2::baseline::FnvSink(&mut hash),
            "{:?}|{:?}",
            batch,
            statuses
        )
        .expect("FnvSink");
        if let Some(every) = hash_every {
            if tick % every == 0 {
                println!("SESSIONHASHAT {tick} {hash:#018x}");
            }
        }
    }
    let session_wall = started.elapsed().as_secs_f64();
    println!("session digest {hash:#018x} ({ticks} ticks, {session_wall:.0} s)");
    assert_eq!(
        hash, result.digest,
        "RaceSession digest {hash:#018x} != runner digest {:#018x}",
        result.digest
    );
}

/// Stage C: the real-rate rows pass at the real bounds and fail just beyond them.
#[test]
fn stage_c_real_rows_fail_beyond_the_real_rates() {
    let race = |rear: f64, bf: f64, big: f64| C6Race { rear_runs: rear, bf_contact_ticks: bf, big, ..Default::default() };
    let judge = |v: &[C6Race]| {
        let refs: Vec<&C6Race> = v.iter().collect();
        c6_real_rows(&refs, refs.len(), true).iter().map(|r| r.1).collect::<Vec<bool>>()
    };
    // At the bounds: a race with 3 rear-end runs and blue-flag contact (4), one with 2 deep; mean
    // contacts 2.0 and deep 1.0 over 4 races.
    let ok = [race(3.0, 7.0, 2.0), race(4.0, 0.0, 2.0), race(0.0, 0.0, 0.0), race(0.0, 0.0, 0.0)];
    assert_eq!(judge(&ok), vec![true; 6]);
    // A race with 5 at-fault contacts fails the worst-race row.
    let five = [race(4.0, 1.0, 0.0), race(0.0, 0.0, 0.0), race(0.0, 0.0, 0.0)];
    assert_eq!(judge(&five)[0], false);
    // Mean over 2.0 with no single race over 4 fails the mean row only.
    let mean = [race(3.0, 0.0, 0.0), race(3.0, 0.0, 0.0)];
    assert_eq!(judge(&mean)[..2], [true, false]);
    // 3 deep excursions in a race, and a mean above 1.06.
    let deep = [race(0.0, 0.0, 3.0), race(0.0, 0.0, 0.0)];
    assert_eq!(judge(&deep)[2..4], [false, false]);
    // Retirements: 2.0 a race passes, more fails.
    let ret = |n: f64| C6Race { retired: n, ..Default::default() };
    assert!(judge(&[ret(3.0), ret(1.0)])[4]);
    assert!(!judge(&[ret(3.0), ret(2.0)])[4]);
}
