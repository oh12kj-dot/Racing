//! TASK-4-9 Phase 4 integration acceptance (`docs/phase-4-task-4-9-integration.md`): the
//! registered identity and its self-checks, and the harness (`task4_9/`): the metric
//! functions with their unit tests, the closed-loop runner and the `#[ignore]`d long runs.
//!
//! - `task4_9_r1_run` / `task4_9_r2_run`: the 60-minute runs (one each; they refuse to start
//!   when their evidence already exists).
//! - `task4_9_r1_replay` / `task4_9_r2_replay`: the one bitwise replay of each.
//! - `task4_9_r3_compare`: criterion 5, from the console output of the unchanged v7 fixture
//!   runner (`blue_flag_b2_fixtures_v7`) run once as "run 4".

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "blue_flag_stage_c/mod.rs"]
mod blue_flag_stage_c;
#[path = "task4_9/mod.rs"]
mod task4_9;

use task4_9::{identity, runner};

#[test]
fn the_registered_runs_match_the_preregistration() {
    assert_eq!(identity::SEED_R1, 0x5C00_0001);
    assert_eq!(identity::SEED_R2, 0x4900_0001);
    assert_eq!(identity::CARS, 24);
    assert_eq!(identity::DURATION_S, 3600);
    assert_eq!(
        identity::DURATION_SIM_TICKS,
        identity::DURATION_S * identity::TICKS_PER_S
    );
    assert_eq!(
        (
            identity::APPROACH_M,
            identity::RETENTION_M,
            identity::RELEASE_CLEARANCE_M,
            identity::MAX_PROGRESS_M
        ),
        (300.0, 400.0, 20.0, 100.0)
    );
    assert_eq!(identity::abilities().len(), identity::CARS);
    assert_eq!(identity::START_PHASE_S, 30.0);
    assert_eq!(identity::MIN_GAP_M, 6.0);
    assert_eq!(identity::BUNCHING_MAX_S, 1.0);
}

#[test]
fn the_registered_abilities_are_unchanged() {
    assert_eq!(identity::abilities_sha256(), identity::ABILITIES_SHA256);
}

/// Prints the current hashes (the values registered in `identity.rs`).
#[test]
#[ignore = "utility: prints the current identity hashes"]
fn print_current_identity_hashes() {
    println!("{}", identity::current_hash_listing());
}

/// The assets, the sources and the abilities are the registered ones (checked by the
/// harness before every run; ignored here because any later source change legitimately
/// changes them, e.g. the harness commit itself touches no hashed file but the results do).
#[test]
#[ignore = "provenance check: valid only while the sources are the registered ones"]
fn the_registered_hashes_match_the_working_tree() {
    let bad = identity::registered_hash_mismatches();
    assert!(bad.is_empty(), "{bad:#?}");
}

// ---------------------------------------------------------------------------------------
// The registered runs (long, `#[ignore]`d, one run and one bitwise replay each)
// ---------------------------------------------------------------------------------------

fn require_registered_sources() {
    let bad = identity::registered_hash_mismatches();
    assert!(
        bad.is_empty(),
        "the sources are not the registered ones: {bad:#?}"
    );
}

/// The summary without the lines that legitimately differ between a run and its replay
/// (wall clock, label, and the Git state of the working tree).
fn without_wall_clock(summary: &str) -> String {
    summary
        .lines()
        .filter(|l| {
            !(l.starts_with("wall_seconds")
                || l.starts_with("label ")
                || l.starts_with("head ")
                || l.starts_with("uncommitted "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn run_once(label: &'static str, seed: u64, require_exposure: bool) {
    require_registered_sources();
    assert!(
        runner::read_digest(identity::EVIDENCE_DIR, label).is_none(),
        "the {label} run already exists: one run only, no reruns"
    );
    let result = runner::run(&runner::RunOptions {
        seed,
        ticks: identity::DURATION_SIM_TICKS,
        dir: identity::EVIDENCE_DIR,
        label,
        require_exposure,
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

fn replay_once(run_label: &'static str, label: &'static str, seed: u64, require_exposure: bool) {
    require_registered_sources();
    let (digest, ticks) =
        runner::read_digest(identity::EVIDENCE_DIR, run_label).expect("the run exists");
    assert!(
        runner::read_digest(identity::EVIDENCE_DIR, label).is_none(),
        "the {label} replay already exists: one replay only"
    );
    let result = runner::run(&runner::RunOptions {
        seed,
        ticks: identity::DURATION_SIM_TICKS,
        dir: identity::EVIDENCE_DIR,
        label,
        require_exposure,
    });
    let first = runner::read_text(identity::EVIDENCE_DIR, &format!("{run_label}.summary.txt"))
        .expect("run summary");
    let identical_digest =
        format!("{:#018x}", result.digest) == digest && result.ticks_run == ticks;
    let identical_summary = without_wall_clock(&first) == without_wall_clock(&result.summary);
    let text = format!(
        "run {run_label} digest {digest} ticks {ticks}\n\
         replay {label} digest {:#018x} ticks {}\n\
         digest identical {identical_digest}\n\
         summary identical (wall clock, label and Git state excluded) {identical_summary}\n\
         criterion 6 {}\n",
        result.digest,
        result.ticks_run,
        if identical_digest && identical_summary {
            "PASS"
        } else {
            "FAIL"
        }
    );
    runner::write_text(
        identity::EVIDENCE_DIR,
        &format!("{label}_comparison.txt"),
        &text,
    );
    println!("{text}");
}

/// Criterion 3 re-evaluation (Opus disposition): the registered run is repeated bitwise
/// (new label, no registered evidence is touched) so that the corrected centre-gap metric
/// can be evaluated; the digest must equal the registered one.
fn c3_reeval(label: &'static str, seed: u64, registered_digest: u64, require_exposure: bool) {
    // Every registered hash except the preregistration document itself, which received the
    // appended Opus disposition after the runs (the simulation sources are unchanged).
    let bad: Vec<String> = identity::registered_hash_mismatches()
        .into_iter()
        .filter(|m| !m.starts_with("docs/phase-4-task-4-9-integration.md"))
        .collect();
    assert!(
        bad.is_empty(),
        "the sources are not the registered ones: {bad:#?}"
    );
    let result = runner::run(&runner::RunOptions {
        seed,
        ticks: identity::DURATION_SIM_TICKS,
        dir: identity::EVIDENCE_DIR,
        label,
        require_exposure,
    });
    println!("{}", result.summary);
    println!(
        "C3REEVAL {label} digest {:#018x} registered {registered_digest:#018x} equal {}",
        result.digest,
        result.digest == registered_digest
    );
    assert_eq!(result.digest, registered_digest);
    assert_eq!(result.ticks_run, identity::DURATION_SIM_TICKS);
}

#[test]
#[ignore = "TASK-4-9 criterion 3 re-evaluation of R1 (target/task4-9/r1_c3)"]
fn task4_9_r1_c3_reeval() {
    c3_reeval("r1_c3", identity::SEED_R1, 0xdab0_4941_c998_818a, true);
}

#[test]
#[ignore = "TASK-4-9 criterion 3 re-evaluation of R2 (target/task4-9/r2_c3)"]
fn task4_9_r2_c3_reeval() {
    c3_reeval("r2_c3", identity::SEED_R2, 0x0e88_d7da_74a3_e848, false);
}

/// R1: the Stage C configuration, seed `0x5C00_0001`, blue flags wired.
#[test]
#[ignore = "TASK-4-9 R1: 60 simulated minutes, one run only (target/task4-9)"]
fn task4_9_r1_run() {
    run_once("r1", identity::SEED_R1, true);
}

#[test]
#[ignore = "TASK-4-9 R1: bitwise replay (target/task4-9)"]
fn task4_9_r1_replay() {
    replay_once("r1", "r1_replay", identity::SEED_R1, true);
}

/// R2: the same field and duration, seed `0x4900_0001`.
#[test]
#[ignore = "TASK-4-9 R2: 60 simulated minutes, one run only (target/task4-9)"]
fn task4_9_r2_run() {
    run_once("r2", identity::SEED_R2, false);
}

#[test]
#[ignore = "TASK-4-9 R2: bitwise replay (target/task4-9)"]
fn task4_9_r2_replay() {
    replay_once("r2", "r2_replay", identity::SEED_R2, false);
}

// ---------------------------------------------------------------------------------------
// R3: the B2 fixtures v7 (criterion 5)
// ---------------------------------------------------------------------------------------

/// `(passed count, failed fixture names)` from the output of a `cargo test` run of the v7
/// fixtures (`test result: ... N passed; M failed` and the final `failures:` list).
fn parse_fixture_results(output: &str) -> (Option<u32>, Vec<String>) {
    let mut passed = None;
    for line in output.lines() {
        if let Some(rest) = line.trim().strip_prefix("test result:") {
            // "FAILED. 10 passed; 1 failed; ..."
            if let Some(first) = rest.split(';').next() {
                passed = first
                    .split_whitespace()
                    .rev()
                    .nth(1)
                    .and_then(|n| n.parse().ok());
            }
        }
    }
    let mut failed = Vec::new();
    let mut in_list = false;
    for line in output.lines() {
        if line.trim_end() == "failures:" {
            in_list = true;
            failed.clear();
            continue;
        }
        if in_list {
            if let Some(name) = line.strip_prefix("    ") {
                let name = name.trim();
                if name.starts_with("fixture_") {
                    failed.push(name.to_string());
                }
            } else if !line.trim().is_empty() {
                in_list = false;
            }
        }
    }
    failed.sort();
    failed.dedup();
    (passed, failed)
}

#[test]
fn the_fixture_result_parser_reads_a_libtest_failure_list() {
    let sample = "running 11 tests\n\
test fixture_01 ... ok\n\
\n\
failures:\n\
\n\
---- fixture_08 stdout ----\n\
thread 'fixture_08' panicked at x.rs:1:1:\n\
fixture 8 start_finish_wrap FAIL: wrap\n\
\n\
failures:\n\
\x20   fixture_08\n\
\n\
test result: FAILED. 10 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 17.80s\n";
    let (passed, failed) = parse_fixture_results(sample);
    assert_eq!(passed, Some(10));
    assert_eq!(failed, vec!["fixture_08".to_string()]);
    let (passed, failed) =
        parse_fixture_results("test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured\n");
    assert_eq!(passed, Some(11));
    assert!(failed.is_empty());
}

fn normalized(text: &str) -> String {
    text.replace('\r', "")
}

/// Criterion 5: compares the R3 run (`target/blue-flag-b2-fixtures-v7-run4`, console output
/// `target/task4-9/r3_output.txt`) with v7 run 3. Run after the R3 command.
#[test]
#[ignore = "TASK-4-9 R3 evaluation: needs the R3 run output (target/task4-9/r3_output.txt)"]
fn task4_9_r3_compare() {
    let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let output = std::fs::read_to_string(target.join("task4-9/r3_output.txt")).expect("r3 output");
    let (passed, failed) = parse_fixture_results(&output);
    let mut text = String::new();
    text.push_str(&format!(
        "R3 console result: passed {passed:?}, failed {failed:?}\n"
    ));
    let run3 = target.join("blue-flag-b2-fixtures-v7-run3");
    let run4 = target.join(identity::R3_EVIDENCE_DIR);
    let mut identical = 0;
    let mut files = 0;
    let mut names: Vec<_> = std::fs::read_dir(&run4)
        .expect("run 4 evidence")
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".log"))
        .collect();
    names.sort();
    for name in &names {
        files += 1;
        let a = std::fs::read_to_string(run3.join(name)).map(|t| normalized(&t));
        let b = std::fs::read_to_string(run4.join(name)).map(|t| normalized(&t));
        match (a, b) {
            (Ok(a), Ok(b)) if a == b => {
                identical += 1;
                text.push_str(&format!("{name}: identical to run 3\n"));
            }
            (Ok(a), Ok(b)) => {
                let (la, lb): (Vec<_>, Vec<_>) = (a.lines().collect(), b.lines().collect());
                let n = la.len().max(lb.len());
                let k = (0..n).find(|k| la.get(*k) != lb.get(*k)).unwrap_or(0);
                text.push_str(&format!(
                    "{name}: DIFFERS from run 3 at line {} ({} vs {} lines)\n  run 3: {:?}\n  run 4: {:?}\n",
                    k + 1,
                    la.len(),
                    lb.len(),
                    la.get(k),
                    lb.get(k)
                ));
            }
            _ => text.push_str(&format!("{name}: missing in run 3 or run 4\n")),
        }
    }
    text.push_str(&format!(
        "logs identical to run 3: {identical} of {files}\n"
    ));
    let pass = failed == vec!["fixture_08".to_string()] && files == 11;
    text.push_str(&format!(
        "criterion 5 (10/11 with only #8 failing, as in run 3): {}\n",
        if pass { "PASS" } else { "FAIL" }
    ));
    runner::write_text(identity::EVIDENCE_DIR, "r3_comparison.txt", &text);
    println!("{text}");
}

/// A harness check (another seed, shorter, another evidence directory). Not a TASK-4-9
/// result; `TASK4_9_SMOKE_TICKS` selects the number of sim ticks (default 7200).
#[test]
#[ignore = "harness check with an unregistered seed; not a TASK-4-9 result"]
fn task4_9_smoke() {
    let ticks = std::env::var("TASK4_9_SMOKE_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(7200);
    let seed = 0x4900_FFFF;
    assert_ne!(seed, identity::SEED_R1);
    assert_ne!(seed, identity::SEED_R2);
    let result = runner::run(&runner::RunOptions {
        seed,
        ticks,
        dir: "task4-9-smoke",
        label: "smoke",
        require_exposure: false,
    });
    println!("{}", result.summary);
}

/// REJOIN fix section 4: the TASK-4-9 races without the provenance check and without the
/// one-run guard, into a separate directory, for an old-against-new digest comparison only.
/// Never used to re-freeze a registered digest.
#[test]
#[ignore = "REJOIN fix: TASK-4-9 R1/R2 digests for an old/new comparison (target/rejoin-t49)"]
fn probe_rejoin_t49_digests() {
    for (label, seed, exposure) in [
        ("r1", identity::SEED_R1, true),
        ("r2", identity::SEED_R2, false),
    ] {
        let r = runner::run(&runner::RunOptions {
            seed,
            ticks: identity::DURATION_SIM_TICKS,
            dir: "rejoin-t49",
            label,
            require_exposure: exposure,
        });
        println!("T49 {label} digest {:#018x}", r.digest);
    }
}
