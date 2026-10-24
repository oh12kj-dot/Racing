//! Preregistered composed-scalar observation harness (test-only). Contract and
//! preregistration: `docs/phase-4-blue-flag-scalar-enclosure.md`.
//!
//! The asset run is `#[ignore]` and waits for the Opus D1 soundness audit; ordinary
//! tests exercise this pipeline only on arbitrary synthetic starts/configurations.
//! Every candidate keeps `BODY_UNCERTIFIED` / `full_certificate=false`; no constant,
//! threshold, grid or budget is tuned, and any identity failure aborts the run.

use super::gates::{
    overall_status, run_candidate, run_prefix, Accs, Ctx, GateAcc, Status, GATES, GATE_NAMES,
    LEAF_BUDGET, MAX_DEPTH, REASON_BLOCKED, REASON_BUDGET, REASON_DEPTH, SCREEN_GATE, SEGMENTS,
    SEGMENT_NAMES,
};
use super::geometry::Geo;
use super::interval::TB1_ULPS;
use crate::blue_flag_r5b::observation::{g17, jstr, run_git, sha256_bytes, sha256_file};
use crate::blue_flag_r5b::{R5b, R5bOutcome};
use crate::blue_flag_settling::{Candidate, Fixture, ENDS, PHASES, SPANS};
use crate::planner::{offset_transition_length, OffsetPath};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub(crate) const PREREG_SHA256: &str =
    "fcf94bb7518fb14aa553f3a86ff86ad59967c07239bd8cc08094d654d41b316b";
const CANDIDATES_SHA256: &str = "2dafe0021ad76904cb68a97b0cd661eb54484cd94f0281e105c34a168fbb8411";
const RAW_SHA256: &str = "7e5743948250c573d5089ce90eb3de6bbce2cd87380b391093405486060ba169";
const ROWS: u64 = 2_503_008;
const PASS_ROWS: u64 = 1_042_920;
const SEARCH: usize = 16;
const BLOCK_GROUPS: usize = 256;

const CANDIDATE_HEADER: &str = "id,search,profile_id,outcome,v,rt,side,phase,start_s,ideal_nonreversal,ideal_plus_sampled_screen,proof_failure,scalar_interval_status,body_interval_status,full_certificate";

fn outcome_name(o: R5bOutcome) -> &'static str {
    match o {
        R5bOutcome::Pass => "R5B_PASS",
        R5bOutcome::PolygonReject => "R5B_POLYGON_REJECT",
        R5bOutcome::JumpReject => "R5B_JUMP_REJECT",
        R5bOutcome::SpanInvalid => "R5B_SPAN_INVALID",
    }
}

fn status_index(s: Status) -> usize {
    match s {
        Status::Certified => 0,
        Status::ProvenFail => 1,
        Status::Uncertified => 2,
    }
}

fn status_code(s: Status) -> &'static str {
    match s {
        Status::Certified => "CERT",
        Status::ProvenFail => "FAIL",
        Status::Uncertified => "UNCERT",
    }
}

// ---- population ----

/// The enumerated search population: `configs` x `phases` x `starts` groups of
/// 16 candidates, in the closed observation's loop order.
pub(crate) struct Population<'a> {
    pub fixture: &'a Fixture,
    pub geo: &'a Geo,
    pub starts: Vec<f64>,
    /// `(v, reaction, side)` in enumeration order.
    pub configs: Vec<(f64, f64, f64)>,
    pub phases: Vec<f64>,
}

impl<'a> Population<'a> {
    /// The preregistered population: 2,897 starts, 18 configurations, 3 phases.
    pub(crate) fn registered(fixture: &'a Fixture, geo: &'a Geo) -> Self {
        let mut configs = Vec::new();
        for v in [20.0, 35.0, 50.0] {
            for rt in [0.15, 0.2, 0.35] {
                for side in [-1.0, 1.0] {
                    configs.push((v, rt, side));
                }
            }
        }
        Self {
            fixture,
            geo,
            starts: fixture.starts.clone(),
            configs,
            phases: PHASES.to_vec(),
        }
    }

    pub(super) fn groups(&self) -> usize {
        self.configs.len() * self.phases.len() * self.starts.len()
    }

    pub(super) fn cell_count(&self) -> usize {
        self.configs.len() * self.phases.len()
    }

    pub(super) fn group(&self, gi: usize) -> Result<Group, String> {
        let per_cfg = self.phases.len() * self.starts.len();
        let ci = gi / per_cfg;
        let rem = gi % per_cfg;
        let pj = rem / self.starts.len();
        let sk = rem % self.starts.len();
        let (v, rt, side) = self.configs[ci];
        let f = self.fixture;
        let delta = f.params.dimensions.width + 1.0;
        let l = offset_transition_length(side * delta, v, rt, &f.envelope);
        let phase = self.phases[pj];
        let start = self.starts[sk];
        let path = OffsetPath {
            start_s: start,
            start_offset: 0.0,
            target: side * delta,
            l_trans: l,
        };
        let s = start + phase * l;
        let mut cands = Vec::with_capacity(SEARCH);
        for hs in SPANS {
            for ds in ENDS {
                let c = Candidate::new(&path, &f.track, s, hs * l, ds * delta, side);
                let within_half_lap = phase * l + c.span + 5.0 < f.track.length() / 2.0;
                if !within_half_lap {
                    return Err(format!("group {gi}: span exceeds half a lap"));
                }
                cands.push(c);
            }
        }
        Ok(Group {
            index: gi,
            cell: ci * self.phases.len() + pj,
            v,
            rt,
            side,
            phase,
            start,
            path,
            s,
            cands,
        })
    }
}

pub(super) struct Group {
    pub(super) index: usize,
    pub(super) cell: usize,
    pub(super) v: f64,
    pub(super) rt: f64,
    pub(super) side: f64,
    pub(super) phase: f64,
    pub(super) start: f64,
    pub(super) path: OffsetPath,
    pub(super) s: f64,
    pub(super) cands: Vec<Candidate>,
}

// ---- inputs ----

struct CandRow {
    id: u64,
    search: u64,
    outcome: String,
    v: String,
    rt: String,
    side: String,
    phase: String,
    start: String,
    sampled_pass: bool,
}

/// Closed-run sampled per-gate worst values (same row order as the candidates).
struct RawRow {
    v: String,
    rt: String,
    side: String,
    phase: String,
    start: String,
    /// denominator_min, heading_max, actual_ratio_max, planner_ratio_max, center_headroom,
    /// yaw_box_headroom (gate order).
    sampled: [f64; GATES],
}

struct RawCols {
    ids: [usize; 5],
    values: [usize; GATES],
    len: usize,
}

fn parse_bool(s: &str, what: &str) -> Result<bool, String> {
    match s {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!(
            "IDENTITY FAILURE: {what} value {s:?} is not true/false"
        )),
    }
}

fn read_cand(line: &str) -> Result<CandRow, String> {
    let c: Vec<&str> = line.trim_end_matches(['\n', '\r']).split(',').collect();
    if c.len() != 15 {
        return Err(format!(
            "IDENTITY FAILURE: candidate row has {} columns",
            c.len()
        ));
    }
    if c[12] != "SCALAR_UNCERTIFIED" || c[13] != "BODY_UNCERTIFIED" || c[14] != "false" {
        return Err("IDENTITY FAILURE: candidate row carries a certificate status".to_string());
    }
    Ok(CandRow {
        id: c[0]
            .parse()
            .map_err(|_| "IDENTITY FAILURE: bad id".to_string())?,
        search: c[1]
            .parse()
            .map_err(|_| "IDENTITY FAILURE: bad search".to_string())?,
        outcome: c[3].to_string(),
        v: c[4].to_string(),
        rt: c[5].to_string(),
        side: c[6].to_string(),
        phase: c[7].to_string(),
        start: c[8].to_string(),
        sampled_pass: parse_bool(c[10], "ideal_plus_sampled_screen")?,
    })
}

fn raw_cols(header: &str) -> Result<RawCols, String> {
    let h: Vec<&str> = header.trim_end_matches(['\n', '\r']).split(',').collect();
    let col = |n: &str| -> Result<usize, String> {
        h.iter()
            .position(|x| *x == n)
            .ok_or_else(|| format!("IDENTITY FAILURE: raw column {n} missing"))
    };
    Ok(RawCols {
        ids: [
            col("v")?,
            col("rt")?,
            col("side")?,
            col("phase")?,
            col("start_s")?,
        ],
        values: [
            col("denominator_min")?,
            col("heading_max")?,
            col("actual_ratio_max")?,
            col("planner_ratio_max")?,
            col("center_headroom")?,
            col("yaw_box_headroom")?,
        ],
        len: h.len(),
    })
}

fn read_raw(line: &str, cols: &RawCols) -> Result<RawRow, String> {
    let c: Vec<&str> = line.trim_end_matches(['\n', '\r']).split(',').collect();
    if c.len() != cols.len {
        return Err(format!("IDENTITY FAILURE: raw row has {} columns", c.len()));
    }
    let mut sampled = [0.0; GATES];
    for (g, &i) in cols.values.iter().enumerate() {
        sampled[g] = c[i]
            .parse()
            .map_err(|_| format!("IDENTITY FAILURE: raw value {:?} not a number", c[i]))?;
    }
    Ok(RawRow {
        v: c[cols.ids[0]].to_string(),
        rt: c[cols.ids[1]].to_string(),
        side: c[cols.ids[2]].to_string(),
        phase: c[cols.ids[3]].to_string(),
        start: c[cols.ids[4]].to_string(),
        sampled,
    })
}

/// A sampled worst value that violates the gate in the closed run.
fn sampled_fails(g: usize, x: f64) -> bool {
    match g {
        0 => x < 0.5,
        1 => x > 0.15,
        2 | 3 => x > 1.0,
        _ => x < 0.0,
    }
}

// ---- tallies ----

#[derive(Clone, Default)]
struct Tally {
    candidates: u64,
    evaluated: u64,
    not_evaluated: u64,
    overall: [u64; 3],
    gate: [[u64; 3]; GATES],
    seg: [[[u64; 3]; SEGMENTS]; GATES],
    leaf_visits: [u64; GATES],
    searches: u64,
    searches_with_certificate: u64,
    /// `[ideal_plus_sampled_screen][overall status]`.
    cross_sampled: [[u64; 3]; 2],
    sampled_fail_in_certified: [u64; GATES],
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.candidates += o.candidates;
        self.evaluated += o.evaluated;
        self.not_evaluated += o.not_evaluated;
        self.searches += o.searches;
        self.searches_with_certificate += o.searches_with_certificate;
        for i in 0..3 {
            self.overall[i] += o.overall[i];
        }
        for g in 0..GATES {
            self.leaf_visits[g] += o.leaf_visits[g];
            self.sampled_fail_in_certified[g] += o.sampled_fail_in_certified[g];
            for i in 0..3 {
                self.gate[g][i] += o.gate[g][i];
                for s in 0..SEGMENTS {
                    self.seg[g][s][i] += o.seg[g][s][i];
                }
            }
        }
        for a in 0..2 {
            for i in 0..3 {
                self.cross_sampled[a][i] += o.cross_sampled[a][i];
            }
        }
    }
}

fn counts3(x: &[u64; 3]) -> String {
    format!(
        "{{\"SCALAR_CERTIFIED\":{},\"SCALAR_PROVEN_FAIL\":{},\"SCALAR_UNCERTIFIED\":{}}}",
        x[0], x[1], x[2]
    )
}

fn tally_json(t: &Tally) -> String {
    let gates: Vec<String> = (0..GATES)
        .map(|g| {
            let segs: Vec<String> = (0..SEGMENTS)
                .map(|s| format!("\"{}\":{}", SEGMENT_NAMES[s], counts3(&t.seg[g][s])))
                .collect();
            format!(
                "\"{}\":{{\"overall\":{},\"segments\":{{{}}},\"leaf_visits\":{},\"sampled_failure_in_certified\":{}}}",
                GATE_NAMES[g],
                counts3(&t.gate[g]),
                segs.join(","),
                t.leaf_visits[g],
                t.sampled_fail_in_certified[g]
            )
        })
        .collect();
    format!(
        "\"candidates\":{},\"evaluated\":{},\"not_evaluated\":{},\"scalar\":{},\"gates\":{{{}}},\"searches\":{},\"searches_with_scalar_certificate\":{},\"cross_sampled_screen_false\":{},\"cross_sampled_screen_true\":{}",
        t.candidates,
        t.evaluated,
        t.not_evaluated,
        counts3(&t.overall),
        gates.join(","),
        t.searches,
        t.searches_with_certificate,
        counts3(&t.cross_sampled[0]),
        counts3(&t.cross_sampled[1]),
    )
}

// ---- per-group work ----

struct GroupIn {
    gi: usize,
    rows: Vec<CandRow>,
    raw: Option<Vec<RawRow>>,
}

struct GroupOut {
    cell: usize,
    scalar: String,
    not_evaluated: String,
    flags: String,
    tally: Tally,
}

fn category(acc: &GateAcc) -> String {
    match acc.status() {
        Status::Certified => "-".to_string(),
        Status::ProvenFail => {
            let seg = acc.seg.iter().position(|s| s.fail.is_some()).unwrap_or(0);
            format!("PROVEN_FAIL@{}", SEGMENT_NAMES[seg])
        }
        Status::Uncertified => {
            let r = acc.seg.iter().fold(0u8, |m, s| m | s.reasons);
            let mut parts = Vec::new();
            if r & REASON_BUDGET != 0 {
                parts.push("BUDGET");
            }
            if r & REASON_DEPTH != 0 {
                parts.push("DEPTH");
            }
            if r & REASON_BLOCKED != 0 {
                parts.push("BLOCKED_BY_DENOMINATOR");
            }
            if parts.is_empty() {
                parts.push("UNSUPPORTED");
            }
            parts.join("+")
        }
    }
}

pub(super) fn scalar_header() -> String {
    let mut h = String::from(
        "id,search,v,rt,side,phase,start_s,span,end,scalar_interval_status,body_interval_status,full_certificate",
    );
    for n in GATE_NAMES {
        h.push_str(&format!(
            ",{n}_status,{n}_prefix,{n}_settling,{n}_probe,{n}_worst_slack,{n}_worst_lo,{n}_worst_hi,{n}_leaves,{n}_category,{n}_fail_lo,{n}_fail_hi"
        ));
    }
    h
}

fn process_group(pop: &Population, input: &GroupIn) -> Result<GroupOut, String> {
    let g = pop.group(input.gi)?;
    let f = pop.fixture;
    let ctx = Ctx::new(
        pop.geo,
        &f.envelope,
        g.v,
        f.params.dimensions.width,
        f.params.dimensions.length,
    );
    let (v_s, rt_s, side_s, phase_s, start_s) = (
        format!("{}", g.v),
        format!("{}", g.rt),
        format!("{}", g.side),
        format!("{}", g.phase),
        format!("{:.17e}", g.start),
    );
    let mut out = GroupOut {
        cell: g.cell,
        scalar: String::new(),
        not_evaluated: String::new(),
        flags: String::new(),
        tally: Tally::default(),
    };
    let mut prefix: Option<Accs> = None;
    let mut group_certificate = false;
    for (j, c) in g.cands.iter().enumerate() {
        let id = (g.index * SEARCH + j) as u64;
        let row = &input.rows[j];
        let r = R5b::build(g.s, c.y, c.d, c.e, c.end, c.span, c.side, f64::MAX);
        let want = outcome_name(r.outcome);
        if row.id != id
            || row.search != (g.index as u64)
            || row.outcome != want
            || row.v != v_s
            || row.rt != rt_s
            || row.side != side_s
            || row.phase != phase_s
            || row.start != start_s
        {
            return Err(format!(
                "IDENTITY FAILURE: candidate {id} differs from the closed population (csv outcome {}, recomputed {want})",
                row.outcome
            ));
        }
        if let Some(raw) = &input.raw {
            let w = &raw[j];
            if w.v != v_s
                || w.rt != rt_s
                || w.side != side_s
                || w.phase != phase_s
                || w.start != start_s
            {
                return Err(format!(
                    "IDENTITY FAILURE: raw row {id} differs from the population"
                ));
            }
        }
        out.tally.candidates += 1;
        if r.outcome != R5bOutcome::Pass {
            out.tally.not_evaluated += 1;
            out.not_evaluated.push_str(&format!("{id},{want}\n"));
            continue;
        }
        if prefix.is_none() {
            prefix = Some(run_prefix(&ctx, &g.path, g.start, g.s)?);
        }
        let accs = run_candidate(&ctx, prefix.as_ref().unwrap(), &r)?;
        let overall = overall_status(&accs);
        out.tally.evaluated += 1;
        out.tally.overall[status_index(overall)] += 1;
        out.tally.cross_sampled[usize::from(row.sampled_pass)][status_index(overall)] += 1;
        group_certificate |= overall == Status::Certified;
        let mut line = format!(
            "{id},{},{v_s},{rt_s},{side_s},{phase_s},{start_s},{},{},{},BODY_UNCERTIFIED,false",
            g.index,
            g17(c.span),
            g17(c.end),
            overall.name()
        );
        for (gate, acc) in accs.iter().enumerate() {
            let st = acc.status();
            out.tally.gate[gate][status_index(st)] += 1;
            out.tally.leaf_visits[gate] += u64::from(acc.visits);
            for s in 0..SEGMENTS {
                out.tally.seg[gate][s][status_index(acc.seg[s].status())] += 1;
            }
            let (slack, at) = acc.worst();
            let fail = acc.seg.iter().find_map(|s| s.fail);
            let (flo, fhi) = fail.map_or((String::new(), String::new()), |(iv, _)| {
                (g17(iv.lo), g17(iv.hi))
            });
            line.push_str(&format!(
                ",{},{},{},{},{},{},{},{},{},{},{}",
                status_code(st),
                status_code(acc.seg[0].status()),
                status_code(acc.seg[1].status()),
                status_code(acc.seg[2].status()),
                g17(slack),
                g17(at.lo),
                g17(at.hi),
                acc.visits,
                category(acc),
                flo,
                fhi
            ));
            if let Some(raw) = &input.raw {
                let x = raw[j].sampled[gate];
                if st == Status::Certified && sampled_fails(gate, x) {
                    out.tally.sampled_fail_in_certified[gate] += 1;
                    out.flags.push_str(&format!(
                        "{id},{},{},{},{}\n",
                        GATE_NAMES[gate],
                        g17(x),
                        g17(slack),
                        if gate == SCREEN_GATE {
                            "SCREEN"
                        } else {
                            "REVIEW"
                        }
                    ));
                }
            }
        }
        line.push('\n');
        out.scalar.push_str(&line);
    }
    out.tally.searches = 1;
    out.tally.searches_with_certificate = u64::from(group_certificate);
    Ok(out)
}

// ---- run ----

pub(crate) struct Config<'a> {
    pub root: PathBuf,
    pub out: PathBuf,
    pub candidates: PathBuf,
    pub candidates_sha: String,
    pub raw: Option<(PathBuf, String)>,
    pub rows: u64,
    pub pass_rows: Option<u64>,
    pub prereg: Option<(PathBuf, String)>,
    pub provenance: bool,
    pub threads: usize,
    pub pop: Population<'a>,
}

fn require_hash(path: &Path, expected: &str) -> Result<String, String> {
    let got = sha256_file(path)?;
    if got != expected {
        return Err(format!(
            "IDENTITY FAILURE: sha256 of {} is {got}, expected {expected}",
            path.display()
        ));
    }
    Ok(got)
}

fn preflight(cfg: &Config, hashes: &[(&str, String)]) -> Result<String, String> {
    let mut f = vec![
        format!("\"status\":{}", jstr("PREFLIGHT_IDENTITY_OK")),
        format!("\"expected_rows\":{}", cfg.rows),
        format!("\"max_depth\":{MAX_DEPTH}"),
        format!("\"leaf_budget\":{LEAF_BUDGET}"),
        format!("\"tb1_ulps\":{TB1_ULPS}"),
        format!("\"threads\":{}", cfg.threads),
    ];
    for (name, h) in hashes {
        f.push(format!("{}:{}", jstr(name), jstr(h)));
    }
    if cfg.provenance {
        let head = String::from_utf8_lossy(&run_git(&cfg.root, &["rev-parse", "HEAD"])?)
            .trim()
            .to_string();
        let diff = run_git(&cfg.root, &["diff", "HEAD"])?;
        let status = String::from_utf8_lossy(&run_git(&cfg.root, &["status", "--porcelain"])?)
            .lines()
            .filter(|l| !l.contains(".claude/"))
            .map(|l| jstr(l.trim_end()))
            .collect::<Vec<_>>();
        f.push(format!("\"head\":{}", jstr(&head)));
        f.push(format!(
            "\"tracked_diff_sha256\":{}",
            jstr(&sha256_bytes(&diff))
        ));
        f.push(format!("\"worktree_status\":[{}]", status.join(",")));
        let rustc = std::process::Command::new("rustc")
            .arg("--version")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        f.push(format!("\"rustc\":{}", jstr(&rustc)));
        let sources = [
            "docs/phase-4-blue-flag-scalar-enclosure.md",
            "docs/phase-4-blue-flag-forward-settling.md",
            "crates/sim-driver/src/blue_flag_scalar.rs",
            "crates/sim-driver/src/blue_flag_scalar/interval.rs",
            "crates/sim-driver/src/blue_flag_scalar/geometry.rs",
            "crates/sim-driver/src/blue_flag_scalar/offset.rs",
            "crates/sim-driver/src/blue_flag_scalar/envelope.rs",
            "crates/sim-driver/src/blue_flag_scalar/gates.rs",
            "crates/sim-driver/src/blue_flag_scalar/observation.rs",
            "crates/sim-driver/src/blue_flag_scalar/tb1.rs",
            "crates/sim-driver/src/blue_flag_scalar/tests.rs",
            "crates/sim-driver/src/blue_flag_r5b.rs",
            "crates/sim-driver/src/blue_flag_settling.rs",
            "crates/sim-driver/src/planner.rs",
            "crates/sim-driver/src/lib.rs",
            "crates/sim-driver/Cargo.toml",
            "crates/sim-line/src/trajectory.rs",
            "crates/sim-line/src/corridor.rs",
            "crates/sim-line/src/speed.rs",
            "crates/sim-line/Cargo.toml",
            "crates/sim-track/src/track.rs",
            "assets/tracks/aoyama_ring.track.json",
            "assets/vehicles/gt_proto_a.spec.json",
            "Cargo.lock",
            "rust-toolchain.toml",
        ];
        let mut parts = Vec::new();
        for s in sources {
            let h = sha256_file(&cfg.root.join(s))?;
            parts.push(format!("{{\"path\":{},\"sha256\":{}}}", jstr(s), jstr(&h)));
        }
        f.push(format!("\"files\":[{}]", parts.join(",")));
    }
    Ok(format!("{{{}}}\n", f.join(",")))
}

fn next_line(rd: &mut impl BufRead, buf: &mut String, what: &str) -> Result<(), String> {
    buf.clear();
    if rd.read_line(buf).map_err(|e| e.to_string())? == 0 {
        return Err(format!("IDENTITY FAILURE: {what} ended early"));
    }
    Ok(())
}

pub(crate) fn run(cfg: &Config) -> Result<String, String> {
    if let Some((path, expected)) = &cfg.prereg {
        require_hash(path, expected)?;
    }
    let mut hashes = vec![(
        "candidates_sha256",
        require_hash(&cfg.candidates, &cfg.candidates_sha)?,
    )];
    if let Some((path, expected)) = &cfg.raw {
        hashes.push(("raw_sha256", require_hash(path, expected)?));
    }
    if let Some((_, sha)) = &cfg.prereg {
        hashes.push(("preregistration_sha256", sha.clone()));
    }
    let groups = cfg.pop.groups();
    if (groups * SEARCH) as u64 != cfg.rows {
        return Err(format!(
            "IDENTITY FAILURE: population has {} candidates, expected {}",
            groups * SEARCH,
            cfg.rows
        ));
    }
    fs::create_dir_all(&cfg.out).map_err(|e| e.to_string())?;
    fs::write(cfg.out.join("preflight.json"), preflight(cfg, &hashes)?)
        .map_err(|e| e.to_string())?;
    let result = run_inner(cfg, groups);
    if result.is_err() {
        for n in [
            "scalar.csv",
            "not-evaluated.csv",
            "cross-check-flags.csv",
            "summary.json",
        ] {
            let _ = fs::remove_file(cfg.out.join(n));
        }
    }
    result
}

fn run_inner(cfg: &Config, groups: usize) -> Result<String, String> {
    let pop = &cfg.pop;
    let mut cands = BufReader::with_capacity(
        4 << 20,
        File::open(&cfg.candidates).map_err(|e| e.to_string())?,
    );
    let mut line = String::new();
    next_line(&mut cands, &mut line, "candidates")?;
    if line.trim_end() != CANDIDATE_HEADER {
        return Err(format!(
            "IDENTITY FAILURE: candidate header {:?}",
            line.trim_end()
        ));
    }
    let (mut raw_rd, raw_cols_) = match &cfg.raw {
        Some((path, _)) => {
            let mut rd =
                BufReader::with_capacity(4 << 20, File::open(path).map_err(|e| e.to_string())?);
            let mut h = String::new();
            next_line(&mut rd, &mut h, "raw")?;
            (Some(rd), Some(raw_cols(&h)?))
        }
        None => (None, None),
    };
    let mut scalar =
        BufWriter::new(File::create(cfg.out.join("scalar.csv")).map_err(|e| e.to_string())?);
    let mut skipped =
        BufWriter::new(File::create(cfg.out.join("not-evaluated.csv")).map_err(|e| e.to_string())?);
    let mut flags = BufWriter::new(
        File::create(cfg.out.join("cross-check-flags.csv")).map_err(|e| e.to_string())?,
    );
    writeln!(scalar, "{}", scalar_header()).map_err(|e| e.to_string())?;
    writeln!(skipped, "id,outcome").map_err(|e| e.to_string())?;
    writeln!(flags, "id,gate,sampled_worst,certified_worst_slack,kind")
        .map_err(|e| e.to_string())?;

    let mut cells: Vec<Tally> = vec![Tally::default(); pop.cell_count()];
    let mut total_rows = 0u64;
    let mut block_start = 0usize;
    while block_start < groups {
        let block_end = (block_start + BLOCK_GROUPS).min(groups);
        let mut inputs = Vec::with_capacity(block_end - block_start);
        for gi in block_start..block_end {
            let mut rows = Vec::with_capacity(SEARCH);
            let mut raws = Vec::new();
            for _ in 0..SEARCH {
                next_line(&mut cands, &mut line, "candidates")?;
                rows.push(read_cand(&line)?);
                if let (Some(rd), Some(cols)) = (raw_rd.as_mut(), raw_cols_.as_ref()) {
                    next_line(rd, &mut line, "raw")?;
                    raws.push(read_raw(&line, cols)?);
                }
            }
            inputs.push(GroupIn {
                gi,
                rows,
                raw: raw_rd.is_some().then_some(raws),
            });
        }
        let n = inputs.len();
        let slots: Vec<Mutex<Option<Result<GroupOut, String>>>> =
            (0..n).map(|_| Mutex::new(None)).collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|sc| {
            for _ in 0..cfg.threads.max(1) {
                sc.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= n {
                        break;
                    }
                    let r = process_group(pop, &inputs[i]);
                    *slots[i].lock().unwrap() = Some(r);
                });
            }
        });
        for slot in slots {
            let g = slot
                .into_inner()
                .unwrap()
                .ok_or("worker produced no result")??;
            scalar
                .write_all(g.scalar.as_bytes())
                .map_err(|e| e.to_string())?;
            skipped
                .write_all(g.not_evaluated.as_bytes())
                .map_err(|e| e.to_string())?;
            flags
                .write_all(g.flags.as_bytes())
                .map_err(|e| e.to_string())?;
            total_rows += g.tally.candidates;
            cells[g.cell].add(&g.tally);
        }
        block_start = block_end;
    }
    next_line_eof(&mut cands)?;
    scalar.flush().map_err(|e| e.to_string())?;
    skipped.flush().map_err(|e| e.to_string())?;
    flags.flush().map_err(|e| e.to_string())?;
    drop((scalar, skipped, flags));

    let mut total = Tally::default();
    for c in &cells {
        total.add(c);
    }
    if total_rows != cfg.rows || total.candidates != cfg.rows {
        return Err(format!(
            "IDENTITY FAILURE: {total_rows} rows accounted, expected {}",
            cfg.rows
        ));
    }
    if let Some(p) = cfg.pass_rows {
        if total.evaluated != p {
            return Err(format!(
                "IDENTITY FAILURE: {} R5B_PASS candidates, expected {p}",
                total.evaluated
            ));
        }
    }
    let phases = pop.phases.len();
    let mut cell_json = Vec::new();
    let mut config_json = Vec::new();
    for (ci, (v, rt, side)) in pop.configs.iter().enumerate() {
        let mut cfg_t = Tally::default();
        for pj in 0..phases {
            let t = &cells[ci * phases + pj];
            cfg_t.add(t);
            cell_json.push(format!(
                "{{\"v\":{v},\"rt\":{rt},\"side\":{side},\"phase\":{},{}}}",
                pop.phases[pj],
                tally_json(t)
            ));
        }
        config_json.push(format!(
            "{{\"v\":{v},\"rt\":{rt},\"side\":{side},{}}}",
            tally_json(&cfg_t)
        ));
    }
    let mut phase_json = Vec::new();
    for pj in 0..phases {
        let mut t = Tally::default();
        for ci in 0..pop.configs.len() {
            t.add(&cells[ci * phases + pj]);
        }
        phase_json.push(format!(
            "{{\"phase\":{},{}}}",
            pop.phases[pj],
            tally_json(&t)
        ));
    }
    let flagged: u64 = total.sampled_fail_in_certified[..SCREEN_GATE].iter().sum();
    let summary = format!(
        "{{\n\"status\":{},\n\"claim\":{},\n\"max_depth\":{MAX_DEPTH},\n\"leaf_budget\":{LEAF_BUDGET},\n\"tb1_ulps\":{TB1_ULPS},\n\"body_uncertified\":{},\n\"full_certificate_true\":0,\n\"sampled_failure_in_certified_gates\":{flagged},\n\"total\":{{{}}},\n\"cells\":[\n{}\n],\n\"configurations\":[\n{}\n],\n\"phases\":[\n{}\n]\n}}\n",
        jstr("COMPLETE_PENDING_INDEPENDENT_VERIFICATION"),
        jstr("COMPOSED_SCALAR_ENCLOSURE_ONLY; BODY_UNCERTIFIED and full_certificate=false for every candidate; not a safe opportunity"),
        total.evaluated,
        tally_json(&total),
        cell_json.join(",\n"),
        config_json.join(",\n"),
        phase_json.join(",\n"),
    );
    fs::write(cfg.out.join("summary.json"), &summary).map_err(|e| e.to_string())?;
    let mut hashes = Vec::new();
    for n in [
        "scalar.csv",
        "not-evaluated.csv",
        "cross-check-flags.csv",
        "summary.json",
    ] {
        hashes.push(format!(
            "{{\"path\":{},\"sha256\":{}}}",
            jstr(n),
            jstr(&sha256_file(&cfg.out.join(n))?)
        ));
    }
    fs::write(
        cfg.out.join("output-hashes.json"),
        format!("{{\"outputs\":[{}]}}\n", hashes.join(",")),
    )
    .map_err(|e| e.to_string())?;
    Ok(summary)
}

fn next_line_eof(rd: &mut impl BufRead) -> Result<(), String> {
    let mut extra = String::new();
    if rd.read_line(&mut extra).map_err(|e| e.to_string())? != 0 {
        return Err("IDENTITY FAILURE: candidates file has trailing rows".to_string());
    }
    Ok(())
}

/// The preregistered run over the 1,042,920 `R5B_PASS` candidates. It waits for the
/// Opus D1 soundness audit of the enclosure (trust base, branch unions, partition).
#[test]
#[ignore = "preregistered composed-scalar observation (1,042,920 candidates); run only after the Opus D1 audit"]
fn blue_flag_scalar_observation() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = Fixture::new();
    let geo = Geo::new(&fixture.track, &fixture.trajectory, &fixture.corridor);
    let out = std::env::var("SCALAR_OUT")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target/blue-flag-scalar"));
    let threads = std::env::var("SCALAR_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        });
    let cfg = Config {
        out,
        candidates: root.join("target/blue-flag-r5b/candidates-r5b.csv"),
        candidates_sha: CANDIDATES_SHA256.to_string(),
        raw: Some((
            root.join("target/blue-flag-forward-settling/raw.csv"),
            RAW_SHA256.to_string(),
        )),
        rows: ROWS,
        pass_rows: Some(PASS_ROWS),
        prereg: Some((
            root.join("docs/phase-4-blue-flag-scalar-enclosure.md"),
            PREREG_SHA256.to_string(),
        )),
        provenance: true,
        threads,
        pop: Population::registered(&fixture, &geo),
        root,
    };
    let t = std::time::Instant::now();
    let summary = run(&cfg).unwrap_or_else(|e| panic!("scalar observation NOT ACCEPTED: {e}"));
    println!("{summary}");
    println!("elapsed_seconds {}", t.elapsed().as_secs());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blue_flag_scalar::tests::shared_fixture;

    fn tmp(name: &str) -> PathBuf {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/blue-flag-scalar-unit")
            .join(name);
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Arbitrary synthetic population (not the preregistered starts/configurations).
    fn synthetic_pop<'a>(fixture: &'a Fixture, geo: &'a Geo) -> Population<'a> {
        Population {
            fixture,
            geo,
            starts: vec![213.7, 1650.2],
            configs: vec![(31.0, 0.22, 1.0), (45.0, 0.3, -1.0)],
            phases: vec![0.4],
        }
    }

    /// Writes a candidates file for the synthetic population and returns
    /// `(path, rows, pass_rows)`.
    fn write_candidates(dir: &Path, pop: &Population) -> (PathBuf, u64, u64) {
        let mut text = format!("{CANDIDATE_HEADER}\n");
        let mut pass = 0;
        let mut id = 0u64;
        for gi in 0..pop.groups() {
            let g = pop.group(gi).unwrap();
            for c in &g.cands {
                let r = R5b::build(g.s, c.y, c.d, c.e, c.end, c.span, c.side, f64::MAX);
                pass += u64::from(r.outcome == R5bOutcome::Pass);
                text.push_str(&format!(
                    "{id},{gi},0,{},{},{},{},{},{:.17e},true,{},PF,SCALAR_UNCERTIFIED,BODY_UNCERTIFIED,false\n",
                    outcome_name(r.outcome),
                    g.v,
                    g.rt,
                    g.side,
                    g.phase,
                    g.start,
                    id % 2 == 0
                ));
                id += 1;
            }
        }
        let p = dir.join("candidates.csv");
        fs::write(&p, text).unwrap();
        (p, id, pass)
    }

    fn config<'a>(
        dir: &Path,
        pop: Population<'a>,
        threads: usize,
        name: &str,
    ) -> (Config<'a>, u64) {
        let (cand, rows, pass) = write_candidates(dir, &pop);
        (
            Config {
                root: dir.to_path_buf(),
                out: dir.join(name),
                candidates_sha: sha256_file(&cand).unwrap(),
                candidates: cand,
                raw: None,
                rows,
                pass_rows: Some(pass),
                prereg: None,
                provenance: false,
                threads,
                pop,
            },
            pass,
        )
    }

    #[test]
    fn pipeline_is_deterministic_and_thread_independent() {
        let fx = shared_fixture();
        let dir = tmp("det");
        let (c1, pass) = config(&dir, synthetic_pop(&fx.f, &fx.geo), 1, "out1");
        assert!(pass > 0);
        let t0 = std::time::Instant::now();
        let s1 = run(&c1).unwrap();
        println!(
            "synthetic pipeline: {} evaluated candidates in {:?} (1 thread)",
            pass,
            t0.elapsed()
        );
        let (mut c3, _) = config(&dir, synthetic_pop(&fx.f, &fx.geo), 3, "out3");
        c3.out = dir.join("out3");
        let s3 = run(&c3).unwrap();
        assert_eq!(s1, s3, "summary independent of thread count");
        for n in [
            "scalar.csv",
            "not-evaluated.csv",
            "cross-check-flags.csv",
            "summary.json",
        ] {
            assert_eq!(
                sha256_file(&c1.out.join(n)).unwrap(),
                sha256_file(&c3.out.join(n)).unwrap(),
                "{n}"
            );
        }
        // Fixed order and accounting.
        let scalar = fs::read_to_string(c1.out.join("scalar.csv")).unwrap();
        let ne = fs::read_to_string(c1.out.join("not-evaluated.csv")).unwrap();
        assert_eq!(scalar.lines().count() as u64 - 1, pass);
        assert_eq!(ne.lines().count() as u64 - 1 + pass, c1.rows);
        let ids: Vec<u64> = scalar
            .lines()
            .skip(1)
            .map(|l| l.split(',').next().unwrap().parse().unwrap())
            .collect();
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
        assert!(s1.contains("\"full_certificate_true\":0"));
        assert!(scalar
            .lines()
            .skip(1)
            .all(|l| l.contains(",BODY_UNCERTIFIED,false,")));
        // Every certificate status is one of the three outcomes; no other word appears.
        for l in scalar.lines().skip(1) {
            let c: Vec<&str> = l.split(',').collect();
            assert!([
                "SCALAR_CERTIFIED",
                "SCALAR_PROVEN_FAIL",
                "SCALAR_UNCERTIFIED"
            ]
            .contains(&c[9]));
        }
        assert_eq!(scalar.lines().next().unwrap(), scalar_header());
    }

    #[test]
    fn identity_failures_abort_without_partial_outputs() {
        let fx = shared_fixture();
        let dir = tmp("ident");
        // Wrong candidates hash.
        let (mut c, _) = config(&dir, synthetic_pop(&fx.f, &fx.geo), 2, "bad-hash");
        c.candidates_sha = "0".repeat(64);
        assert!(run(&c).unwrap_err().contains("IDENTITY FAILURE"));
        assert!(!c.out.join("scalar.csv").exists());
        // Wrong row count.
        let (mut c, _) = config(&dir, synthetic_pop(&fx.f, &fx.geo), 2, "bad-rows");
        c.rows += 16;
        assert!(run(&c).unwrap_err().contains("IDENTITY FAILURE"));
        // Wrong R5B_PASS count.
        let (mut c, pass) = config(&dir, synthetic_pop(&fx.f, &fx.geo), 2, "bad-pass");
        c.pass_rows = Some(pass + 1);
        assert!(run(&c).unwrap_err().contains("R5B_PASS candidates"));
        assert!(!c.out.join("summary.json").exists());
        // A tampered row (different start) aborts.
        let (mut c, _) = config(&dir, synthetic_pop(&fx.f, &fx.geo), 2, "bad-row");
        let text = fs::read_to_string(&c.candidates).unwrap();
        let tampered = text.replacen("2.13699999999999989e2", "2.13699999999999990e2", 1);
        assert_ne!(text, tampered);
        fs::write(&c.candidates, &tampered).unwrap();
        c.candidates_sha = sha256_file(&c.candidates).unwrap();
        assert!(run(&c).unwrap_err().contains("IDENTITY FAILURE"));
        assert!(!c.out.join("scalar.csv").exists());
        // A row claiming a certificate status aborts.
        let (mut c, _) = config(&dir, synthetic_pop(&fx.f, &fx.geo), 2, "bad-status");
        let text = fs::read_to_string(&c.candidates).unwrap();
        fs::write(
            &c.candidates,
            text.replacen("SCALAR_UNCERTIFIED", "SCALAR_CERTIFIED", 1),
        )
        .unwrap();
        c.candidates_sha = sha256_file(&c.candidates).unwrap();
        assert!(run(&c).unwrap_err().contains("certificate status"));
        // Wrong preregistration hash aborts before any processing.
        let (mut c, _) = config(&dir, synthetic_pop(&fx.f, &fx.geo), 2, "bad-prereg");
        c.prereg = Some((c.candidates.clone(), "0".repeat(64)));
        assert!(run(&c).unwrap_err().contains("IDENTITY FAILURE"));
        assert!(!c.out.join("preflight.json").exists());
    }

    #[test]
    fn registered_population_shape_without_evaluation() {
        let fx = shared_fixture();
        let pop = Population::registered(&fx.f, &fx.geo);
        assert_eq!(pop.starts.len(), 2897);
        assert_eq!(pop.groups() * SEARCH, ROWS as usize);
        assert_eq!(pop.cell_count(), 54);
        // Group arithmetic matches the closed enumeration order (first and last group).
        let first = pop.group(0).unwrap();
        assert_eq!(
            (first.v, first.rt, first.side, first.phase),
            (20.0, 0.15, -1.0, 0.25)
        );
        assert_eq!(first.start, pop.starts[0]);
        let last = pop.group(pop.groups() - 1).unwrap();
        assert_eq!(
            (last.v, last.rt, last.side, last.phase),
            (50.0, 0.35, 1.0, 0.75)
        );
        assert_eq!(last.start, *pop.starts.last().unwrap());
        assert_eq!(last.cands.len(), SEARCH);
        // The registered identity constants are the documented ones.
        assert_eq!(PREREG_SHA256.len(), 64);
        assert_eq!((ROWS, PASS_ROWS), (2_503_008, 1_042_920));
    }

    #[test]
    fn raw_sampled_cross_check_flags_certified_gate_violations() {
        assert!(sampled_fails(0, 0.49) && !sampled_fails(0, 0.5));
        assert!(sampled_fails(1, 0.1500001) && !sampled_fails(1, 0.15));
        assert!(sampled_fails(2, 1.0001) && sampled_fails(3, 2.0) && !sampled_fails(3, 1.0));
        assert!(sampled_fails(4, -0.1) && !sampled_fails(4, 0.0) && sampled_fails(5, -1e-9));
        let header = "v,rt,side,phase,start_s,center_headroom,yaw_box_headroom,denominator_min,heading_max,actual_ratio_max,planner_ratio_max";
        let cols = raw_cols(header).unwrap();
        let row = read_raw("20,0.15,-1,0.25,1.0e0,2.0,3.0,0.9,0.01,0.5,0.6", &cols).unwrap();
        assert_eq!(row.sampled, [0.9, 0.01, 0.5, 0.6, 2.0, 3.0]);
        assert!(raw_cols("v,rt").is_err());
    }
}
