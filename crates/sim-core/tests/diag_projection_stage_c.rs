//! Read-only diagnostic of the Stage C projection / lap-crossing / limits monitors.
//!
//! Flag-free replica of the Stage C configuration (24 cars, standard grid, 60 sim minutes,
//! Aoyama, `identity::abilities()`, no blue flag authority wired). Uses only World/Track APIs
//! that exist at `cbb8e38` too, so the same file can run on that commit. Output goes to
//! `$DIAG_OUT` (default `target/diag-projection.txt`). `DIAG_TICKS` overrides the length.
//! Run: `cargo test --release -p sim-core --test diag_projection_stage_c -- --ignored --nocapture`.

#![allow(
    clippy::needless_range_loop,
    clippy::useless_vec,
    clippy::type_complexity,
    clippy::neg_cmp_op_on_partial_ord,
    clippy::unnecessary_map_or
)] // read-only diagnostic harness; style lints are not worth restructuring it

#[path = "blue_flag_stage_c/identity.rs"]
#[allow(dead_code)]
mod id;

use sim_core::{
    DriverModel, LapCrossing, RacingLine, Track, TrackCoord, VehicleEntry, VehicleId, World,
    STATIONARY_HOLD,
};
use sim_math::{Rng, Vec3};
use sim_race::{build_grid, CarSnapshot, GridSpec, RaceConfig, RaceControl, RaceState};
use sim_track::{detect_lap_crossing, load_track};
use sim_vehicle::{VehicleParams, WheelIndex};
use std::fmt::Write as _;
use std::path::PathBuf;

const N: usize = id::CARS;
const BIN_M: f64 = 50.0;

fn params() -> VehicleParams {
    VehicleParams::from_json_str(include_str!(
        "../../../assets/vehicles/gt_proto_a.spec.json"
    ))
    .expect("gt_proto_a loads")
}

fn build_world() -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut world = World::new(track);
    let line = RacingLine::generate(world.track(), &params(), RacingLine::DEFAULT_STEP_M);
    world.attach_racing_line(line);
    let coords = {
        let track = world.track();
        let line = world.racing_line().unwrap();
        let corridor = line.corridor();
        let trajectory = line.trajectory();
        let p = params();
        let spec = GridSpec {
            n: N,
            car_length: p.dimensions.length,
            car_width: p.dimensions.width,
            d_lat: id::D_LAT_M,
            start_finish_s: track.start_finish_s(),
        };
        build_grid(
            track,
            spec,
            |s| trajectory.t_at(s),
            |s| corridor.white_bounds(s),
        )
        .expect("grid fits")
    };
    let models: Vec<DriverModel> = id::abilities();
    let race = Rng::from_seed(id::RACE_SEED);
    for (i, coord) in coords.iter().enumerate() {
        let vid = VehicleId(i);
        let rng = sim_core::rng::driver_rng(&race, vid);
        world
            .spawn_with_driver(params(), coord.s, coord.t, models[i], rng)
            .unwrap();
    }
    world
}

fn rc_config() -> RaceConfig {
    RaceConfig {
        sim_dt: sim_core::SIM_DT,
        countdown_ticks: id::COUNTDOWN_TICKS,
        total_laps: id::TOTAL_LAPS,
        retire_stall_ticks: id::RETIRE_STALL_TICKS,
        retire_stall_ds: id::RETIRE_STALL_DS_M,
    }
}

/// g(s) of the frame-table projection used by `world_to_track`.
fn g_at(track: &Track, s: f64, p: Vec3) -> f64 {
    let f = track.frame_at(s);
    (f.position - p).dot(f.tangent)
}

/// Continue the `world_to_track` correction loop from `s` (same update, step clamp 4 m).
/// Returns (steps needed to reach |g|<=1e-9 or None within `max`, g sequence).
fn continue_iter(track: &Track, mut s: f64, p: Vec3, max: usize) -> (Option<usize>, Vec<f64>) {
    let mut seq = Vec::new();
    for k in 0..=max {
        let g = g_at(track, s, p);
        seq.push(g);
        if g.abs() <= 1.0e-9 {
            return (Some(k), seq);
        }
        s = track.wrap_s(s + (-g).clamp(-4.0, 4.0));
    }
    (None, seq)
}

/// Brute-force nearest point of the frame table around `s0`: (s*, t*, dist).
fn dense_nearest(track: &Track, s0: f64, p: Vec3, half: f64) -> (f64, f64, f64) {
    let mut best = (f64::INFINITY, s0);
    let mut s = s0 - half;
    while s <= s0 + half {
        let f = track.frame_at(s);
        let d2 = (f.position - p).length_squared();
        if d2 < best.0 {
            best = (d2, s);
        }
        s += 0.02;
    }
    let c = best.1;
    let mut best2 = best;
    let mut s = c - 0.03;
    while s <= c + 0.03 {
        let f = track.frame_at(s);
        let d2 = (f.position - p).length_squared();
        if d2 < best2.0 {
            best2 = (d2, s);
        }
        s += 0.001;
    }
    let f = track.frame_at(best2.1);
    let t = (p - f.position).dot(f.lateral);
    (track.wrap_s(best2.1), t, best2.0.sqrt())
}

fn limit_depth(track: &Track, c: TrackCoord) -> f64 {
    let sign = if c.t >= 0.0 { 1.0 } else { -1.0 };
    let inside = |a: f64| track.is_within_limits(TrackCoord::new(c.s, sign * a));
    let a0 = c.t.abs();
    let (mut lo, mut hi);
    if inside(a0) {
        return 0.0;
    }
    lo = 0.0;
    hi = a0;
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if inside(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo - a0 // negative: how far outside the limit
}

#[derive(Default)]
struct Hist {
    b: [u64; 8],
}
impl Hist {
    // buckets of |g|: <=1e-9 conv, <1e-8,1e-7,1e-6,1e-5,1e-4,1e-3,>=1e-3
    fn add(&mut self, g: f64) {
        let a = g.abs();
        let i = if a <= 1e-9 {
            0
        } else if a < 1e-8 {
            1
        } else if a < 1e-7 {
            2
        } else if a < 1e-6 {
            3
        } else if a < 1e-5 {
            4
        } else if a < 1e-4 {
            5
        } else if a < 1e-3 {
            6
        } else {
            7
        };
        self.b[i] += 1;
    }
    fn show(&self) -> String {
        format!(
            "conv={} <1e-8:{} <1e-7:{} <1e-6:{} <1e-5:{} <1e-4:{} <1e-3:{} >=1e-3:{}",
            self.b[0], self.b[1], self.b[2], self.b[3], self.b[4], self.b[5], self.b[6], self.b[7]
        )
    }
}

struct Diag {
    nbins: usize,
    // projection (sim-tick level, as Stage C monitors)
    checked: u64,
    ref_nc: u64,
    wheel_nc: u64,
    wheel_out: u64,
    ref_hist: Hist,
    wheel_hist: Hist,
    nc_by_bin: Vec<u64>,
    out_by_bin: Vec<u64>,
    nc_sinside: u64, // nc where kappa*t > 0 (inner side)
    nc_total_cls: u64,
    nc_converge_after: [u64; 6], // extra steps needed: <=2,<=5,<=10,<=20,<=100, never
    nc_rate_pairs: Vec<(f64, f64)>, // (observed |g1/g0|, predicted kappa*t)
    nc_worst: Vec<(f64, u64, usize, f64, f64, f64, Vec<f64>)>, // |g|, tick, car, s, t, kappa, trace
    nc_samples: Vec<(u64, usize, f64, f64, f64, Vec<f64>)>,
    ref_nc_samples: Vec<String>,
    // out of limits
    out_depth_hist: [u64; 6],
    out_nc_overlap: u64,
    out_artifact: u64, // |t - t*| > 0.05 or limit status differs for dense nearest
    out_status_differs: u64,
    out_max_dt: f64,
    out_ex: Vec<String>,
    out_by_car: Vec<u64>,
    out_runs: u64,
    out_max_depth: f64,
    out_all4: u64,
    // suspects (physics tick level)
    prev_s: Vec<f64>,
    prev_pos: Vec<Vec3>,
    prev_valid: bool,
    suspects: Vec<String>,
    suspect_n: u64,
    suspect_seam: u64,
    suspect_by_bin: Vec<u64>,
    suspect_proj_jump: u64,
    suspect_fullscan_agree: u64,
    suspect_disp_big: u64,
    // laps (independent)
    ref_s: Vec<f64>,
    ref_laps: Vec<u32>,
    // per-car breakdown
    nc_by_car: Vec<u64>,
    nc_big_by_car: Vec<u64>,
    ref_nc_by_car: Vec<u64>,
    ref_nc_big_by_car: Vec<u64>,
    suspect_by_car: Vec<u64>,
    out_first_last: Vec<(u64, u64)>,
    trace: Vec<String>,
    // digest
    hash: u64,
}

fn fnv(h: &mut u64, v: u64) {
    for b in v.to_le_bytes() {
        *h = (*h ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
}

impl Diag {
    fn new(length: f64) -> Diag {
        let nbins = (length / BIN_M).ceil() as usize + 1;
        Diag {
            nbins,
            checked: 0,
            ref_nc: 0,
            wheel_nc: 0,
            wheel_out: 0,
            ref_hist: Hist::default(),
            wheel_hist: Hist::default(),
            nc_by_bin: vec![0; nbins],
            out_by_bin: vec![0; nbins],
            nc_sinside: 0,
            nc_total_cls: 0,
            nc_converge_after: [0; 6],
            nc_rate_pairs: Vec::new(),
            nc_worst: Vec::new(),
            nc_samples: Vec::new(),
            ref_nc_samples: Vec::new(),
            out_depth_hist: [0; 6],
            out_nc_overlap: 0,
            out_artifact: 0,
            out_status_differs: 0,
            out_max_dt: 0.0,
            out_ex: Vec::new(),
            out_by_car: vec![0; N],
            out_runs: 0,
            out_max_depth: 0.0,
            out_all4: 0,
            prev_s: vec![0.0; N],
            prev_pos: vec![Vec3::ZERO; N],
            prev_valid: false,
            suspects: Vec::new(),
            suspect_n: 0,
            suspect_seam: 0,
            suspect_by_bin: vec![0; nbins],
            suspect_proj_jump: 0,
            suspect_fullscan_agree: 0,
            suspect_disp_big: 0,
            ref_s: vec![0.0; N],
            ref_laps: vec![0; N],
            nc_by_car: vec![0; N],
            nc_big_by_car: vec![0; N],
            ref_nc_by_car: vec![0; N],
            ref_nc_big_by_car: vec![0; N],
            suspect_by_car: vec![0; N],
            out_first_last: vec![(u64::MAX, 0); N],
            trace: Vec::new(),
            hash: 0xcbf29ce484222325,
        }
    }

    fn bin(&self, s: f64) -> usize {
        ((s / BIN_M) as usize).min(self.nbins - 1)
    }

    fn physics_tick(&mut self, ptick: u64, track: &Track, cars: &[VehicleEntry]) {
        // suspects: last_crossing / coord reflect the previous physics tick.
        if self.prev_valid {
            for (i, e) in cars.iter().enumerate() {
                if e.last_crossing == LapCrossing::Suspect {
                    self.suspect_n += 1;
                    self.suspect_by_car[i] += 1;
                    let st = e.vehicle.state();
                    let p = st.position;
                    let ps = self.prev_s[i];
                    let ns = e.coord.s;
                    let delta = track.signed_delta_s(ps, ns);
                    let disp = (p - self.prev_pos[i]).length();
                    let full = track.world_to_track(p, None);
                    let agree = track.signed_delta_s(full.s, ns).abs() < 0.5;
                    let prev_at_prev_pos = track.world_to_track(self.prev_pos[i], None);
                    let sf = track.start_finish_s();
                    let rel_a = track.signed_delta_s(sf, ps);
                    let rel_b = track.signed_delta_s(sf, ns);
                    let seam = rel_a.signum() != rel_b.signum() && rel_a.abs() < 60.0;
                    if seam {
                        self.suspect_seam += 1;
                    }
                    if disp < 2.0 {
                        self.suspect_proj_jump += 1;
                    } else {
                        self.suspect_disp_big += 1;
                    }
                    if agree {
                        self.suspect_fullscan_agree += 1;
                    }
                    let b = self.bin(ps);
                    self.suspect_by_bin[b] += 1;
                    if self.suspects.len() < 40 {
                        let (g, ok) = {
                            let g = g_at(track, ns, p);
                            (g, g.abs() <= 1e-9)
                        };
                        self.suspects.push(format!(
                            "ptick {} car {} laps {} prev_s {:.3} new_s {:.3} delta {:.3} disp {:.3} v {:.1} t {:.2} \
                             fullscan_s {:.3} (prev_pos_fullscan_s {:.3}) g_new {:.2e} conv {} seam {}",
                            ptick - 1, i, e.laps_completed, ps, ns, delta, disp,
                            st.forward_speed(), e.coord.t, full.s, prev_at_prev_pos.s, g, ok, seam
                        ));
                    }
                }
            }
        }
        for (i, e) in cars.iter().enumerate() {
            self.prev_s[i] = e.coord.s;
            self.prev_pos[i] = e.vehicle.state().position;
        }
        self.prev_valid = true;
    }

    fn sim_tick_monitors(&mut self, tick: u64, track: &Track, cars: &[VehicleEntry]) {
        for (i, e) in cars.iter().enumerate() {
            let st = e.vehicle.state();
            self.checked += 1;
            let tf: u64 = std::env::var("DIAG_TRACE_FROM")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(u64::MAX);
            let tt: u64 = std::env::var("DIAG_TRACE_TO")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            if i == 5 && tick >= tf && tick <= tt {
                let mut near = (f64::INFINITY, 99usize);
                for (j, o) in cars.iter().enumerate() {
                    if j != i {
                        let d = (o.vehicle.state().position - st.position).length();
                        if d < near.0 {
                            near = (d, j);
                        }
                    }
                }
                self.trace.push(format!("tick {tick} s={:.2} t={:.2} v={:.2} yaw={:.3} yawrate={:.3} vel_lat={:.2} nearest_car={} d={:.1}", e.coord.s, e.coord.t, st.forward_speed(), st.yaw(), st.angular_velocity.y, st.velocity.dot(track.frame_at(e.coord.s).lateral), near.1, near.0));
            }
            // reference
            let c = track.world_to_track(st.position, Some(e.coord.s));
            let g = g_at(track, c.s, st.position);
            self.ref_hist.add(g);
            if !(g.abs() <= 1e-9) {
                self.ref_nc += 1;
                self.ref_nc_by_car[i] += 1;
                if g.abs() >= 1e-3 {
                    self.ref_nc_big_by_car[i] += 1;
                }
                if self.ref_nc_samples.len() < 8 {
                    let (n, seq) = continue_iter(track, c.s, st.position, 40);
                    self.ref_nc_samples.push(format!(
                        "tick {tick} car {i} s={:.2} t={:.2} v={:.1} kappa={:.4} |g|={:.2e} extra_steps={:?} seq[..6]={:?}",
                        c.s, c.t, st.forward_speed(), track.frame_at(c.s).curvature, g.abs(), n,
                        seq.iter().take(6).map(|x| format!("{x:.2e}")).collect::<Vec<_>>()
                    ));
                }
            }
            let params = e.vehicle.params();
            let mut out_cnt = 0;
            for w in WheelIndex::ALL {
                let (center, _) = e.vehicle.wheel_world_transform(w);
                let contact = center - st.up() * params.tyre_radius(w);
                let coord = track.world_to_track(contact, Some(e.coord.s));
                let g = g_at(track, coord.s, contact);
                self.wheel_hist.add(g);
                let nc = !(g.abs() <= 1e-9);
                let b = self.bin(coord.s);
                if nc {
                    self.wheel_nc += 1;
                    self.nc_by_car[i] += 1;
                    if g.abs() >= 1e-3 {
                        self.nc_big_by_car[i] += 1;
                    }
                    self.nc_by_bin[b] += 1;
                    let kappa = track.frame_at(coord.s).curvature;
                    let kt = kappa * coord.t;
                    self.nc_total_cls += 1;
                    if kt > 0.0 {
                        self.nc_sinside += 1;
                    }
                    let (n, seq) = continue_iter(track, coord.s, contact, 300);
                    let idx = match n {
                        Some(k) if k <= 2 => 0,
                        Some(k) if k <= 5 => 1,
                        Some(k) if k <= 10 => 2,
                        Some(k) if k <= 20 => 3,
                        Some(k) if k <= 100 => 4,
                        _ => 5,
                    };
                    self.nc_converge_after[idx] += 1;
                    if seq.len() >= 3 && seq[0].abs() > 0.0 && self.nc_rate_pairs.len() < 20000 {
                        self.nc_rate_pairs
                            .push((seq[2].abs() / seq[1].abs().max(1e-300), kt));
                    }
                    if self.nc_samples.len() < 10 && (tick % 997 == 0 || self.nc_samples.len() < 3)
                    {
                        self.nc_samples
                            .push((tick, i, coord.s, coord.t, kappa, seq.clone()));
                    }
                    // worst
                    let worse = self.nc_worst.last().map_or(true, |x| g.abs() > x.0)
                        || self.nc_worst.len() < 5;
                    if worse {
                        self.nc_worst
                            .push((g.abs(), tick, i, coord.s, coord.t, kappa, seq));
                        self.nc_worst.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
                        self.nc_worst.truncate(5);
                    }
                }
                if !track.is_within_limits(coord) {
                    self.wheel_out += 1;
                    out_cnt += 1;
                    self.out_by_bin[b] += 1;
                    self.out_by_car[i] += 1;
                    let fl = &mut self.out_first_last[i];
                    fl.0 = fl.0.min(tick);
                    fl.1 = fl.1.max(tick);
                    if nc {
                        self.out_nc_overlap += 1;
                    }
                    let depth = limit_depth(track, coord);
                    self.out_max_depth = self.out_max_depth.min(depth);
                    let ai = match -depth {
                        d if d < 0.02 => 0,
                        d if d < 0.1 => 1,
                        d if d < 0.3 => 2,
                        d if d < 0.6 => 3,
                        d if d < 1.0 => 4,
                        _ => 5,
                    };
                    self.out_depth_hist[ai] += 1;
                    // projection artefact check: dense nearest point
                    let (ss, tt, dist) = dense_nearest(track, coord.s, contact, 4.0);
                    let dt = (tt - coord.t).abs();
                    self.out_max_dt = self.out_max_dt.max(dt);
                    let within2 = track.is_within_limits(TrackCoord::new(ss, tt));
                    if dt > 0.02 {
                        self.out_artifact += 1;
                    }
                    if within2 {
                        self.out_status_differs += 1;
                    }
                    if self.out_ex.len() < 12
                        && (self.wheel_out % 1500 == 1 || self.out_ex.len() < 3)
                    {
                        self.out_ex.push(format!(
                            "tick {tick} car {i} wheel {w:?} s={:.1} t={:.3} depth={:.3} v={:.1} surface={:?} | dense s*={:.3} t*={:.3} dist={:.3} within*={}",
                            coord.s, coord.t, depth, st.forward_speed(), track.surface_at(coord), ss, tt, dist, within2
                        ));
                    }
                }
            }
            if out_cnt == 4 {
                self.out_all4 += 1;
            }
            // digest
            fnv(&mut self.hash, st.position.x.to_bits());
            fnv(&mut self.hash, st.position.y.to_bits());
            fnv(&mut self.hash, st.position.z.to_bits());
        }
    }

    fn ref_laps_update(&mut self, track: &Track, cars: &[VehicleEntry]) {
        for (i, e) in cars.iter().enumerate() {
            let full = track.world_to_track(e.vehicle.state().position, None);
            let prev = self.ref_s[i];
            if detect_lap_crossing(track, prev, full.s, 20.0) == LapCrossing::Forward {
                self.ref_laps[i] += 1;
            }
            self.ref_s[i] = full.s;
        }
    }
}

#[test]
#[ignore]
fn diag_projection_stage_c() {
    let ticks: u64 = std::env::var("DIAG_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(id::DURATION_SIM_TICKS);
    let out_path =
        std::env::var("DIAG_OUT").unwrap_or_else(|_| "target/diag-projection.txt".into());
    let mut world = build_world();
    let models = id::abilities();
    let reaction: Vec<f64> = models.iter().map(|m| m.reaction_time).collect();
    let mut rc = RaceControl::new(&reaction, rc_config());
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    let length = world.track().length();
    let mut d = Diag::new(length);
    for (i, e) in world.vehicles().iter().enumerate() {
        d.ref_s[i] = e.coord.s;
    }
    let mut out = String::new();
    let mut ptick_counter: u64 = 0;
    let mut mismatched_rank = 0u64;
    let t0 = std::time::Instant::now();

    for _ in 0..ticks {
        let tick = world.sim_tick();
        let snaps: Vec<CarSnapshot> = world
            .vehicles()
            .iter()
            .map(|e| CarSnapshot {
                laps: e.laps_completed,
                s: e.coord.s,
            })
            .collect();
        rc.update(tick, &snaps);
        let any_held = (0..N).any(|i| rc.is_held(i));
        // monitors at sim tick level (state at the end of the previous sim tick)
        d.sim_tick_monitors(tick, world.track(), world.vehicles());
        d.ref_laps_update(world.track(), world.vehicles());
        // rank comparison: classification (laps, s) of the world vs reference laps/s ordering
        if tick % 60 == 0 {
            let mut a: Vec<usize> = (0..N).collect();
            a.sort_by(|&x, &y| {
                let (ex, ey) = (&world.vehicles()[x], &world.vehicles()[y]);
                ey.laps_completed
                    .cmp(&ex.laps_completed)
                    .then(ey.coord.s.partial_cmp(&ex.coord.s).unwrap())
            });
            let mut b: Vec<usize> = (0..N).collect();
            b.sort_by(|&x, &y| {
                d.ref_laps[y]
                    .cmp(&d.ref_laps[x])
                    .then(d.ref_s[y].partial_cmp(&d.ref_s[x]).unwrap())
            });
            if a != b {
                mismatched_rank += 1;
            }
        }
        if any_held {
            let overrides: Vec<Option<sim_core::ControlInput>> = (0..N)
                .map(|i| rc.is_held(i).then_some(STATIONARY_HOLD))
                .collect();
            world.step_sim_tick_with_overrides(&overrides);
            // physics tick bookkeeping (no observer available): approximate
            d.physics_tick(ptick_counter, world.track(), world.vehicles());
            ptick_counter += 4;
        } else {
            let mut pt = ptick_counter;
            world.step_sim_tick_observed(|_, track, cars, _| {
                d.physics_tick(pt, track, cars);
                pt += 1;
            });
            ptick_counter = pt;
        }
        if tick % 30000 == 0 {
            writeln!(out, "digest tick {tick}: {:#018x}", d.hash).unwrap();
        }
    }
    writeln!(out, "digest end: {:#018x}", d.hash).unwrap();
    writeln!(
        out,
        "ticks {ticks} wall {:.1}s checked_car_ticks {}",
        t0.elapsed().as_secs_f64(),
        d.checked
    )
    .unwrap();
    writeln!(
        out,
        "laps world {:?}",
        world
            .vehicles()
            .iter()
            .map(|e| e.laps_completed)
            .collect::<Vec<_>>()
    )
    .unwrap();
    writeln!(out, "laps ref   {:?}", d.ref_laps).unwrap();
    writeln!(out, "rank mismatch (world standings vs fullscan-ref standings) at 1 Hz samples: {mismatched_rank}").unwrap();
    writeln!(out, "== Q1 suspects: n={} seam={} disp<2m(proj jump)={} disp>=2m={} fullscan_agree_with_new_s={}", d.suspect_n, d.suspect_seam, d.suspect_proj_jump, d.suspect_disp_big, d.suspect_fullscan_agree).unwrap();
    for s in &d.suspects {
        writeln!(out, "  {s}").unwrap();
    }
    writeln!(
        out,
        "suspect by {BIN_M} m bin (prev_s): {:?}",
        d.suspect_by_bin
            .iter()
            .enumerate()
            .filter(|(_, &n)| n > 0)
            .map(|(b, &n)| (b as f64 * BIN_M, n))
            .collect::<Vec<_>>()
    )
    .unwrap();
    writeln!(out, "== Q2 ref: nc={} hist {}", d.ref_nc, d.ref_hist.show()).unwrap();
    for s in &d.ref_nc_samples {
        writeln!(out, "  {s}").unwrap();
    }
    writeln!(
        out,
        "== Q2 wheel: nc={} hist {}",
        d.wheel_nc,
        d.wheel_hist.show()
    )
    .unwrap();
    writeln!(
        out,
        "  nc inner-side (kappa*t>0): {} / {}",
        d.nc_sinside, d.nc_total_cls
    )
    .unwrap();
    writeln!(out, "  extra steps beyond 8 needed to reach 1e-9: <=2:{} <=5:{} <=10:{} <=20:{} <=100:{} never(300):{}", d.nc_converge_after[0], d.nc_converge_after[1], d.nc_converge_after[2], d.nc_converge_after[3], d.nc_converge_after[4], d.nc_converge_after[5]).unwrap();
    // rate vs kappa*t
    let mut worst_resid: f64 = 0.0;
    let mut n_ok = 0;
    for (r, kt) in &d.nc_rate_pairs {
        if kt.abs() > 1e-3 && *r > 1e-12 {
            worst_resid = worst_resid.max((r - kt.abs()).abs());
            n_ok += 1;
        }
    }
    let mut sample_pairs: Vec<_> = d
        .nc_rate_pairs
        .iter()
        .step_by((d.nc_rate_pairs.len() / 10).max(1))
        .take(10)
        .collect();
    sample_pairs.truncate(10);
    writeln!(out, "  observed contraction |g2/g1| vs predicted |kappa*t| (n={n_ok}, max abs diff {worst_resid:.3}); samples: {:?}", sample_pairs).unwrap();
    for (tick, car, s, t, k, seq) in &d.nc_samples {
        writeln!(out, "  sample tick {tick} car {car} s={s:.2} t={t:.2} kappa={k:.4} kt={:.3} g-seq(from s after 8 its): {:?}", k * t, seq.iter().take(10).map(|x| format!("{x:.2e}")).collect::<Vec<_>>()).unwrap();
    }
    for (g, tick, car, s, t, k, seq) in &d.nc_worst {
        writeln!(out, "  worst |g|={g:.3e} tick {tick} car {car} s={s:.2} t={t:.2} kappa={k:.4} kt={:.3} seq {:?}", k * t, seq.iter().take(8).map(|x| format!("{x:.2e}")).collect::<Vec<_>>()).unwrap();
    }
    writeln!(
        out,
        "  nc by {BIN_M} m bin: {:?}",
        d.nc_by_bin
            .iter()
            .enumerate()
            .filter(|(_, &n)| n > 0)
            .map(|(b, &n)| (b as f64 * BIN_M, n))
            .collect::<Vec<_>>()
    )
    .unwrap();
    writeln!(
        out,
        "== Q3 wheel out of limits: {} car-wheel-ticks; all4 wheels out: {} ; also nc: {}",
        d.wheel_out, d.out_all4, d.out_nc_overlap
    )
    .unwrap();
    writeln!(
        out,
        "  depth outside limit [m]: <0.02:{} <0.1:{} <0.3:{} <0.6:{} <1.0:{} >=1.0:{} max {:.3}",
        d.out_depth_hist[0],
        d.out_depth_hist[1],
        d.out_depth_hist[2],
        d.out_depth_hist[3],
        d.out_depth_hist[4],
        d.out_depth_hist[5],
        -d.out_max_depth
    )
    .unwrap();
    writeln!(out, "  dense-nearest vs projection: |dt|>0.02 count {} ; still-outside=false (dense says within) {} ; max |dt| {:.4}", d.out_artifact, d.out_status_differs, d.out_max_dt).unwrap();
    writeln!(out, "  out by car: {:?}", d.out_by_car).unwrap();
    writeln!(
        out,
        "  out by {BIN_M} m bin: {:?}",
        d.out_by_bin
            .iter()
            .enumerate()
            .filter(|(_, &n)| n > 0)
            .map(|(b, &n)| (b as f64 * BIN_M, n))
            .collect::<Vec<_>>()
    )
    .unwrap();
    for s in &d.out_ex {
        writeln!(out, "  {s}").unwrap();
    }
    writeln!(
        out,
        "== per car: wheel_nc {:?}
  wheel_nc>=1e-3 {:?}
  ref_nc {:?}
  ref_nc>=1e-3 {:?}
  suspects {:?}
  out first/last tick car5 {:?}",
        d.nc_by_car,
        d.nc_big_by_car,
        d.ref_nc_by_car,
        d.ref_nc_big_by_car,
        d.suspect_by_car,
        d.out_first_last[5]
    )
    .unwrap();
    for t in &d.trace {
        writeln!(out, "  TRACE {t}").unwrap();
    }
    let _ = d.out_runs;
    std::fs::write(&out_path, &out).unwrap();
    println!("{out}");
}
