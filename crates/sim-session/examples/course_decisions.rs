//! D1: what every driver decided on every tick after the green, and the T4 start figures
//! (`docs/driving/2026-12-31/00-inventory.md`). It only reads the session.
//!
//! `cargo run --release -p sim-session --example course_decisions -- OUT_DIR key=value ...`
//!
//! class=gt3|formula|road|gt3+road|formula+gt3|formula+road|formula+gt3+road seed=N until_s=S
//! laps=N rain=0|1 gt3=a,b,.. road=a,b,.. (cars per model) pairs=0 (no contact observation)
//! track_name=NAME (the bundled circuit under another name, nothing else changed)
//!
//! Derived from `probe.rs` of the circuits work (circuits-20261230, target/.../t4-d1, not committed
//! there). OUT_DIR gets setup.txt, decisions.csv, pairs.csv, t4.csv and summary.txt.
use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::race_setup::*;
use sim_session::{RaceSession, CARS};
use sim_track::SurfaceKind;
use std::fmt::Write as _;
use std::io::Write as _;

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const VENUE: &str = include_str!("../../../assets/tracks/aoyama_ring.venue.json");
const GT: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const FORMULA: &str = include_str!("../../../assets/vehicles/formula_x.spec.json");

/// T4: a contact of at least this force; a car counts again after so many ticks without one.
const CONTACT_N: f64 = 1000.0;
const CONTACT_GAP_TICKS: u32 = 60;
/// T4: a car is stopped after so many ticks in a row at no more than this speed.
const STOPPED_MPS: f64 = 1.0;
const STOPPED_TICKS: u32 = 3600;

const COLUMNS: &str = "tick,car,laps,s,t,t_ref,q,v,surface,white_right,white_left,\
path,owner,lane_x,lane_paired,lane_extended,lane_merge_x,lane_merge_target,merge_reason,\
yield_now,yield_car,rc_kind,rival,chosen_right,chosen_left,asked_right,asked_left,\
beside_right,beside_left,least_room,give_way_v,give_way_car,\
rejoin,crawls,crawl_aid,\
plan_t,path_offset,v_target,safe_v,gap_coast,pedal_brake,pedal_lift,\
steer,throttle,brake,clutch,gear,drs,kn\n";

fn counts<const N: usize>(v: &str) -> [u8; N] {
    let c: Vec<u8> = v.split(',').map(|x| x.parse().unwrap()).collect();
    c.try_into().expect("one count per model")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = std::path::PathBuf::from(args.first().expect("course_decisions OUT_DIR key=value"));
    std::fs::create_dir_all(&out).unwrap();
    let get = |key: &str| {
        args[1..].iter().find_map(|a| {
            let (k, v) = a.split_once('=').expect("key=value");
            (k == key).then_some(v)
        })
    };
    let num = |key: &str, or: f64| get(key).map_or(or, |v| v.parse().expect("a number"));

    let class = get("class").unwrap_or("gt3");
    let mut setup = RaceSetup {
        class: match class {
            "gt3" => RaceClass::Gt3,
            "formula" => RaceClass::Formula,
            "road" => RaceClass::Road,
            _ => RaceClass::Mixed,
        },
        mix: match class {
            "formula+gt3" => MixPair::FormulaGt3,
            "formula+road" => MixPair::FormulaRoad,
            "formula+gt3+road" => MixPair::FormulaGt3Road,
            "gt3" | "formula" | "road" | "gt3+road" => MixPair::Gt3Road,
            _ => panic!("unknown class {class}"),
        },
        laps: num("laps", 5.0) as u32,
        pit: PitChoice::None,
        field_size: CARS as u32,
        ..RaceSetup::default()
    };
    setup.conditions.rain = num("rain", 0.0) != 0.0;
    if let Some(v) = get("gt3") {
        (setup.lineup, setup.gt3_counts) = (Lineup::Counts, counts(v));
    }
    if let Some(v) = get("road") {
        (setup.lineup, setup.road_counts) = (Lineup::Counts, counts(v));
    }
    let seed: u64 = get("seed").map_or(42, |v| v.parse().unwrap());
    let last = (num("until_s", 60.0) * 60.0) as u64;

    let track = get("track_name").map_or(TRACK.to_string(), |name| {
        const FIELD: &str = r#""name": "Aoyama Ring""#;
        assert_eq!(TRACK.matches(FIELD).count(), 1, "one name in the asset");
        TRACK.replace(FIELD, &format!(r#""name": "{name}""#))
    });
    let race = resolve(&setup, seed).unwrap_or_else(|r| panic!("{}", r.text()));
    let spec = if setup.class == RaceClass::Formula {
        FORMULA
    } else {
        GT
    };
    let mut s = RaceSession::new_from_resolved(&track, spec, PIT, seed, &race).expect("race");
    s.configure_venue_walls(VENUE).unwrap();
    // The observation knows the bundled circuit by its name too: another name has no pairs.csv.
    let observed = num("pairs", 1.0) != 0.0 && s.enable_contact_observation().is_ok();
    std::fs::write(
        out.join("setup.txt"),
        format!(
            "{}\nseed {seed}\ntrack {}\npairs {observed}\n{setup:#?}\n{race:#?}\n",
            args[1..].join(" "),
            s.world().track().name(),
        ),
    )
    .unwrap();

    let file = |name: &str| {
        std::io::BufWriter::new(std::fs::File::create(out.join(name)).expect("a file"))
    };
    let mut decisions = file("decisions.csv");
    decisions.write_all(COLUMNS.as_bytes()).unwrap();
    let mut pairs = file("pairs.csv");
    writeln!(pairs, "tick,substep,a,b,force_n").unwrap();

    let n = s.cars();
    // The lane last seen, and whether it is a paired and an extended one: these two are not public,
    // so they are read from its text, once per change.
    let mut lanes: Vec<Option<sim_driver::LanePath>> = vec![None; n];
    let mut lane_flags = vec![(0u8, 0u8); n];
    let mut yields = vec![0u32; n];
    let (mut touching, mut contacts) = (vec![0u32; n], vec![0u32; n]);
    let mut first_contact: Option<(u64, usize)> = None;
    let (mut slow, mut stopped) = (vec![0u32; n], vec![false; n]);
    let mut line = String::new();
    loop {
        if observed {
            s.try_step_with_contact_observation(1).unwrap();
        } else {
            s.step(1);
        }
        let Some(green) = s.green_tick() else {
            continue;
        };
        let tick = s.sim_tick() - green;
        let world = s.world();
        let track = world.track();
        for c in world.last_contact_substeps() {
            let p = c.pair;
            writeln!(pairs, "{tick},{},{},{},{}", c.substep, p.a, p.b, p.force_n).unwrap();
        }
        for (i, entry) in world.vehicles().iter().enumerate() {
            let id = VehicleId(i);
            let driver = world.driver(id).unwrap();
            let line_of = world.racing_line_of(id).unwrap();
            let (station, t) = (entry.coord.s, entry.coord.t);
            let t_ref = line_of.trajectory().t_at(station);
            let (right, left) = line_of.corridor().white_bounds(station);
            let v = entry.vehicle.state().forward_speed();
            let surface = track.surface_at(entry.coord);
            let (plan, rc, input) = (
                driver.plan(),
                driver.racecraft_trace(),
                world.last_tick_inputs()[i],
            );
            let kn = world
                .last_vehicle_contact(id)
                .map_or(0.0, |c| c.force.length());
            if kn >= CONTACT_N {
                if touching[i] == 0 {
                    contacts[i] += 1;
                    first_contact.get_or_insert((tick, i));
                }
                touching[i] = CONTACT_GAP_TICKS;
            } else {
                touching[i] = touching[i].saturating_sub(1);
            }
            slow[i] = if v.abs() <= STOPPED_MPS {
                slow[i] + 1
            } else {
                0
            };
            stopped[i] |= slow[i] >= STOPPED_TICKS;

            line.clear();
            write!(
                line,
                "{tick},{i},{},{station},{t},{t_ref},{},{v},{surface:?},{right},{left},",
                entry.laps_completed,
                t - t_ref,
            )
            .unwrap();
            let (path, owner, offset) = plan.offset.map_or(("None", "None".into(), 0.0), |p| {
                let kind = match p.lateral {
                    LateralPath::Offset(_) => "Offset",
                    LateralPath::Settling(_) => "Settling",
                    LateralPath::Lane(_) => "Lane",
                    LateralPath::Share(_) => "Share",
                };
                (kind, format!("{:?}", p.owner), p.lateral.dt(track, station))
            });
            let lane = plan.offset.and_then(|p| match p.lateral {
                LateralPath::Lane(l) => Some(l),
                _ => None,
            });
            if let Some(l) = lane.filter(|_| lanes[i] != lane) {
                let text = format!("{l:?}");
                let is = |name: &str| {
                    assert!(text.contains(name), "no {name} in the lane");
                    u8::from(text.contains(&format!("{name}: true")))
                };
                lane_flags[i] = (is("paired_start"), is("extended"));
                lanes[i] = lane;
            }
            let reason = driver.lane_debug().0.map_or(0, |d| d.2);
            match lane {
                Some(l) => {
                    let (mx, mt) = l.merge.map_or((-1.0, 0.0), |m| (m.x_m, m.target));
                    write!(
                        line,
                        "{path},{owner},{},{},{},{mx},{mt},{reason},",
                        l.x(track, station),
                        lane_flags[i].0,
                        lane_flags[i].1,
                    )
                }
                None => write!(line, "{path},{owner},-1,0,0,-1,0,{reason},"),
            }
            .unwrap();
            let (yield_ticks, yield_car) = driver.start_yield_debug();
            let yielding = yield_ticks > yields[i];
            yields[i] = yield_ticks;
            write!(
                line,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},",
                u8::from(yielding),
                yield_car.filter(|_| yielding).map_or(0, |c| c + 1),
                rc.kind,
                rc.rival,
                rc.chosen.0,
                rc.chosen.1,
                rc.asked.0,
                rc.asked.1,
                rc.beside.0,
                rc.beside.1,
                rc.least_room,
                rc.give_way.0,
                rc.give_way.1,
            )
            .unwrap();
            let rejoin = driver.rejoin_status().0;
            // The crawl alone drives first gear with the clutch closed on gravel in a rejoin; above
            // its usual throttle it is the aid.
            let aid = rejoin
                && driver.rejoin_crawls() > 0
                && surface == SurfaceKind::Gravel
                && input.gear == 1
                && input.clutch == 0.0
                && input.throttle > 0.32;
            let (pedal_brake, pedal_lift) = plan.pedals.unwrap_or((f64::NAN, f64::NAN));
            writeln!(
                line,
                "{},{},{},{},{offset},{},{},{},{pedal_brake},{pedal_lift},{},{},{},{},{},{},{}",
                u8::from(rejoin),
                driver.rejoin_crawls(),
                u8::from(aid),
                plan.t_target,
                plan.v_target,
                plan.safe_v,
                u8::from(plan.gap_coast),
                input.steer,
                input.throttle,
                input.brake,
                input.clutch,
                input.gear,
                u8::from(input.drs),
                kn / 1000.0,
            )
            .unwrap();
            decisions.write_all(line.as_bytes()).unwrap();
        }
        if tick >= last {
            break;
        }
    }
    decisions.flush().unwrap();
    pairs.flush().unwrap();

    let mut t4 = String::from("car,class,model,contacts,stopped,slow_ticks_at_end\n");
    for i in 0..n {
        writeln!(
            t4,
            "{i},{:?},{},{},{},{}",
            race.field[i].class,
            race.field[i].model,
            contacts[i],
            u8::from(stopped[i]),
            slow[i],
        )
        .unwrap();
    }
    std::fs::write(out.join("t4.csv"), t4).unwrap();
    let summary = format!(
        "class {class} seed {seed} ticks {last} contacts {} stopped {} slow_at_end {} first_contact {}\n",
        contacts.iter().sum::<u32>(),
        stopped.iter().filter(|x| **x).count(),
        slow.iter().filter(|x| **x > 0).count(),
        first_contact.map_or("-".into(), |(t, i)| format!("{t}:{i}")),
    );
    std::fs::write(out.join("summary.txt"), &summary).unwrap();
    print!("{summary}");
}
