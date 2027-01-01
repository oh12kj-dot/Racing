//! Runs one race of a `RaceSetup` and writes what every car did on every lap
//! (`docs/race-setup/2026-12-27/DESIGN-CONTRACT.md`, chapters 4, 4b and 12).
//!
//! `cargo run --release -p sim-session --example setup_probe -- OUT_DIR key=value ...`
//!
//! class=gt3|formula|road|gt3+road|formula+gt3|formula+road|formula+gt3+road laps=N pit=auto|none|optional|mandatory rain=0|1 n=CARS seed=N
//! gt3=a,b,.. road=a,b,.. (cars per model) shuffled=0|1 three=0|1
//! until_lap=N (stops when every running car has finished racing lap N) until_s=S (after green)
//! until_leader=N (stops when the first car has finished racing lap N) log=1 (log.csv, 10 Hz, every car)
//! until_m=M (stops when every running car is M metres past its grid slot)
//! driver=P,B,C (one car: a driver of balanced abilities with this pace, braking and cornering)
//! Tests only: wear0=W (wear of the first tyres) skill=S (braking and cornering skill of all)
//! strategy=1 (the team strategy decides the stops)
//! stay=1 (nobody stops, on the tyres of the chosen pit rule)
//! stop=LAP (every car stops on it) load=heavy|middle|light (start fuel of all)
//! qualify=1 (the grid is set by a qualifying session; writes qualifying.csv) slow_first=1
//! aside=1 (the blue flag of a faster class reaches the driver) race_all=1 (the classes race each other)
//! unscaled=1 (the race without the tyre and fuel scale) fuel=KG (start fuel of all)
//! track=ID track_dir=PATH (selected circuit with its own tracks.json, requires snapshot-tools)
//! white=1 records starts of excursions at least 1 m beyond the white line
//! resume_s=S saves and strictly reloads at S seconds after green (snapshot-file-tools)
//! proof_ticks=N records a state fingerprint at every tick through tick N (snapshot-tools)
//!
//! OUT_DIR gets setup.txt, laps.csv and summary.txt.
use sim_core::VehicleId;
use sim_session::race_setup::*;
use sim_session::{RaceSession, CARS};
use sim_track::SurfaceKind;
use std::fmt::Write as _;

const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
const VENUE: &str = include_str!("../../../assets/tracks/aoyama_ring.venue.json");
const GT: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const FORMULA: &str = include_str!("../../../assets/vehicles/formula_x.spec.json");

#[derive(Clone, Default)]
struct Lap {
    contact_ticks: u32,
    contacts: u32,
    off_ticks: u32,
    offs: u32,
    recoveries: u32,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = args
        .first()
        .filter(|arg| !arg.starts_with("track="))
        .expect("usage: setup_probe OUT_DIR [key=value ...]");
    let out = std::path::PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    let get = |key: &str| {
        args[1..].iter().find_map(|a| {
            let (k, v) = a.split_once('=').expect("key=value");
            (k == key).then(|| v.to_string())
        })
    };
    let num = |key: &str| get(key).map(|v| v.parse::<f64>().expect("a number"));
    let on = |key: &str| num(key).is_some_and(|v| v != 0.0);
    fn counts<const N: usize>(v: Option<String>) -> Option<[u8; N]> {
        v.map(|v| {
            let c: Vec<u8> = v.split(',').map(|x| x.parse().unwrap()).collect();
            c.try_into().expect("one count per model")
        })
    }
    let mut setup = RaceSetup {
        class: match get("class").as_deref() {
            Some("formula") => RaceClass::Formula,
            Some("road") => RaceClass::Road,
            Some("gt3+road" | "formula+gt3" | "formula+road" | "formula+gt3+road") => {
                RaceClass::Mixed
            }
            _ => RaceClass::Gt3,
        },
        laps: num("laps").unwrap_or(5.0) as u32,
        pit: match get("pit").as_deref() {
            Some("none") => PitChoice::None,
            Some("optional") => PitChoice::Optional,
            Some("mandatory") => PitChoice::Mandatory,
            _ => PitChoice::Auto,
        },
        field_size: num("n").unwrap_or(CARS as f64) as u32,
        ..RaceSetup::default()
    };
    setup.mix = match get("class").as_deref() {
        Some("formula+gt3") => MixPair::FormulaGt3,
        Some("formula+road") => MixPair::FormulaRoad,
        Some("formula+gt3+road") => MixPair::FormulaGt3Road,
        _ => MixPair::Gt3Road,
    };
    setup.conditions.rain = on("rain");
    setup.strategy_v2 = on("strategy");
    if on("shuffled") {
        setup.grid = GridOrder::Shuffled;
    }
    if on("three") {
        setup.lineup = Lineup::AutoThree;
    }
    if let Some(c) = counts(get("gt3")) {
        (setup.lineup, setup.gt3_counts) = (Lineup::Counts, c);
    }
    if let Some(c) = counts(get("road")) {
        (setup.lineup, setup.road_counts) = (Lineup::Counts, c);
    }
    let seed = num("seed").unwrap_or(f64::from(0x6C0A_0051u32)) as u64;
    let initial_settings = |race: &mut Resolved| {
        if let Some(w) = num("wear0") {
            race.start_tyre_wear = w;
        }
        race.skill = num("skill");

        if let Some(v) = get("driver") {
            let v: Vec<f64> = v.split(',').map(|x| x.parse().expect("a number")).collect();
            assert!(
                v.len() == 3 && race.field.len() == 1,
                "driver=P,B,C with n=1"
            );
            let mut model = sim_core::DriverModel::balanced();
            (model.pace, model.braking_skill, model.cornering_skill) = (v[0], v[1], v[2]);
            model.validate().expect("abilities within 0..1");
            race.attack_driver = Some((0, model));
        }
        if on("stay") {
            race.config.pit_call_policy = sim_session::PitCallPolicy::Disabled;
        }
        if let Some(kg) = num("fuel") {
            race.start_fuel_kg.fill(kg);
        }
    };
    let laps_requested = setup.laps;
    let service_settings = |race: &mut Resolved| {
        race.stop_lap = num("stop").map(|v| v as u32);
        if let Some(load) = get("load") {
            let less = match load.as_str() {
                "heavy" => 0.0,
                "middle" => 0.5,
                "light" => 1.0,
                _ => panic!("load=heavy|middle|light"),
            };
            race.set_load(laps_requested, less);
        }
    };
    let spec = if setup.class == RaceClass::Formula {
        FORMULA
    } else {
        GT
    };
    let (mut s, race) = if let Some(id) = get("track") {
        #[cfg(not(feature = "snapshot-tools"))]
        panic!("selected course {id} requires --features snapshot-tools");
        #[cfg(feature = "snapshot-tools")]
        {
            use sim_session::CourseAssets;
            use sim_track::catalog::{TrackCatalog, TrackFileKind};
            assert!(
                !on("qualify"),
                "selected course probe does not run qualifying"
            );
            assert!(
                get("load").is_none(),
                "selected course probe uses fuel=KG for a specific fuel load"
            );
            assert!(
                setup.class != RaceClass::Mixed || !on("stay"),
                "selected course probe cannot disable automatic stops in a mixed field"
            );
            let dir = std::path::PathBuf::from(get("track_dir").expect("track_dir=PATH"));
            let read = |path: std::path::PathBuf| {
                std::fs::read_to_string(&path)
                    .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
            };
            let catalog = TrackCatalog::from_json(&read(dir.join("tracks.json"))).unwrap();
            let entry = catalog.select(&id).unwrap();
            let geometry_json = read(entry.file(&dir, TrackFileKind::Geometry));
            let pit_json = read(entry.file(&dir, TrackFileKind::Pit));
            let rules_json = read(entry.file(&dir, TrackFileKind::Rules));
            let venue_json = read(entry.file(&dir, TrackFileKind::Venue));
            let assets = CourseAssets {
                entry,
                geometry_json: &geometry_json,
                pit_json: &pit_json,
                rules_json: Some(&rules_json),
            };
            let (mut s, race) = RaceSession::new_course_probe(
                assets,
                spec,
                seed,
                &setup,
                !on("unscaled"),
                |race| {
                    initial_settings(race);
                    service_settings(race);
                },
            )
            .expect("selected course race");
            s.configure_venue_walls(&venue_json).unwrap();
            (s, race)
        }
    } else {
        let mut race = if on("unscaled") {
            resolve_without_wear(&setup, seed)
        } else {
            resolve(&setup, seed)
        }
        .unwrap_or_else(|r| panic!("{}", r.text()));
        initial_settings(&mut race);
        if on("qualify") {
            use sim_session::qualifying;
            setup.qualifying = true;
            if on("slow_first") {
                setup.mixed_grid = MixedGrid::SlowFirst;
            }
            let spec = if race.parts[0].class == RaceClass::Formula {
                FORMULA
            } else {
                GT
            };
            let course = qualifying::Course {
                track: TRACK,
                spec,
                pit: PIT,
                venue: Some(VENUE),
                contact_damage: false,
                rules: None,
            };
            let threads = num("threads").map_or_else(
                || std::thread::available_parallelism().map_or(1, |p| p.get().saturating_sub(2)),
                |v| v as usize,
            );
            let clock = std::time::Instant::now();
            let attacks = qualifying::run(&course, &race, seed, threads).expect("qualifying");
            let seconds = clock.elapsed().as_secs_f64();
            let times: Vec<_> = attacks.iter().map(|a| a.lap_ticks).collect();
            let grid = qualifying::grid(&race, &times, setup.mixed_grid);
            let mut csv = format!(
            "# threads {threads} seconds {seconds:.2}\ncar,class,model,lap_ticks,s1,s2,s3,grid\n"
        );
            for (i, a) in attacks.iter().enumerate() {
                let [s1, s2, s3] = a.sector_ticks;
                writeln!(
                    csv,
                    "{i},{:?},{},{},{s1},{s2},{s3},{}",
                    race.field[i].class,
                    race.field[i].model,
                    a.lap_ticks.unwrap_or(0),
                    grid[i]
                )
                .unwrap();
            }
            std::fs::write(out.join("qualifying.csv"), csv).unwrap();
            println!("qualifying {seconds:.2} s on {threads} threads");
            race = resolve_qualified(&setup, seed, &grid).expect("grid");
        }
        service_settings(&mut race);
        let mut s = RaceSession::new_from_resolved(TRACK, spec, PIT, seed, &race).expect("race");
        s.configure_venue_walls(VENUE).unwrap();
        (s, race)
    };
    s.set_class_rules(sim_session::mixed::ClassRules {
        flag_moves_aside: on("aside"),
        no_racing_between_classes: !on("race_all"),
    });
    let resume_s = num("resume_s");
    #[cfg(not(feature = "snapshot-file-tools"))]
    assert!(resume_s.is_none(), "resume_s requires snapshot-file-tools");
    let proof_ticks = num("proof_ticks").map(|t| t as u64);
    #[cfg(not(feature = "snapshot-tools"))]
    assert!(proof_ticks.is_none(), "proof_ticks requires snapshot-tools");
    std::fs::write(
        out.join("setup.txt"),
        format!(
            "{}\nseed {seed}\n{setup:#?}\n{race:#?}\n",
            args[1..].join(" ")
        ),
    )
    .unwrap();

    let n = s.cars();
    let until_lap = num("until_lap").map(|v| v as u32);
    let until_leader = num("until_leader").map(|v| v as u32);
    // How far beyond the white line `white=1` counts (a wall study passes the wall distance).
    let white_beyond_m: f64 =
        get("white_beyond").map_or(1.0, |v| v.parse().expect("white_beyond=M"));
    let logging = on("log");
    let mut log = String::from("t,car,laps,s,q,v,state,pit,off,kn,class_flag,yielding\n");
    // The hardest contact since the last line of the log.
    let mut hardest = vec![0.0_f64; n];
    let until_s = num("until_s");
    let until_m = num("until_m");
    let length = s.world().track().length();
    let slot: Vec<f64> = s.world().vehicles().iter().map(|e| e.coord.s).collect();
    let mut laps = String::from(
        "car,model,skill,lap,lap_s,position,interval_s,fuel_kg,burn_kg,wear_max,wear_mean,temp_f,temp_r,grip_min,stops,entry_lap,stationary_s,decision_lap,decision,contact_ticks,contacts,off_ticks,offs,recoveries,run_state,dnf\n",
    );
    let mut now = vec![Lap::default(); n];
    let mut total = vec![Lap::default(); n];
    let (mut touching, mut off, mut episodes) = (vec![0u32; n], vec![false; n], vec![0u32; n]);
    let (mut last_laps, mut last_fuel) = (vec![0u32; n], vec![f64::NAN; n]);
    let (mut last_tick, mut dry) = (vec![0u64; n], vec![None; n]);
    let limit = 60 * 60 * 90;
    // trace=1: twice a second, every slow car and every car on the pit surface.
    let mut trace = String::from("t_s,car,laps,s,t,speed,steer,throttle,brake,kn,run_state\n");
    let tracing = on("trace");
    let white_check = on("white");
    let mut top_mps = 0.0f64; // of the first car
    let mut white_events = String::from("tick,car,lap,s,t,excess_m\n");
    let mut beyond_white = vec![false; n];
    #[cfg(feature = "snapshot-file-tools")]
    let mut pending_snapshot_tick = resume_s.map(|sec| {
        assert!(sec.is_finite() && sec > 0.0, "resume_s must be positive");
        let tick = (sec * 60.0).round() as u64;
        assert!(tick > 0, "resume_s must reach at least one tick");
        tick
    });
    #[cfg(feature = "snapshot-tools")]
    let (mut proof, mut canonical) = (Vec::new(), Vec::new());
    loop {
        s.step(1);
        #[cfg(feature = "snapshot-tools")]
        if proof_ticks.is_some_and(|limit| s.sim_tick() <= limit) {
            s.write_continuation(&mut canonical).unwrap();
            proof.extend_from_slice(&sim_snapshot::sha256(&canonical));
        }
        let Some(green) = s.green_tick() else {
            continue;
        };
        let t = s.sim_tick() - green;
        #[cfg(feature = "snapshot-file-tools")]
        if pending_snapshot_tick == Some(t) {
            use sim_session::snapshot_file::{
                load_snapshot_file, save_snapshot_file, SnapshotIdentity,
            };
            let path = out.join("resume.snapshot");
            let identity = SnapshotIdentity::from_race("setup_probe", &s).unwrap();
            let saved = s.save_state().unwrap();
            save_snapshot_file(&path, &saved, identity.clone()).unwrap();
            let (loaded, _, _) = load_snapshot_file(&path, &identity, false).unwrap();
            let resumed = RaceSession::resume(&s.resume_inputs().unwrap(), &loaded).unwrap();
            let (mut before, mut after) = (Vec::new(), Vec::new());
            s.write_continuation(&mut before).unwrap();
            resumed.write_continuation(&mut after).unwrap();
            assert!(before == after, "snapshot differs at tick {}", s.sim_tick());
            println!(
                "strictly restored matching continuation at tick {}",
                s.sim_tick()
            );
            s = resumed;
            pending_snapshot_tick = None;
        }
        top_mps = top_mps.max(s.world().vehicles()[0].vehicle.state().forward_speed());
        if tracing && t % 30 == 0 {
            let status = s.car_status();
            for i in 0..n {
                let e = &s.world().vehicles()[i];
                let speed = e.vehicle.state().forward_speed();
                let pit = s.world().track().surface_at(e.coord) == SurfaceKind::PitLane;
                if s.world().is_withdrawn(VehicleId(i)) || !(pit || speed < 12.0) {
                    continue;
                }
                let kn = s.world().last_vehicle_contact(VehicleId(i));
                let c = s.world().last_tick_inputs()[i];
                writeln!(
                    trace,
                    "{:.1},{i},{},{:.2},{:.2},{speed:.2},{:.2},{:.2},{:.2},{:.1},{}",
                    t as f64 / 60.0,
                    e.laps_completed,
                    e.coord.s,
                    e.coord.t,
                    c.steer,
                    c.throttle,
                    c.brake,
                    kn.map_or(0.0, |c| c.force.length() / 1000.0),
                    status[i].run_state,
                )
                .unwrap();
            }
        }
        let mut crossed = false;
        for i in 0..n {
            let id = VehicleId(i);
            let e = &s.world().vehicles()[i];
            let kn = s
                .world()
                .last_vehicle_contact(id)
                .map_or(0.0, |c| c.force.length());
            if white_check {
                let corridor = s.world().racing_line_of(id).unwrap().corridor();
                let (right, left) = corridor.white_bounds(e.coord.s);
                let excess = (right - e.coord.t).max(e.coord.t - left);
                let beyond = excess >= white_beyond_m;
                if beyond && !beyond_white[i] {
                    writeln!(
                        white_events,
                        "{t},{i},{},{:.3},{:.3},{excess:.3}",
                        e.laps_completed, e.coord.s, e.coord.t,
                    )
                    .unwrap();
                }
                beyond_white[i] = beyond;
            }
            hardest[i] = hardest[i].max(kn);
            let l = &mut now[i];
            if kn >= 1000.0 {
                l.contact_ticks += 1;
                l.contacts += u32::from(touching[i] == 0);
                touching[i] = 60;
            } else {
                touching[i] = touching[i].saturating_sub(1);
            }
            let is_off = matches!(
                s.world().track().surface_at(e.coord),
                SurfaceKind::Grass | SurfaceKind::Gravel
            );
            l.off_ticks += u32::from(is_off);
            l.offs += u32::from(is_off && !off[i]);
            off[i] = is_off;
            let ep = s.world().driver(id).map_or(0, |d| d.rejoin_status().1);
            l.recoveries += ep - episodes[i];
            episodes[i] = ep;
            let c = e.vehicle.state().consumables.expect("consumables");
            let fuel = c.fuel_kg.unwrap_or(f64::NAN);
            if fuel <= 0.0 && dry[i].is_none() {
                dry[i] = Some((e.laps_completed, s.checker_crossing(i).is_some()));
            }
            crossed |= e.laps_completed != last_laps[i];
            if last_fuel[i].is_nan() {
                last_fuel[i] = fuel;
            }
        }
        if logging && t % 6 == 0 {
            let status = s.car_status();
            for i in 0..n {
                let id = VehicleId(i);
                let e = &s.world().vehicles()[i];
                let line = s.world().racing_line_of(id).unwrap().trajectory();
                let flag = s.class_flags().get(i).copied().flatten();
                let kn = std::mem::take(&mut hardest[i]);
                writeln!(
                    log,
                    "{:.1},{i},{},{:.1},{:.2},{:.1},{},{},{},{:.2},{},{}",
                    t as f64 / 60.0,
                    e.laps_completed,
                    e.coord.s,
                    e.coord.t - line.t_at(e.coord.s),
                    e.vehicle.state().forward_speed(),
                    status[i].run_state,
                    status[i].pit_phase,
                    u8::from(off[i]),
                    kn / 1000.0,
                    flag.map_or(-1, |f| i64::from(f.passer)),
                    u8::from(s.world().driver(id).is_some_and(|d| {
                        d.blue_flag_status().yielding.state != sim_driver::YieldState::Idle
                    })),
                )
                .unwrap();
            }
        }
        if crossed {
            let status = s.car_status();
            let decisions = s.team_pit_decisions();
            let entry = s.pit_entry_laps();
            for i in 0..n {
                let e = &s.world().vehicles()[i];
                if e.laps_completed == last_laps[i] {
                    continue;
                }
                let c = e.vehicle.state().consumables.unwrap();
                let fuel = c.fuel_kg.unwrap();
                let wear = c.tyres.map(|t| t.wear);
                let m = *s.world().driver(VehicleId(i)).unwrap().model();
                let (dl, dr) = decisions[i].clone().unwrap_or((0, String::new()));
                let (l, st) = (&now[i], &status[i]);
                writeln!(
                    laps,
                    "{i},{},{:.3},{},{:.3},{},{:.3},{fuel:.3},{:.4},{:.5},{:.5},{},{},{:.5},{},{},{:.2},{dl},{dr},{},{},{},{},{},{},{}",
                    race.field[i].model,
                    0.5 * (m.braking_skill + m.cornering_skill),
                    e.laps_completed - 1,
                    (s.sim_tick() - last_tick[i].max(green)) as f64 / 60.0,
                    st.position,
                    st.interval_s,
                    last_fuel[i] - fuel,
                    wear.iter().copied().fold(0.0, f64::max),
                    wear.iter().sum::<f64>() / 4.0,
                    st.tyre_temp_front_c,
                    st.tyre_temp_rear_c,
                    c.tyres.iter().map(|t| t.grip_factor).fold(9.0, f64::min),
                    st.stops,
                    entry[i],
                    s.pit_stationary_s(i),
                    l.contact_ticks,
                    l.contacts,
                    l.off_ticks,
                    l.offs,
                    l.recoveries,
                    st.run_state,
                    st.dnf_reason,
                )
                .unwrap();
                let tot = &mut total[i];
                tot.contact_ticks += l.contact_ticks;
                tot.contacts += l.contacts;
                tot.off_ticks += l.off_ticks;
                tot.offs += l.offs;
                tot.recoveries += l.recoveries;
                now[i] = Lap::default();
                (last_laps[i], last_fuel[i], last_tick[i]) = (e.laps_completed, fuel, s.sim_tick());
            }
        }
        let status_running =
            |i: usize| !s.world().is_withdrawn(VehicleId(i)) && s.car_status()[i].run_state == 0;
        let far = |i: usize| {
            let e = &s.world().vehicles()[i];
            let d = (e.coord.s - slot[i]).rem_euclid(length);
            e.laps_completed > 0 && d < 0.8 * length && d >= until_m.unwrap()
        };
        let done = t >= limit
            || until_leader.is_some_and(|u| last_laps.iter().any(|&l| l > u))
            || until_s.is_some_and(|u| t as f64 >= u * 60.0)
            || (t % 60 == 0 && {
                if let Some(u) = until_lap {
                    (0..n).all(|i| last_laps[i] > u || !status_running(i))
                } else if until_m.is_some() {
                    (0..n).all(|i| far(i) || !status_running(i))
                } else {
                    until_s.is_none()
                        && (0..n).all(|i| s.checker_crossing(i).is_some() || !status_running(i))
                }
            });
        if done {
            break;
        }
    }
    #[cfg(feature = "snapshot-file-tools")]
    assert!(
        pending_snapshot_tick.is_none(),
        "run ended before the requested snapshot tick"
    );
    let status = s.car_status();
    let entry = s.pit_entry_laps();
    let mut sum = String::new();
    writeln!(
        sum,
        "sim_s {:.1}",
        (s.sim_tick() - s.green_tick().unwrap()) as f64 / 60.0
    )
    .unwrap();
    writeln!(sum, "passes {}", s.passes().len()).unwrap();
    writeln!(sum, "car model laps finish_s stops entry_lap stationary_s start_fuel fuel contacts contact_ticks offs off_ticks recoveries state dnf out_of_fuel(lap,after_flag)").unwrap();
    for i in 0..n {
        let (st, l, k) = (&status[i], &now[i], &total[i]);
        writeln!(
            sum,
            "{i} {} {} {} {} {} {:.2} {:.1} {:.1} {} {} {} {} {} {} {} {}",
            race.field[i].model,
            st.laps,
            s.checker_crossing(i).map_or("-".into(), |(_, t)| format!(
                "{:.2}",
                (t - s.green_tick().unwrap()) as f64 / 60.0
            )),
            st.stops,
            entry[i],
            s.pit_stationary_s(i),
            race.start_fuel_kg[i],
            st.fuel_kg,
            k.contacts + l.contacts,
            k.contact_ticks + l.contact_ticks,
            k.offs + l.offs,
            k.off_ticks + l.off_ticks,
            k.recoveries + l.recoveries,
            st.run_state,
            st.dnf_reason,
            dry[i].map_or("-".into(), |(l, f)| format!("{l},{f}")),
        )
        .unwrap();
    }
    if logging {
        std::fs::write(out.join("log.csv"), log).unwrap();
    }
    if tracing {
        std::fs::write(out.join("trace.csv"), trace).unwrap();
    }
    if white_check {
        std::fs::write(out.join("white.csv"), white_events).unwrap();
    }
    #[cfg(feature = "snapshot-tools")]
    if let Some(ticks) = proof_ticks {
        assert_eq!(proof.len() as u64, ticks * 32, "proof ended early");
        std::fs::write(out.join("tick-sha256.bin"), proof).unwrap();
    }
    std::fs::write(out.join("laps.csv"), laps).unwrap();
    writeln!(sum, "top_speed_mps={top_mps:.3}").unwrap();
    std::fs::write(out.join("summary.txt"), &sum).unwrap();
    println!("{sum}");
}
