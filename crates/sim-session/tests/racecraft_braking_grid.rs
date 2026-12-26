//! Closed-loop braking grid of the driving rework (docs/driving/DESIGN-CONTRACT.md section 6):
//! one follower with its real perception (delay and noise), planner, controller and vehicle behind
//! a scripted lead on the line. With the switch on it must not come closer than
//! `min(the smallest gap with the switch off, 1 m)`, must not touch where it did not, and must not
//! hit harder where it did.
//!
//! Leads that brake only after a while, drive beside the line or come over it are judged by the
//! number of contacts of each class: the paths of two runs differ too much for one case to tell.

use sim_core::{ControlInput, DriverModel, RacingLine, World};
use sim_math::{DetMath, Rng};
use sim_session::Pb2Config;
use sim_track::load_track;
use sim_vehicle::VehicleParams;

/// What the lead does after the start.
#[derive(Clone, Copy, Debug)]
enum Lead {
    /// Keeps its speed.
    Steady,
    /// Brakes at `a` m/s^2 for `t` s, then accelerates at `up` m/s^2.
    Dab { a: f64, t: f64, up: f64 },
    /// Accelerates at `a` m/s^2 from its own (low) speed.
    Pulls { a: f64 },
    /// Keeps its speed until `at` s, then brakes at `a` m/s^2 to a stop.
    Late { at: f64, a: f64 },
}

struct Case {
    v: f64,
    v_lead: f64,
    gap: f64,
    lead: Lead,
    /// The lead's offset from the line [m] and how fast it comes back to it from 0.5 s on [m/s].
    beside: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug)]
struct Seen {
    /// Smallest bumper gap [m].
    gap: f64,
    /// Closing speed half a metre before the contact [m/s] (0 without one).
    hit: f64,
    /// Seconds of real braking (over 3 m/s^2).
    braked: f64,
}

/// The start of the back straight.
const S0: f64 = 330.0;

fn spec(name: &str) -> VehicleParams {
    let path = format!(
        "{}/../../assets/vehicles/{name}.spec.json",
        env!("CARGO_MANIFEST_DIR")
    );
    VehicleParams::from_json_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The follower's class: car, product settings and line.
const CLASSES: [&str; 3] = ["formula_x", "gt3_crest", "road_supra"];

fn run(name: &str, case: &Case, parts: u32) -> Seen {
    let track = load_track(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let mut w = World::new(track);
    let car = spec(name);
    let step = RacingLine::DEFAULT_STEP_M;
    let config = match name {
        "formula_x" => {
            w.attach_spectator_formula_line(&car, step).unwrap();
            Pb2Config::app(true, 5)
        }
        "road_supra" => {
            w.attach_road_grid_lines(std::slice::from_ref(&car), step)
                .unwrap();
            Pb2Config::app_road()
        }
        _ => {
            w.attach_racing_line(RacingLine::generate(w.track(), &car, step));
            Pb2Config::app_gt3(true, 5)
        }
    };
    let length = car.dimensions.length;
    let t_at = |w: &World, s: f64| w.racing_line().unwrap().trajectory().t_at(s);
    let (from, back) = case.beside.unwrap_or_default();
    let (t0, t1) = (t_at(&w, S0), t_at(&w, S0 + case.gap + length) + from);
    let model = DriverModel {
        error_rate: 0.0,
        ..DriverModel::balanced()
    };
    for (s, t, v, seed) in [
        (S0, t0, case.v, 21),
        (S0 + case.gap + length, t1, case.v_lead, 22),
    ] {
        w.spawn_with_driver_rolling(car.clone(), s, t, model, Rng::from_seed(seed), v)
            .unwrap();
    }
    if name == "road_supra" {
        w.prepare_road_grid();
    }
    config.apply_world_settings(&mut w);
    w.set_racecraft_parts(parts);
    let mut seen = Seen {
        gap: f64::INFINITY,
        hit: 0.0,
        braked: 0.0,
    };
    let mut near = None;
    let (mut target, mut before) = (case.v_lead, case.v);
    for tick in 0..60 * 7 {
        let time = tick as f64 / 60.0;
        let (e, l) = (w.vehicles()[0].coord, w.vehicles()[1].coord);
        let speed = |i: usize| w.vehicles()[i].vehicle.state().velocity.length();
        let (ve, vl) = (speed(0), speed(1));
        let ds = w.track().signed_delta_s(e.s, l.s);
        let same = (e.t - l.t).abs() < car.dimensions.width;
        if case.beside.is_some() {
            if ds < -length {
                break; // past
            }
        } else if ds < 0.0 || (e.t - l.t).abs() > car.dimensions.width + 0.1 {
            break; // it went past beside the lead: no longer a braking case
        }
        if same || case.beside.is_none() {
            seen.gap = seen.gap.min(ds - length);
        }
        if ds - length < 0.5 && near.is_none() && (same || case.beside.is_none()) {
            near = Some((ve - vl).max(0.01));
        }
        seen.braked += f64::from(u8::from((before - ve) * 60.0 > 3.0)) / 60.0;
        before = ve;
        let slope = match case.lead {
            Lead::Steady => 0.0,
            Lead::Dab { a, t, up } => {
                if time < t {
                    -a
                } else {
                    up
                }
            }
            Lead::Pulls { a } => a,
            Lead::Late { at, a } => {
                if time < at {
                    0.0
                } else {
                    -a
                }
            }
        };
        target = (target + slope / 60.0).max(0.0);
        let left = (from.abs() - back * (time - 0.2).max(0.0)).max(0.0) * from.signum();
        let to = t_at(&w, w.track().wrap_s(l.s + 12.0 + 0.4 * vl)) + left;
        let frame = w.track().frame_at(l.s);
        let yaw =
            w.vehicles()[1].vehicle.state().yaw() - (-frame.tangent.z).datan2(frame.tangent.x);
        let aim = (to - l.t).datan2(12.0 + 0.4 * vl);
        let error = target - vl;
        let command = ControlInput {
            steer: (-(aim - yaw) * 1.2).clamp(-0.3, 0.3),
            throttle: (0.15 + 0.6 * error).clamp(0.0, 1.0),
            brake: if error < -0.05 {
                (0.12 * -error + 0.08 * -slope.min(0.0)).clamp(0.0, 1.0)
            } else {
                0.0
            },
            gear: 1 + (vl / 13.0).min(4.0) as i8,
            ..Default::default()
        };
        w.step_sim_tick_with_overrides(&[None, Some(command)]);
        if ds.abs() <= length && (e.t - l.t).abs() < car.dimensions.width {
            seen.hit = near.unwrap_or(ve - vl).max(0.01);
            seen.gap = 0.0;
            break;
        }
    }
    seen
}

/// The parts that act on the pedals only (`racecraft::part`: RUNNING, BRAKES, LIFT): the follower
/// stays behind instead of driving past.
const PEDALS: u32 = 2 | 8 | 32;

fn grid() -> Vec<Case> {
    let mut out = Vec::new();
    let case = |v, v_lead, gap, lead| Case {
        v,
        v_lead,
        gap,
        lead,
        beside: None,
    };
    // Stopped and very slow cars.
    for v in [25.0, 40.0, 55.0] {
        for (v_lead, gap) in [(0.0, 150.0), (2.0, 100.0), (5.0, 150.0), (12.0, 60.0)] {
            out.push(case(v, v_lead, gap, Lead::Steady));
        }
    }
    // The cases of the contract's reviews.
    out.push(case(50.0, 28.0, 60.0, Lead::Steady));
    out.push(case(60.0, 30.0, 90.0, Lead::Steady));
    out.push(case(60.0, 5.0, 220.0, Lead::Steady));
    out.push(case(
        63.88,
        61.05,
        35.66,
        Lead::Dab {
            a: 15.55,
            t: 7.0,
            up: 0.0,
        },
    ));
    for a in [1.0, 1.5] {
        out.push(case(60.0, 6.0, 200.0, Lead::Pulls { a }));
        out.push(case(50.0, 6.0, 150.0, Lead::Pulls { a }));
    }
    for v in [25.0, 40.0, 55.0] {
        for closing in [0.0, 6.0, 15.0] {
            for time in [0.35, 0.8, 1.6] {
                for lead in [
                    Lead::Steady,
                    Lead::Dab {
                        a: 4.0,
                        t: 1.5,
                        up: 3.0,
                    },
                    Lead::Dab {
                        a: 9.0,
                        t: 1.0,
                        up: 3.0,
                    },
                    Lead::Dab {
                        a: 9.0,
                        t: 7.0,
                        up: 0.0,
                    },
                ] {
                    out.push(case(v, v - closing, v * time, lead));
                }
            }
        }
    }
    out
}

/// Every case of every class with the switch off and with each of `parts` on.
fn runs(cases: fn() -> Vec<Case>, parts: &[u32]) -> Vec<(&'static str, Case, Seen, Vec<Seen>)> {
    let jobs: Vec<(&str, Case)> = CLASSES
        .iter()
        .flat_map(|name| cases().into_iter().map(|c| (*name, c)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let rows = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((name, case)) = jobs.get(i) else {
                    break;
                };
                let on = parts.iter().map(|&p| run(name, case, p)).collect();
                let row = (i, run(name, case, 0), on);
                rows.lock().unwrap().push(row);
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by_key(|r| r.0);
    jobs.into_iter()
        .zip(rows)
        .map(|((name, case), (_, off, on))| (name, case, off, on))
        .collect()
}

/// No class touches more often with `parts` on than with the switch off, nor in more than one case
/// in `rare` where it did not.
fn no_more_contacts(cases: fn() -> Vec<Case>, looks: &[(&str, u32, usize)]) {
    let parts: Vec<u32> = looks.iter().map(|l| l.1).collect();
    let rows = runs(cases, &parts);
    let mut bad = Vec::new();
    for (k, class) in (0..looks.len()).flat_map(|k| CLASSES.map(|c| (k, c))) {
        let (what, _, rare) = looks[k];
        let (mut n, mut off, mut on, mut new) = (0, 0, 0, 0);
        for (_, c, a, b) in rows.iter().filter(|r| r.0 == class) {
            let b = b[k];
            n += 1;
            off += usize::from(a.hit > 0.0);
            on += usize::from(b.hit > 0.0);
            if a.hit == 0.0 && b.hit > 0.0 {
                new += 1;
                println!(
                    "new {what} {class} v {} lead {} gap {:.1} {:?} beside {:?}: {:.1} m/s",
                    c.v, c.v_lead, c.gap, c.lead, c.beside, b.hit
                );
            }
        }
        let text = format!("{what} {class}: {n} cases, contacts off {off}, on {on}, new {new}");
        println!("{text}");
        if on > off || new * rare > n {
            bad.push(text);
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Leads that begin to brake while the ego comes up to them.
fn late() -> Vec<Case> {
    let mut out = Vec::new();
    for v in [30.0, 38.0, 50.0] {
        for closing in [0.0, 3.0, 4.9, 8.0] {
            for time in [0.5, 0.8, 1.4] {
                for at in [0.5, 1.2, 2.0] {
                    for a in [6.0, 9.0] {
                        out.push(Case {
                            v,
                            v_lead: v - closing,
                            gap: v * time,
                            lead: Lead::Late { at, a },
                            beside: None,
                        });
                    }
                }
            }
        }
    }
    out
}

/// Slower cars that drive beside the line.
fn beside() -> Vec<Case> {
    let mut out = Vec::new();
    for v in [30.0, 36.0, 42.0, 45.0, 52.0] {
        for closing in [6.0, 10.0, 15.0, 20.0] {
            for time in [1.1, 1.5, 2.0] {
                for at in [-3.0, -2.0, -1.0, 1.0, 1.5, 2.0] {
                    out.push(Case {
                        v,
                        v_lead: v - closing,
                        gap: v * time,
                        lead: Lead::Steady,
                        beside: Some((at, 0.0)),
                    });
                }
            }
        }
    }
    out
}

/// Cars that come over to the line in front of the ego, looking at nobody; half of them brake.
fn cut_in() -> Vec<Case> {
    let mut out = Vec::new();
    for v in [35.0, 45.0, 60.0] {
        for closing in [3.0, 8.0, 15.0, 25.0] {
            for time in [0.6, 1.0, 1.6] {
                for from in [-3.6, -2.6, 2.6, 3.6] {
                    for speed in [1.5, 3.0] {
                        for lead in [Lead::Steady, Lead::Late { at: 0.8, a: 7.0 }] {
                            out.push(Case {
                                v,
                                v_lead: v - closing,
                                gap: v * time,
                                lead,
                                beside: Some((from, speed)),
                            });
                        }
                    }
                }
            }
        }
    }
    out
}

#[test]
fn a_lead_that_brakes_later_is_not_hit_more_often() {
    no_more_contacts(
        late,
        &[("late, pedals", PEDALS, 100), ("late, all", u32::MAX, 100)],
    );
}

#[test]
fn a_slower_car_beside_the_line_is_not_hit_more_often() {
    no_more_contacts(beside, &[("beside, all", u32::MAX, 100)]);
}

/// The ego may be beside the car that comes over, which then drives into it: no limit on new ones.
#[test]
fn a_car_that_comes_over_is_not_hit_more_often() {
    no_more_contacts(
        cut_in,
        &[
            ("cut in, pedals", PEDALS, 100),
            ("cut in, all", u32::MAX, 1),
        ],
    );
}

#[test]
fn the_reworked_brakes_never_cost_the_gap() {
    let rows = runs(grid, &[PEDALS]);
    let mut bad = Vec::new();
    let mut braked = [0.0; 2];
    for (name, c, off, on) in &rows {
        let on = on[0];
        let text = format!(
            "{name:10} v {:5.2} lead {:5.2} gap {:6.2} {:?}: off {off:?} on {on:?}",
            c.v, c.v_lead, c.gap, c.lead
        );
        println!("{text}");
        braked[0] += off.braked;
        braked[1] += on.braked;
        // Two centimetres and 0.1 m/s are the scatter of the same braking.
        if on.gap < off.gap.min(1.0) - 0.02 || on.hit > off.hit + 0.1 {
            bad.push(text);
        }
    }
    println!("braking time off {:.1} s, on {:.1} s", braked[0], braked[1]);
    assert!(bad.is_empty(), "{} cases:\n{}", bad.len(), bad.join("\n"));
}
