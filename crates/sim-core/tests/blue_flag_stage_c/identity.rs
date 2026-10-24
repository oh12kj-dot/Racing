//! TASK-4-8 Stage C identity (`docs/phase-4-blue-flag-stage-c.md`, the preregistration).
//!
//! This file is committed ALONE, before the Stage C runner exists and before any Stage C
//! run. It fixes the chosen base test, the seed, the abilities, the field, the duration,
//! the authority values, the wiring decisions, the in-window definitions and the hashes
//! of the assets and of the source that the run uses. Nothing here is changed after the
//! run. The runner (`blue_flag_stage_c.rs`, added in a later commit, `#[ignore]`d) checks
//! these hashes before it starts, so the run is demonstrably made on the registered
//! sources.
//!
//! Hashes are SHA-256 over the file bytes with every `\r` removed (so that a CRLF working
//! copy and the LF blob in Git agree). A crate's source hash is the SHA-256 of the lines
//! `<path relative to the repository root, '/' separators>\n<file hash>\n` of every `.rs`
//! file below `crates/<crate>/src`, sorted by path (byte order).

use sim_core::DriverModel;
use sim_math::Rng;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------------------
// The base test and the field
// ---------------------------------------------------------------------------------------

/// The most recent existing 24-car multi-car test in `crates/sim-core/tests`, by the last
/// commit that touched its file (`git log`, 0bcadb4, 2026-09-30; the next candidates are
/// `task4_6_aero_wake_s02.rs`, a 24-point circle and not a 24-car race, and
/// `task4_7_s08.rs`, 2026-09-29). Its configuration is the product-default gate
/// `t_core_grid_b2_ten_laps_avoidance_enabled` (calls `run_b2_scenario`).
pub const BASE_TEST: &str =
    "crates/sim-core/tests/grid_spawn.rs::t_core_grid_b2_ten_laps_avoidance_enabled";
/// Abilities: `varied_models(ABILITY_SEED, CARS)` of that file, copied verbatim below
/// ([`abilities`]); it is the existing ability spread, no pace gap is constructed.
pub const ABILITY_SEED: u64 = 0xB2;
/// The Stage C race seed (grid wiring and `driver_rng(&Rng::from_seed(RACE_SEED), id)`).
/// One run only, plus one bitwise replay.
pub const RACE_SEED: u64 = 0x5C00_0001;
/// Field: 24 cars on the standard grid `build_grid` of the real S/F straight.
pub const CARS: usize = 24;
/// The grid lateral spacing of `grid_spawn.rs` / `race_start.rs` [m].
pub const D_LAT_M: f64 = 2.117;
/// Duration: 60 simulated minutes. One sim tick is 1/60 s (four 240 Hz physics steps).
pub const DURATION_S: u64 = 3600;
/// `DURATION_S` in sim ticks (`SIM_DT = 1/60`), i.e. 864 000 physics steps at 240 Hz.
pub const DURATION_SIM_TICKS: u64 = 216_000;

/// Race start: `RaceControl` of `race_start.rs` (Formation -> Gridded -> Countdown ->
/// Green after `COUNTDOWN_TICKS`; every car is released at its reaction time). The race
/// never reaches its lap count inside the duration (`TOTAL_LAPS`), so `Finished` is not
/// entered; retirement uses the `race_start.rs` values.
pub const COUNTDOWN_TICKS: u64 = 120;
pub const TOTAL_LAPS: u32 = 1_000_000;
pub const RETIRE_STALL_TICKS: u64 = 3600;
pub const RETIRE_STALL_DS_M: f64 = 0.5;

/// Wake and traffic avoidance: the `World` defaults, not set by the runner (both on).
pub const WAKE_AND_AVOIDANCE: &str = "World defaults (aero wake on, traffic avoidance on)";

// ---------------------------------------------------------------------------------------
// Authority and wiring
// ---------------------------------------------------------------------------------------

/// Production authority values (hybrid contract, "Production authority values").
pub const APPROACH_M: f64 = 300.0;
pub const RETENTION_M: f64 = 400.0;
pub const RELEASE_CLEARANCE_M: f64 = 20.0;
pub const MAX_PROGRESS_M: f64 = 100.0;

/// The wiring decisions of the runner (the v7 `WiringV5` orchestration, adapted to a race
/// that starts on the grid instead of a mid-race start):
/// - `RaceTiming` is updated for every car every decision tick (max step 5 m);
/// - `BlueFlagCar { confirmed_laps: timer.laps_completed(), timing_started:
///   timer.has_started(), s: coord.s, eligible: Green and released and not retired }`
///   (the documented contract of `eligible`);
/// - the authority is re-anchored at decision tick 1 and updated afterwards; an error
///   clears that tick's batch and is counted and reported;
/// - the batch (`BlueFlagSignal { passer, episode, issue_tick, valid_tick: tick }`) is
///   delivered by `World::set_blue_flags` on every tick; there is no delivery rule,
///   no fault injection, no release hook and no hazard car.
pub const WIRING: &str = "WiringV5 orchestration with RaceControl eligibility, see the doc comment";

// ---------------------------------------------------------------------------------------
// Definitions fixed before the run (interpretation of the preregistration)
// ---------------------------------------------------------------------------------------

/// Episode window: from the Outward start to the episode conclusion (completed, or the
/// episode counters grow). Contact window (attributable contact): from the flag issue
/// (the first decision tick on which the authority flags the car with a new episode id)
/// to the episode conclusion, or, when no episode started, to the clearing of the flag
/// (the authority drops it) or to the machine counting the episode as missed.
/// Participants: the yielder, the authority's passer and the machine's latched passer.
/// Attributable contact: any SAT overlap of a participant's footprint with any other car
/// (a third car included) at any tick of the participant's contact window.
/// In-window monitors, for the yielder and its passers, from the Outward start to the
/// conclusion: reference or any wheel contact-point projection not converged
/// (`Track::world_to_track_checked`), a wheel contact point outside the track limits,
/// a non-finite state of any car (any tick), `recovered_steps` growth, or a Suspect lap
/// crossing. Every other tick of every car is "out of window" and is counted separately.
/// Stop at the first attributable contact, in-window monitor event or non-finite state.
pub const DEFINITIONS: &str = "see the doc comment of this constant";

// ---------------------------------------------------------------------------------------
// Abilities (verbatim copy of `varied_models` of grid_spawn.rs)
// ---------------------------------------------------------------------------------------

/// `varied_models(seed, n)` of `crates/sim-core/tests/grid_spawn.rs`, unchanged.
pub fn varied_models(seed: u64, n: usize) -> Vec<DriverModel> {
    let mut rng = Rng::from_seed(seed).derive("varied_models");
    (0..n)
        .map(|_| DriverModel {
            pace: rng.range_f64(0.4, 0.9),
            braking_skill: rng.range_f64(0.4, 0.9),
            cornering_skill: rng.range_f64(0.4, 0.9),
            racecraft: rng.range_f64(0.1, 0.9),
            aggression: rng.range_f64(0.1, 0.9),
            consistency: rng.range_f64(0.5, 1.0),
            overtaking_skill: rng.range_f64(0.3, 0.8),
            defending_skill: rng.range_f64(0.3, 0.8),
            wet_skill: rng.range_f64(0.3, 0.8),
            tyre_management: rng.range_f64(0.3, 0.8),
            risk_tolerance: rng.range_f64(0.1, 0.9),
            reaction_time: rng.range_f64(0.15, 0.35),
            spatial_awareness: rng.range_f64(0.6, 1.0),
            error_rate: rng.range_f64(0.0, 0.2),
        })
        .collect()
}

/// The 24 abilities of Stage C.
pub fn abilities() -> Vec<DriverModel> {
    varied_models(ABILITY_SEED, CARS)
}

/// SHA-256 of `format!("{:?}", abilities())`.
pub fn abilities_sha256() -> String {
    sha256_hex(format!("{:?}", abilities()).as_bytes())
}

// ---------------------------------------------------------------------------------------
// Registered hashes
// ---------------------------------------------------------------------------------------

/// The HEAD on which the identity is registered (the parent of the identity commit).
pub const REGISTERED_ON_HEAD: &str = "13dd9b3398ef902fc35b5520697ada6d9201e273";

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
        "75833566435fd6ac9a28ae3d735bc4ac5e35fc2685e388f317ba9d23e4afeb3a",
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

/// Individual files: the machine, the reference test and the v7 orchestration the runner
/// reuses, the lock file and the toolchain.
pub const FILE_HASHES: [(&str, &str); 8] = [
    (
        "crates/sim-driver/src/yielding.rs",
        "80e573b922658578007b7e74acb51b96661555d7bf080ae221fe4395f9d4488d",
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
        "Cargo.lock",
        "2845e0595d3bd84a387fe25c1f29ff145d3eb5296a7d8bba2817f55be8b1fae1",
    ),
    (
        "rust-toolchain.toml",
        "a6a0bbd29ffaa8182dc22d1d9149709f1091e47df40ed96eb8a78a711c66a4ce",
    ),
];

// ---------------------------------------------------------------------------------------
// SHA-256 (FIPS 180-4), no dependency
// ---------------------------------------------------------------------------------------

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256_hex(data: &[u8]) -> String {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in chunk.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (slot, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *slot = slot.wrapping_add(v);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Hash of the file at `rel` (relative to the repository root), `\r` removed.
pub fn file_hash(rel: &str) -> String {
    let mut bytes =
        std::fs::read(repo_root().join(rel)).unwrap_or_else(|e| panic!("cannot read {rel}: {e}"));
    bytes.retain(|b| *b != b'\r');
    sha256_hex(&bytes)
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot list {}: {e}", dir.display()))
        .map(|e| e.expect("directory entry").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Source hash of `crates/<name>/src` as defined in the module documentation.
pub fn crate_source_hash(name: &str) -> String {
    let root = repo_root().canonicalize().expect("repository root exists");
    let mut files = Vec::new();
    rs_files(&root.join("crates").join(name).join("src"), &mut files);
    let mut lines: Vec<(String, String)> = files
        .iter()
        .map(|p| {
            let rel = p
                .strip_prefix(&root)
                .expect("below the root")
                .to_string_lossy()
                .replace('\\', "/");
            let hash = file_hash(&rel);
            (rel, hash)
        })
        .collect();
    lines.sort();
    let mut manifest = String::new();
    for (path, hash) in lines {
        manifest.push_str(&path);
        manifest.push('\n');
        manifest.push_str(&hash);
        manifest.push('\n');
    }
    sha256_hex(manifest.as_bytes())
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
        check(format!("crates/{name}/src"), crate_source_hash(name), hash);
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
        out.push_str(&format!("crates/{name}/src {}\n", crate_source_hash(name)));
    }
    out
}
