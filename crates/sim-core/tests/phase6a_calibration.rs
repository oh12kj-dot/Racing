//! Phase 6A-5 calibration harness (`docs/phase-6-tyres-fuel.md` §3.2, §11 Amendment 1 (c)).
//!
//! `#[ignore]`: this is a measuring instrument, not an acceptance test. Solo gt_proto_a on
//! aoyama_ring, rolling start, `ConsumablesConfig::race_default()`, balanced driver, fixed seed.
//! It prints one row per completed lap and a `SUMMARY` line; the two calibrated scalars are
//! overridden through the environment so a bisection can drive it from the shell:
//!
//! ```text
//! P6A_ETA=0.30 P6A_KW=8e-8 P6A_MIN=60 P6A_OUT=path.txt \
//!   cargo test --release -p sim-core --test phase6a_calibration -- --ignored --nocapture
//! ```
//!
//! Lap 1 is the partial lap from the rolling start (s = 40 m) to the first line crossing.
//! Slip-power columns come from the read-only `Vehicle::slip_energy_split_j` telemetry.

use std::fmt::Write as _;
use std::path::PathBuf;

use sim_core::rng::driver_rng;
use sim_core::{ConsumablesConfig, DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const GRID_S: f64 = 40.0;
const SEED: u64 = 0x6A05;

fn seed() -> u64 {
    // Phase 6A D3a: `P6A_SEED` (hex, e.g. 0x6AF30001) selects the F3 seed; unset = SEED.
    std::env::var("P6A_SEED")
        .ok()
        .and_then(|v| u64::from_str_radix(v.trim_start_matches("0x"), 16).ok())
        .unwrap_or(SEED)
}

fn params() -> VehicleParams {
    VehicleParams::from_json_str(SPEC_JSON).expect("spec loads")
}

fn env_f64(key: &str) -> Option<f64> {
    std::env::var(key).ok().and_then(|v| v.parse().ok())
}

#[derive(Default, Clone)]
struct Lap {
    time_s: f64,
    ticks: u32,
    t_sum: [f64; 4],
    t_max: [f64; 4],
    wear_end: [f64; 4],
    g_sum: [f64; 4],
    gplan_sum: f64,
    gplan_n: u32,
    cfeel_sum: f64,
    slides: u32,
    off_ticks: u32,
    fuel_end: f64,
    /// Slip energy accumulated in this lap, `[wheel][long, lat]` [J].
    slip_j: [[f64; 2]; 4],
    rear_slip_ratio_abs_sum: f64,
    rear_throttle_sum: f64,
    speed_sum: f64,
    /// Sum over ticks of the mean wheel load per axle `[front, rear]` [N].
    load_sum: [f64; 2],
    /// Sum over ticks of the estimated flex heating power `c_flex * Fz * |v|` per axle [W].
    flex_sum: [f64; 2],
    /// D3a: sums of |slip ratio| and |slip angle| per wheel, grip factor at lap end.
    k_abs: [f64; 4],
    a_abs: [f64; 4],
    g_end: [f64; 4],
}

fn mean(xs: &[f64]) -> f64 {
    xs.iter().sum::<f64>() / xs.len() as f64
}

/// Least-squares slope of `y` against `x`.
fn slope(x: &[f64], y: &[f64]) -> f64 {
    let mx = mean(x);
    let my = mean(y);
    let num: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
    let den: f64 = x.iter().map(|a| (a - mx) * (a - mx)).sum();
    num / den
}

#[test]
#[ignore = "Phase 6A-5 calibration instrument; env-driven, run with --ignored --nocapture"]
fn calibration_run() {
    let minutes = env_f64("P6A_MIN").unwrap_or(60.0);
    let mut cfg = ConsumablesConfig::race_default();
    let mut compound = cfg.compound.expect("tyre model on");
    if let Some(e) = env_f64("P6A_ETA") {
        compound.eta_heat = e;
    }
    if let Some(k) = env_f64("P6A_KW") {
        compound.k_wear_per_j = k;
    }
    cfg.compound = Some(compound);
    // D3a supplement: `P6A_FUEL=none` (fuel model off) or a start mass in kg; unset = race default.
    if let Ok(f) = std::env::var("P6A_FUEL") {
        cfg.start_fuel_kg = f.parse::<f64>().ok();
    }

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/tracks/aoyama_ring.track.json");
    let mut w = World::new(load_track(path).expect("track loads"));
    let line = RacingLine::generate(w.track(), &params(), RacingLine::DEFAULT_STEP_M);
    w.attach_racing_line(line);
    w.set_consumables(Some(cfg));
    let t = w.racing_line().unwrap().trajectory().t_at(GRID_S);
    let rng = driver_rng(&Rng::from_seed(seed()), VehicleId(0));
    let id = w
        .spawn_with_driver_rolling(params(), GRID_S, t, DriverModel::balanced(), rng, 20.0)
        .expect("spawn");

    let mut laps: Vec<Lap> = Vec::new();
    let mut cur = Lap::default();
    let mut prev_laps = w.vehicles()[id.0].laps_completed;
    let mut prev_events = 0u32;
    let mut prev_split = [[0.0f64; 2]; 4];
    let mut lap_start_tick = 0u64;
    let total_ticks = (minutes * 60.0 * 60.0) as u64;
    let mut off_total = 0u64;
    let mut recovered0 = None;
    let mut recovered_last = 0;
    let mut max_t_all = 0.0f64;

    for k in 0..total_ticks {
        w.step_sim_tick();
        let e = &w.vehicles()[id.0];
        let st = e.vehicle.state();
        let c = st.consumables.expect("consumables on");
        recovered0.get_or_insert(st.recovered_steps);
        recovered_last = st.recovered_steps;
        cur.ticks += 1;
        for i in 0..4 {
            let tt = c.tyres[i].temp_c;
            cur.t_sum[i] += tt;
            cur.t_max[i] = cur.t_max[i].max(tt);
            cur.g_sum[i] += c.tyres[i].grip_factor;
            max_t_all = max_t_all.max(tt);
        }
        let d = w.driver(id).unwrap();
        if let Some(g) = d.perceived_grip() {
            cur.gplan_sum += g;
            cur.gplan_n += 1;
        }
        cur.cfeel_sum += d.grip_feel();
        let ev = d.slide_events();
        cur.slides += ev - prev_events;
        prev_events = ev;
        if !w.track().is_within_limits(e.coord) {
            cur.off_ticks += 1;
            off_total += 1;
        }
        cur.rear_slip_ratio_abs_sum +=
            0.5 * (st.wheels[2].slip_ratio.abs() + st.wheels[3].slip_ratio.abs());
        cur.rear_throttle_sum += st.last_input.throttle;
        cur.speed_sum += st.forward_speed();
        for i in 0..4 {
            cur.k_abs[i] += st.wheels[i].slip_ratio.abs();
            cur.a_abs[i] += st.wheels[i].slip_angle.abs();
        }
        let lf = 0.5 * (st.wheels[0].load + st.wheels[1].load);
        let lr = 0.5 * (st.wheels[2].load + st.wheels[3].load);
        cur.load_sum[0] += lf;
        cur.load_sum[1] += lr;
        cur.flex_sum[0] += compound.c_flex * lf * st.forward_speed().abs();
        cur.flex_sum[1] += compound.c_flex * lr * st.forward_speed().abs();

        let laps_now = e.laps_completed;
        if laps_now != prev_laps {
            prev_laps = laps_now;
            cur.time_s = (k + 1 - lap_start_tick) as f64 / 60.0;
            lap_start_tick = k + 1;
            for i in 0..4 {
                cur.wear_end[i] = c.tyres[i].wear;
                cur.g_end[i] = c.tyres[i].grip_factor;
            }
            cur.fuel_end = c.fuel_kg.unwrap_or(f64::NAN);
            let split = e.vehicle.slip_energy_split_j();
            for i in 0..4 {
                for j in 0..2 {
                    cur.slip_j[i][j] = split[i][j] - prev_split[i][j];
                }
            }
            prev_split = split;
            laps.push(std::mem::take(&mut cur));
        }
    }

    let e = &w.vehicles()[id.0];
    let c_end = e.vehicle.state().consumables.unwrap();
    let wear_end: [f64; 4] = std::array::from_fn(|i| c_end.tyres[i].wear);
    let g_end: [f64; 4] = std::array::from_fn(|i| c_end.tyres[i].grip_factor);
    let fuel_end = c_end.fuel_kg.unwrap_or(f64::NAN);

    let mut out = String::new();
    writeln!(
        out,
        "# eta_heat={} k_wear={:e} minutes={} seed={:#x} laps_completed={}",
        compound.eta_heat,
        compound.k_wear_per_j,
        minutes,
        seed(),
        laps.len()
    )
    .unwrap();
    writeln!(
        out,
        "# lap time_s | Tmean FL FR RL RR | Tmax FL FR RL RR | wear FL FR RL RR | g_mean(4) | gplan cfeel slides off | fuel | P_long F R [W] P_lat F R [W] | rear|kappa| rear_thr v_mean | Fz F R [N] P_flex F R [W] | per-wheel P_long/P_lat [W] (FL FR RL RR)"
    )
    .unwrap();
    let mut t_mean: Vec<[f64; 4]> = Vec::new();
    let mut t_maxv: Vec<[f64; 4]> = Vec::new();
    for (n, l) in laps.iter().enumerate() {
        let tm: [f64; 4] = std::array::from_fn(|i| l.t_sum[i] / f64::from(l.ticks));
        t_mean.push(tm);
        t_maxv.push(l.t_max);
        let secs = f64::from(l.ticks) / 60.0;
        let pl_f = (l.slip_j[0][0] + l.slip_j[1][0]) / secs;
        let pl_r = (l.slip_j[2][0] + l.slip_j[3][0]) / secs;
        let pt_f = (l.slip_j[0][1] + l.slip_j[1][1]) / secs;
        let pt_r = (l.slip_j[2][1] + l.slip_j[3][1]) / secs;
        let g_mean = l.g_sum.iter().sum::<f64>() / (4.0 * f64::from(l.ticks));
        // Per-wheel mean slip power split [W] (Amendment 1 (c) evidence on a gate failure).
        let wheel_split: String = (0..4)
            .map(|i| {
                format!(
                    " w{i}:{:.0}/{:.0}",
                    l.slip_j[i][0] / secs,
                    l.slip_j[i][1] / secs
                )
            })
            .collect();
        writeln!(
            out,
            "{:3} {:7.2} | {:5.1} {:5.1} {:5.1} {:5.1} | {:5.1} {:5.1} {:5.1} {:5.1} | {:.3} {:.3} {:.3} {:.3} | {:.3} | {:.3} {:.4} {:3} {:4} | {:5.2} | {:6.0} {:6.0} {:6.0} {:6.0} | {:.4} {:.3} {:.1} | {:5.0} {:5.0} {:4.0} {:4.0} |{}",
            n + 1,
            l.time_s,
            tm[0], tm[1], tm[2], tm[3],
            l.t_max[0], l.t_max[1], l.t_max[2], l.t_max[3],
            l.wear_end[0], l.wear_end[1], l.wear_end[2], l.wear_end[3],
            g_mean,
            if l.gplan_n > 0 { l.gplan_sum / f64::from(l.gplan_n) } else { f64::NAN },
            l.cfeel_sum / f64::from(l.ticks),
            l.slides,
            l.off_ticks,
            l.fuel_end,
            pl_f, pl_r, pt_f, pt_r,
            l.rear_slip_ratio_abs_sum / f64::from(l.ticks),
            l.rear_throttle_sum / f64::from(l.ticks),
            l.speed_sum / f64::from(l.ticks),
            l.load_sum[0] / f64::from(l.ticks),
            l.load_sum[1] / f64::from(l.ticks),
            l.flex_sum[0] / f64::from(l.ticks),
            l.flex_sum[1] / f64::from(l.ticks),
            wheel_split,
        )
        .unwrap();
    }

    // ---- aggregates -------------------------------------------------------------------
    // "Race-pace laps" = laps 3.. (lap 1 is the partial rolling-start lap, lap 2 the warm-up).
    let n = laps.len();
    let first = 2usize.min(n.saturating_sub(1)); // index of lap 3
    let axle = |tm: &[f64; 4], rear: bool| {
        if rear {
            0.5 * (tm[2] + tm[3])
        } else {
            0.5 * (tm[0] + tm[1])
        }
    };
    let front_t = mean(
        &t_mean[first..]
            .iter()
            .map(|t| axle(t, false))
            .collect::<Vec<_>>(),
    );
    let rear_t = mean(
        &t_mean[first..]
            .iter()
            .map(|t| axle(t, true))
            .collect::<Vec<_>>(),
    );
    let hot_t = front_t.max(rear_t);
    let cool_t = front_t.min(rear_t);
    let lap_max_all = t_maxv[first..]
        .iter()
        .flat_map(|m| m.iter().copied())
        .fold(0.0f64, f64::max);
    let s_first = 4usize.min(n.saturating_sub(2)); // index of lap 5
    let xs: Vec<f64> = (s_first..n).map(|k| (k + 1) as f64).collect();
    let slopes: [f64; 4] = std::array::from_fn(|i| {
        let ys: Vec<f64> = (s_first..n).map(|k| t_mean[k][i]).collect();
        slope(&xs, &ys)
    });
    let wear_mean = mean(&wear_end);
    let wear_max = wear_end.iter().copied().fold(0.0f64, f64::max);
    let comp = compound;
    let f_w_end: [f64; 4] = std::array::from_fn(|i| comp.wear_factor(wear_end[i]));
    let fw_mean = mean(&f_w_end);
    let deg_per_lap = (1.0 - fw_mean) / n as f64;
    // Lap-time slope over laps 3.. (informative).
    let lt_x: Vec<f64> = (first..n).map(|k| (k + 1) as f64).collect();
    let lt_y: Vec<f64> = (first..n).map(|k| laps[k].time_s).collect();
    let lt_slope = slope(&lt_x, &lt_y);
    let slides_total: u32 = laps.iter().map(|l| l.slides).sum();
    // Slip-power split over race-pace laps, per axle [W].
    let mut psplit = [[0.0f64; 2]; 2]; // [axle][long, lat]
    let mut secs = 0.0;
    for l in &laps[first..] {
        secs += f64::from(l.ticks) / 60.0;
        for i in 0..4 {
            for j in 0..2 {
                psplit[usize::from(i >= 2)][j] += l.slip_j[i][j];
            }
        }
    }
    for a in &mut psplit {
        for x in a.iter_mut() {
            *x /= secs;
        }
    }
    let rear_kappa = mean(
        &laps[first..]
            .iter()
            .map(|l| l.rear_slip_ratio_abs_sum / f64::from(l.ticks))
            .collect::<Vec<_>>(),
    );
    let tk: f64 = laps[first..].iter().map(|l| f64::from(l.ticks)).sum();
    let flex_f = laps[first..].iter().map(|l| l.flex_sum[0]).sum::<f64>() / tk;
    let flex_r = laps[first..].iter().map(|l| l.flex_sum[1]).sum::<f64>() / tk;
    let fz_f = laps[first..].iter().map(|l| l.load_sum[0]).sum::<f64>() / tk;
    let fz_r = laps[first..].iter().map(|l| l.load_sum[1]).sum::<f64>() / tk;
    writeln!(
        out,
        "SUMMARY eta={} kw={:e} laps={} T_front={:.2} T_rear={:.2} T_hot={:.2} T_cool={:.2} spread={:.2} lapmax_max={:.1} max_T_any_tick={:.1} slopes[FL FR RL RR]={:.3} {:.3} {:.3} {:.3} wear_mean={:.4} wear_max={:.4} wear[{:.3} {:.3} {:.3} {:.3}] g_end[{:.3} {:.3} {:.3} {:.3}] fw_mean={:.4} deg_per_lap={:.5} lt_slope={:.4} off_ticks={} slides_total={} fuel_end={:.2} recovered_delta={} P_long[F R]=[{:.0} {:.0}]W P_lat[F R]=[{:.0} {:.0}]W rear_abs_kappa={:.4} Fz[F R]=[{:.0} {:.0}]N P_flex[F R]=[{:.0} {:.0}]W",
        compound.eta_heat, compound.k_wear_per_j, n,
        front_t, rear_t, hot_t, cool_t, hot_t - cool_t, lap_max_all, max_t_all,
        slopes[0], slopes[1], slopes[2], slopes[3],
        wear_mean, wear_max,
        wear_end[0], wear_end[1], wear_end[2], wear_end[3],
        g_end[0], g_end[1], g_end[2], g_end[3],
        fw_mean, deg_per_lap, lt_slope, off_total, slides_total, fuel_end,
        recovered_last - recovered0.unwrap_or(0),
        psplit[0][0], psplit[1][0], psplit[0][1], psplit[1][1],
        rear_kappa, fz_f, fz_r, flex_f, flex_r,
    )
    .unwrap();

    if let Ok(p) = std::env::var("P6A_D3_OUT") {
        // D3a per-lap per-wheel table (docs/phase-6-tyres-fuel.md 13b). Energies in kJ/lap.
        let mut d3 = String::new();
        let mut hdr = String::from("lap,lap_s,gplan,cfeel,slides,off_ticks");
        for wn in ["FL", "FR", "RL", "RR"] {
            for c in [
                "Tm",
                "Tmax",
                "w",
                "g_mean",
                "g_end",
                "Plong_kJ",
                "Plat_kJ",
                "kappa",
                "alpha_deg",
            ] {
                write!(hdr, ",{wn}_{c}").unwrap();
            }
        }
        writeln!(d3, "{hdr}").unwrap();
        for (n, l) in laps.iter().enumerate() {
            let nt = f64::from(l.ticks);
            let mut row = format!(
                "{},{:.2},{:.4},{:.4},{},{}",
                n + 1,
                l.time_s,
                if l.gplan_n > 0 {
                    l.gplan_sum / f64::from(l.gplan_n)
                } else {
                    f64::NAN
                },
                l.cfeel_sum / nt,
                l.slides,
                l.off_ticks
            );
            for i in 0..4 {
                write!(
                    row,
                    ",{:.2},{:.2},{:.4},{:.4},{:.4},{:.1},{:.1},{:.4},{:.3}",
                    l.t_sum[i] / nt,
                    l.t_max[i],
                    l.wear_end[i],
                    l.g_sum[i] / nt,
                    l.g_end[i],
                    l.slip_j[i][0] / 1000.0,
                    l.slip_j[i][1] / 1000.0,
                    l.k_abs[i] / nt,
                    (l.a_abs[i] / nt).to_degrees()
                )
                .unwrap();
            }
            writeln!(d3, "{row}").unwrap();
        }
        std::fs::write(p, d3).expect("write P6A_D3_OUT");
    }

    print!("{out}");
    if let Ok(p) = std::env::var("P6A_OUT") {
        std::fs::write(p, &out).expect("write P6A_OUT");
    }
}
