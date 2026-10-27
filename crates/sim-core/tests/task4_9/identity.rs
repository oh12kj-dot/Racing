//! TASK-4-9 identity (`docs/phase-4-task-4-9-integration.md`, the preregistration).
//!
//! This file is committed ALONE, before the TASK-4-9 harness exists and before any run.
//! It fixes the seeds, the field, the duration, the authority values, the wiring, the
//! definitions, the thresholds and the hashes of the assets and of the sources that the
//! runs use. Nothing here is changed after the runs. The harness (a later commit,
//! `#[ignore]`d long tests) checks these hashes before every run, so the runs are
//! demonstrably made on the registered sources.
//!
//! Hashes are SHA-256 over the file bytes with every `\r` removed (so that a CRLF working
//! copy and the LF blob in Git agree); a crate's source hash is the SHA-256 of the lines
//! `<path relative to the repository root, '/' separators>\n<file hash>\n` of every `.rs`
//! file below `crates/<crate>/src`, sorted by path. The hash functions are those of the
//! Stage C identity (`blue_flag_stage_c/identity.rs`, unchanged).

use crate::blue_flag_stage_c::identity as stage_c;
use sim_core::DriverModel;

pub use stage_c::{file_hash, sha256_hex};

// ---------------------------------------------------------------------------------------
// Runs
// ---------------------------------------------------------------------------------------

/// R1: the Stage C configuration and seed, blue flags wired, on the current behaviour.
pub const SEED_R1: u64 = 0x5C00_0001;
/// R2: the same field and duration, another seed, blue flags wired.
pub const SEED_R2: u64 = 0x4900_0001;
/// Field: 24 cars on the standard grid of the real S/F straight (the Stage C field).
pub const CARS: usize = 24;
/// Duration: 60 simulated minutes (one sim tick is 1/60 s, four 240 Hz physics steps).
pub const DURATION_S: u64 = 3600;
/// `DURATION_S` in sim ticks.
pub const DURATION_SIM_TICKS: u64 = 216_000;
/// Sim ticks per second.
pub const TICKS_PER_S: u64 = 60;

/// Authority values (production): approach, retention, release clearance, max progress.
pub const APPROACH_M: f64 = stage_c::APPROACH_M;
pub const RETENTION_M: f64 = stage_c::RETENTION_M;
pub const RELEASE_CLEARANCE_M: f64 = stage_c::RELEASE_CLEARANCE_M;
pub const MAX_PROGRESS_M: f64 = stage_c::MAX_PROGRESS_M;

/// Abilities: those of Stage C (`varied_models(0xB2, 24)` of `grid_spawn.rs`), unchanged.
pub fn abilities() -> Vec<DriverModel> {
    stage_c::abilities()
}

/// Wiring: `blue_flag_stage_c/wiring.rs` (the `WiringV5` orchestration with `RaceControl`
/// eligibility). The race starts on the grid as in Stage C (`runner.rs`); wake and traffic
/// avoidance are the `World` defaults. R3 is `blue_flag_b2_fixtures_v7.rs`, unchanged,
/// run once with `B2_WRITE_EVIDENCE=1 B2_EVIDENCE_DIR=blue-flag-b2-fixtures-v7-run4`.
pub const WIRING: &str = "Stage C wiring (StageCWiring), see the doc comment";

/// R3 evidence directory below `target/` (the fixtures' own variable).
pub const R3_EVIDENCE_DIR: &str = "blue-flag-b2-fixtures-v7-run4";
/// R1/R2 evidence directory below `target/`.
pub const EVIDENCE_DIR: &str = "task4-9";

// ---------------------------------------------------------------------------------------
// Pass-criteria parameters (from the preregistration; nothing is tuned after the runs)
// ---------------------------------------------------------------------------------------

/// Start phase: the first 30 s after the green flag.
pub const START_PHASE_S: f64 = 30.0;
/// Criterion 3: a Follow interval fails if its bumper gap stays below this for longer
/// than `BUNCHING_MAX_S` continuously (the preregistered 6 m, formerly `decision.rs::MIN_GAP_M`, now `BLUE_FLAG_INIT_GAP_M`).
pub const MIN_GAP_M: f64 = 6.0;
pub const BUNCHING_MAX_S: f64 = 1.0;
/// Criterion 1: a wheel contact point more than this beyond the limits fails.
pub const WHEEL_BEYOND_LIMITS_M: f64 = 1.0;
/// Criterion 1: an on-track reference projection with |g| above this fails [m].
pub const PROJECTION_G_M: f64 = 1.0e-6;
/// Drop-off: the lead's speed does not exceed the follower's by more than this [m/s].
pub const DROP_OFF_LEAD_SPEED_MARGIN_MPS: f64 = 1.0;
/// Speed band width for the time-gap distribution [m/s].
pub const SPEED_BAND_MPS: f64 = 10.0;
/// `decision.rs` constants the harness mirrors (the exit range of Following):
/// `FOLLOW_EXIT_FACTOR`, `TARGET_GAP_TIME_CAUTIOUS_S`, `TARGET_GAP_TIME_CONFIDENT_S`.
pub const FOLLOW_EXIT_FACTOR: f64 = 1.5;
pub const TARGET_GAP_TIME_CAUTIOUS_S: f64 = 0.9;
pub const TARGET_GAP_TIME_CONFIDENT_S: f64 = 0.4;
/// Lead search of `perception.rs` (same lane, ahead, within range), mirrored on ground truth.
pub const SAME_LANE_HALF_WIDTH_M: f64 = 2.5;
pub const FOLLOW_SEARCH_MAX_M: f64 = 120.0;
/// Lock onset (as in the lock-release diagnostics): slip ratio below this at speed above
/// `LOCK_MIN_SPEED_MPS`.
pub const LOCK_SLIP_RATIO: f64 = -0.9;
pub const LOCK_MIN_SPEED_MPS: f64 = 8.0;

/// Definitions fixed before the runs (interpretation of the preregistration):
///
/// - Excluded tick of a car pair (follower, lead): the tick lies in the start phase, or
///   either car is in mode `Avoiding`, or either car is a participant (yielder, authority
///   passer, latched passer) of a B2 window from its Outward start to its conclusion.
/// - Follow interval of a follower: a maximal run of ticks with mode `Following` and a
///   constant ground-truth lead id (nearest car ahead in the same lane within range, the
///   rule of `perception.rs` on current truth).
/// - Gap: `signed_delta_s(follower.s, lead.s)` minus both half lengths; the time gap is the
///   gap over the follower's forward speed (reported for speed above 1 m/s).
/// - Criterion 3 counts, per interval, runs of consecutive non-excluded ticks with gap
///   below `MIN_GAP_M`; a run longer than `BUNCHING_MAX_S` fails.
/// - Rear-end contact: a tick on which the follower is `Following`, the lead is ahead of
///   it, the two footprints overlap and the follower's front-half rectangle overlaps the
///   lead's rear-half rectangle. Contact kinds, in this order: start phase (any contact in
///   the start phase or before the green flag), rear-end, side (the minimum-penetration
///   SAT axis is a lateral axis), other.
/// - Drop-off: a Follow interval that ends because the car leaves `Following` (not a lead
///   change, not into `Avoiding`) while the Decision's own inputs (`Driver::gap`,
///   `Driver::perceived`) put the gap above the exit range
///   `(MIN_GAP_M + target_gap_time * speed) * FOLLOW_EXIT_FACTOR`, or no lead is perceived
///   but the old lead's true centre gap is above it; and the lead's speed is not above the
///   follower's by more than `DROP_OFF_LEAD_SPEED_MARGIN_MPS`.
/// - Blue flag windows, contacts attributable to them and in-window monitors are those of
///   Stage C (`blue_flag_stage_c/runner.rs`), but the run does not stop at the first event.
pub const DEFINITIONS: &str = "see the doc comment of this constant";

// ---------------------------------------------------------------------------------------
// Registered hashes
// ---------------------------------------------------------------------------------------

/// The HEAD on which the identity is registered (the parent of the identity commit).
pub const REGISTERED_ON_HEAD: &str = "b5d7cb5aea6e21edc3434bd8d81ac46526016425";

pub const ABILITIES_SHA256: &str =
    "42f50189b606d4b8d4c122b07a8f78aef29d7a4a81772afdcdbb22370fe9efb0";

/// `(path relative to the repository root, SHA-256)`.
pub const ASSET_HASHES: [(&str, &str); 2] = [
    (
        "assets/tracks/aoyama_ring.track.json",
        "a88a8f301e81415e7961421c0fa34275ea74c581757b0db96d7e573f3905990e",
    ),
    (
        "assets/vehicles/gt_proto_a.spec.json",
        "78faed0aba2d9b48800b69842eaa712060bd9d4bddfe17d4ccff1f56acc06a06",
    ),
];

/// `(crate, source hash)` for every crate the closed loop runs.
pub const CRATE_SOURCE_HASHES: [(&str, &str); 7] = [
    (
        "sim-math",
        "0e09d3ac2f443a82bd93e6b335b9281ebfa8d610966cf94442305de8589b846a",
    ),
    (
        "sim-track",
        "cb11e7222ca2f925c9382ca40def23fbc3a33b9a32a7d74a9000ef6faaafedff",
    ),
    (
        "sim-vehicle",
        "327f7f0cebc961d9b076a2946a5331f9164429c57bbcf656ba17c7e279359dc5",
    ),
    (
        "sim-line",
        "91001581b7408d1faa8d0d242060bee29ca765ef99b1d27d42d389edc1a2f5b6",
    ),
    (
        "sim-driver",
        "9ccfc28e84fa352b6aefb6d9dd2a78234ef21ba4a9be291a3f946a637ed9c74d",
    ),
    (
        "sim-core",
        "48379b889d314b446369d66572fb5fde514e53985e26a63d18dc4f159995675e",
    ),
    (
        "sim-race",
        "33910073326e138de19f8c1df6840cdfcbb5713c2fce0f0620570ba77a6662bc",
    ),
];

/// Individual files: the preregistration, the wiring and runner sources the harness reuses,
/// the R3 fixture runner and its spec, the lock file and the toolchain.
pub const FILE_HASHES: [(&str, &str); 13] = [
    (
        "docs/phase-4-task-4-9-integration.md",
        "82b30c4072c12e71ad6e489b9abe993adaf5cae89c7453830d95f5492653eb51",
    ),
    (
        "crates/sim-core/tests/blue_flag_stage_c/identity.rs",
        "a4b5e5e55902d150c6c2d9b92a62eabb5e2df7e491391d246688461ca3e19f96",
    ),
    (
        "crates/sim-core/tests/blue_flag_stage_c/wiring.rs",
        "0e76371939a473c1fe45daee4930afdeb2a927ff0bbf944c88ce54f1e608acc9",
    ),
    (
        "crates/sim-core/tests/blue_flag_stage_c/runner.rs",
        "5f2b266ea7b49b3d24b44239e1fd9ca93f3d7ad49a52ef4ac3f490c30fa70bce",
    ),
    (
        "crates/sim-core/tests/blue_flag_b2/wiring.rs",
        "eeb1070fe67c9c279637875fec5815099094cfdbb56ea4d71ac1f1bc134a36ea",
    ),
    (
        "crates/sim-core/tests/blue_flag_b2/wiring_v5.rs",
        "e668e410c283b2057bebac42bae13d3fef18d4df6b8a801a873fc390eff1dfcc",
    ),
    (
        "crates/sim-core/tests/blue_flag_b2/baseline.rs",
        "1d39204c909b1c6d16828def39c6f825a4ce8c98ba1f40cdb6d5aa7349a26394",
    ),
    (
        "crates/sim-core/tests/blue_flag_b2/spec_v7.rs",
        "b932a90631cc7514d58ea705d753dddc77c354fdfde90687c4e9e0448e4384fe",
    ),
    (
        "crates/sim-core/tests/blue_flag_b2_fixtures_v7.rs",
        "da7d30d1eda9a42b001f6fa75f696477c042ad9167097e99f43480089bd11e84",
    ),
    (
        "crates/sim-core/tests/grid_spawn.rs",
        "04de6cce9f5ac522e42a0a9f94cabb2370ff12e7b1f2aa2c3bcb96824d54c784",
    ),
    (
        "crates/sim-core/tests/race_start.rs",
        "259a4fb2c9be6e3a1db4b672ee94ae1c05fe00200cbbd367af6b71ef4c339138",
    ),
    (
        "Cargo.lock",
        "2845e0595d3bd84a387fe25c1f29ff145d3eb5296a7d8bba2817f55be8b1fae1",
    ),
    (
        "rust-toolchain.toml",
        "a6a0bbd29ffaa8182dc22d1d9149709f1091e47df40ed96eb8a78a711c66a4ce",
    ),
];

/// SHA-256 of `format!("{:?}", abilities())`.
pub fn abilities_sha256() -> String {
    sha256_hex(format!("{:?}", abilities()).as_bytes())
}

/// Every current hash that differs from the registered one (empty when the run is made on
/// the registered sources and assets).
pub fn registered_hash_mismatches() -> Vec<String> {
    let mut bad = Vec::new();
    let mut check = |what: String, now: String, registered: &str| {
        if now != registered {
            bad.push(format!("{what}: now {now}, registered {registered}"));
        }
    };
    check(
        "abilities".to_string(),
        abilities_sha256(),
        ABILITIES_SHA256,
    );
    for (path, hash) in ASSET_HASHES.iter().chain(FILE_HASHES.iter()) {
        check((*path).to_string(), file_hash(path), hash);
    }
    for (name, hash) in CRATE_SOURCE_HASHES {
        check(
            format!("crates/{name}/src"),
            stage_c::crate_source_hash(name),
            hash,
        );
    }
    bad
}

/// A readable listing of the current hashes (the values pasted above).
pub fn current_hash_listing() -> String {
    let mut out = String::new();
    out.push_str(&format!("abilities {}\n", abilities_sha256()));
    for (path, _) in ASSET_HASHES.iter().chain(FILE_HASHES.iter()) {
        out.push_str(&format!("{path} {}\n", file_hash(path)));
    }
    for (name, _) in CRATE_SOURCE_HASHES {
        out.push_str(&format!(
            "crates/{name}/src {}\n",
            stage_c::crate_source_hash(name)
        ));
    }
    out
}
