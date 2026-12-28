//! Per-race totals for comparing two collision-box layouts on the shipped presets
//! (`docs/car-references/gt3/measurements/STAGE2-COLLISION.md`, V4).
//! `collision_eval <gt3|road|formula> <first seed> <seeds>` prints one CSV row per race.
use sim_core::VehicleId;
use sim_math::Vec3;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS, DNF_NONE, RUN_RUNNING};
use sim_track::venue::VenueSpec;

#[cfg(feature = "snapshot-file-tools")]
#[path = "support/window.rs"]
mod snapshot_window;

const LAPS: u32 = 5;
const MAX_TICKS: u32 = 60 * 900;
/// A change of ground speed in one tick beyond tyres and brakes: 1 m/s in 1/60 s.
const JOLT_MPS: f64 = 1.0;

fn vec(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

// The first crossing in a post-green restored interval completes a lap
// that may have begun before the checkpoint. Exclude it conservatively.
fn interval_lap_eligible(skip_first: &mut bool, start_stops: &mut u32, now_stops: u32) -> bool {
    let eligible = !*skip_first && *start_stops == now_stops;
    *skip_first = false;
    *start_stops = now_stops;
    eligible
}

fn race(
    class: &str,
    seed: u64,
    v2: bool,
    #[cfg(feature = "snapshot-file-tools")] window: Option<&snapshot_window::Window>,
) -> String {
    let read = |f: &str| std::fs::read_to_string(std::path::Path::new("assets").join(f)).unwrap();
    let (spec, mut cfg) = match class {
        "gt3" => (
            "gt_proto_a",
            Pb2Config::app_gt3(true, LAPS).with_desktop_pits(),
        ),
        "road" => ("gt_proto_a", Pb2Config::app_road_laps(LAPS)),
        "formula" => ("formula_x", Pb2Config::app(false, LAPS).with_desktop_pits()),
        _ => panic!("gt3, road or formula"),
    };
    cfg.racecraft_v2 = v2;
    let mut r = RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json"),
        &read(&format!("vehicles/{spec}.spec.json")),
        &read("tracks/aoyama_ring.pit.json"),
        seed,
        StrategyArm::All,
        &cfg,
    )
    .unwrap();
    r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json"))
        .unwrap();
    r.configure_contact_consequence(true);
    #[cfg(feature = "snapshot-file-tools")]
    let (limit, initial_passes) = if let Some(window) = window {
        r = window
            .resume(&r)
            .expect("snapshot matches the collision_eval race");
        (window.ticks, r.passes().len())
    } else {
        (MAX_TICKS, 0)
    };
    #[cfg(not(feature = "snapshot-file-tools"))]
    let (limit, initial_passes) = (MAX_TICKS, 0);
    #[cfg(feature = "snapshot-file-tools")]
    let interval = window.is_some();
    #[cfg(not(feature = "snapshot-file-tools"))]
    let interval = false;
    let mut skip_first_lap = [interval && r.green_tick().is_some(); CARS];
    let mut lap_start_stops = [0u32; CARS];
    for st in r.car_status() {
        lap_start_stops[st.car as usize] = st.stops;
    }
    let spec = VenueSpec::from_json(&read("tracks/aoyama_ring.venue.json")).unwrap();
    let mut strips = spec.bake(r.world().track()).unwrap();
    strips.retain(|b| !b.two_sided);
    let mut outside = [false; CARS]; // CG behind a one-sided wall at any sample
    let mut touch = [0u32; CARS]; // ticks since the last contact, plus one
    if initial_passes != 0 || r.sim_tick() != 0 {
        for (car, previous) in touch.iter_mut().enumerate() {
            if r.world()
                .last_vehicle_contact(VehicleId(car))
                .is_some_and(|wrench| wrench.force.length() >= 1000.0)
            {
                *previous = 60;
            }
        }
    }
    let mut wall = [0u32; CARS];
    let mut slow = [0u32; CARS];
    let (mut contacts, mut hard, mut walls, mut stuck) = (0u32, 0u32, 0u32, [false; CARS]);
    let mut vel: Vec<_> = r
        .world()
        .vehicles()
        .iter()
        .map(|e| e.vehicle.state().velocity)
        .collect();
    let mut best = [f64::NAN; CARS];
    let mut lap_sum = (0.0, 0u32);
    let mut last_laps = [0u32; CARS];
    for (lap, status) in last_laps.iter_mut().zip(r.car_status()) {
        *lap = status.laps;
    }
    let (mut bad, mut end) = (0u32, limit);
    for tick in 1..=limit {
        r.step(1);
        for c in 0..CARS {
            let force = r
                .world()
                .last_vehicle_contact(VehicleId(c))
                .map_or(0.0, |w| w.force.length());
            if force >= 1000.0 {
                contacts += u32::from(touch[c] == 0);
                touch[c] = 60;
                hard += u32::from(force >= 100_000.0);
            } else {
                touch[c] = touch[c].saturating_sub(1);
            }
            let v = r.world().vehicles()[c].vehicle.state().velocity;
            bad += u32::from(!v.is_finite());
            if (v - vel[c]).length() > JOLT_MPS && touch[c] == 0 {
                walls += u32::from(wall[c] == 0);
                wall[c] = 60;
            } else {
                wall[c] = wall[c].saturating_sub(1);
            }
            vel[c] = v;
        }
        if !r.sim_tick().is_multiple_of(6) {
            continue;
        }
        for (c, out) in outside.iter_mut().enumerate() {
            let e = &r.world().vehicles()[c];
            let p = e.vehicle.state().position;
            for w in strips.iter().flat_map(|b| b.stations.windows(2)) {
                let (a, b) = (vec(w[0].bottom), vec(w[1].bottom));
                let (edge, n) = ((b - a).xz(), vec(w[0].inward).xz());
                let u = (p - a).xz().dot(edge) / edge.length_squared();
                let depth = (p - a).xz().dot(n);
                *out |= (0.0..=1.0).contains(&u) && (-5.0..-0.05).contains(&depth);
            }
        }
        let st = r.car_status();
        let green = r.green_tick().is_some_and(|g| r.sim_tick() > g + 600);
        let mut done = 0;
        for c in &st {
            let i = c.car as usize;
            if c.laps != last_laps[i] {
                last_laps[i] = c.laps;
                let clean = if interval {
                    interval_lap_eligible(&mut skip_first_lap[i], &mut lap_start_stops[i], c.stops)
                } else {
                    c.stops == 0
                };
                if c.laps >= 2 && c.last_lap_s.is_finite() && clean && c.laps <= LAPS {
                    lap_sum = (lap_sum.0 + c.last_lap_s, lap_sum.1 + 1);
                    best[i] = best[i].min(c.last_lap_s);
                }
            }
            let racing = c.run_state == RUN_RUNNING && c.laps <= LAPS && c.pit_phase == 0;
            slow[i] = if green && racing && c.speed_mps < 0.5 {
                slow[i] + 6
            } else {
                0
            };
            stuck[i] |= slow[i] >= 60 * 60;
            done += u32::from(c.laps > LAPS || c.dnf_reason != DNF_NONE);
        }
        if done == CARS as u32 {
            end = tick;
            break;
        }
    }
    let st = r.car_status();
    let dnf = st.iter().filter(|c| c.dnf_reason != DNF_NONE).count();
    let finished = st
        .iter()
        .filter(|c| c.dnf_reason == DNF_NONE && c.laps > LAPS)
        .count();
    let mut b: Vec<f64> = best.iter().copied().filter(|x| x.is_finite()).collect();
    b.sort_by(f64::total_cmp);
    format!(
        "{class},{seed},{finished},{dnf},{contacts},{hard},{walls},{},{bad},{},{},{:.3},{:.3},{:.1}",
        stuck.iter().filter(|x| **x).count(),
        outside.iter().filter(|x| **x).count(),
        r.passes().len() - initial_passes,
        if interval && lap_sum.1 == 0 { f64::NAN } else { lap_sum.0 / f64::from(lap_sum.1.max(1)) },
        b.get(b.len() / 2).copied().unwrap_or(f64::NAN),
        f64::from(end) / 60.0,
    )
}

fn main() {
    #[allow(unused_mut)]
    let mut a: Vec<String> = std::env::args().collect();
    #[cfg(feature = "snapshot-file-tools")]
    let window = snapshot_window::Window::parse(&mut a).expect("valid interval arguments");
    #[cfg(not(feature = "snapshot-file-tools"))]
    if a.iter().any(|arg| arg == "--from" || arg == "--for") {
        eprintln!("snapshot intervals require --features snapshot-file-tools");
        std::process::exit(2);
    }
    let (class, first, n): (&str, u64, u64) = (&a[1], a[2].parse().unwrap(), a[3].parse().unwrap());
    let v2 = a.get(4).is_some_and(|x| x == "v2");
    #[cfg(feature = "snapshot-file-tools")]
    let window = window.as_ref();
    #[cfg(feature = "snapshot-file-tools")]
    if window.is_some() {
        assert_eq!(n, 1, "a snapshot identifies one race");
        println!("# diagnostic carry-over; interval counts; not valid for gates");
    }
    #[cfg(feature = "snapshot-file-tools")]
    if window.is_some() {
        println!("class,seed,race_total_finished,race_total_dnf,interval_contacts,interval_hard_ticks,interval_walls,interval_stuck,interval_nonfinite,interval_outside,interval_passes,contained_lap_mean,contained_best_median,interval_end_s");
    } else {
        println!("class,seed,finished,dnf,contacts,hard_ticks,walls,stuck,nonfinite,outside,passes,lap_mean,best_median,end_s");
    }
    #[cfg(not(feature = "snapshot-file-tools"))]
    println!("class,seed,finished,dnf,contacts,hard_ticks,walls,stuck,nonfinite,outside,passes,lap_mean,best_median,end_s");
    std::thread::scope(|s| {
        let races: Vec<_> = (first..first + n)
            .map(|k| {
                s.spawn(move || {
                    race(
                        class,
                        k,
                        v2,
                        #[cfg(feature = "snapshot-file-tools")]
                        window,
                    )
                })
            })
            .collect();
        for r in races {
            println!("{}", r.join().unwrap());
        }
    });
}

#[cfg(test)]
mod interval_tests {
    use super::*;
    #[test]
    fn lap_begun_before_restore_or_with_new_pit_stop_is_not_contained_clean_lap() {
        let (mut skip, mut stops) = (true, 2);
        assert!(!interval_lap_eligible(&mut skip, &mut stops, 2));
        assert!(interval_lap_eligible(&mut skip, &mut stops, 2));
        assert!(!interval_lap_eligible(&mut skip, &mut stops, 3));
        assert!(interval_lap_eligible(&mut skip, &mut stops, 3));
    }
}
