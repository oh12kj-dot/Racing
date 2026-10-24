//! TASK-4-8 Stage C (`docs/phase-4-blue-flag-stage-c.md`): the registered identity and
//! its self-checks (committed first, alone) and the long closed-loop runner (added after
//! the identity commit, before the single run). The runner tests are `#[ignore]`d.
//!
//! - `stage_c_run`: the one run (seed `identity::RACE_SEED`, 60 simulated minutes);
//!   refuses to start if its evidence already exists.
//! - `stage_c_replay`: the one bitwise replay; compares digest and summary with the run.
//! - `stage_c_smoke`: a harness check with a different seed (`SMOKE_SEED`) and a shorter
//!   duration, written to another evidence directory; it is not a Stage C result.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "blue_flag_stage_c/mod.rs"]
mod blue_flag_stage_c;

use blue_flag_stage_c::{identity, runner};

const EVIDENCE_DIR: &str = "blue-flag-stage-c";
const SMOKE_DIR: &str = "blue-flag-stage-c-smoke";
/// Harness-check seed (not the registered seed).
const SMOKE_SEED: u64 = 0x5C00_FFFF;

#[test]
fn sha256_matches_the_standard_test_vectors() {
    assert_eq!(
        identity::sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        identity::sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    // Two blocks (the length padding spills into a second block).
    assert_eq!(
        identity::sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

#[test]
fn the_registered_field_matches_the_preregistration() {
    assert_eq!(identity::CARS, 24);
    assert_eq!(identity::RACE_SEED, 0x5C00_0001);
    assert_eq!(identity::DURATION_S, 3600);
    // One sim tick is 1/60 s.
    assert_eq!(identity::DURATION_SIM_TICKS, identity::DURATION_S * 60);
    assert_eq!(
        (
            identity::APPROACH_M,
            identity::RETENTION_M,
            identity::RELEASE_CLEARANCE_M,
            identity::MAX_PROGRESS_M
        ),
        (300.0, 400.0, 20.0, 100.0)
    );
    let abilities = identity::abilities();
    assert_eq!(abilities.len(), identity::CARS);
    // A real spread of pace (lapping arises from it, not from a constructed gap).
    let (lo, hi) = abilities.iter().fold((f64::MAX, f64::MIN), |(lo, hi), m| {
        (lo.min(m.pace), hi.max(m.pace))
    });
    assert!(hi - lo > 0.3, "pace spread {lo}..{hi}");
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

/// The assets, the sources and the abilities are the registered ones (checked by the runner
/// before the run; ignored here because any later source change legitimately changes them).
#[test]
#[ignore = "provenance check: valid only while the sources are the registered ones"]
fn the_registered_hashes_match_the_working_tree() {
    let bad = identity::registered_hash_mismatches();
    assert!(bad.is_empty(), "{bad:#?}");
}

fn require_registered_sources() {
    let bad = identity::registered_hash_mismatches();
    assert!(
        bad.is_empty(),
        "the sources are not the registered ones: {bad:#?}"
    );
}

fn without_wall_clock(summary: &str) -> String {
    summary
        .lines()
        .filter(|l| !l.starts_with("wall_seconds") && !l.starts_with("label "))
        .collect::<Vec<_>>()
        .join(
            "
",
        )
}

/// The one Stage C run.
#[test]
#[ignore = "Stage C: 60 simulated minutes, one run only (target/blue-flag-stage-c)"]
fn stage_c_run() {
    require_registered_sources();
    assert!(
        runner::read_digest(EVIDENCE_DIR, "run").is_none(),
        "the Stage C run already exists: one run only"
    );
    let result = runner::run(&runner::RunOptions {
        seed: identity::RACE_SEED,
        ticks: identity::DURATION_SIM_TICKS,
        dir: EVIDENCE_DIR,
        label: "run",
    });
    println!("{}", result.summary);
    assert_eq!(
        result.verdict_before_replay, "PASS_PENDING_REPLAY",
        "stop: {:?}",
        result.stop
    );
}

/// The one bitwise replay of the Stage C run.
#[test]
#[ignore = "Stage C: bitwise replay of the run (target/blue-flag-stage-c)"]
fn stage_c_replay() {
    require_registered_sources();
    let (digest, ticks) = runner::read_digest(EVIDENCE_DIR, "run").expect("the run exists");
    assert!(
        runner::read_digest(EVIDENCE_DIR, "replay").is_none(),
        "the Stage C replay already exists: one replay only"
    );
    let result = runner::run(&runner::RunOptions {
        seed: identity::RACE_SEED,
        ticks: identity::DURATION_SIM_TICKS,
        dir: EVIDENCE_DIR,
        label: "replay",
    });
    let first = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target")
            .join(EVIDENCE_DIR)
            .join("run.summary.txt"),
    )
    .expect("run summary");
    let identical_digest =
        format!("{:#018x}", result.digest) == digest && result.ticks_run == ticks;
    let identical_summary = without_wall_clock(&first) == without_wall_clock(&result.summary);
    let text = format!(
        "run digest {digest} ticks {ticks}
replay digest {:#018x} ticks {}
         digest identical {identical_digest}
summary identical (wall clock excluded)          {identical_summary}
",
        result.digest, result.ticks_run
    );
    runner::write_text(EVIDENCE_DIR, "replay_comparison.txt", &text);
    println!("{text}");
    assert!(identical_digest && identical_summary, "the replay differs");
}

/// A harness check (different seed, shorter, other evidence directory). Not a Stage C
/// result; `STAGE_C_SMOKE_TICKS` selects the number of sim ticks (default 3600).
#[test]
#[ignore = "harness check with a different seed; not a Stage C result"]
fn stage_c_smoke() {
    let ticks = std::env::var("STAGE_C_SMOKE_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3600);
    // `STAGE_C_SMOKE_SEED` selects another harness-check seed (never the registered one).
    let seed = std::env::var("STAGE_C_SMOKE_SEED")
        .ok()
        .and_then(|v| u64::from_str_radix(v.trim_start_matches("0x"), 16).ok())
        .unwrap_or(SMOKE_SEED);
    assert_ne!(
        seed,
        identity::RACE_SEED,
        "the smoke test never uses the registered seed"
    );
    let label: &'static str = Box::leak(format!("smoke_{seed:x}").into_boxed_str());
    let result = runner::run(&runner::RunOptions {
        seed,
        ticks,
        dir: SMOKE_DIR,
        label,
    });
    println!("{}", result.summary);
}
