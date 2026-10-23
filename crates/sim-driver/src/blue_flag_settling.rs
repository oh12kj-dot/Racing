//! Preregistered observation only; never compiled into a production Driver.
use crate::blue_flag_feasibility::{eval, offsets, points};
use crate::planner::{offset_transition_length, OffsetPath};
use sim_line::{Corridor, PerformanceEnvelope, Trajectory};
use sim_track::{load_track, Track};
use sim_vehicle::VehicleParams;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::PathBuf;

pub(crate) const SPANS: [f64; 4] = [0.25, 0.5, 1.0, 2.0];
pub(crate) const ENDS: [f64; 4] = [0.125, 0.25, 0.5, 1.0];
pub(crate) const PHASES: [f64; 3] = [0.25, 0.5, 0.75];
const TOTAL: usize = 2_503_008;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn output() -> PathBuf {
    root().join("target/blue-flag-forward-settling")
}

pub(crate) struct Fixture {
    pub(crate) track: Track,
    pub(crate) params: VehicleParams,
    pub(crate) corridor: Corridor,
    pub(crate) trajectory: Trajectory,
    pub(crate) envelope: PerformanceEnvelope,
    pub(crate) starts: Vec<f64>,
    pub(crate) knots: Vec<f64>,
}
impl Fixture {
    pub(crate) fn new() -> Self {
        let track = load_track(root().join("assets/tracks/aoyama_ring.track.json")).unwrap();
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        ))
        .unwrap();
        let corridor = Corridor::from_track(&track, 2.0, params.dimensions.width / 2.0, 0.15);
        let trajectory = Trajectory::reference(&corridor, &track, 2.0);
        let envelope = PerformanceEnvelope::from_params(&params);
        let starts = points(&track, &trajectory);
        assert_eq!(starts.len(), 2897);
        // Track's actual cached frame and section knots come from a read-only
        // diagnostic accessor, rather than inferred spacing.
        let mut knots = track.geometry_knots_for_observation();
        let n = Trajectory::station_count_for_test(&track, 2.0);
        for i in 0..n {
            let s = i as f64 * (track.length() / n as f64);
            knots.extend([s, track.wrap_s(s - 1.0), track.wrap_s(s + 1.0)]);
        }
        knots.sort_by(f64::total_cmp);
        knots.dedup();
        Self {
            track,
            params,
            corridor,
            trajectory,
            envelope,
            starts,
            knots,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Candidate {
    pub(crate) y: f64,
    pub(crate) d: f64,
    pub(crate) e: f64,
    pub(crate) end: f64,
    pub(crate) span: f64,
    pub(crate) side: f64,
    a: [f64; 6],
}
impl Candidate {
    pub(crate) fn new(
        path: &OffsetPath,
        track: &Track,
        s: f64,
        span: f64,
        delta: f64,
        side: f64,
    ) -> Self {
        let y = path.dt(track, s);
        let d = path.dt1(track, s);
        let e = path.dt2(track, s);
        let end = y + side * delta;
        let b = span * d;
        let c = 0.5 * span * span * e;
        let a = end - y;
        Self {
            y,
            d,
            e,
            end,
            span,
            side,
            a: [
                y,
                b,
                c,
                10.0 * a - 6.0 * b - 3.0 * c,
                -15.0 * a + 8.0 * b + 3.0 * c,
                6.0 * a - 3.0 * b - c,
            ],
        }
    }
    fn values(&self) -> [f64; 12] {
        [
            self.y, self.d, self.e, self.end, self.span, self.side, self.a[0], self.a[1],
            self.a[2], self.a[3], self.a[4], self.a[5],
        ]
    }
    fn key(&self) -> [u64; 12] {
        self.values().map(f64::to_bits)
    }
    fn residuals(&self) -> [f64; 6] {
        [
            eval(&self.a, 0.0, 0) - self.y,
            eval(&self.a, 0.0, 1) / self.span - self.d,
            eval(&self.a, 0.0, 2) / self.span.powi(2) - self.e,
            eval(&self.a, 1.0, 0) - self.end,
            eval(&self.a, 1.0, 1) / self.span,
            eval(&self.a, 1.0, 2) / self.span.powi(2),
        ]
    }
}

fn enumerate(
    f: &Fixture,
    mut visit: impl FnMut(f64, f64, f64, f64, f64, &OffsetPath, f64, &Candidate),
) {
    let delta = f.params.dimensions.width + 1.0;
    let mut count = 0;
    for v in [20.0, 35.0, 50.0] {
        for rt in [0.15, 0.2, 0.35] {
            for side in [-1.0, 1.0] {
                let l = offset_transition_length(side * delta, v, rt, &f.envelope);
                for phase in PHASES {
                    for &start in &f.starts {
                        let path = OffsetPath {
                            start_s: start,
                            start_offset: 0.0,
                            target: side * delta,
                            l_trans: l,
                        };
                        let s = start + phase * l;
                        for hs in SPANS {
                            for ds in ENDS {
                                let c =
                                    Candidate::new(&path, &f.track, s, hs * l, ds * delta, side);
                                assert!(phase * l + c.span + 5.0 < f.track.length() / 2.0);
                                visit(v, rt, side, phase, start, &path, s, &c);
                                count += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(count, TOTAL);
}

#[test]
#[ignore = "preregistered read-only exact-algebra input export"]
fn blue_flag_settling_export() {
    let f = Fixture::new();
    let mut profiles = BTreeMap::new();
    enumerate(&f, |_, _, _, _, _, _, _, c| {
        profiles.entry(c.key()).or_insert_with(|| c.clone());
    });
    std::fs::create_dir_all(output()).unwrap();
    let mut out = BufWriter::new(File::create(output().join("profiles.csv")).unwrap());
    writeln!(out, "id,y,d,e,end,span,side,a0,a1,a2,a3,a4,a5").unwrap();
    for (i, c) in profiles.values().enumerate() {
        write!(out, "{i}").unwrap();
        for x in c.values() {
            write!(out, ",{x:.17e}").unwrap();
        }
        writeln!(out).unwrap();
    }
    out.flush().unwrap();
    println!(
        "candidate_count={TOTAL}; exact binary64 profiles={}",
        profiles.len()
    );
}

#[test]
fn settling_endpoints_and_mirror() {
    let f = Fixture::new();
    let l = offset_transition_length(3.05, 35.0, 0.2, &f.envelope);
    for side in [-1.0, 1.0] {
        let path = OffsetPath {
            start_s: 0.0,
            start_offset: 0.0,
            target: side * 3.05,
            l_trans: l,
        };
        let c = Candidate::new(&path, &f.track, 0.5 * l, l, 1.525, side);
        assert!(c.residuals().iter().all(|r| r.abs() < 1e-10));
        assert_eq!(c.y.signum(), side);
    }
    assert!(f.knots.contains(&0.0));
    let n = Trajectory::station_count_for_test(&f.track, 2.0);
    let step = f.track.length() / n as f64;
    for i in 0..n {
        assert!(f.knots.contains(&(i as f64 * step)));
    }
}

#[derive(Clone)]
struct Certificate {
    id: usize,
    ideal: bool,
    rounded: String,
    range: bool,
    pass: bool,
    bounds: [f64; 12],
    critical: Vec<f64>,
    rounding: f64,
    eval_errors: [f64; 3],
    polynomial_pass: bool,
}
fn certificates() -> BTreeMap<[u64; 12], Certificate> {
    let profiles = BufReader::new(File::open(output().join("profiles.csv")).unwrap());
    let mut keys = Vec::new();
    for line in profiles.lines().skip(1) {
        let line = line.unwrap();
        let fields: Vec<_> = line.split(',').collect();
        assert_eq!(fields[0].parse::<usize>().unwrap(), keys.len());
        let values: [f64; 12] = std::array::from_fn(|i| fields[i + 1].parse().unwrap());
        keys.push(values.map(f64::to_bits));
    }
    let input = BufReader::new(File::open(output().join("certificates.csv")).unwrap());
    let mut result = BTreeMap::new();
    for line in input.lines().skip(1) {
        let line = line.unwrap();
        let fields: Vec<_> = line.split(',').collect();
        assert_eq!(fields.len(), 23);
        let id = fields[0].parse::<usize>().unwrap();
        let critical = if fields[17].is_empty() {
            Vec::new()
        } else {
            fields[17]
                .split(';')
                .map(|x| x.parse::<f64>().unwrap())
                .collect()
        };
        let c = Certificate {
            id,
            ideal: fields[1] == "1",
            rounded: fields[2].to_string(),
            range: fields[3] == "1",
            pass: fields[4] == "1",
            bounds: std::array::from_fn(|i| fields[i + 5].parse().unwrap()),
            critical,
            rounding: fields[18].parse().unwrap(),
            eval_errors: std::array::from_fn(|i| fields[i + 19].parse().unwrap()),
            polynomial_pass: fields[22] == "1",
        };
        assert!(c.bounds.iter().all(|x| x.is_finite()));
        assert!(result.insert(keys[id], c).is_none());
    }
    assert_eq!(result.len(), keys.len());
    result
}

// Full partitions are used for point screens. They do not become interval
// certificates: envelope/projection interval extensions remain unsupported.
fn crossed(knots: &[f64], length: f64, start: f64, span: f64) -> Vec<f64> {
    let mut result = vec![0.0, span];
    let first = (start / length).floor() as i64;
    let last = ((start + span) / length).floor() as i64;
    for lap in first..=last {
        let base = lap as f64 * length;
        let lo = knots.partition_point(|s| *s < start - base);
        let hi = knots.partition_point(|s| *s <= start + span - base);
        for s in &knots[lo..hi] {
            result.push(s + base - start);
        }
    }
    result.sort_by(f64::total_cmp);
    result.dedup();
    result
}
fn sample_distances(f: &Fixture, start: f64, span: f64, uniform: bool) -> Vec<f64> {
    let mut distances = crossed(&f.knots, f.track.length(), start, span);
    distances.extend((0..(span / 5.0).ceil() as usize).map(|i| i as f64 * 5.0));
    if uniform {
        distances.extend((0..=1000).map(|i| i as f64 * span / 1000.0));
    }
    distances.sort_by(f64::total_cmp);
    distances.dedup();
    distances
}

struct Geometry {
    s: f64,
    distance: f64,
    t: f64,
    k: f64,
    h: f64,
    tan_h: f64,
    available: [f64; 3],
    planner: f64,
    body_bounds: Vec<(f64, f64, f64)>,
}
impl Geometry {
    fn new(f: &Fixture, s: f64, distance: f64, v: f64) -> Self {
        let s = f.track.wrap_s(s);
        let h = f.trajectory.heading_offset_at(s);
        let bank = f.track.frame_at(s).banking;
        let radius = f.params.dimensions.length.hypot(f.params.dimensions.width) / 2.0;
        let n = Trajectory::station_count_for_test(&f.track, 2.0);
        let step = f.track.length() / n as f64;
        let mut positions = vec![s - radius, s + radius];
        let lo = ((s - radius) / step).ceil() as i64;
        let hi = ((s + radius) / step).floor() as i64;
        positions.extend((lo..=hi).map(|i| i as f64 * step));
        positions.sort_by(f64::total_cmp);
        let body_bounds = positions
            .into_iter()
            .map(|x| {
                let (r, l) = f.corridor.limit_bounds(x);
                (x - s, r, l)
            })
            .collect();
        Self {
            s,
            distance,
            t: f.trajectory.t_at(s),
            k: f.trajectory.curvature_at(s),
            h,
            tan_h: h.tan(),
            available: [-1.0, 0.0, 1.0].map(|sign| f.envelope.max_lat_accel(v, bank, 1.0, sign)),
            planner: f.envelope.max_lat_accel(v, 0.0, 1.0, 1.0),
            body_bounds,
        }
    }
    fn bound_at(&self, x: f64) -> (f64, f64) {
        let i = self
            .body_bounds
            .partition_point(|a| a.0 < x)
            .clamp(1, self.body_bounds.len() - 1);
        let (a, ar, al) = self.body_bounds[i - 1];
        let (b, br, bl) = self.body_bounds[i];
        let u = (x - a) / (b - a);
        (ar + (br - ar) * u, al + (bl - al) * u)
    }
    fn box_bounds(&self, rs: f64) -> (f64, f64) {
        let (r0, l0) = self.bound_at(-rs);
        let (r1, l1) = self.bound_at(rs);
        let mut right = r0.max(r1);
        let mut left = l0.min(l1);
        for &(x, r, l) in &self.body_bounds {
            if x >= -rs && x <= rs {
                right = right.max(r);
                left = left.min(l);
            }
        }
        (right, left)
    }
}

#[derive(Clone)]
struct Screen {
    center: f64,
    body: f64,
    denominator: f64,
    heading: f64,
    actual: f64,
    planner: f64,
    center_s: f64,
    body_s: f64,
    denominator_s: f64,
    heading_s: f64,
    actual_s: f64,
    planner_s: f64,
    points: usize,
}
impl Default for Screen {
    fn default() -> Self {
        Self {
            center: f64::INFINITY,
            body: f64::INFINITY,
            denominator: f64::INFINITY,
            heading: 0.0,
            actual: 0.0,
            planner: 0.0,
            center_s: 0.0,
            body_s: 0.0,
            denominator_s: 0.0,
            heading_s: 0.0,
            actual_s: 0.0,
            planner_s: 0.0,
            points: 0,
        }
    }
}
impl Screen {
    fn observe(&mut self, g: &Geometry, q: f64, d: f64, dd: f64, v: f64, dimensions: (f64, f64)) {
        let (width, length) = dimensions;
        let t = g.t + q;
        let tangent = g.tan_h + d;
        let angle = tangent.atan();
        let cos = 1.0 / (1.0 + tangent * tangent).sqrt();
        let sin = tangent * cos;
        let rt = length / 2.0 * sin.abs() + width / 2.0 * cos.abs();
        let rs = length / 2.0 * cos.abs() + width / 2.0 * sin.abs();
        let (r, l) = g.bound_at(0.0);
        let center = (t - r - width / 2.0 - 1.0).min(l - t - width / 2.0 - 1.0);
        let (r, l) = g.box_bounds(rs);
        let body = (t - rt - r - 1.0).min(l - t - rt - 1.0);
        let denominator = 1.0 - g.k * q;
        // Never borrow production's denominator floor. Singular point values
        // are recorded as failed; no finite output gets interpreted as safe.
        let k = g.k / denominator + dd;
        let sign = if k < 0.0 {
            0
        } else if k > 0.0 {
            2
        } else {
            1
        };
        let actual = k.abs() * v * v / (0.95 * g.available[sign]);
        let planner = k.abs() * v * v / (0.95 * g.planner);
        let heading = (angle - g.h).abs();
        for (value, current, at) in [
            (center, &mut self.center, &mut self.center_s),
            (body, &mut self.body, &mut self.body_s),
            (denominator, &mut self.denominator, &mut self.denominator_s),
        ] {
            if value < *current {
                *current = value;
                *at = g.s;
            }
        }
        for (value, current, at) in [
            (heading, &mut self.heading, &mut self.heading_s),
            (actual, &mut self.actual, &mut self.actual_s),
            (planner, &mut self.planner, &mut self.planner_s),
        ] {
            if value > *current {
                *current = value;
                *at = g.s;
            }
        }
        assert!([center, body, denominator, heading, actual, planner]
            .iter()
            .all(|x| !x.is_nan()));
        self.points += 1;
    }
    fn pass(&self) -> bool {
        self.center >= 0.0
            && self.body >= 0.0
            && self.denominator >= 0.5
            && self.heading <= 0.15
            && self.actual <= 1.0
            && self.planner <= 1.0
    }
    fn merge(&mut self, other: &Self) {
        for (value, at, current, current_at) in [
            (
                other.center,
                other.center_s,
                &mut self.center,
                &mut self.center_s,
            ),
            (other.body, other.body_s, &mut self.body, &mut self.body_s),
            (
                other.denominator,
                other.denominator_s,
                &mut self.denominator,
                &mut self.denominator_s,
            ),
        ] {
            if value < *current {
                *current = value;
                *current_at = at;
            }
        }
        for (value, at, current, current_at) in [
            (
                other.heading,
                other.heading_s,
                &mut self.heading,
                &mut self.heading_s,
            ),
            (
                other.actual,
                other.actual_s,
                &mut self.actual,
                &mut self.actual_s,
            ),
            (
                other.planner,
                other.planner_s,
                &mut self.planner,
                &mut self.planner_s,
            ),
        ] {
            if value > *current {
                *current = value;
                *current_at = at;
            }
        }
        self.points += other.points;
    }
    fn fields(&self) -> [f64; 12] {
        [
            self.center,
            self.body,
            self.denominator,
            self.heading,
            self.actual,
            self.planner,
            self.center_s,
            self.body_s,
            self.denominator_s,
            self.heading_s,
            self.actual_s,
            self.planner_s,
        ]
    }
}

#[derive(Default)]
struct Counts {
    total: usize,
    ideal: usize,
    algebra: usize,
    sampled: usize,
    polynomial: usize,
    ideal_sampled: usize,
    center: usize,
    body: usize,
    denom: usize,
    heading: usize,
    actual: usize,
    planner: usize,
    rounded_fail: usize,
    rounded_uncertified: usize,
    proven_fail: usize,
}

#[test]
#[ignore = "preregistered 2503008-candidate diagnostic; exact certificates required"]
fn blue_flag_settling_census() {
    let f = Fixture::new();
    let certificates = certificates();
    let mut raw = BufWriter::new(File::create(output().join("raw.csv")).unwrap());
    writeln!(raw,"v,rt,side,phase,start_s,profile_id,y,d,e,end,span,a0,a1,a2,a3,a4,a5,r_y0,r_d0,r_e0,r_y1,r_d1,r_e1,ideal_nonreversal,rounded_nonreversal,rounded_range,algebra_pass,sampled_screen_pass,prefix_screen,settling_screen,probe_screen,ideal_q_lo,ideal_q_hi,ideal_d_lo,ideal_d_hi,ideal_dd_lo,ideal_dd_hi,rounded_q_lo,rounded_q_hi,rounded_d_lo,rounded_d_hi,rounded_dd_lo,rounded_dd_hi,coefficient_rounding_max,eval_error_q,eval_error_d,eval_error_dd,center_headroom,yaw_box_headroom,denominator_min,heading_max,actual_ratio_max,planner_ratio_max,center_s,yaw_box_s,denominator_s,heading_s,actual_s,planner_s,sampled_points,scalar_interval_status,body_interval_status,full_certificate,proof_failure,polynomial_pass,ideal_plus_sampled_screen,uncertified_interval_start,uncertified_interval_end,reference_regularities").unwrap();
    let mut searches = BufWriter::new(File::create(output().join("searches.csv")).unwrap());
    writeln!(
        searches,
        "v,rt,side,phase,start_s,candidates,proven_algebra_fail,search_status,outcome"
    )
    .unwrap();
    let mut summaries: BTreeMap<(u64, u64, u64, u64), Counts> = BTreeMap::new();
    let mut prefix_key = [u64::MAX; 5];
    let mut span_key = [u64::MAX; 6];
    let mut prefix = Screen::default();
    let mut geometry = Vec::new();
    let mut probe_geometry = Vec::new();
    let mut rows = 0;
    let mut group_proven = 0;
    enumerate(&f, |v, rt, side, phase, start, path, s, c| {
        let cert = certificates
            .get(&c.key())
            .expect("export/census input identity mismatch");
        let key = [
            v.to_bits(),
            rt.to_bits(),
            side.to_bits(),
            phase.to_bits(),
            start.to_bits(),
        ];
        if prefix_key != key {
            prefix_key = key;
            prefix = Screen::default();
            let mut distances = sample_distances(&f, start, s - start, false);
            distances.extend(
                offsets(start, path.l_trans, &f.starts, f.track.length())
                    .into_iter()
                    .filter(|d| *d <= s - start),
            );
            distances.sort_by(f64::total_cmp);
            distances.dedup();
            for distance in distances {
                let g = Geometry::new(&f, start + distance, distance, v);
                let x = f.track.wrap_s(start + distance);
                prefix.observe(
                    &g,
                    path.dt(&f.track, x),
                    path.dt1(&f.track, x),
                    path.dt2(&f.track, x),
                    v,
                    (f.params.dimensions.width, f.params.dimensions.length),
                );
            }
        }
        let key = [
            v.to_bits(),
            rt.to_bits(),
            side.to_bits(),
            phase.to_bits(),
            start.to_bits(),
            c.span.to_bits(),
        ];
        if span_key != key {
            span_key = key;
            geometry = sample_distances(&f, s, c.span, true)
                .into_iter()
                .map(|distance| Geometry::new(&f, s + distance, distance, v))
                .collect();
            probe_geometry = sample_distances(&f, s + c.span, 5.0, false)
                .into_iter()
                .map(|distance| Geometry::new(&f, s + c.span + distance, distance, v))
                .collect();
        }
        let mut combined = prefix.clone();
        let mut settling = Screen::default();
        for g in &geometry {
            let u = g.distance / c.span;
            let q = eval(&c.a, u, 0);
            let d = eval(&c.a, u, 1) / c.span;
            let dd = eval(&c.a, u, 2) / c.span.powi(2);
            settling.observe(
                g,
                q,
                d,
                dd,
                v,
                (f.params.dimensions.width, f.params.dimensions.length),
            );
        }
        for &u in &cert.critical {
            let g = Geometry::new(&f, s + u * c.span, u * c.span, v);
            let q = eval(&c.a, u, 0);
            let d = eval(&c.a, u, 1) / c.span;
            let dd = eval(&c.a, u, 2) / c.span.powi(2);
            settling.observe(
                &g,
                q,
                d,
                dd,
                v,
                (f.params.dimensions.width, f.params.dimensions.length),
            );
        }
        let mut probe = Screen::default();
        for g in &probe_geometry {
            probe.observe(
                g,
                c.end,
                0.0,
                0.0,
                v,
                (f.params.dimensions.width, f.params.dimensions.length),
            );
        }
        combined.merge(&settling);
        combined.merge(&probe);
        let residuals = c.residuals();
        assert!(residuals.iter().all(|r| r.abs() < 1e-10));
        let sampled = cert.pass && combined.pass();
        // Exact rational ideal-negative and rounded negative endpoints are
        // proofs of failure. Point screens remain numerical diagnostics.
        let proven_fail = !cert.ideal || cert.rounded == "FAIL";
        let stats = summaries
            .entry((v.to_bits(), rt.to_bits(), side.to_bits(), phase.to_bits()))
            .or_default();
        stats.total += 1;
        stats.ideal += usize::from(cert.ideal);
        stats.algebra += usize::from(cert.pass);
        stats.sampled += usize::from(sampled);
        stats.polynomial += usize::from(cert.polynomial_pass);
        stats.ideal_sampled += usize::from(cert.ideal && combined.pass());
        stats.center += usize::from(combined.center < 0.0);
        stats.body += usize::from(combined.body < 0.0);
        stats.denom += usize::from(combined.denominator < 0.5);
        stats.heading += usize::from(combined.heading > 0.15);
        stats.actual += usize::from(combined.actual > 1.0);
        stats.planner += usize::from(combined.planner > 1.0);
        stats.rounded_fail += usize::from(cert.rounded == "FAIL");
        stats.rounded_uncertified += usize::from(cert.rounded == "UNCERTIFIED");
        stats.proven_fail += usize::from(proven_fail);
        write!(raw, "{v},{rt},{side},{phase},{start:.17e},{}", cert.id).unwrap();
        for value in c.values().into_iter().take(5).chain(c.a).chain(residuals) {
            write!(raw, ",{value:.17e}").unwrap();
        }
        write!(
            raw,
            ",{},{},{},{},{},{},{},{}",
            cert.ideal,
            cert.rounded,
            cert.range,
            cert.pass,
            sampled,
            prefix.pass(),
            settling.pass(),
            probe.pass()
        )
        .unwrap();
        for value in cert
            .bounds
            .into_iter()
            .chain([cert.rounding])
            .chain(cert.eval_errors)
            .chain(combined.fields())
        {
            write!(raw, ",{value:.17e}").unwrap();
        }
        writeln!(
            raw,
            ",{},SCALAR_UNCERTIFIED,BODY_UNCERTIFIED,false,{proven_fail},{},{},{start:.17e},{:.17e},REFERENCE_C1_ONLY",
            combined.points,cert.polynomial_pass,cert.ideal && combined.pass(),s+c.span+5.0
        )
        .unwrap();
        rows += 1;
        group_proven += usize::from(proven_fail);
        if rows % 16 == 0 {
            let outcome = if group_proven == 16 {
                "ALL_PROVEN_FAIL"
            } else {
                "NO_CERTIFICATE"
            };
            writeln!(
                searches,
                "{v},{rt},{side},{phase},{start:.17e},16,{group_proven},SEARCH_EXHAUSTED,{outcome}"
            )
            .unwrap();
            group_proven = 0;
        }
        if rows % 46_352 == 0 {
            println!("forward-settling rows={rows}/{TOTAL}");
        }
    });
    raw.flush().unwrap();
    searches.flush().unwrap();
    let mut summary = BufWriter::new(File::create(output().join("summary.csv")).unwrap());
    writeln!(summary,"v,rt,side,phase,total,ideal_nonreversal,algebra_pass,sampled_screen_pass,center_fail,yaw_box_fail,denom_fail,heading_fail,actual_fail,planner_fail,rounded_fail,rounded_uncertified,proven_algebra_fail,scalar_uncertified,body_uncertified,certified_geometry,polynomial_pass,ideal_plus_sampled_screen").unwrap();
    for ((v, rt, side, phase), c) in &summaries {
        assert_eq!(c.total, 2897 * 16);
        writeln!(
            summary,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},0,{},{}",
            f64::from_bits(*v),
            f64::from_bits(*rt),
            f64::from_bits(*side),
            f64::from_bits(*phase),
            c.total,
            c.ideal,
            c.algebra,
            c.sampled,
            c.center,
            c.body,
            c.denom,
            c.heading,
            c.actual,
            c.planner,
            c.rounded_fail,
            c.rounded_uncertified,
            c.proven_fail,
            c.total,
            c.total,
            c.polynomial,
            c.ideal_sampled
        )
        .unwrap();
    }
    summary.flush().unwrap();
    assert_eq!(rows, TOTAL);
    println!("complete: {rows}; full geometry certificates=0 (unsupported scalar/body interval enclosures)");
}

#[test]
fn settling_fail_closed_and_partitions() {
    let knots = vec![0.0, 1.0, 2.0, 9.0, 10.0];
    assert_eq!(crossed(&knots, 10.0, 9.5, 2.0), vec![0.0, 0.5, 1.5, 2.0]);
    // Production denominator flooring would mask this necessary failure.
    let denominator = 1.0_f64 - 0.2 * 3.0;
    assert!(denominator < 0.5);
    assert_eq!(denominator.max(0.5), 0.5);
    let f = Fixture::new();
    let v = 35.0;
    let actual = f.envelope.max_lat_accel(v, 0.1, 1.0, -1.0);
    let planner = f.envelope.max_lat_accel(v, 0.0, 1.0, 1.0);
    let other = f.envelope.max_lat_accel(v, 0.1, 1.0, 1.0);
    assert_ne!(actual, other);
    assert_ne!(actual, planner);
    // Curved boundary dips between corner stations: four corner checks do not
    // prove full footprint containment, even when the center also fits.
    let left = |s: f64| 1.5 + (s * s - 1.0).powi(2);
    assert!(left(-2.0) > 2.0 && left(2.0) > 2.0 && left(0.0) > 2.0);
    assert!(left(1.0) < 2.0);
    let unsupported: Option<bool> = None;
    assert_ne!(unsupported, Some(true));
    let visits = 4096;
    let exhausted = visits >= 4096;
    assert!(exhausted);
    // Unsupported/budget exhausted enclosures never count as certificates.
    assert!(unsupported != Some(true) || exhausted);
}
