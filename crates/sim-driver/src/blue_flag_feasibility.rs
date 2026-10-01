//! Test-only B2 geometry census. Reads production geometry and transition math.
use crate::planner::{offset_transition_length, OffsetPath};
use sim_line::{Corridor, PerformanceEnvelope, Trajectory};
use sim_track::{load_track, Track};
use sim_vehicle::VehicleParams;
use std::fmt::Write as _;
use std::path::PathBuf;

pub(super) fn points(track: &Track, trajectory: &Trajectory) -> Vec<f64> {
    let length = track.length();
    let count = Trajectory::station_count_for_test(track, 2.0);
    assert_eq!(trajectory.length(), length);
    let mut points: Vec<_> = (0..count)
        .map(|i| i as f64 * length / count as f64)
        .collect();
    points.extend((0..(length / 5.0).ceil() as usize).map(|i| i as f64 * 5.0));
    points.sort_by(f64::total_cmp);
    points.dedup();
    points
}

pub(super) fn offsets(start: f64, span: f64, stations: &[f64], length: f64) -> Vec<f64> {
    let mut offsets = vec![0.0, span];
    offsets.extend((0..(span / 5.0).ceil() as usize).map(|i| i as f64 * 5.0));
    for &s in stations {
        let d = (s - start).rem_euclid(length);
        if d <= span {
            offsets.push(d);
        }
    }
    for u in [
        0.5,
        (3.0 - 3.0_f64.sqrt()) / 6.0,
        (3.0 + 3.0_f64.sqrt()) / 6.0,
    ] {
        offsets.push(u * span);
    }
    offsets.sort_by(f64::total_cmp);
    offsets.dedup();
    offsets
}

#[derive(Default)]
struct Stats {
    total: usize,
    pass: usize,
    bounds: usize,
    denominator: usize,
    heading: usize,
    envelope: usize,
    headroom: f64,
    denom: f64,
    heading_max: f64,
    util: f64,
    max_window: f64,
}

// Normalized quintic coefficients from arbitrary C2 initial and constant end.
fn hold_coefficients(y: f64, d: f64, dd: f64, span: f64) -> [f64; 6] {
    let b = d * span;
    let c = 0.5 * dd * span * span;
    [y, b, c, -6.0 * b - 3.0 * c, 8.0 * b + 3.0 * c, -3.0 * b - c]
}
pub(super) fn eval(a: &[f64; 6], u: f64, order: usize) -> f64 {
    let mut out = 0.0;
    for (i, &coefficient) in a.iter().enumerate().skip(order) {
        let factor = (0..order).fold(1.0, |f, j| f * (i - j) as f64);
        out += coefficient * factor * u.powi((i - order) as i32);
    }
    out
}

#[test]
#[ignore = "read-only preregistered B2 geometry/algebra census; writes local evidence"]
fn blue_flag_b2_feasibility_census() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let track = load_track(root.join("assets/tracks/aoyama_ring.track.json")).unwrap();
    let params = VehicleParams::from_json_str(include_str!(
        "../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .unwrap();
    let corridor = Corridor::from_track(&track, 2.0, params.dimensions.width / 2.0, 0.15);
    let trajectory = Trajectory::reference(&corridor, &track, 2.0);
    let envelope = PerformanceEnvelope::from_params(&params);
    let stations = points(&track, &trajectory);
    let displacement = params.dimensions.width + 1.0;
    let margin = params.dimensions.width / 2.0 + 1.0;
    let mut summary=format!("length_m={:.12}\nstarts={}\nwidth_m={}\ndisplacement_m={}\nhold_m=0 (optimistic lower bound)\n",track.length(),stations.len(),params.dimensions.width,displacement);
    summary.push_str("v,rt,side,l_out,l_return,span,total,sampled_survivors,bounds_fail,denom_fail,heading_fail,envelope_fail,min_headroom,min_denom,max_heading,max_envelope_ratio,longest_sampled_start_window_m\n");
    let mut raw =
        String::from("v,rt,side,start_s,headroom,denom,heading,envelope_ratio,sampled_survivor\n");
    let mut handovers=String::from("v,rt,side,phase,span,c2_residual,max_offset_excursion,min_slope,max_slope,max_abs_second_derivative\n");
    for v in [20.0_f64, 35.0, 50.0] {
        for rt in [0.15, 0.20, 0.35] {
            for side in [-1.0, 1.0] {
                let target = side * displacement;
                let l = offset_transition_length(target, v, rt, &envelope);
                assert!(l.is_finite() && l > 0.0 && 2.0 * l < track.length() / 2.0);
                let mut stats = Stats {
                    headroom: f64::INFINITY,
                    denom: f64::INFINITY,
                    ..Stats::default()
                };
                let mut survivors = Vec::new();
                for &start in &stations {
                    let mut headroom = f64::INFINITY;
                    let mut denom = f64::INFINITY;
                    let mut heading = 0.0_f64;
                    let mut util = 0.0_f64;
                    for (phase_start, from, to) in
                        [(start, 0.0, target), (track.wrap_s(start + l), target, 0.0)]
                    {
                        let path = OffsetPath {
                            start_s: phase_start,
                            start_offset: from,
                            target: to,
                            l_trans: l,
                        };
                        for distance in offsets(phase_start, l, &stations, track.length()) {
                            let s = track.wrap_s(phase_start + distance);
                            let offset = path.dt(&track, s);
                            let (right, left) = corridor.limit_bounds(s);
                            let t = trajectory.t_at(s) + offset;
                            headroom = headroom.min((t - right - margin).min(left - margin - t));
                            let k = trajectory.curvature_at(s);
                            let den = 1.0 - k * offset;
                            denom = denom.min(den);
                            let h = trajectory.heading_offset_at(s);
                            heading =
                                heading.max(((h.tan() + path.dt1(&track, s)).atan() - h).abs());
                            let kp = path.kappa_path(&track, &trajectory, s);
                            let bank = track.frame_at(s).banking;
                            let available = envelope.max_lat_accel(v, bank, 1.0, kp.signum());
                            util = util.max(kp.abs() * v * v / (0.95 * available));
                        }
                    }
                    assert!([headroom, denom, heading, util]
                        .iter()
                        .all(|x| x.is_finite()));
                    let pass = headroom >= 0.0 && denom >= 0.5 && heading <= 0.15 && util <= 1.0;
                    stats.total += 1;
                    stats.pass += usize::from(pass);
                    stats.bounds += usize::from(headroom < 0.0);
                    stats.denominator += usize::from(denom < 0.5);
                    stats.heading += usize::from(heading > 0.15);
                    stats.envelope += usize::from(util > 1.0);
                    stats.headroom = stats.headroom.min(headroom);
                    stats.denom = stats.denom.min(denom);
                    stats.heading_max = stats.heading_max.max(heading);
                    stats.util = stats.util.max(util);
                    survivors.push(pass);
                    writeln!(raw,"{v},{rt},{side},{start:.12},{headroom:.12},{denom:.12},{heading:.12},{util:.12},{pass}").unwrap();
                }
                // Count sampled consecutive starts cyclically, retaining real spacing.
                let mut run = 0.0_f64;
                for i in 0..2 * stations.len() {
                    let j = i % stations.len();
                    if survivors[j] && survivors[(j + 1) % stations.len()] {
                        let next = (j + 1) % stations.len();
                        let gap = (stations[next] - stations[j]).rem_euclid(track.length());
                        run = (run + gap).min(track.length());
                        stats.max_window = stats.max_window.max(run);
                    } else {
                        run = 0.0;
                    }
                }
                writeln!(summary,"{v},{rt},{side},{l:.12},{l:.12},{:.12},{},{},{},{},{},{},{:.12},{:.12},{:.12},{:.12},{:.12}",2.0*l,stats.total,stats.pass,stats.bounds,stats.denominator,stats.heading,stats.envelope,stats.headroom,stats.denom,stats.heading_max,stats.util,stats.max_window).unwrap();
                for phase in [0.25, 0.50, 0.75] {
                    let path = OffsetPath {
                        start_s: 0.0,
                        start_offset: 0.0,
                        target,
                        l_trans: l,
                    };
                    let s = phase * l;
                    let y = path.dt(&track, s);
                    let d = path.dt1(&track, s);
                    let dd = path.dt2(&track, s);
                    let a = hold_coefficients(y, d, dd, l);
                    let residual = (eval(&a, 0.0, 0) - y)
                        .abs()
                        .max((eval(&a, 0.0, 1) / l - d).abs())
                        .max((eval(&a, 0.0, 2) / (l * l) - dd).abs())
                        .max((eval(&a, 1.0, 0) - y).abs())
                        .max((eval(&a, 1.0, 1) / l).abs())
                        .max((eval(&a, 1.0, 2) / (l * l)).abs());
                    let mut excursion = 0.0_f64;
                    let mut min_slope = f64::INFINITY;
                    let mut max_slope = f64::NEG_INFINITY;
                    let mut second = 0.0_f64;
                    for i in 0..=1000 {
                        let u = i as f64 / 1000.0;
                        excursion = excursion.max((eval(&a, u, 0) - y).abs());
                        let slope = eval(&a, u, 1) / l;
                        min_slope = min_slope.min(slope);
                        max_slope = max_slope.max(slope);
                        second = second.max((eval(&a, u, 2) / (l * l)).abs());
                    }
                    assert!(
                        residual < 1e-10 && excursion > 0.0 && min_slope < 0.0 && max_slope > 0.0
                    );
                    writeln!(handovers,"{v},{rt},{side},{phase},{l:.12},{residual:.12e},{excursion:.12},{min_slope:.12},{max_slope:.12},{second:.12}").unwrap();
                }
            }
        }
    }
    let output = root.join("target/blue-flag-b2-feasibility");
    std::fs::create_dir_all(&output).unwrap();
    std::fs::write(output.join("summary.txt"), &summary).unwrap();
    std::fs::write(output.join("raw.csv"), raw).unwrap();
    std::fs::write(output.join("handover.csv"), handovers).unwrap();
    println!("{summary}");
}
