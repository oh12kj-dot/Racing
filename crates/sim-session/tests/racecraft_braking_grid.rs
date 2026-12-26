//! Closed-loop braking grid of the driving rework (docs/driving/DESIGN-CONTRACT.md section 6):
//! one follower with its real perception (delay and noise), planner, controller and vehicle behind
//! a scripted lead on the line. With the switch on it must not come closer than
//! `min(the smallest gap with the switch off, 1 m)`, must not touch where it did not, and must not
//! hit harder where it did.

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
}

struct Case {
    v: f64,
    v_lead: f64,
    gap: f64,
    lead: Lead,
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
    let (t0, t1) = (t_at(&w, S0), t_at(&w, S0 + case.gap + length));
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
        if ds < 0.0 || (e.t - l.t).abs() > car.dimensions.width + 0.1 {
            break; // it went past beside the lead: no longer a braking case
        }
        seen.gap = seen.gap.min(ds - length);
        if ds - length < 0.5 && near.is_none() {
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
        };
        target = (target + slope / 60.0).max(0.0);
        let to = t_at(&w, w.track().wrap_s(l.s + 12.0 + 0.4 * vl));
        let frame = w.track().frame_at(l.s);
        let yaw = w.vehicles()[1].vehicle.state().yaw() - (-frame.tangent.z).datan2(frame.tangent.x);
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
        if ds <= length && (e.t - l.t).abs() < car.dimensions.width {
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
    };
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

#[test]
fn the_reworked_brakes_never_cost_the_gap() {
    let jobs: Vec<(&str, Case)> = CLASSES
        .iter()
        .flat_map(|name| grid().into_iter().map(|c| (*name, c)))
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
                let row = (i, run(name, case, 0), run(name, case, PEDALS));
                rows.lock().unwrap().push(row);
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by_key(|r| r.0);
    let mut bad = Vec::new();
    let mut braked = [0.0; 2];
    for (i, off, on) in &rows {
        let (name, c) = &jobs[*i];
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
