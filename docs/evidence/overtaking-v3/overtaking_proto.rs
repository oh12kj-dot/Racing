//! Throwaway feasibility prototype of the overtaking design (docs/overtaking-v3-prototype.md):
//! two cars, one lap, the attacker's and the defender's decisions scripted in the harness.
//! Run with `LINE_OPT=40,9,0` and both experiment diffs applied.

use sim_core::{DriverModel, RacingLine, VehicleId, World};
use sim_math::Rng;
use sim_track::load_track;
use std::path::PathBuf;

const BODY: f64 = 4.6;
const WID: f64 = 1.95;
const N: usize = 1;
const DT: f64 = 1.0 / 60.0;
const MIRROR: f64 = 0.92;
const INSIDE: f64 = 3.0;

fn base() -> World {
    let track = load_track(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks/aoyama_ring.track.json"),
    )
    .expect("Aoyama loads");
    let mut w = World::new(track);
    w.set_attack_commits_enabled(true);
    w.set_corner_mistakes_enabled(false);
    w.set_flat_out_straights_enabled(true);
    w.attach_variant_racing_lines(RacingLine::DEFAULT_STEP_M);
    w
}

/// Every world starts from the same base; a lock keeps the line search single.
static BUILD: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn fresh() -> World {
    let w = {
        let _g = BUILD.lock().unwrap();
        base()
    };
    let mut w = w;
    w.set_corner_mistakes_enabled(false);
    w
}

fn draw(rng: &mut Rng) -> DriverModel {
    DriverModel {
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
    }
}
fn risk(m: &DriverModel) -> f64 {
    (0.6 * m.risk_tolerance + 0.4 * m.aggression).clamp(0.0, 1.0)
}
fn skill(m: &DriverModel) -> f64 {
    0.8 + 0.2 * m.braking_skill
}
const LIMITS: [f64; 3] = [1.15, 1.15, 1.03];
/// Run 2: the dive uses the car up to its own limit in the zone, by risk appetite.
fn dive_f(m: &DriverModel, z: usize) -> f64 {
    let r = std::env::var("PROTO_R").map_or(risk(m), |x| x.parse().unwrap());
    let n = normal_f(m, z).unwrap_or(skill(m));
    n + r * (LIMITS[z] - n).max(0.0)
}
/// The normal braking scale; `PROTO_P4` = the share of the limit everybody plans normally.
fn normal_f(_m: &DriverModel, z: usize) -> Option<f64> {
    std::env::var("PROTO_P4").ok().map(|x| LIMITS[z] * x.parse::<f64>().unwrap())
}

#[derive(Clone)]
struct Trace {
    /// station speed, lateral, time from the line, per metre
    u: Vec<f64>,
    t: Vec<f64>,
    tau: Vec<f64>,
}
impl Trace {
    fn i(&self, s: f64) -> usize {
        (s.max(0.0) as usize).min(self.u.len() - 1)
    }
    fn u(&self, s: f64) -> f64 {
        self.u[self.i(s)]
    }
    fn t(&self, s: f64) -> f64 {
        self.t[self.i(s)]
    }
    fn tau(&self, s: f64) -> f64 {
        self.tau[self.i(s)]
    }
    /// Own braking onset in [a, b], and the decel over its first 60 m.
    fn onset(&self, a: f64, b: f64) -> (f64, f64) {
        let mut best = a;
        let mut s = a;
        while s < b {
            if self.u(s) >= self.u(best) {
                best = s;
            }
            s += 1.0;
        }
        let acc = (self.u(best).powi(2) - self.u(best + 60.0).powi(2)) / 120.0;
        (best, acc.max(3.0))
    }
}

/// (start of the straight, set-up window start, end of the zone, inside side)
#[derive(Clone, Copy)]
struct Zone {
    start: f64,
    off: f64,
    sign: f64,
}
fn zones(w: &World) -> Vec<Zone> {
    let tr = w.racing_line().unwrap().trajectory();
    [(1250.0, 1400.0, 1560.0), (1680.0, 1790.0, 1920.0), (3000.0, 3160.0, 3330.0)]
        .into_iter()
        .map(|(start, on, off)| {
            let (mut b, mut x) = (0.0f64, on);
            while x < off + 20.0 {
                let k = tr.curvature_at(x);
                if k.abs() > b.abs() {
                    b = k;
                }
                x += 1.0;
            }
            Zone { start, off, sign: b.signum() }
        })
        .collect()
}

/// A lap alone. `inside`: 3 m inside through the zones (from `pos` before the onset of `normal`),
/// `f`: braking scale there.
fn solo(m: DriverModel, zs: &[Zone], normal: Option<&Trace>, f: &dyn Fn(usize) -> Option<f64>) -> Trace {
    solo_line(m, zs, normal, f, INSIDE)
}
fn solo_line(m: DriverModel, zs: &[Zone], normal: Option<&Trace>, f: &dyn Fn(usize) -> Option<f64>, inside: f64) -> Trace {
    let mut w = fresh();
    let len = w.track().length();
    let s0 = len - 700.0;
    let (t, v) = {
        let l = w.racing_line().unwrap();
        (l.trajectory().t_at(s0), l.speed_profile().v_at(s0) * 0.97)
    };
    w.spawn_with_driver_rolling(
        sim_core::variants::variant_params(0),
        s0,
        t,
        m,
        sim_core::rng::driver_rng(&Rng::from_seed(0xA1), VehicleId(0)),
        v,
    )
    .unwrap();
    let id = VehicleId(0);
    let mut pts: Vec<(f64, f64, f64)> = Vec::new(); // s unwrapped from the line, t, time
    let mut prog = -700.0;
    let mut last = s0;
    let mut tick = 0;
    while prog < len + 5.0 && tick < 60 * 200 {
        if let Some(n) = normal {
            let s = w.vehicles()[0].coord.s;
            let mut off = 0.0;
            let mut sc = None;
            if prog > 0.0 {
                for (zi, z) in zs.iter().enumerate() {
                    let (b, _) = n.onset(z.start, z.off);
                    let a = apex(n, z);
                    if s > b - 180.0 && s < a + 10.0 {
                        off = inside * z.sign;
                    }
                    if s > b - 60.0 && s < a {
                        sc = f(zi);
                    }
                }
            }
            w.set_lateral_offset_target(id, off);
            w.driver_mut_for_tests(id).unwrap().set_brake_scale_for_tests(sc);
        }
        w.step_sim_tick();
        tick += 1;
        let s = w.vehicles()[0].coord.s;
        prog += w.track().signed_delta_s(last, s);
        last = s;
        pts.push((prog, w.vehicles()[0].coord.t, tick as f64 * DT));
    }
    let n = len as usize + 1;
    let (mut u, mut tt, mut tau) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    let mut j = 0;
    let t0 = {
        while pts[j + 1].0 < 0.0 {
            j += 1;
        }
        let (a, b) = (pts[j], pts[j + 1]);
        a.2 + (0.0 - a.0) / (b.0 - a.0) * DT
    };
    for i in 0..n {
        let s = i as f64;
        while j + 2 < pts.len() && pts[j + 1].0 < s {
            j += 1;
        }
        let (a, b) = (pts[j], pts[j + 1]);
        let f = (s - a.0) / (b.0 - a.0).max(1e-6);
        u[i] = (b.0 - a.0) / DT;
        tt[i] = a.1 + f * (b.1 - a.1);
        tau[i] = a.2 + f * DT - t0;
    }
    Trace { u, t: tt, tau }
}
/// The normal line with the normal braking scale in the zones.
fn solo_normal(m: DriverModel, zs: &[Zone], first: &Trace) -> Trace {
    solo_line(m, zs, Some(first), &|z| normal_f(&m, z), 0.0)
}
fn apex(n: &Trace, z: &Zone) -> f64 {
    let (b, _) = n.onset(z.start, z.off);
    let mut best = b;
    let mut s = b;
    while s < z.off + 20.0 {
        if n.u(s) < n.u(best) {
            best = s;
        }
        s += 1.0;
    }
    best
}

#[derive(Clone)]
struct Know {
    m: DriverModel,
    normal: Trace,
    inside: Trace,
    dive: Trace,
}
fn know(m: DriverModel, zs: &[Zone]) -> Know {
    let first = solo(m, zs, None, &|_| None);
    let normal = if std::env::var("PROTO_P4").is_ok() { solo_normal(m, zs, &first) } else { first.clone() };
    let inside = solo(m, zs, Some(&normal), &|z| normal_f(&m, z));
    let dive = solo(m, zs, Some(&normal), &|z| Some(dive_f(&m, z)));
    Know { m, normal, inside, dive }
}

/// What a trace says about one zone.
struct ZoneKnow {
    s_a: f64,
    s_x: f64,
    ti: f64,
}
fn zone_know(lead: &Trace, ins: &Trace, z: &Zone, wid: f64, w: &World) -> ZoneKnow {
    let s_a = apex(lead, z);
    let tr = w.racing_line().unwrap().trajectory();
    let (b, _) = lead.onset(z.start, z.off);
    let mut ti = b;
    while ti < s_a && tr.curvature_at(ti).abs() < 0.004 {
        ti += 1.0;
    }
    let mut s_x = ti;
    while s_x < s_a && z.sign * (ins.t(s_x) - lead.t(s_x)) > wid + 0.6 {
        s_x += 1.0;
    }
    ZoneKnow { s_a, s_x, ti }
}

#[derive(Clone, Copy)]
struct Obs {
    s: f64,
    u: f64,
    t: f64,
}
fn advance(o: &mut Obs, tr: &Trace, on: (f64, f64), dt: f64) {
    let s2 = o.s + o.u * dt;
    let du = (tr.u(s2) - tr.u(o.s)).max(0.0);
    let cap = if s2 >= on.0 {
        tr.u(s2)
    } else {
        (tr.u(on.0).powi(2) + 2.0 * on.1 * (on.0 - s2)).sqrt()
    };
    o.u = (o.u + du).min(cap);
    o.s = s2;
}
/// The predicted M when the two *paths* (not the same station) come too close, and at `s_a`; with
/// no conflict the first is M at `s_a`. `lat_t` is the lead's lateral trace.
#[allow(clippy::too_many_arguments)]
fn predict(mut a: Obs, mut l: Obs, ta: &Trace, tl: &Trace, z: &Zone, k: &ZoneKnow) -> Option<(f64, f64)> {
    let (oa, ol) = (ta.onset(z.start, z.off), tl.onset(z.start, z.off));
    let mut mx = None;
    for _ in 0..200 {
        let m = a.s - l.s + MIRROR;
        let f = a.s.max(l.s);
        let sep = z.sign * (ta.t(a.s) - tl.t(l.s));
        if mx.is_none() && f >= k.ti - 20.0 && (a.s - l.s).abs() < BODY + 0.5 && sep < WID + 0.3 {
            mx = Some(m);
        }
        if f >= k.s_a {
            return Some((mx.unwrap_or(m), m));
        }
        advance(&mut a, ta, oa, 0.05);
        advance(&mut l, tl, ol, 0.05);
    }
    None
}
/// The lateral displacement away from the attacker that keeps the bodies and 0.6 m apart on the
/// predicted paths, up to 20 m past the apex.
fn displacement(mut a: Obs, mut l: Obs, ta: &Trace, tl: &Trace, z: &Zone, k: &ZoneKnow) -> f64 {
    let (oa, ol) = (ta.onset(z.start, z.off), tl.onset(z.start, z.off));
    let mut disp = 0.0f64;
    for _ in 0..200 {
        if a.s.min(l.s) > k.s_a + 20.0 {
            break;
        }
        if (a.s - l.s).abs() < BODY + 1.0 {
            disp = disp.max(WID + 0.6 - z.sign * (ta.t(a.s) - tl.t(l.s)));
        }
        advance(&mut a, ta, oa, 0.05);
        advance(&mut l, tl, ol, 0.05);
    }
    disp
}
/// Full braking from now puts the attacker fully behind by the time the lead is at `s_x`.
fn can_retreat(a: Obs, mut l: Obs, tl: &Trace, z: &Zone, k: &ZoneKnow, len: f64, react: f64) -> bool {
    let ol = tl.onset(z.start, z.off);
    let (mut s, mut u, mut t) = (a.s, a.u, 0.0);
    for _ in 0..200 {
        if l.s >= k.s_x {
            return l.s - s > len;
        }
        advance(&mut l, tl, ol, 0.05);
        if t > react {
            u = (u - ol.1 * 1.1 * 0.05).max(0.0);
        }
        s += u * 0.05;
        t += 0.05;
    }
    true
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum St {
    Follow,
    Position,
    Dive,
    GiveUp,
}

#[derive(Default, Clone)]
struct Out {
    gap: f64,
    pass: bool,
    contact: bool,
    contact_where: String,
    out: (u32, u32),
    attempts: u32,
    go: u32,
    nogo: u32,
    giveup: u32,
    concede: u32,
    log: String,
    /// (zone, point 0..3, error at the first car reaching s_x / s_a worst)
    errs: Vec<(usize, usize, f64)>,
    loss: Option<(f64, f64)>,
    /// (zone, time gap at the follower's onset, min M realised)
    opp: Vec<(usize, f64, f64, f64)>,
    /// (time gap at the line at the start of the lap, passed, contact) per lap with the follower behind
    laps: Vec<(f64, bool, bool)>,
}

struct Mode {
    p_row: bool,
    learned: bool,
    sigma: f64,
}

fn run(kl: &Know, kf: &Know, gap: f64, seed: u64, zs: &[Zone], mode: &Mode) -> Out {
    let par = sim_core::variants::variant_params(0);
    let (len, wid) = (par.dimensions.length, par.dimensions.width);
    let mut w = fresh();
    let lap = w.track().length();
    let race = Rng::from_seed(0x0E20_5000 ^ seed.wrapping_mul(0x9E37_79B9));
    // The follower at s 600 (the straight), the lead where the follower will be `gap` s later.
    let sf = 600.0;
    let mut sl = sf;
    while kf.normal.tau(sl) - kf.normal.tau(sf) < gap {
        sl += 0.1;
    }
    for (i, (k, s)) in [(kl, sl), (kf, sf)].into_iter().enumerate() {
        w.spawn_with_driver_rolling(
            sim_core::variants::variant_params(0),
            s,
            k.normal.t(s),
            k.m,
            sim_core::rng::driver_rng(&race, VehicleId(i)),
            k.normal.u(s),
        )
        .expect("spawn");
    }
    let (lead, fol) = (VehicleId(0), VehicleId(1));
    for id in [lead, fol] {
        w.driver_mut_for_tests(id).unwrap().pause_attack_commits_for_tests(true);
    }
    if let Ok(x) = std::env::var("PROTO_TOW") {
        w.set_wake_drag_reduction(x.parse().unwrap());
    }
    if std::env::var("PROTO_MISTAKES").is_ok() {
        w.set_corner_mistakes_enabled(true);
    }
    if mode.p_row {
        w.set_blind_for_tests(lead, true);
    }
    if std::env::var("PROTO_BLIND").is_ok() {
        w.set_blind_for_tests(fol, true);
    }
    let mut out = Out { gap, ..Out::default() };
    let mut nrng = [race.derive("proto_lead"), race.derive("proto_fol")];
    let mut noise = [[0.0f64; 3]; 2];
    let mut hist: Vec<[Obs; 2]> = Vec::new();
    let mut prog = [sl, sf];
    let mut last = [sl, sf];
    let mut st = St::Follow;
    let mut cur = 0usize; // zone
    let mut dive_scale;
    let mut decided_l = [false; 3];
    let mut conceding: Option<(usize, f64)> = None;
    // P-row: predictions at the three points, against the realised M
    let mut pred: Vec<(usize, usize, (f64, f64))> = Vec::new();
    let mut seen = [[false; 3]; 3];
    let mut real: [[Option<f64>; 2]; 3] = [[None; 2]; 3];
    let mut contact_tick = None;
    let mut tgap = [f64::NAN; 3];
    let zkf: Vec<ZoneKnow> = zs.iter().map(|z| zone_know(&kf.normal, &kf.dive, z, wid, &w)).collect();
    let zkl: Vec<ZoneKnow> = zs.iter().map(|z| zone_know(&kl.normal, &kl.dive, z, wid, &w)).collect();
    let (lead_tr_f, dive_tr_l) = if mode.learned { (&kl.normal, &kf.dive) } else { (&kf.normal, &kl.dive) };
    let mut att_zone: Option<usize> = None;
    let mut times: Vec<[f64; 2]> = Vec::new(); // prog per tick for the loss
    let mut lead_cross = None::<usize>;
    let mut lap_gap = gap;
    let mut lap_contact = false;
    let mut laps = 0;
    for tick in 0..60 * 110usize * 6 {
        w.step_sim_tick();
        let mut o = [Obs { s: 0.0, u: 0.0, t: 0.0 }; 2];
        for i in 0..2 {
            let s = w.vehicles()[i].coord.s;
            let d = w.track().signed_delta_s(last[i], s);
            last[i] = s;
            prog[i] += d;
            o[i] = Obs { s: prog[i], u: d / DT, t: w.vehicles()[i].coord.t };
        }
        if seed == 1 && gap == 0.35 && std::env::var("PROTO_STEP").is_ok() && tick % 30 == 0 && tick < 900 {
            println!("STEP {tick} L s {:.0} u {:.1} F s {:.0} u {:.1} d {:.1} st {st:?} parts {:?}", o[0].s, o[0].u, o[1].s, o[1].u, prog[1]-prog[0], w.driver(fol).map(|d| (d.gap().map(|g| (g.gap_s as f32, g.relative_speed as f32)), d.gap_speeds(), d.free_parts().map(|x| x as f32), d.intent().mode, format!("{:?}", d.predictive_status()))));
        }
        if std::env::var("PROTO_CASE").ok() == Some(format!("{seed}:{gap}")) && prog[0] > 3180.0 && prog[0] < 3360.0 && tick % 6 == 0 {
            println!("CASE L s {:.0} u {:.1} t {:+.1} (trace {:+.1}) | F s {:.0} u {:.1} t {:+.1} (dive trace {:+.1}) | d {:+.1} lat {:.2} st {st:?} conc {}", o[0].s, o[0].u, o[0].t, kl.normal.t(o[0].s), o[1].s, o[1].u, o[1].t, kf.dive.t(o[1].s), prog[1]-prog[0], (o[0].t-o[1].t).abs(), conceding.is_some());
        }
        hist.push(o);
        times.push(prog);
        // perception copy
        for (i, k) in [kl, kf].into_iter().enumerate() {
            let un = 1.0 - k.m.spatial_awareness;
            for (c, sg) in [2.0, 1.0, 0.25].into_iter().enumerate() {
                let x = nrng[i].normal(0.0, (un * sg).max(f64::MIN_POSITIVE));
                noise[i][c] += (x - noise[i][c]) * (1.0 - (-DT / 0.5f64).exp());
            }
        }
        let view = |i: usize, k: &Know| -> (Obs, Obs) {
            let dl = (k.m.reaction_time / DT).ceil() as usize;
            let h = hist[hist.len() - 1 - dl.min(hist.len() - 1)];
            let mut other = h[1 - i];
            other.s += noise[i][0];
            other.u += noise[i][1];
            other.t += noise[i][2];
            (h[i], other)
        };
        let d = prog[1] - prog[0];
        let lat = (o[0].t - o[1].t).abs();
        if d.abs() < len && lat < wid && contact_tick.is_none() {
            contact_tick = Some(tick);
            out.contact = true;
            lap_contact = true;
            out.contact_where = format!("s {:.0} d {d:+.1} st {st:?} conc {}", prog[0] % lap, conceding.is_some());
        }
        for i in 0..2 {
            if !w.track().is_within_limits(w.vehicles()[i].coord) {
                if i == 0 {
                    out.out.0 += 1
                } else {
                    out.out.1 += 1
                }
            }
        }
        // realised M (common stations: the lead's knowledge of its own line)
        for zi in 0..zs.len() {
            for (p, s) in [zkf[zi].s_x, zkf[zi].s_a].into_iter().enumerate() {
                if real[zi][p].is_none() && prog[0].max(prog[1]) >= s && contact_tick.is_none() {
                    real[zi][p] = Some(d + MIRROR);
                }
            }
        }
        for zi in 0..zs.len() {
            let sb = kf.normal.onset(zs[zi].start, zs[zi].off).0;
            if tgap[zi].is_nan() && prog[1] >= sb {
                tgap[zi] = -d / o[1].u;
            }
        }
        // ---- the attacker ----
        let (me, op) = view(1, kf);
        if cur < zs.len() {
            let (z, k) = (&zs[cur], &zkf[cur]);
            let (sb, _) = kf.inside.onset(z.start, z.off);
            let tb = kf.normal.tau(sb) - kf.normal.tau(me.s);
            let r = risk(&kf.m);
            let md = || predict(me, op, &kf.dive, lead_tr_f, z, k);
            let mn = || predict(me, op, &kf.inside, lead_tr_f, z, k);
            let set = |w: &mut World, blind: bool, off: f64, sc: Option<f64>| {
                w.set_blind_for_tests(fol, blind || std::env::var("PROTO_BLIND").is_ok());
                w.set_lateral_offset_target(fol, off);
                w.driver_mut_for_tests(fol).unwrap().set_brake_scale_for_tests(sc);
            };
            if mode.p_row {
                // prediction rows
                for (pt, now) in [tb <= 3.0, me.s >= sb, me.s >= k.ti].into_iter().enumerate() {
                    if now && !seen[cur][pt] && me.s < k.s_a {
                        seen[cur][pt] = true;
                        if let Some(p) = md() {
                            pred.push((cur, pt, p));
                        }
                    }
                }
            }
            match st {
                St::Follow => {
                    let win = (2.5..=3.5).contains(&tb) && me.s < sb;
                    let ok = if mode.p_row {
                        tb <= 3.0 && me.s < sb
                    } else {
                        win && op.s - me.s > 0.0
                            && op.s - me.s < 60.0
                            && md().is_some_and(|m| m.0.min(m.1) >= 0.0)
                            && can_retreat(me, op, lead_tr_f, z, k, len, kf.m.reaction_time)
                    };
                    if ok {
                        st = St::Position;
                        out.attempts += 1;
                        att_zone = Some(cur);
                        set(&mut w, true, INSIDE * z.sign, None);
                    } else if me.s > sb {
                        if me.s > k.s_a + 20.0 {
                            cur += 1;
                        }
                    }
                }
                St::Position => {
                    if me.s >= sb - 60.0 && mode.p_row {
                        st = St::Dive;
                        dive_scale = Some(dive_f(&kf.m, cur));
                        set(&mut w, true, INSIDE * z.sign, dive_scale);
                    } else if me.s >= sb - 8.0 - me.u * (kf.m.reaction_time + 0.05) && !mode.p_row {
                        let th = (1.0 - r) * mode.sigma;
                        let n = mn().map_or(-99.0, |m| m.0.min(m.1));
                        let dd = md().map_or(-99.0, |m| m.0.min(m.1));
                        out.log += &format!("[z{cur} go? n {n:+.1} d {dd:+.1} th {th:.1}]");
                        if n >= th || dd >= th {
                            st = St::Dive;
                            out.go += 1;
                            dive_scale = if n >= th { normal_f(&kf.m, cur) } else { Some(dive_f(&kf.m, cur)) };
                            set(&mut w, true, INSIDE * z.sign, dive_scale);
                        } else {
                            st = St::GiveUp;
                            out.nogo += 1;
                            set(&mut w, false, 0.0, None);
                        }
                    }
                }
                St::Dive => {
                    let m = md().map_or(0.0, |m| m.0.min(m.1));
                    if !mode.p_row && me.s < k.s_x && m < 0.0 && can_retreat(me, op, lead_tr_f, z, k, len, 0.0) {
                        st = St::GiveUp;
                        out.giveup += 1;
                        set(&mut w, false, INSIDE * z.sign, None);
                    }
                    if prog[1] > k.s_a + 5.0 && (d > len + 0.5 || d < -len - 0.5 || prog[1] > k.s_a + 250.0) {
                        st = St::Follow;
                        set(&mut w, false, 0.0, None);
                        cur += 1;
                    }
                }
                St::GiveUp => {
                    if d < -len - 0.5 || d > len + 0.5 {
                        set(&mut w, false, 0.0, None);
                        if prog[1] > k.s_a + 20.0 {
                            st = St::Follow;
                            cur += 1;
                        }
                    } else if prog[1] > k.s_a + 250.0 {
                        set(&mut w, false, 0.0, None);
                        st = St::Follow;
                        cur += 1;
                    }
                }
            }
        }
        if std::env::var("PROTO_P4").is_ok() {
            for (id, k, i) in [(lead, kl, 0usize), (fol, kf, 1)] {
                if i == 1 && st != St::Follow {
                    continue;
                }
                let sc = (0..zs.len()).find(|&zi| {
                    let (b, _) = k.normal.onset(zs[zi].start, zs[zi].off);
                    prog[i] > b - 60.0 && prog[i] < apex(&k.normal, &zs[zi])
                }).and_then(|zi| normal_f(&k.m, zi));
                w.driver_mut_for_tests(id).unwrap().set_brake_scale_for_tests(sc);
            }
        }
        // ---- the defender ----
        if !mode.p_row {
            let (me, op) = view(0, kl);
            if let Some((zi, off)) = conceding {
                let (z, k) = (&zs[zi], &zkl[zi]);
                let gone = predict(op, me, dive_tr_l, &kl.normal, z, k).is_none_or(|m| m.1 < -2.0 * len);
                if prog[0] > k.s_a + 20.0 || (gone && d < -len - 0.5) {
                    conceding = None;
                    w.set_lateral_offset_target(lead, 0.0);
                } else {
                    w.set_lateral_offset_target(lead, off);
                }
            }
            for zi in 0..zs.len() {
                let (z, k) = (&zs[zi], &zkl[zi]);
                let tx = kl.normal.tau(k.s_x) - kl.normal.tau(me.s);
                if !decided_l[zi] && conceding.is_none() && me.s > z.start && (0.0..=1.8).contains(&tx) {
                    let beside = z.sign * (op.t - me.t) >= wid;
                    if beside && op.s - me.s > -4.0 * len && op.s - me.s < len {
                        if let Some(m) = predict(op, me, dive_tr_l, &kl.normal, z, k) {
                            let mm = m.0.min(m.1);
                            let give = mm >= -(1.0 - risk(&kl.m)) * mode.sigma;
                            if give {
                                decided_l[zi] = true;
                                out.log += &format!("[z{zi} def {mm:+.1} give]");
                                out.concede += 1;
                                let disp = displacement(op, me, dive_tr_l, &kl.normal, z, k);
                                conceding = Some((zi, -disp * z.sign));
                            }
                        }
                    }
                }
            }
        }
        if lead_cross.is_none() && prog[0] >= lap + 600.0 {
            lead_cross = Some(tick);
        }
        if prog[1] >= lap + 600.0 {
            let pass = prog[1] > prog[0];
            if lap_gap > 0.0 {
                out.laps.push((lap_gap, pass, lap_contact));
            }
            if pass || mode.p_row {
                break;
            }
            let g = lead_cross.map_or(-1.0, |t0| (tick - t0) as f64 * DT);
            laps += 1;
            if g > 1.5 || laps >= 6 {
                break;
            }
            lap_gap = g;
            lap_contact = false;
            lead_cross = None;
            st = St::Follow;
            cur = 0;
            decided_l = [false; 3];
            conceding = None;
            contact_tick = None;
            w.set_lateral_offset_target(lead, 0.0);
            w.set_lateral_offset_target(fol, 0.0);
            w.set_blind_for_tests(fol, false);
            w.driver_mut_for_tests(fol).unwrap().set_brake_scale_for_tests(None);
            prog[0] -= lap;
            prog[1] -= lap;
            for h in &mut hist {
                h[0].s -= lap;
                h[1].s -= lap;
            }
        }
    }
    out.pass = prog[1] > prog[0];
    for zi in 0..zs.len() {
        if let (Some(a), Some(b)) = (real[zi][0], real[zi][1]) {
            out.opp.push((zi, tgap[zi], a.min(b), b));
        }
    }
    if let Some(zi) = att_zone {
        let (a, b) = (zkf[zi].s_a - 250.0, zkf[zi].s_a + 300.0);
        let t = |i: usize, s: f64| times.iter().position(|p| p[i] >= s).map(|x| x as f64 * DT);
        if let (Some(a0), Some(a1), Some(b0), Some(b1)) = (t(0, a), t(0, b), t(1, a), t(1, b)) {
            out.loss = Some((
                a1 - a0 - (kl.normal.tau(b) - kl.normal.tau(a)),
                b1 - b0 - (kf.normal.tau(b) - kf.normal.tau(a)),
            ));
        }
    }
    for (zi, pt, p) in pred {
        if let (Some(rx), Some(ra)) = (real[zi][0], real[zi][1]) {
            out.errs.push((zi, pt, p.1 - ra)); // the same quantity on both sides: M at the apex
            out.log += &format!("[z{zi} p{pt} pred {:+.1}/{:+.1} real {rx:+.1}/{ra:+.1}]", p.0, p.1);
        }
    }
    out
}

fn med(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}
fn wilson(k: usize, n: usize) -> (f64, f64) {
    let (n, p, z) = (n as f64, k as f64 / n as f64, 1.96);
    let c = (p + z * z / (2.0 * n)) / (1.0 + z * z / n);
    let h = z / (1.0 + z * z / n) * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt();
    (100.0 * (c - h), 100.0 * (c + h))
}

#[test]
#[ignore = "feasibility prototype (docs/overtaking-v3-prototype.md)"]
fn proto() {
    assert!(std::env::var("LINE_OPT").is_ok(), "run on the experiment line");
    let _ = N;
    let pairs: u64 = std::env::var("PROTO_PAIRS").map_or(96, |x| x.parse().unwrap());
    let p_row = std::env::var("PROTO_P").is_ok();
    let learned = std::env::var("KNOW").map_or(true, |x| x != "0");
    let sigma: f64 = std::env::var("PROTO_SIGMA").map_or(1.0, |x| x.parse().unwrap());
    let w0 = fresh();
    let zs = zones(&w0);
    let jobs: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(match std::env::var("PROTO_ONLY") { Ok(x) => vec![x.parse().unwrap()], _ => (0..pairs).collect() });
    let res: std::sync::Mutex<Vec<(u64, Vec<Out>)>> = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..14 {
            sc.spawn(|| loop {
                let Some(j) = jobs.lock().unwrap().pop() else { break };
                let mut rng = Rng::from_seed(0x9707_0000 + j);
                let (ml, mf) = (draw(&mut rng), draw(&mut rng));
                let (kl, kf) = (know(ml, &zs), know(mf, &zs));
                if j == 0 && std::env::var("PROTO_TRACE").is_ok() {
                    let tr = w0.racing_line().unwrap().trajectory();
                    for s in (0..4300).step_by(50) {
                        let x = s as f64;
                        println!("TR {s} ref t {:+.1} k {:+.4} | n u {:.1} t {:+.1} | i u {:.1} t {:+.1} | d u {:.1} t {:+.1}", tr.t_at(x), tr.curvature_at(x), kl.normal.u(x), kl.normal.t(x), kl.inside.u(x), kl.inside.t(x), kl.dive.u(x), kl.dive.t(x));
                    }
                }
                if j == 0 {
                    for (i, z) in zs.iter().enumerate() {
                        let k = zone_know(&kl.normal, &kl.dive, z, 1.95, &w0);
                        let o = [&kl.normal, &kl.inside, &kl.dive].map(|t| t.onset(z.start, z.off));
                        println!(
                            "PROTO zone {i} sign {:+} onset {:?} ti {:.0} s_x {:.0} s_a {:.0}; lap {:.2}/{:.2}/{:.2}",
                            z.sign, o, k.ti, k.s_x, k.s_a,
                            kl.normal.tau.last().unwrap(), kl.inside.tau.last().unwrap(), kl.dive.tau.last().unwrap()
                        );
                    }
                }
                let v = if p_row { vec![0.15, 0.25, 0.35, 0.45] } else { vec![0.3] }
                    .iter()
                    .map(|&g| run(&kl, &kf, g, j, &zs, &Mode { p_row, learned, sigma }))
                    .collect();
                res.lock().unwrap().push((j, v));
            });
        }
    });
    let mut res = res.into_inner().unwrap();
    res.sort_by_key(|x| x.0);
    if p_row && std::env::var("PROTO_LOG").is_ok() {
        for (j, v) in &res {
            for o in v {
                println!("  {j} gap {:.2} {} out {:?} | {}", o.gap, o.contact_where, o.out, o.log);
            }
        }
    }
    if p_row {
        for zi in 0..zs.len() {
            for (a, b) in [(-9.0, 0.0), (0.0, 0.1), (0.1, 0.2), (0.2, 0.3), (0.3, 0.4), (0.4, 0.6), (0.6, 9.0)] {
                let mut m: Vec<f64> = res.iter().flat_map(|r| r.1.iter().flat_map(|o| o.opp.iter())).filter(|x| x.0 == zi && x.1 >= a && x.1 < b).map(|x| x.2).collect();
                let k = m.iter().filter(|x| **x >= 0.0).count();
                let ap = res.iter().flat_map(|r| r.1.iter().flat_map(|o| o.opp.iter())).filter(|x| x.0 == zi && x.1 >= a && x.1 < b && x.3 >= 0.0).count();
                println!("PROTO OPP zone {zi} gap at onset {a:+.1}..{b:+.1}: n {} owned {k} (at the apex alone {ap}) median M {:+.1}", m.len(), med(&mut m));
            }
        }
        for zi in 0..zs.len() + 1 {
            for pt in 0..3 {
                let mut e: Vec<f64> = res
                    .iter()
                    .flat_map(|r| r.1.iter().flat_map(|o| o.errs.iter()))
                    .filter(|x| (zi == zs.len() || x.0 == zi) && x.1 == pt)
                    .map(|x| x.2)
                    .collect();
                let n = e.len() as f64;
                let mean = e.iter().sum::<f64>() / n;
                let sd = (e.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt();
                println!("PROTO P zone {zi} point {pt}: n {n} median {:+.2} mean {mean:+.2} sd {sd:.2}", med(&mut e));
            }
        }
        return;
    }
    let lap: Vec<(f64, bool, bool)> = res.iter().flat_map(|r| r.1.iter().flat_map(|o| o.laps.iter().copied())).collect();
    let (mut tp, mut tc) = (0, 0);
    for (a, b, real) in [(0.0, 0.1, 52.0), (0.1, 0.2, 36.0), (0.2, 0.3, 17.0), (0.3, 0.4, 8.7), (0.4, 0.5, 4.9), (0.5, 1.0, 1.8)] {
        let v: Vec<_> = lap.iter().filter(|x| x.0 >= a && x.0 < b).collect();
        let (n, p, c) = (v.len(), v.iter().filter(|x| x.1).count(), v.iter().filter(|x| x.2).count());
        tp += p;
        tc += c;
        if n == 0 {
            println!("PROTO gap {a:.1}-{b:.1}: no laps");
            continue;
        }
        let (lo, hi) = wilson(p, n);
        println!(
            "PROTO gap {a:.1}-{b:.1}: laps {n} passed {p} = {:.1} % (95 % {lo:.1}-{hi:.1}, real {real}, band {:.1}-{:.1}) contact laps {c}",
            100.0 * p as f64 / n as f64, real * 0.67, real * 1.65
        );
    }
    let v: Vec<&Out> = res.iter().flat_map(|r| r.1.iter()).collect();
    let sum = |f: fn(&Out) -> u32| v.iter().map(|o| f(o)).sum::<u32>();
    let mut ll: Vec<f64> = v.iter().filter(|o| o.laps.iter().any(|l| l.1)).filter_map(|o| o.loss).map(|l| l.0).collect();
    let mut lf: Vec<f64> = v.iter().filter(|o| o.laps.iter().any(|l| l.1)).filter_map(|o| o.loss).map(|l| l.1).collect();
    println!("PROTO passes {tp} contact laps {tc} = {:.2} per pass; attempts {} go {} nogo {} giveup {} concede {} out ticks {}/{}; pass loss lead {:+.2} follower {:+.2}",
        tc as f64 / tp.max(1) as f64, sum(|o| o.attempts), sum(|o| o.go), sum(|o| o.nogo), sum(|o| o.giveup), sum(|o| o.concede), sum(|o| o.out.0), sum(|o| o.out.1), med(&mut ll), med(&mut lf));
    if std::env::var("PROTO_LOG").is_ok() {
        for (j, v) in &res {
            for o in v {
                if o.attempts > 0 || o.contact {
                    println!("  {j} gap {:.2} pass {} contact {} {} | {}", o.gap, o.pass, o.contact, o.contact_where, o.log);
                }
            }
        }
    }
}

/// What the car can do alone on the inside line with the braking scale f: per zone the slowest
/// station speed, the largest deviation from the f = none inside line, the time lost over the zone,
/// and ticks outside the limits.
#[test]
#[ignore = "feasibility prototype (docs/overtaking-v3-prototype.md)"]
fn limit() {
    let w0 = fresh();
    let zs = zones(&w0);
    for bs in [0.4, 0.65, 0.9] {
        let m = DriverModel { braking_skill: bs, cornering_skill: 0.65, pace: 0.65, error_rate: 0.0, reaction_time: 0.25, consistency: 0.75, spatial_awareness: 0.8, ..DriverModel::balanced() };
        let normal = solo(m, &zs, None, &|_| None);
        let fs = [0.0, 1.0, 1.05, 1.1, 1.15, 1.2, 1.3];
        let tr: Vec<Trace> = std::thread::scope(|sc| {
            let h: Vec<_> = fs.iter().map(|&f| { let (n, z) = (&normal, &zs); sc.spawn(move || solo(m, z, Some(n), &|_| if f == 0.0 { None } else { Some(f) })) }).collect();
            h.into_iter().map(|x| x.join().unwrap()).collect()
        });
        for (zi, z) in zs.iter().enumerate() {
            let a = apex(&normal, z);
            for (f, t) in fs.iter().zip(&tr) {
                let dev = (z.start as usize..(a + 60.0) as usize).map(|i| (t.t[i] - tr[0].t[i]).abs()).fold(0.0, f64::max);
                let d = |s: f64| t.tau(s) - t.tau(z.start) - (normal.tau(s) - normal.tau(z.start));
                let onset = t.onset(z.start, z.off).0;
                println!("LIMIT bs {bs} zone {zi} f {f:.2}: onset {onset:.0} (normal {:.0}) u apex {:.1}/{:.1} dev {dev:.1} time to apex {:+.2} to apex+100 {:+.2} +300 {:+.2}",
                    normal.onset(z.start, z.off).0, t.u(a), normal.u(a), d(a), d(a + 100.0), d(a + 300.0));
            }
        }
    }
}
