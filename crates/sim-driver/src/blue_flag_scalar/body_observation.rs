//! Preregistered footprint-containment observation harness (test-only). Contract and
//! preregistration: `docs/phase-4-blue-flag-footprint-containment.md`.
//!
//! The asset run is `#[ignore]` and waits for the Opus F2 soundness audit; ordinary tests
//! exercise this pipeline only on arbitrary synthetic starts/configurations. The
//! population is the `SCALAR_CERTIFIED` rows of the closed scalar observation. Nothing is
//! tuned, and any identity failure aborts the run.

use super::body::{
    run_body_candidate, run_body_prefix, BodyAcc, BodyCtx, BodyStatus, FrameMap, REASONS,
    REASON_NAMES, SIGMA_DEPTH, STATION_BUDGET, STATION_DEPTH, WINDOW_M,
};
use super::gates::{Ctx, SEGMENTS, SEGMENT_NAMES};
use super::interval::TB1_ULPS;
use super::observation::{scalar_header, Population};
use crate::blue_flag_r5b::observation::{g17, jstr, run_git, sha256_bytes, sha256_file};
use crate::blue_flag_r5b::{R5b, R5bOutcome};
use crate::blue_flag_settling::Fixture;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// SHA256 of `docs/phase-4-blue-flag-footprint-containment.md` (registered, f71ad6c).
pub(crate) const BODY_PREREG_SHA256: &str =
    "4b328bb1a0af2771a0ae68f535f50a7f06874dc7388129a519d56815aa9cdde0";
/// Candidates of the closed enumeration (2,897 starts x 18 configurations x 3 phases x 16).
const POPULATION_CANDIDATES: u64 = 2_503_008;
/// Rows of the closed scalar output (the `R5B_PASS` candidates).
const SCALAR_ROWS: u64 = 1_042_920;
/// `SCALAR_CERTIFIED` rows: the evaluated population.
const SCALAR_CERTIFIED_ROWS: u64 = 403_023;
const SEARCH: usize = 16;
const BLOCK_GROUPS: usize = 256;

const OUTPUTS: [&str; 3] = ["body.csv", "not-evaluated.csv", "summary.json"];

/// Cross-tabulation labels of the closed (interval) yaw-box screen.
const YAW_NAMES: [&str; 3] = ["CERT", "FAIL", "UNCERT"];

fn yaw_index(s: &str) -> Result<usize, String> {
    YAW_NAMES
        .iter()
        .position(|n| *n == s)
        .ok_or_else(|| format!("IDENTITY FAILURE: yaw_box_screen_status {s:?}"))
}

fn body_index(s: BodyStatus) -> usize {
    match s {
        BodyStatus::Certified => 0,
        BodyStatus::Uncertified => 1,
    }
}

fn status_code(s: BodyStatus) -> &'static str {
    match s {
        BodyStatus::Certified => "CERT",
        BodyStatus::Uncertified => "UNCERT",
    }
}

/// `"sha256"` of `path` inside an `output-hashes.json` text.
pub(crate) fn hash_in_manifest(text: &str, path: &str) -> Option<String> {
    let key = format!("\"path\":\"{path}\",\"sha256\":\"");
    let start = text.find(&key)? + key.len();
    let hex = text.get(start..start + 64)?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| hex.to_ascii_lowercase())
}

/// `BODY_OUT` must be absolute; a relative path is refused.
pub(crate) fn resolve_out(env: Option<String>, default: PathBuf) -> Result<PathBuf, String> {
    match env {
        None => Ok(default),
        Some(s) => {
            let p = PathBuf::from(s);
            if p.is_absolute() {
                Ok(p)
            } else {
                Err(format!(
                    "BODY_OUT must be an absolute path, got {}",
                    p.display()
                ))
            }
        }
    }
}

// ---- inputs ----

struct Cols {
    id: usize,
    search: usize,
    v: usize,
    rt: usize,
    side: usize,
    phase: usize,
    start: usize,
    span: usize,
    end: usize,
    status: usize,
    yaw: usize,
    len: usize,
}

fn scalar_cols(header: &str) -> Result<Cols, String> {
    if header.trim_end_matches(['\n', '\r']) != scalar_header() {
        return Err("IDENTITY FAILURE: scalar.csv header differs from the registered one".into());
    }
    let h: Vec<&str> = header.trim_end_matches(['\n', '\r']).split(',').collect();
    let col = |n: &str| -> Result<usize, String> {
        h.iter()
            .position(|x| *x == n)
            .ok_or_else(|| format!("IDENTITY FAILURE: scalar column {n} missing"))
    };
    Ok(Cols {
        id: col("id")?,
        search: col("search")?,
        v: col("v")?,
        rt: col("rt")?,
        side: col("side")?,
        phase: col("phase")?,
        start: col("start_s")?,
        span: col("span")?,
        end: col("end")?,
        status: col("scalar_interval_status")?,
        yaw: col("yaw_box_screen_status")?,
        len: h.len(),
    })
}

struct RowIn {
    id: u64,
    search: u64,
    v: String,
    rt: String,
    side: String,
    phase: String,
    start: String,
    span: String,
    end: String,
    yaw: usize,
}

struct GroupIn {
    gi: usize,
    rows: Vec<RowIn>,
}

// ---- tallies ----

#[derive(Clone, Default)]
struct Tally {
    evaluated: u64,
    certified: u64,
    uncertified: u64,
    fail_indicated: u64,
    d3: u64,
    /// `[segment][certified, uncertified]`
    seg: [[u64; 2]; SEGMENTS],
    seg_reason: [[u64; REASONS]; SEGMENTS],
    reason_any: [u64; REASONS],
    seg_fail: [u64; SEGMENTS],
    exhausted: u64,
    leaf_visits: u64,
    searches: u64,
    searches_with_d3: u64,
    /// `[yaw-box screen CERT/FAIL/UNCERT][BODY_CERTIFIED, BODY_UNCERTIFIED]`
    cross: [[u64; 2]; 3],
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.evaluated += o.evaluated;
        self.certified += o.certified;
        self.uncertified += o.uncertified;
        self.fail_indicated += o.fail_indicated;
        self.d3 += o.d3;
        self.exhausted += o.exhausted;
        self.leaf_visits += o.leaf_visits;
        self.searches += o.searches;
        self.searches_with_d3 += o.searches_with_d3;
        for s in 0..SEGMENTS {
            self.seg_fail[s] += o.seg_fail[s];
            for i in 0..2 {
                self.seg[s][i] += o.seg[s][i];
            }
            for r in 0..REASONS {
                self.seg_reason[s][r] += o.seg_reason[s][r];
            }
        }
        for r in 0..REASONS {
            self.reason_any[r] += o.reason_any[r];
        }
        for a in 0..3 {
            for b in 0..2 {
                self.cross[a][b] += o.cross[a][b];
            }
        }
    }
}

fn reasons_json(x: &[u64; REASONS]) -> String {
    let parts: Vec<String> = (0..REASONS)
        .map(|r| format!("\"{}\":{}", REASON_NAMES[r], x[r]))
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn pair_json(x: &[u64; 2]) -> String {
    format!(
        "{{\"BODY_CERTIFIED\":{},\"BODY_UNCERTIFIED\":{}}}",
        x[0], x[1]
    )
}

fn tally_json(t: &Tally) -> String {
    let segs: Vec<String> = (0..SEGMENTS)
        .map(|s| {
            format!(
                "\"{}\":{{\"outcome\":{},\"uncertified_reasons\":{},\"fail_indicated\":{}}}",
                SEGMENT_NAMES[s],
                pair_json(&t.seg[s]),
                reasons_json(&t.seg_reason[s]),
                t.seg_fail[s]
            )
        })
        .collect();
    let cross: Vec<String> = (0..3)
        .map(|y| format!("\"yaw_box_{}\":{}", YAW_NAMES[y], pair_json(&t.cross[y])))
        .collect();
    format!(
        "\"evaluated\":{},\"outcome\":{},\"fail_indicated\":{},\"certified_geometry_candidate_d3\":{},\"budget_exhausted\":{},\"candidate_reasons\":{},\"segments\":{{{}}},\"station_visits\":{},\"searches\":{},\"searches_with_d3\":{},\"cross_yaw_box_screen\":{{{}}}",
        t.evaluated,
        pair_json(&[t.certified, t.uncertified]),
        t.fail_indicated,
        t.d3,
        t.exhausted,
        reasons_json(&t.reason_any),
        segs.join(","),
        t.leaf_visits,
        t.searches,
        t.searches_with_d3,
        cross.join(",")
    )
}

// ---- per-group work ----

struct GroupOut {
    cell: usize,
    body: String,
    tally: Tally,
}

fn reason_names(mask: u8) -> String {
    if mask == 0 {
        return "-".to_string();
    }
    (0..REASONS)
        .filter(|r| mask & (1 << r) != 0)
        .map(|r| REASON_NAMES[r])
        .collect::<Vec<_>>()
        .join("+")
}

pub(super) fn body_header() -> String {
    "id,search,v,rt,side,phase,start_s,span,end,yaw_box_screen_status,body_interval_status,body_diagnostic,geometry_candidate_d3,prefix_status,settling_status,probe_status,reasons,station_visits,worst_margin,worst_margin_lo,worst_margin_hi,fail_segment,fail_station_lo,fail_station_hi,fail_sigma_lo,fail_sigma_hi,fail_tau_lo,fail_tau_hi,tau_lo,tau_hi,out_of_plane_lo,out_of_plane_hi".to_string()
}

fn opt_iv(x: Option<crate::blue_flag_r5b::Iv>) -> (String, String) {
    x.map_or((String::new(), String::new()), |i| (g17(i.lo), g17(i.hi)))
}

struct Env<'a> {
    pop: &'a Population<'a>,
    map: &'a FrameMap,
}

fn process_group(env: &Env, input: &GroupIn) -> Result<GroupOut, String> {
    let pop = env.pop;
    let g = pop.group(input.gi)?;
    let f = pop.fixture;
    let ctx = Ctx::new(
        pop.geo,
        &f.envelope,
        g.v,
        f.params.dimensions.width,
        f.params.dimensions.length,
    );
    let bc = BodyCtx::new(&ctx, env.map, pop.geo);
    let (v_s, rt_s, side_s, phase_s, start_s) = (
        format!("{}", g.v),
        format!("{}", g.rt),
        format!("{}", g.side),
        format!("{}", g.phase),
        format!("{:.17e}", g.start),
    );
    let mut out = GroupOut {
        cell: g.cell,
        body: String::new(),
        tally: Tally::default(),
    };
    let mut prefix: Option<BodyAcc> = None;
    let mut group_d3 = false;
    for row in &input.rows {
        let j = (row.id as usize) % SEARCH;
        let c = &g.cands[j];
        let r = R5b::build(g.s, c.y, c.d, c.e, c.end, c.span, c.side, f64::MAX);
        if row.id != (g.index * SEARCH + j) as u64
            || row.search != g.index as u64
            || r.outcome != R5bOutcome::Pass
            || row.v != v_s
            || row.rt != rt_s
            || row.side != side_s
            || row.phase != phase_s
            || row.start != start_s
            || row.span != g17(c.span)
            || row.end != g17(c.end)
        {
            return Err(format!(
                "IDENTITY FAILURE: candidate {} differs from the closed population",
                row.id
            ));
        }
        if prefix.is_none() {
            prefix = Some(run_body_prefix(&bc, &g.path, g.start, g.s)?);
        }
        let acc = run_body_candidate(&bc, prefix.as_ref().unwrap(), &r)?;
        let status = acc.status();
        let fail = acc.fail();
        let d3 = status == BodyStatus::Certified;
        group_d3 |= d3;
        let t = &mut out.tally;
        t.evaluated += 1;
        t.certified += u64::from(d3);
        t.uncertified += u64::from(!d3);
        t.d3 += u64::from(d3);
        t.fail_indicated += u64::from(fail.is_some());
        t.exhausted += u64::from(acc.exhausted);
        t.leaf_visits += u64::from(acc.visits);
        t.cross[row.yaw][body_index(status)] += 1;
        let mask = acc.reasons();
        for r in 0..REASONS {
            t.reason_any[r] += u64::from(mask & (1 << r) != 0);
        }
        for s in 0..SEGMENTS {
            t.seg[s][body_index(acc.seg[s].status())] += 1;
            t.seg_fail[s] += u64::from(acc.seg[s].fail.is_some());
            for r in 0..REASONS {
                t.seg_reason[s][r] += u64::from(acc.seg[s].reasons & (1 << r) != 0);
            }
        }
        let (margin, at) = acc.worst_margin();
        let (fs, flo, fhi, slo, shi, tlo, thi) = match fail {
            Some((s, fr)) => (
                SEGMENT_NAMES[s].to_string(),
                g17(fr.station.lo),
                g17(fr.station.hi),
                g17(fr.sigma.lo),
                g17(fr.sigma.hi),
                g17(fr.tau.lo),
                g17(fr.tau.hi),
            ),
            None => (
                "-".to_string(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                String::new(),
            ),
        };
        let (tau_lo, tau_hi) = opt_iv(acc.tau());
        let (oop_lo, oop_hi) = opt_iv(acc.oop());
        out.body.push_str(&format!(
            "{},{},{v_s},{rt_s},{side_s},{phase_s},{start_s},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
            row.id,
            g.index,
            row.span,
            row.end,
            YAW_NAMES[row.yaw],
            status.name(),
            if fail.is_some() { "BODY_FAIL_INDICATED" } else { "-" },
            if d3 { "CERTIFIED_GEOMETRY_CANDIDATE_D3" } else { "-" },
            status_code(acc.seg[0].status()),
            status_code(acc.seg[1].status()),
            status_code(acc.seg[2].status()),
            reason_names(mask),
            acc.visits,
            g17(margin),
            g17(at.lo),
            g17(at.hi),
            fs,
            flo,
            fhi,
            slo,
            shi,
            tlo,
            thi,
            tau_lo,
            tau_hi,
            oop_lo,
            oop_hi
        ));
    }
    out.tally.searches = 1;
    out.tally.searches_with_d3 = u64::from(group_d3);
    Ok(out)
}

// ---- run ----

pub(crate) struct Config<'a> {
    pub root: PathBuf,
    pub out: PathBuf,
    pub scalar_csv: PathBuf,
    pub scalar_sha: String,
    /// The closed scalar output manifest whose `scalar.csv` hash is the identity (optional).
    pub scalar_manifest: Option<PathBuf>,
    pub population_candidates: u64,
    pub scalar_rows: u64,
    pub evaluated_rows: Option<u64>,
    pub prereg: Option<(PathBuf, String)>,
    pub provenance: bool,
    pub threads: usize,
    pub pop: Population<'a>,
    pub map: FrameMap,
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
        format!("\"expected_scalar_rows\":{}", cfg.scalar_rows),
        format!("\"window_m\":{WINDOW_M}"),
        format!("\"sigma_depth\":{SIGMA_DEPTH}"),
        format!("\"station_depth\":{STATION_DEPTH}"),
        format!("\"station_budget\":{STATION_BUDGET}"),
        format!("\"tb1_ulps\":{TB1_ULPS}"),
        format!("\"threads\":{}", cfg.threads),
        format!("\"out\":{}", jstr(&cfg.out.display().to_string())),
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
            "docs/phase-4-blue-flag-footprint-containment.md",
            "docs/phase-4-blue-flag-scalar-enclosure.md",
            "docs/evidence/blue-flag-scalar/output-hashes.json",
            "crates/sim-driver/src/blue_flag_scalar.rs",
            "crates/sim-driver/src/blue_flag_scalar/body.rs",
            "crates/sim-driver/src/blue_flag_scalar/body_observation.rs",
            "crates/sim-driver/src/blue_flag_scalar/body_tests.rs",
            "crates/sim-driver/src/blue_flag_scalar/interval.rs",
            "crates/sim-driver/src/blue_flag_scalar/geometry.rs",
            "crates/sim-driver/src/blue_flag_scalar/offset.rs",
            "crates/sim-driver/src/blue_flag_scalar/envelope.rs",
            "crates/sim-driver/src/blue_flag_scalar/gates.rs",
            "crates/sim-driver/src/blue_flag_scalar/observation.rs",
            "crates/sim-driver/src/blue_flag_scalar/tb1.rs",
            "crates/sim-driver/src/blue_flag_r5b.rs",
            "crates/sim-driver/src/blue_flag_settling.rs",
            "crates/sim-driver/src/planner.rs",
            "crates/sim-driver/src/lib.rs",
            "crates/sim-driver/Cargo.toml",
            "crates/sim-line/src/trajectory.rs",
            "crates/sim-line/src/corridor.rs",
            "crates/sim-line/Cargo.toml",
            "crates/sim-track/src/track.rs",
            "crates/sim-track/Cargo.toml",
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

fn next_line(rd: &mut impl BufRead, buf: &mut String) -> Result<bool, String> {
    buf.clear();
    let n = rd.read_line(buf).map_err(|e| e.to_string())?;
    if n == 0 {
        return Ok(false);
    }
    Ok(true)
}

pub(crate) fn run(cfg: &Config) -> Result<String, String> {
    if !cfg.out.is_absolute() {
        return Err(format!(
            "BODY_OUT must be an absolute path, got {}",
            cfg.out.display()
        ));
    }
    if let Some((path, expected)) = &cfg.prereg {
        require_hash(path, expected)?;
    }
    let mut hashes = vec![(
        "scalar_csv_sha256",
        require_hash(&cfg.scalar_csv, &cfg.scalar_sha)?,
    )];
    if let Some(m) = &cfg.scalar_manifest {
        let text = fs::read_to_string(m).map_err(|e| e.to_string())?;
        let want = hash_in_manifest(&text, "scalar.csv")
            .ok_or("IDENTITY FAILURE: scalar.csv hash missing from the evidence manifest")?;
        if want != cfg.scalar_sha {
            return Err(format!(
                "IDENTITY FAILURE: evidence manifest scalar.csv sha256 {want} differs from {}",
                cfg.scalar_sha
            ));
        }
        hashes.push(("scalar_manifest_sha256", sha256_file(m)?));
    }
    if let Some((_, sha)) = &cfg.prereg {
        hashes.push(("preregistration_sha256", sha.clone()));
    }
    let groups = cfg.pop.groups();
    if (groups * SEARCH) as u64 != cfg.population_candidates {
        return Err(format!(
            "IDENTITY FAILURE: population has {} candidates, expected {}",
            groups * SEARCH,
            cfg.population_candidates
        ));
    }
    fs::create_dir_all(&cfg.out).map_err(|e| e.to_string())?;
    fs::write(cfg.out.join("preflight.json"), preflight(cfg, &hashes)?)
        .map_err(|e| e.to_string())?;
    let result = run_inner(cfg, groups);
    if result.is_err() {
        for n in OUTPUTS {
            let _ = fs::remove_file(cfg.out.join(n));
        }
    }
    result
}

fn parse_row(line: &str, cols: &Cols) -> Result<(RowIn, bool, String), String> {
    let c: Vec<&str> = line.trim_end_matches(['\n', '\r']).split(',').collect();
    if c.len() != cols.len {
        return Err(format!(
            "IDENTITY FAILURE: scalar row has {} columns",
            c.len()
        ));
    }
    let num = |i: usize, what: &str| -> Result<u64, String> {
        c[i].parse()
            .map_err(|_| format!("IDENTITY FAILURE: bad {what}"))
    };
    let status = c[cols.status];
    if ![
        "SCALAR_CERTIFIED",
        "SCALAR_PROVEN_FAIL",
        "SCALAR_UNCERTIFIED",
    ]
    .contains(&status)
    {
        return Err(format!("IDENTITY FAILURE: scalar status {status:?}"));
    }
    let cert = status == "SCALAR_CERTIFIED";
    let yaw = if cert { yaw_index(c[cols.yaw])? } else { 0 };
    Ok((
        RowIn {
            id: num(cols.id, "id")?,
            search: num(cols.search, "search")?,
            v: c[cols.v].to_string(),
            rt: c[cols.rt].to_string(),
            side: c[cols.side].to_string(),
            phase: c[cols.phase].to_string(),
            start: c[cols.start].to_string(),
            span: c[cols.span].to_string(),
            end: c[cols.end].to_string(),
            yaw,
        },
        cert,
        status.to_string(),
    ))
}

fn run_inner(cfg: &Config, groups: usize) -> Result<String, String> {
    let pop = &cfg.pop;
    let env = Env { pop, map: &cfg.map };
    let mut rd = BufReader::with_capacity(
        4 << 20,
        File::open(&cfg.scalar_csv).map_err(|e| e.to_string())?,
    );
    let mut line = String::new();
    if !next_line(&mut rd, &mut line)? {
        return Err("IDENTITY FAILURE: scalar.csv is empty".into());
    }
    let cols = scalar_cols(&line)?;
    let mut body =
        BufWriter::new(File::create(cfg.out.join("body.csv")).map_err(|e| e.to_string())?);
    let mut skipped =
        BufWriter::new(File::create(cfg.out.join("not-evaluated.csv")).map_err(|e| e.to_string())?);
    writeln!(body, "{}", body_header()).map_err(|e| e.to_string())?;
    writeln!(skipped, "id,scalar_interval_status").map_err(|e| e.to_string())?;

    let mut cells: Vec<Tally> = vec![Tally::default(); pop.cell_count()];
    let (mut total_rows, mut total_cert) = (0u64, 0u64);
    let mut last_id: Option<u64> = None;
    let mut pending: Vec<GroupIn> = Vec::new();
    let mut cur: Option<GroupIn> = None;

    let flush = |pending: &mut Vec<GroupIn>,
                 cells: &mut Vec<Tally>,
                 body: &mut BufWriter<File>|
     -> Result<(), String> {
        let n = pending.len();
        let slots: Vec<Mutex<Option<Result<GroupOut, String>>>> =
            (0..n).map(|_| Mutex::new(None)).collect();
        let next = AtomicUsize::new(0);
        let inputs = &*pending;
        std::thread::scope(|sc| {
            for _ in 0..cfg.threads.max(1) {
                sc.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    if i >= n {
                        break;
                    }
                    let r = process_group(&env, &inputs[i]);
                    *slots[i].lock().unwrap() = Some(r);
                });
            }
        });
        for slot in slots {
            let g = slot
                .into_inner()
                .unwrap()
                .ok_or("worker produced no result")??;
            body.write_all(g.body.as_bytes())
                .map_err(|e| e.to_string())?;
            cells[g.cell].add(&g.tally);
        }
        pending.clear();
        Ok(())
    };

    while next_line(&mut rd, &mut line)? {
        let (row, cert, status) = parse_row(&line, &cols)?;
        if last_id.is_some_and(|p| row.id <= p) || row.id as usize >= groups * SEARCH {
            return Err("IDENTITY FAILURE: scalar rows are not strictly ascending ids".into());
        }
        last_id = Some(row.id);
        total_rows += 1;
        let gi = (row.id as usize) / SEARCH;
        if cur.as_ref().is_some_and(|c| c.gi != gi) {
            if let Some(g) = cur.take() {
                if !g.rows.is_empty() {
                    pending.push(g);
                }
            }
            if pending.len() >= BLOCK_GROUPS {
                flush(&mut pending, &mut cells, &mut body)?;
            }
        }
        if !cert {
            writeln!(skipped, "{},{status}", row.id).map_err(|e| e.to_string())?;
            continue;
        }
        total_cert += 1;
        cur.get_or_insert_with(|| GroupIn {
            gi,
            rows: Vec::new(),
        })
        .rows
        .push(row);
    }
    if let Some(g) = cur.take() {
        if !g.rows.is_empty() {
            pending.push(g);
        }
    }
    flush(&mut pending, &mut cells, &mut body)?;
    body.flush().map_err(|e| e.to_string())?;
    skipped.flush().map_err(|e| e.to_string())?;
    drop((body, skipped));

    if total_rows != cfg.scalar_rows {
        return Err(format!(
            "IDENTITY FAILURE: {total_rows} scalar rows read, expected {}",
            cfg.scalar_rows
        ));
    }
    if let Some(p) = cfg.evaluated_rows {
        if total_cert != p {
            return Err(format!(
                "IDENTITY FAILURE: {total_cert} SCALAR_CERTIFIED rows, expected {p}"
            ));
        }
    }
    let mut total = Tally::default();
    for c in &cells {
        total.add(c);
    }
    if total.evaluated != total_cert {
        return Err("IDENTITY FAILURE: evaluated rows differ from the certified rows".into());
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
    let summary = format!(
        "{{\n\"status\":{},\n\"claim\":{},\n\"window_m\":{WINDOW_M},\n\"sigma_depth\":{SIGMA_DEPTH},\n\"station_depth\":{STATION_DEPTH},\n\"station_budget\":{STATION_BUDGET},\n\"tb1_ulps\":{TB1_ULPS},\n\"scalar_rows\":{total_rows},\n\"not_evaluated\":{},\n\"total\":{{{}}},\n\"cells\":[\n{}\n],\n\"configurations\":[\n{}\n],\n\"phases\":[\n{}\n]\n}}\n",
        jstr("COMPLETE_PENDING_INDEPENDENT_VERIFICATION"),
        jstr("FRAME_MAP_FOOTPRINT_CONTAINMENT_ONLY; planar ideal-preimage containment in the frame-table road; CERTIFIED_GEOMETRY_CANDIDATE_D3 is not a safe opportunity (production projection consistency, traffic, reachable uncertainty and the closed-loop contract remain open)"),
        total_rows - total_cert,
        tally_json(&total),
        cell_json.join(",\n"),
        config_json.join(",\n"),
        phase_json.join(",\n"),
    );
    fs::write(cfg.out.join("summary.json"), &summary).map_err(|e| e.to_string())?;
    let mut hashes = Vec::new();
    for n in OUTPUTS {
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

/// The preregistered run over the 403,023 `SCALAR_CERTIFIED` candidates. It waits for the
/// Opus F2 soundness audit (steps 1-3 of the slice formulation).
#[test]
#[ignore = "preregistered footprint-containment observation (403,023 candidates); run only after the Opus F2 audit"]
fn blue_flag_body_observation() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture = Fixture::new();
    let geo = super::geometry::Geo::new(&fixture.track, &fixture.trajectory, &fixture.corridor);
    let default_out = std::path::absolute(root.join("target/blue-flag-body"))
        .unwrap_or_else(|e| panic!("cannot resolve the default output directory: {e}"));
    let out =
        resolve_out(std::env::var("BODY_OUT").ok(), default_out).unwrap_or_else(|e| panic!("{e}"));
    let threads = std::env::var("BODY_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
        });
    let manifest = root.join("docs/evidence/blue-flag-scalar/output-hashes.json");
    let text = fs::read_to_string(&manifest).unwrap_or_else(|e| panic!("manifest: {e}"));
    let scalar_sha = hash_in_manifest(&text, "scalar.csv")
        .unwrap_or_else(|| panic!("scalar.csv hash missing from the evidence manifest"));
    let map = FrameMap::from_track(&fixture.track);
    let cfg = Config {
        out,
        scalar_csv: root.join("target/blue-flag-scalar/scalar.csv"),
        scalar_sha,
        scalar_manifest: Some(manifest),
        population_candidates: POPULATION_CANDIDATES,
        scalar_rows: SCALAR_ROWS,
        evaluated_rows: Some(SCALAR_CERTIFIED_ROWS),
        prereg: Some((
            root.join("docs/phase-4-blue-flag-footprint-containment.md"),
            BODY_PREREG_SHA256.to_string(),
        )),
        provenance: true,
        threads,
        pop: Population::registered(&fixture, &geo),
        map,
        root,
    };
    let t = std::time::Instant::now();
    let summary = run(&cfg).unwrap_or_else(|e| panic!("body observation NOT ACCEPTED: {e}"));
    println!("{summary}");
    println!("elapsed_seconds {}", t.elapsed().as_secs());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blue_flag_scalar::geometry::Geo;
    use crate::blue_flag_scalar::tests::shared_fixture;

    fn tmp(name: &str) -> PathBuf {
        let d = std::path::absolute(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/blue-flag-body-unit")
                .join(name),
        )
        .unwrap();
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

    /// Writes a scalar.csv-shaped file for the synthetic population (`R5B_PASS` rows only);
    /// every third row is `SCALAR_CERTIFIED`. Returns `(path, rows, certified)`.
    fn write_scalar(dir: &Path, pop: &Population) -> (PathBuf, u64, u64) {
        let header = scalar_header();
        let cols = scalar_cols(&header).unwrap();
        let mut text = format!("{header}\n");
        let (mut rows, mut cert) = (0u64, 0u64);
        for gi in 0..pop.groups() {
            let g = pop.group(gi).unwrap();
            for (j, c) in g.cands.iter().enumerate() {
                let r = R5b::build(g.s, c.y, c.d, c.e, c.end, c.span, c.side, f64::MAX);
                if r.outcome != R5bOutcome::Pass {
                    continue;
                }
                let id = (gi * SEARCH + j) as u64;
                let mut f = vec!["-".to_string(); cols.len];
                f[cols.id] = id.to_string();
                f[cols.search] = gi.to_string();
                f[cols.v] = format!("{}", g.v);
                f[cols.rt] = format!("{}", g.rt);
                f[cols.side] = format!("{}", g.side);
                f[cols.phase] = format!("{}", g.phase);
                f[cols.start] = format!("{:.17e}", g.start);
                f[cols.span] = g17(c.span);
                f[cols.end] = g17(c.end);
                let certified = rows % 3 == 0;
                f[cols.status] = if certified {
                    "SCALAR_CERTIFIED"
                } else if rows % 3 == 1 {
                    "SCALAR_PROVEN_FAIL"
                } else {
                    "SCALAR_UNCERTIFIED"
                }
                .to_string();
                f[cols.yaw] = YAW_NAMES[(rows % 3) as usize].to_string();
                text.push_str(&f.join(","));
                text.push('\n');
                rows += 1;
                cert += u64::from(certified);
            }
        }
        let p = dir.join("scalar.csv");
        fs::write(&p, text).unwrap();
        (p, rows, cert)
    }

    fn config<'a>(
        dir: &Path,
        fixture: &'a Fixture,
        geo: &'a Geo,
        threads: usize,
        name: &str,
    ) -> (Config<'a>, u64) {
        let pop = synthetic_pop(fixture, geo);
        let (csv, rows, cert) = write_scalar(dir, &pop);
        (
            Config {
                root: dir.to_path_buf(),
                out: dir.join(name),
                scalar_sha: sha256_file(&csv).unwrap(),
                scalar_csv: csv,
                scalar_manifest: None,
                population_candidates: (pop.groups() * SEARCH) as u64,
                scalar_rows: rows,
                evaluated_rows: Some(cert),
                prereg: None,
                provenance: false,
                threads,
                map: FrameMap::from_track(&fixture.track),
                pop,
            },
            cert,
        )
    }

    #[test]
    fn pipeline_is_deterministic_and_thread_independent() {
        let fx = shared_fixture();
        let dir = tmp("det");
        let (c1, cert) = config(&dir, &fx.f, &fx.geo, 1, "out1");
        assert!(cert >= 3);
        let t0 = std::time::Instant::now();
        let s1 = run(&c1).unwrap();
        println!(
            "synthetic body pipeline: {cert} evaluated candidates in {:?} (1 thread)",
            t0.elapsed()
        );
        let (c3, _) = config(&dir, &fx.f, &fx.geo, 3, "out3");
        let s3 = run(&c3).unwrap();
        assert_eq!(s1, s3, "summary independent of thread count");
        for n in OUTPUTS {
            assert_eq!(
                sha256_file(&c1.out.join(n)).unwrap(),
                sha256_file(&c3.out.join(n)).unwrap(),
                "{n}"
            );
        }
        let body = fs::read_to_string(c1.out.join("body.csv")).unwrap();
        let skipped = fs::read_to_string(c1.out.join("not-evaluated.csv")).unwrap();
        assert_eq!(body.lines().next().unwrap(), body_header());
        assert_eq!(body.lines().count() as u64 - 1, cert);
        assert_eq!(
            skipped.lines().count() as u64 - 1 + cert,
            c1.scalar_rows,
            "every scalar row is evaluated or listed"
        );
        let width = body_header().split(',').count();
        let mut last = None;
        let mut d3 = 0;
        for l in body.lines().skip(1) {
            let c: Vec<&str> = l.split(',').collect();
            assert_eq!(c.len(), width);
            let id: u64 = c[0].parse().unwrap();
            assert!(last.is_none_or(|p| id > p));
            last = Some(id);
            assert!(["BODY_CERTIFIED", "BODY_UNCERTIFIED"].contains(&c[10]));
            assert_eq!(
                c[12] == "CERTIFIED_GEOMETRY_CANDIDATE_D3",
                c[10] == "BODY_CERTIFIED"
            );
            d3 += usize::from(c[12] != "-");
        }
        assert!(s1.contains(&format!("\"certified_geometry_candidate_d3\":{d3}")));
        assert!(s1.contains(&format!("\"scalar_rows\":{}", c1.scalar_rows)));
        assert!(s1.contains("not a safe opportunity"));
        assert!(fs::read_to_string(c1.out.join("output-hashes.json"))
            .unwrap()
            .contains("body.csv"));
    }

    #[test]
    fn identity_failures_abort_without_partial_outputs() {
        let fx = shared_fixture();
        let dir = tmp("ident");
        let (mut c, _) = config(&dir, &fx.f, &fx.geo, 2, "bad-hash");
        c.scalar_sha = "0".repeat(64);
        assert!(run(&c).unwrap_err().contains("IDENTITY FAILURE"));
        assert!(!c.out.join("body.csv").exists());
        let (mut c, _) = config(&dir, &fx.f, &fx.geo, 2, "bad-rows");
        c.scalar_rows += 1;
        assert!(run(&c).unwrap_err().contains("IDENTITY FAILURE"));
        assert!(!c.out.join("summary.json").exists());
        let (mut c, cert) = config(&dir, &fx.f, &fx.geo, 2, "bad-cert");
        c.evaluated_rows = Some(cert + 1);
        assert!(run(&c).unwrap_err().contains("SCALAR_CERTIFIED rows"));
        let (mut c, _) = config(&dir, &fx.f, &fx.geo, 2, "bad-population");
        c.population_candidates += 16;
        assert!(run(&c).unwrap_err().contains("IDENTITY FAILURE"));
        // A tampered certified row (different speed) aborts.
        let (mut c, _) = config(&dir, &fx.f, &fx.geo, 2, "bad-row");
        let cols = scalar_cols(&scalar_header()).unwrap();
        let text = fs::read_to_string(&c.scalar_csv).unwrap();
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        let k = lines
            .iter()
            .position(|l| l.contains(",SCALAR_CERTIFIED,"))
            .unwrap();
        let mut f: Vec<String> = lines[k].split(',').map(str::to_string).collect();
        f[cols.v] = "32".to_string();
        lines[k] = f.join(",");
        fs::write(&c.scalar_csv, lines.join("\n") + "\n").unwrap();
        c.scalar_sha = sha256_file(&c.scalar_csv).unwrap();
        assert!(run(&c).unwrap_err().contains("IDENTITY FAILURE"));
        assert!(!c.out.join("body.csv").exists());
        // Ids that are not strictly ascending abort.
        let (mut c, _) = config(&dir, &fx.f, &fx.geo, 2, "bad-order");
        let text = fs::read_to_string(&c.scalar_csv).unwrap();
        let mut lines: Vec<&str> = text.lines().collect();
        lines.swap(2, 3);
        fs::write(&c.scalar_csv, lines.join("\n") + "\n").unwrap();
        c.scalar_sha = sha256_file(&c.scalar_csv).unwrap();
        assert!(run(&c).unwrap_err().contains("IDENTITY FAILURE"));
        // A wrong header aborts.
        let (mut c, _) = config(&dir, &fx.f, &fx.geo, 2, "bad-header");
        let text = fs::read_to_string(&c.scalar_csv).unwrap();
        fs::write(&c.scalar_csv, text.replacen("id,search", "id,searchx", 1)).unwrap();
        c.scalar_sha = sha256_file(&c.scalar_csv).unwrap();
        assert!(run(&c).unwrap_err().contains("header"));
        // Wrong preregistration hash aborts before any processing.
        let (mut c, _) = config(&dir, &fx.f, &fx.geo, 2, "bad-prereg");
        c.prereg = Some((c.scalar_csv.clone(), "0".repeat(64)));
        assert!(run(&c).unwrap_err().contains("IDENTITY FAILURE"));
        assert!(!c.out.join("preflight.json").exists());
        // A relative output path is refused.
        let (mut c, _) = config(&dir, &fx.f, &fx.geo, 2, "rel");
        c.out = PathBuf::from("relative-body-out");
        assert!(run(&c).unwrap_err().contains("absolute"));
        assert!(!Path::new("relative-body-out").exists());
    }

    #[test]
    fn manifest_hash_and_output_directory_rules() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text =
            fs::read_to_string(root.join("docs/evidence/blue-flag-scalar/output-hashes.json"))
                .unwrap();
        let h = hash_in_manifest(&text, "scalar.csv").unwrap();
        assert_eq!(
            h,
            "e5bac837db28861da35b02675cfbaf9611eae7383868e7ffe3477d11579e7967"
        );
        assert!(hash_in_manifest(&text, "missing.csv").is_none());
        assert!(
            hash_in_manifest("{\"path\":\"scalar.csv\",\"sha256\":\"xyz\"}", "scalar.csv")
                .is_none()
        );
        let abs = std::path::absolute("body-out").unwrap();
        assert!(resolve_out(None, abs.clone()).is_ok());
        assert_eq!(
            resolve_out(Some(abs.display().to_string()), PathBuf::new()).unwrap(),
            abs
        );
        assert!(resolve_out(Some("target/blue-flag-body".into()), abs)
            .unwrap_err()
            .contains("absolute"));
    }

    #[test]
    fn registered_identity_constants() {
        assert_eq!(BODY_PREREG_SHA256.len(), 64);
        assert_eq!(
            (POPULATION_CANDIDATES, SCALAR_ROWS, SCALAR_CERTIFIED_ROWS),
            (2_503_008, 1_042_920, 403_023)
        );
        let fx = shared_fixture();
        let pop = Population::registered(&fx.f, &fx.geo);
        assert_eq!(pop.groups() * SEARCH, POPULATION_CANDIDATES as usize);
        // The registered document is the committed one.
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let doc = root.join("docs/phase-4-blue-flag-footprint-containment.md");
        assert_eq!(sha256_file(&doc).unwrap(), BODY_PREREG_SHA256);
    }
}
