//! TASK-4-9 Phase 4 integration acceptance (`docs/phase-4-task-4-9-integration.md`): the
//! registered identity and its self-checks (committed first, alone). The harness and the
//! `#[ignore]`d long runs are added in a later commit, before the runs.

#[path = "blue_flag_b2/mod.rs"]
mod blue_flag_b2;
#[path = "blue_flag_stage_c/mod.rs"]
mod blue_flag_stage_c;
#[path = "task4_9/mod.rs"]
mod task4_9;

use task4_9::identity;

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
