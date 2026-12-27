//! Per-race totals for comparing two collision-box layouts on the shipped presets
//! (`docs/car-references/gt3/measurements/STAGE2-COLLISION.md`, V4).
//! `collision_eval <gt3|road|formula> <first seed> <seeds>` prints one CSV row per race.
use sim_core::VehicleId;
use sim_math::Vec3;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS, DNF_NONE, RUN_RUNNING};
use sim_track::venue::VenueSpec;

const LAPS: u32 = 5;
const MAX_TICKS: u32 = 60 * 900;
/// A change of ground speed in one tick beyond tyres and brakes: 1 m/s in 1/60 s.
const JOLT_MPS: f64 = 1.0;

fn vec(a: [f64; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

fn race(class: &str, seed: u64, v2: bool) -> String {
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
    let spec = VenueSpec::from_json(&read("tracks/aoyama_ring.venue.json")).unwrap();
    let mut strips = spec.bake(r.world().track()).unwrap();
    strips.retain(|b| !b.two_sided);
    let mut outside = [false; CARS]; // CG behind a one-sided wall at any sample
    let mut touch = [0u32; CARS]; // ticks since the last contact, plus one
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
    let (mut bad, mut end) = (0u32, MAX_TICKS);
    for tick in 1..=MAX_TICKS {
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
        if tick % 6 != 0 {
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
        let green = r.green_tick().is_some_and(|g| u64::from(tick) > g + 600);
        let mut done = 0;
        for c in &st {
            let i = c.car as usize;
            if c.laps != last_laps[i] {
                last_laps[i] = c.laps;
                if c.laps >= 2 && c.last_lap_s.is_finite() && c.stops == 0 && c.laps <= LAPS {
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
        r.passes().len(),
        lap_sum.0 / f64::from(lap_sum.1.max(1)),
        b.get(b.len() / 2).copied().unwrap_or(f64::NAN),
        f64::from(end) / 60.0,
    )
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (class, first, n): (&str, u64, u64) = (&a[1], a[2].parse().unwrap(), a[3].parse().unwrap());
    let v2 = a.get(4).is_some_and(|x| x == "v2");
    println!("class,seed,finished,dnf,contacts,hard_ticks,walls,stuck,nonfinite,outside,passes,lap_mean,best_median,end_s");
    std::thread::scope(|s| {
        let races: Vec<_> = (first..first + n)
            .map(|k| s.spawn(move || race(class, k, v2)))
            .collect();
        for r in races {
            println!("{}", r.join().unwrap());
        }
    });
}
