//! TASK-4-8 Stage C (`docs/phase-4-blue-flag-stage-c.md`). At this commit the file only
//! carries the registered identity and its self-checks; the long runner is added by a
//! later commit, after the identity commit and before the (single) run.

#[path = "blue_flag_stage_c/mod.rs"]
mod blue_flag_stage_c;

use blue_flag_stage_c::identity;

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
