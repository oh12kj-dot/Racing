//! R5B algebra observation over the closed forward-settling population (test-only).
//! Preregistration: `docs/phase-4-blue-flag-r5b-observation.md`.
//!
//! Algebra-only. No geometry, body, traffic or ownership claim is made, and every
//! candidate keeps SCALAR_UNCERTIFIED / BODY_UNCERTIFIED / full_certificate=false.
//! No constant, threshold or grid is tuned; identity failures abort the whole run.

use super::{jumps, R5b, R5bOutcome};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const PREREG_SHA256: &str = "c249fec471630001cbea28fe8cac6cefd0b30da494d4fbd1c003cfe965331385";
const PROFILES_SHA256: &str = "1eca90a4548afa8b944db42093846ddf2c7b56c7f79083605cacc749a6c6a26f";
const RAW_SHA256: &str = "7e5743948250c573d5089ce90eb3de6bbce2cd87380b391093405486060ba169";
const PROFILES: usize = 7392;
const ROWS: u64 = 2_503_008;
const SEARCH: usize = 16;

const OUTCOMES: [&str; 4] = [
    "R5B_PASS",
    "R5B_POLYGON_REJECT",
    "R5B_JUMP_REJECT",
    "R5B_SPAN_INVALID",
];

fn outcome_index(o: R5bOutcome) -> usize {
    match o {
        R5bOutcome::Pass => 0,
        R5bOutcome::PolygonReject => 1,
        R5bOutcome::JumpReject => 2,
        R5bOutcome::SpanInvalid => 3,
    }
}

// ---- SHA-256 (no external dependency) ----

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

struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    len: usize,
    total: u64,
}

impl Sha256 {
    fn new() -> Self {
        Self {
            h: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            len: 0,
            total: 0,
        }
    }

    fn block(&mut self, b: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = self.h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for (h, x) in self.h.iter_mut().zip(v) {
            *h = h.wrapping_add(x);
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total += data.len() as u64;
        if self.len > 0 {
            let take = (64 - self.len).min(data.len());
            self.buf[self.len..self.len + take].copy_from_slice(&data[..take]);
            self.len += take;
            data = &data[take..];
            if self.len == 64 {
                let b = self.buf;
                self.block(&b);
                self.len = 0;
            }
        }
        while data.len() >= 64 {
            let mut b = [0u8; 64];
            b.copy_from_slice(&data[..64]);
            self.block(&b);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.len = data.len();
        }
    }

    fn finish(mut self) -> String {
        let bits = self.total * 8;
        let mut pad = vec![0x80u8];
        while (self.len + pad.len()) % 64 != 56 {
            pad.push(0);
        }
        pad.extend_from_slice(&bits.to_be_bytes());
        let saved = self.total;
        self.update(&pad);
        self.total = saved;
        self.h.iter().map(|x| format!("{x:08x}")).collect()
    }
}

pub(crate) fn sha256_bytes(data: &[u8]) -> String {
    let mut s = Sha256::new();
    s.update(data);
    s.finish()
}

pub(crate) fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut s = Sha256::new();
    let mut buf = vec![0u8; 4 << 20];
    loop {
        let n = std::io::Read::read(&mut f, &mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        s.update(&buf[..n]);
    }
    Ok(s.finish())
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

// ---- profiles ----

struct Profile {
    y: f64,
    d: f64,
    e: f64,
    end: f64,
    span: f64,
    side: f64,
    /// Original printed strings of y,d,e,end,span, cross-checked against raw rows.
    text: [String; 5],
}

const PROFILE_HEADER: &str = "id,y,d,e,end,span,side,a0,a1,a2,a3,a4,a5";

fn load_profiles(path: &Path, expected: usize) -> Result<Vec<Profile>, String> {
    let f = File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut lines = BufReader::new(f).lines();
    let header = lines
        .next()
        .ok_or("IDENTITY FAILURE: empty profiles file")?
        .map_err(|e| e.to_string())?;
    if header != PROFILE_HEADER {
        return Err(format!("IDENTITY FAILURE: profile header {header:?}"));
    }
    let mut out = Vec::new();
    for (i, line) in lines.enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        let c: Vec<&str> = line.split(',').collect();
        if c.len() != 13 || c[0].parse::<usize>().ok() != Some(i) {
            return Err(format!("IDENTITY FAILURE: malformed profile row {i}"));
        }
        let mut v = [0.0f64; 6];
        for (k, x) in v.iter_mut().enumerate() {
            let s = c[k + 1];
            let p: f64 = s
                .parse()
                .map_err(|_| format!("IDENTITY FAILURE: profile {i} field {k} not a number"))?;
            if !p.is_finite() || format!("{p:.17e}") != s {
                return Err(format!(
                    "IDENTITY FAILURE: profile {i} field {k} {s:?} does not round-trip at 17 digits"
                ));
            }
            *x = p;
        }
        out.push(Profile {
            y: v[0],
            d: v[1],
            e: v[2],
            end: v[3],
            span: v[4],
            side: v[5],
            text: [
                c[1].to_string(),
                c[2].to_string(),
                c[3].to_string(),
                c[4].to_string(),
                c[5].to_string(),
            ],
        });
    }
    if out.len() != expected {
        return Err(format!(
            "IDENTITY FAILURE: {} profiles, expected {expected}",
            out.len()
        ));
    }
    Ok(out)
}

struct Analysis {
    r: R5b,
    poly: [bool; 3],
    j1c: Vec<f64>,
    j2c: Vec<f64>,
}

fn analyse(p: &Profile) -> Analysis {
    let r = R5b::build(0.0, p.y, p.d, p.e, p.end, p.span, p.side, f64::MAX);
    let (j1c, j2c, poly) = if r.outcome == R5bOutcome::SpanInvalid {
        (Vec::new(), Vec::new(), [false; 3])
    } else {
        let (a, b) = jumps(&r.p, p.span, p.d, p.e);
        let q = &r.p;
        let poly = if p.side > 0.0 {
            [q[1] > q[0], q[2] >= q[1], q[3] >= q[2]]
        } else {
            [q[1] < q[0], q[2] <= q[1], q[3] <= q[2]]
        };
        (a.0, b.0, poly)
    };
    Analysis { r, poly, j1c, j2c }
}

// ---- evaluator consistency (pass profiles only) ----

fn bump_up(x: f64) -> f64 {
    if x == 0.0 {
        f64::from_bits(1)
    } else if x > 0.0 {
        f64::from_bits(x.to_bits() + 1)
    } else {
        f64::from_bits(x.to_bits() - 1)
    }
}

fn bump_down(x: f64) -> f64 {
    -bump_up(-x)
}

#[derive(Default)]
struct EvalReport {
    profiles: u64,
    evaluations: u64,
    violations: u64,
    first_violation: Option<String>,
}

fn check_evaluator(p: &Profile, a: &Analysis, rep: &mut EvalReport) {
    let r = &a.r;
    rep.profiles += 1;
    let (lo, hi) = (p.y.min(p.end), p.y.max(p.end));
    let mut grid: Vec<f64> = (0..=1024).map(|i| i as f64 / 1024.0).collect();
    let mut x = 1.0;
    for _ in 0..64 {
        x = bump_down(x);
        grid.push(x);
    }
    let mut x = 0.0;
    for _ in 0..64 {
        x = bump_up(x);
        grid.push(x);
    }
    let bad = |rep: &mut EvalReport, msg: String| {
        rep.violations += 1;
        if rep.first_violation.is_none() {
            rep.first_violation = Some(msg);
        }
    };
    let ok =
        |q: f64, qs: f64, qss: f64| lo <= q && q <= hi && p.side * qs >= 0.0 && qss.is_finite();
    for &u in &grid {
        let (q, qu, quu) = r.eval_u(u);
        rep.evaluations += 1;
        if !ok(q, qu, quu) {
            bad(rep, format!("eval_u u={u:e} -> ({q:e},{qu:e},{quu:e})"));
        }
        let s = r.s0 + u * r.h;
        let (q, qs, qss) = r.eval(s);
        rep.evaluations += 1;
        let terminal = s >= r.s0 + r.h;
        if !ok(q, qs, qss) {
            bad(rep, format!("eval s={s:e} -> ({q:e},{qs:e},{qss:e})"));
        }
        if terminal && !(q.to_bits() == p.end.to_bits() && qs.to_bits() == 0 && qss.to_bits() == 0)
        {
            bad(rep, format!("terminal s={s:e} not bitwise (Y,0,0)"));
        }
    }
    let end_s = r.s0 + r.h;
    let mut probes = vec![end_s];
    let (mut up, mut down) = (end_s, end_s);
    for _ in 0..8 {
        up = bump_up(up);
        down = bump_down(down);
        probes.push(up);
        probes.push(down);
    }
    for s in probes {
        let (q, qs, qss) = r.eval(s);
        rep.evaluations += 1;
        if !ok(q, qs, qss) {
            bad(rep, format!("end probe s={s:e} -> ({q:e},{qs:e},{qss:e})"));
        }
        if s >= end_s
            && !(q.to_bits() == p.end.to_bits() && qs.to_bits() == 0 && qss.to_bits() == 0)
        {
            bad(rep, format!("end probe s={s:e} not bitwise (Y,0,0)"));
        }
    }
}

// ---- tallies ----

#[derive(Clone, Default)]
struct Cell {
    cand: [u64; 4],
    ideal: [[u64; 2]; 4],
    screen: [[u64; 2]; 4],
    searches_pass: u64,
    searches_none: u64,
    seen: Vec<bool>,
}

struct Agg {
    cand: [u64; 4],
    ideal: [[u64; 2]; 4],
    screen: [[u64; 2]; 4],
    searches_pass: u64,
    searches_none: u64,
    profiles: [u64; 4],
}

fn aggregate(cells: &[&Cell], profile_outcome: &[usize]) -> Agg {
    let mut a = Agg {
        cand: [0; 4],
        ideal: [[0; 2]; 4],
        screen: [[0; 2]; 4],
        searches_pass: 0,
        searches_none: 0,
        profiles: [0; 4],
    };
    let mut union = vec![false; profile_outcome.len()];
    for c in cells {
        for o in 0..4 {
            a.cand[o] += c.cand[o];
            for t in 0..2 {
                a.ideal[o][t] += c.ideal[o][t];
                a.screen[o][t] += c.screen[o][t];
            }
        }
        a.searches_pass += c.searches_pass;
        a.searches_none += c.searches_none;
        for (u, s) in union.iter_mut().zip(&c.seen) {
            *u |= *s;
        }
    }
    for (i, &u) in union.iter().enumerate() {
        if u {
            a.profiles[profile_outcome[i]] += 1;
        }
    }
    a
}

fn counts4(x: &[u64; 4]) -> String {
    let parts: Vec<String> = (0..4)
        .map(|i| format!("\"{}\":{}", OUTCOMES[i], x[i]))
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn cross(x: &[[u64; 2]; 4]) -> String {
    let parts: Vec<String> = (0..4)
        .map(|i| {
            format!(
                "\"{}\":{{\"false\":{},\"true\":{}}}",
                OUTCOMES[i], x[i][0], x[i][1]
            )
        })
        .collect();
    format!("{{{}}}", parts.join(","))
}

fn agg_json(a: &Agg) -> String {
    format!(
        "\"profiles\":{},\"candidates\":{},\"ideal_nonreversal\":{},\"ideal_plus_sampled_screen\":{},\"searches_with_pass\":{},\"searches_without_pass\":{}",
        counts4(&a.profiles),
        counts4(&a.cand),
        cross(&a.ideal),
        cross(&a.screen),
        a.searches_pass,
        a.searches_none
    )
}

pub(crate) fn jstr(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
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

// ---- run ----

struct Config {
    root: PathBuf,
    profiles: PathBuf,
    raw: PathBuf,
    out: PathBuf,
    profiles_sha: String,
    raw_sha: String,
    n_profiles: usize,
    n_rows: u64,
    /// (path, expected sha256) of the preregistration; None for synthetic tests.
    prereg: Option<(PathBuf, String)>,
    /// Record git identity and source hashes in preflight.json.
    provenance: bool,
}

pub(crate) fn run_git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let o = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !o.status.success() {
        return Err(format!("git {args:?} failed"));
    }
    Ok(o.stdout)
}

fn preflight(cfg: &Config, hashes: (&str, &str)) -> Result<String, String> {
    let mut f = vec![
        format!("\"status\":{}", jstr("PREFLIGHT_IDENTITY_OK")),
        format!("\"profiles_sha256\":{}", jstr(hashes.0)),
        format!("\"raw_sha256\":{}", jstr(hashes.1)),
        format!("\"expected_profiles\":{}", cfg.n_profiles),
        format!("\"expected_rows\":{}", cfg.n_rows),
    ];
    if let Some((_, sha)) = &cfg.prereg {
        f.push(format!("\"preregistration_sha256\":{}", jstr(sha)));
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
        let rustc = Command::new("rustc")
            .arg("--version")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();
        f.push(format!("\"rustc\":{}", jstr(&rustc)));
        let sources = [
            "docs/phase-4-blue-flag-r5b-observation.md",
            "docs/phase-4-blue-flag-offset-representation.md",
            "crates/sim-driver/src/blue_flag_r5b.rs",
            "crates/sim-driver/src/blue_flag_r5b/observation.rs",
            "crates/sim-driver/src/lib.rs",
            "crates/sim-driver/Cargo.toml",
            "tools/verify_blue_flag_r5b.py",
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

pub(crate) fn g17(x: f64) -> String {
    format!("{x:.17e}")
}

fn join_g17(v: &[f64]) -> String {
    v.iter().map(|x| g17(*x)).collect::<Vec<_>>().join(";")
}

fn run(cfg: &Config) -> Result<String, String> {
    if let Some((path, expected)) = &cfg.prereg {
        require_hash(path, expected)?;
    }
    let ph = require_hash(&cfg.profiles, &cfg.profiles_sha)?;
    let rh = require_hash(&cfg.raw, &cfg.raw_sha)?;
    fs::create_dir_all(&cfg.out).map_err(|e| e.to_string())?;
    let pre = preflight(cfg, (&ph, &rh))?;
    fs::write(cfg.out.join("preflight.json"), pre).map_err(|e| e.to_string())?;

    let profiles = load_profiles(&cfg.profiles, cfg.n_profiles)?;
    let analyses: Vec<Analysis> = profiles.iter().map(analyse).collect();
    let profile_outcome: Vec<usize> = analyses
        .iter()
        .map(|a| outcome_index(a.r.outcome))
        .collect();

    let mut rep = EvalReport::default();
    for (p, a) in profiles.iter().zip(&analyses) {
        if a.r.outcome == R5bOutcome::Pass {
            check_evaluator(p, a, &mut rep);
        }
    }
    if rep.violations > 0 {
        return Err(format!(
            "EVALUATOR CONSISTENCY VIOLATED ({} violations, first: {:?}); implementation error, run NOT ACCEPTED",
            rep.violations, rep.first_violation
        ));
    }

    // profiles-r5b.csv
    let mut w =
        BufWriter::new(File::create(cfg.out.join("profiles-r5b.csv")).map_err(|e| e.to_string())?);
    writeln!(
        w,
        "id,side,outcome,p0,p1,p2,p3,p4,p5,poly_p1,poly_p2,poly_p3,j1,j2,j1_components,j2_components"
    )
    .map_err(|e| e.to_string())?;
    let mut max_j1 = 0.0f64;
    let mut max_j2 = 0.0f64;
    for (i, (p, a)) in profiles.iter().zip(&analyses).enumerate() {
        if a.r.outcome == R5bOutcome::Pass {
            max_j1 = max_j1.max(a.r.j1);
            max_j2 = max_j2.max(a.r.j2);
        }
        let ps: Vec<String> = a.r.p.iter().map(|x| g17(*x)).collect();
        writeln!(
            w,
            "{i},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            g17(p.side),
            OUTCOMES[outcome_index(a.r.outcome)],
            ps[0],
            ps[1],
            ps[2],
            ps[3],
            ps[4],
            ps[5],
            a.poly[0],
            a.poly[1],
            a.poly[2],
            g17(a.r.j1),
            g17(a.r.j2),
            join_g17(&a.j1c),
            join_g17(&a.j2c)
        )
        .map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())?;
    drop(w);

    // stream raw.csv
    let cand_path = cfg.out.join("candidates-r5b.csv");
    let result = stream_raw(cfg, &profiles, &profile_outcome, &cand_path);
    let (cells, rows, searches, span_invalid) = match result {
        Ok(x) => x,
        Err(e) => {
            let _ = fs::remove_file(&cand_path);
            return Err(e);
        }
    };

    let mut profile_counts = [0u64; 4];
    for &o in &profile_outcome {
        profile_counts[o] += 1;
    }
    let all: Vec<&Cell> = cells.iter().map(|(_, c)| c).collect();
    let total = aggregate(&all, &profile_outcome);
    let disagreement = total.ideal[0][0];
    let mut configs: Vec<String> = Vec::new();
    let mut phases: Vec<String> = Vec::new();
    for (k, _) in &cells {
        let mut it = k.split('|');
        let (v, rt, side, phase) = (
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
        );
        let c = format!("{v}|{rt}|{side}");
        if !configs.contains(&c) {
            configs.push(c);
        }
        if !phases.contains(&phase.to_string()) {
            phases.push(phase.to_string());
        }
    }
    let mut cell_json = Vec::new();
    for (k, c) in &cells {
        let a = aggregate(&[c], &profile_outcome);
        let mut it = k.split('|');
        let (v, rt, side, phase) = (
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
            it.next().unwrap(),
        );
        cell_json.push(format!(
            "{{\"v\":{},\"rt\":{},\"side\":{},\"phase\":{},{}}}",
            jstr(v),
            jstr(rt),
            jstr(side),
            jstr(phase),
            agg_json(&a)
        ));
    }
    let mut config_json = Vec::new();
    for cfgkey in &configs {
        let sel: Vec<&Cell> = cells
            .iter()
            .filter(|(k, _)| k.rsplit_once('|').map(|x| x.0) == Some(cfgkey.as_str()))
            .map(|(_, c)| c)
            .collect();
        let a = aggregate(&sel, &profile_outcome);
        let mut it = cfgkey.split('|');
        config_json.push(format!(
            "{{\"v\":{},\"rt\":{},\"side\":{},{}}}",
            jstr(it.next().unwrap()),
            jstr(it.next().unwrap()),
            jstr(it.next().unwrap()),
            agg_json(&a)
        ));
    }
    let mut phase_json = Vec::new();
    for ph in &phases {
        let sel: Vec<&Cell> = cells
            .iter()
            .filter(|(k, _)| k.rsplit('|').next() == Some(ph.as_str()))
            .map(|(_, c)| c)
            .collect();
        let a = aggregate(&sel, &profile_outcome);
        phase_json.push(format!("{{\"phase\":{},{}}}", jstr(ph), agg_json(&a)));
    }
    let jump_reject_profiles = profile_counts[2];
    let summary = format!(
        "{{\n\"status\":{},\n\"claim\":{},\n\"profiles\":{},\n\"profile_outcomes\":{},\n\"candidates\":{},\n\"candidate_outcomes\":{},\n\"span_invalid_rows\":{},\n\"ideal_nonreversal_crosstab\":{},\n\"representation_disagreement\":{},\n\"R5B_ALGEBRA_WITH_PRIOR_IDEAL_SCREEN\":{},\n\"searches\":{{\"total\":{},\"with_pass\":{},\"without_pass\":{}}},\n\"jump\":{{\"max_j1_over_pass_profiles\":{},\"max_j2_over_pass_profiles\":{},\"jump_reject_profiles\":{},\"jump_reject_candidates\":{}}},\n\"evaluator_consistency\":{{\"pass_profiles_checked\":{},\"evaluations\":{},\"violations\":{}}},\n\"scalar_uncertified\":{},\n\"body_uncertified\":{},\n\"full_certificate_true\":0,\n\"cells\":[\n{}\n],\n\"configurations\":[\n{}\n],\n\"phases\":[\n{}\n]\n}}\n",
        jstr("COMPLETE_PENDING_INDEPENDENT_VERIFICATION"),
        jstr("OFFSET_ALGEBRA_ONLY; NOT a safe opportunity; no SAMPLED_SCREEN_PASS; SCALAR_UNCERTIFIED and BODY_UNCERTIFIED for all candidates"),
        profiles.len(),
        counts4(&profile_counts),
        rows,
        counts4(&total.cand),
        span_invalid,
        cross(&total.ideal),
        disagreement,
        cross(&total.screen),
        searches,
        total.searches_pass,
        total.searches_none,
        jstr(&g17(max_j1)),
        jstr(&g17(max_j2)),
        jump_reject_profiles,
        total.cand[2],
        rep.profiles,
        rep.evaluations,
        rep.violations,
        rows,
        rows,
        cell_json.join(",\n"),
        config_json.join(",\n"),
        phase_json.join(",\n"),
    );
    fs::write(cfg.out.join("summary.json"), &summary).map_err(|e| e.to_string())?;
    Ok(summary)
}

type Cells = Vec<(String, Cell)>;

fn stream_raw(
    cfg: &Config,
    profiles: &[Profile],
    profile_outcome: &[usize],
    cand_path: &Path,
) -> Result<(Cells, u64, u64, u64), String> {
    let f = File::open(&cfg.raw).map_err(|e| e.to_string())?;
    let mut rd = BufReader::with_capacity(4 << 20, f);
    let mut line = String::new();
    rd.read_line(&mut line).map_err(|e| e.to_string())?;
    let header: Vec<String> = line.trim_end().split(',').map(str::to_string).collect();
    let col = |n: &str| -> Result<usize, String> {
        header
            .iter()
            .position(|h| h == n)
            .ok_or_else(|| format!("IDENTITY FAILURE: raw column {n} missing"))
    };
    let (c_v, c_rt, c_side, c_phase, c_start) = (
        col("v")?,
        col("rt")?,
        col("side")?,
        col("phase")?,
        col("start_s")?,
    );
    let c_pid = col("profile_id")?;
    let c_in = [col("y")?, col("d")?, col("e")?, col("end")?, col("span")?];
    let (c_ideal, c_screen, c_proof) = (
        col("ideal_nonreversal")?,
        col("ideal_plus_sampled_screen")?,
        col("proof_failure")?,
    );
    let (c_scalar, c_body, c_full) = (
        col("scalar_interval_status")?,
        col("body_interval_status")?,
        col("full_certificate")?,
    );
    let mut out = BufWriter::new(File::create(cand_path).map_err(|e| e.to_string())?);
    writeln!(
        out,
        "id,search,profile_id,outcome,v,rt,side,phase,start_s,ideal_nonreversal,ideal_plus_sampled_screen,proof_failure,scalar_interval_status,body_interval_status,full_certificate"
    )
    .map_err(|e| e.to_string())?;

    let mut cells: Cells = Vec::new();
    let mut cur_key = String::new();
    let mut cur_cell = usize::MAX;
    let mut rows = 0u64;
    let mut searches = 0u64;
    // SPAN_INVALID never appears in proof_failure (true/false only); any occurrence aborts.
    let span_invalid = 0u64;
    let mut group_pass = false;
    let mut group_key = String::new();
    let mut group_n = 0usize;
    loop {
        line.clear();
        if rd.read_line(&mut line).map_err(|e| e.to_string())? == 0 {
            break;
        }
        let c: Vec<&str> = line.trim_end_matches(['\n', '\r']).split(',').collect();
        if c.len() != header.len() {
            return Err(format!(
                "IDENTITY FAILURE: raw row {rows} has {} columns",
                c.len()
            ));
        }
        let pid: usize = c[c_pid]
            .parse()
            .map_err(|_| format!("IDENTITY FAILURE: raw row {rows} bad profile_id"))?;
        let prof = profiles.get(pid).ok_or_else(|| {
            format!("IDENTITY FAILURE: raw row {rows} profile_id {pid} out of range")
        })?;
        for (k, &ci) in c_in.iter().enumerate() {
            if c[ci] != prof.text[k] {
                return Err(format!(
                    "IDENTITY FAILURE: raw row {rows} column {} {:?} != profile text {:?}",
                    header[ci], c[ci], prof.text[k]
                ));
            }
        }
        let row_side: f64 = c[c_side]
            .parse()
            .map_err(|_| format!("IDENTITY FAILURE: raw row {rows} bad side"))?;
        if row_side != prof.side {
            return Err(format!(
                "IDENTITY FAILURE: raw row {rows} side != profile side"
            ));
        }
        if c[c_scalar] != "SCALAR_UNCERTIFIED"
            || c[c_body] != "BODY_UNCERTIFIED"
            || c[c_full] != "false"
        {
            return Err(format!(
                "IDENTITY FAILURE: raw row {rows} carries a certificate status"
            ));
        }
        if c[c_proof].contains("SPAN_INVALID") {
            return Err(format!(
                "SPAN_INVALID present at raw row {rows}; this run's design assumed none and does not patch around it"
            ));
        }
        let ideal = parse_bool(c[c_ideal], "ideal_nonreversal")?;
        let screen = parse_bool(c[c_screen], "ideal_plus_sampled_screen")?;
        let o = profile_outcome[pid];

        let key = format!("{}|{}|{}|{}", c[c_v], c[c_rt], c[c_side], c[c_phase]);
        if key != cur_key {
            cur_cell = match cells.iter().position(|(k, _)| *k == key) {
                Some(i) => i,
                None => {
                    cells.push((
                        key.clone(),
                        Cell {
                            seen: vec![false; profiles.len()],
                            ..Cell::default()
                        },
                    ));
                    cells.len() - 1
                }
            };
            cur_key = key.clone();
        }
        let cell = &mut cells[cur_cell].1;
        cell.cand[o] += 1;
        cell.ideal[o][ideal as usize] += 1;
        cell.screen[o][screen as usize] += 1;
        cell.seen[pid] = true;

        let skey = format!("{key}|{}", c[c_start]);
        if group_n == 0 {
            group_key = skey;
            group_pass = false;
        } else if group_key != skey {
            return Err(format!(
                "IDENTITY FAILURE: raw row {rows} breaks 16-row search grouping"
            ));
        }
        group_pass |= o == 0;
        group_n += 1;
        writeln!(
            out,
            "{rows},{searches},{pid},{},{},{},{},{},{},{},{},{},{},{},{}",
            OUTCOMES[o],
            c[c_v],
            c[c_rt],
            c[c_side],
            c[c_phase],
            c[c_start],
            c[c_ideal],
            c[c_screen],
            c[c_proof],
            c[c_scalar],
            c[c_body],
            c[c_full]
        )
        .map_err(|e| e.to_string())?;
        rows += 1;
        if group_n == SEARCH {
            if group_pass {
                cells[cur_cell].1.searches_pass += 1;
            } else {
                cells[cur_cell].1.searches_none += 1;
            }
            searches += 1;
            group_n = 0;
        }
    }
    out.flush().map_err(|e| e.to_string())?;
    if group_n != 0 {
        return Err("IDENTITY FAILURE: trailing partial search group".to_string());
    }
    if rows != cfg.n_rows {
        return Err(format!(
            "IDENTITY FAILURE: {rows} raw rows, expected {}",
            cfg.n_rows
        ));
    }
    Ok((cells, rows, searches, span_invalid))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/blue-flag-r5b-unit")
            .join(name);
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let mut s = Sha256::new();
        for _ in 0..1000 {
            s.update(&[b'a'; 1000]);
        }
        assert_eq!(
            s.finish(),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
        // Chunk boundaries must not matter.
        let data: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
        let mut s = Sha256::new();
        for ch in data.chunks(13) {
            s.update(ch);
        }
        assert_eq!(s.finish(), sha256_bytes(&data));
    }

    /// Valid synthetic profiles: (y,d,e,end,span,side) formatted at 17 digits.
    fn profile_line(i: usize, v: [f64; 6]) -> String {
        let f: Vec<String> = v.iter().map(|x| g17(*x)).collect();
        format!("{i},{},0,0,0,0,0,0", f.join(","))
    }

    fn write_profiles(dir: &Path, rows: &[String]) -> PathBuf {
        let p = dir.join("profiles.csv");
        fs::write(&p, format!("{PROFILE_HEADER}\n{}\n", rows.join("\n"))).unwrap();
        p
    }

    fn good_profiles() -> Vec<String> {
        vec![
            profile_line(0, [0.25, 0.1, 0.0, 1.5, 8.0, 1.0]),
            profile_line(1, [0.0, 0.0, 0.0, 1.0, 2.0, 1.0]),
        ]
    }

    #[test]
    fn identity_wrong_hash() {
        let d = tmp("hash");
        let p = write_profiles(&d, &good_profiles());
        let err = require_hash(&p, &"0".repeat(64)).unwrap_err();
        assert!(err.contains("IDENTITY FAILURE"));
        assert!(require_hash(&p, &sha256_file(&p).unwrap()).is_ok());
    }

    #[test]
    fn identity_wrong_count() {
        let d = tmp("count");
        let p = write_profiles(&d, &good_profiles());
        assert_eq!(load_profiles(&p, 2).unwrap().len(), 2);
        let err = load_profiles(&p, 3).err().unwrap();
        assert!(err.contains("2 profiles, expected 3"));
    }

    #[test]
    fn identity_non_round_trip() {
        let d = tmp("roundtrip");
        let mut rows = good_profiles();
        rows[1] = "1,0.1,0,0,1.0e0,2.0e0,1.0e0,0,0,0,0,0,0".to_string();
        let p = write_profiles(&d, &rows);
        let err = load_profiles(&p, 2).err().unwrap();
        assert!(err.contains("round-trip"), "{err}");
        // Non-sequential id is also an identity failure.
        let mut rows = good_profiles();
        rows[1] = profile_line(5, [0.0, 0.0, 0.0, 1.0, 2.0, 1.0]);
        let p = write_profiles(&d, &rows);
        assert!(load_profiles(&p, 2).is_err());
    }

    fn raw_row(prof: &[Profile], pid: usize, start: &str, proof: &str) -> String {
        let p = &prof[pid];
        format!(
            "20,0.15,{},0.25,{start},{pid},{},{},{},{},{},false,{proof},false,false,SCALAR_UNCERTIFIED,BODY_UNCERTIFIED,false",
            p.side, p.text[0], p.text[1], p.text[2], p.text[3], p.text[4]
        )
    }

    const RAW_HEADER: &str = "v,rt,side,phase,start_s,profile_id,y,d,e,end,span,ideal_nonreversal,proof_failure,ideal_plus_sampled_screen,polynomial_pass,scalar_interval_status,body_interval_status,full_certificate";

    fn synthetic(
        name: &str,
        rows: usize,
        tweak: impl Fn(usize, String) -> String,
    ) -> (Config, Vec<Profile>) {
        let d = tmp(name);
        let pp = write_profiles(&d, &good_profiles());
        let profiles = load_profiles(&pp, 2).unwrap();
        let mut text = format!("{RAW_HEADER}\n");
        for i in 0..rows {
            text.push_str(&tweak(i, raw_row(&profiles, i % 2, "0.0", "PF")));
            text.push('\n');
        }
        let rp = d.join("raw.csv");
        fs::write(&rp, text).unwrap();
        let cfg = Config {
            root: d.clone(),
            profiles_sha: sha256_file(&pp).unwrap(),
            raw_sha: sha256_file(&rp).unwrap(),
            profiles: pp,
            raw: rp,
            out: d.join("out"),
            n_profiles: 2,
            n_rows: rows as u64,
            prereg: None,
            provenance: false,
        };
        (cfg, profiles)
    }

    #[test]
    fn synthetic_end_to_end_and_identity_aborts() {
        let (cfg, _) = synthetic("e2e", 16, |_, r| r);
        let summary = run(&cfg).unwrap();
        // profile 0 (d=0.1, h=8) passes; profile 1 (d=0) fails the strict P1>P0 polygon.
        assert!(
            summary.contains("\"R5B_PASS\":8,\"R5B_POLYGON_REJECT\":8"),
            "{summary}"
        );
        assert!(summary.contains("\"searches\":{\"total\":1,\"with_pass\":1,\"without_pass\":0}"));
        assert!(summary.contains("\"representation_disagreement\":8"));
        assert!(cfg.out.join("candidates-r5b.csv").exists());

        // Wrong row count aborts and leaves no candidates file.
        let (mut cfg, _) = synthetic("rows", 16, |_, r| r);
        cfg.n_rows = 32;
        assert!(run(&cfg).unwrap_err().contains("16 raw rows, expected 32"));
        assert!(!cfg.out.join("candidates-r5b.csv").exists());
        assert!(!cfg.out.join("summary.json").exists());

        // Wrong raw hash aborts before any processing.
        let (mut cfg, _) = synthetic("rawhash", 16, |_, r| r);
        cfg.raw_sha = "0".repeat(64);
        assert!(run(&cfg).unwrap_err().contains("IDENTITY FAILURE"));
        assert!(!cfg.out.join("profiles-r5b.csv").exists());

        // Row/profile text mismatch aborts.
        let (cfg, _) = synthetic("mismatch", 16, |i, r| {
            if i == 3 {
                r.replace("2.0", "3.0")
            } else {
                r
            }
        });
        let err = run(&cfg).unwrap_err();
        assert!(err.contains("IDENTITY FAILURE"), "{err}");

        // SPAN_INVALID is surfaced, not patched around.
        let (cfg, _) = synthetic("span", 16, |i, r| {
            if i == 0 {
                r.replace("PF", "SPAN_INVALID")
            } else {
                r
            }
        });
        assert!(run(&cfg).unwrap_err().contains("SPAN_INVALID"));

        // Broken 16-row search grouping aborts.
        let (cfg, _) = synthetic("group", 16, |i, r| {
            if i == 5 {
                r.replace(",0.0,", ",1.0,")
            } else {
                r
            }
        });
        assert!(run(&cfg).unwrap_err().contains("search grouping"));
    }

    #[test]
    fn evaluator_check_detects_violation() {
        let profiles = load_profiles(&write_profiles(&tmp("eval"), &good_profiles()), 2).unwrap();
        let mut a = analyse(&profiles[0]);
        assert_eq!(a.r.outcome, R5bOutcome::Pass);
        let mut rep = EvalReport::default();
        check_evaluator(&profiles[0], &a, &mut rep);
        assert_eq!((rep.violations, rep.profiles), (0, 1));
        assert!(rep.evaluations > 2000);
        // A control polygon that overshoots Y must be flagged.
        a.r.p[2] = 9.0;
        let mut rep = EvalReport::default();
        check_evaluator(&profiles[0], &a, &mut rep);
        assert!(rep.violations > 0);
    }

    /// The preregistered run over the closed 2,503,008-candidate population.
    #[test]
    #[ignore = "preregistered R5B algebra observation (~3 GB raw.csv)"]
    fn blue_flag_r5b_observation() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let input = root.join("target/blue-flag-forward-settling");
        let out = match std::env::var("R5B_OUT") {
            Ok(v) => PathBuf::from(v),
            Err(_) => root.join("target/blue-flag-r5b"),
        };
        let cfg = Config {
            profiles: input.join("profiles.csv"),
            raw: input.join("raw.csv"),
            out,
            profiles_sha: PROFILES_SHA256.to_string(),
            raw_sha: RAW_SHA256.to_string(),
            n_profiles: PROFILES,
            n_rows: ROWS,
            prereg: Some((
                root.join("docs/phase-4-blue-flag-r5b-observation.md"),
                PREREG_SHA256.to_string(),
            )),
            provenance: true,
            root,
        };
        let t = std::time::Instant::now();
        let summary = run(&cfg).unwrap_or_else(|e| panic!("R5B observation NOT ACCEPTED: {e}"));
        println!("{summary}");
        println!("elapsed_seconds {}", t.elapsed().as_secs());
    }
}
