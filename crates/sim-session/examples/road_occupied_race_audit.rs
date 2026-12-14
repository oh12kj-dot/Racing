use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::collections::BTreeMap;

fn main() {
    let seed = std::env::args().nth(1).map_or(3, |v| v.parse().unwrap());
    let limit = std::env::args()
        .nth(2)
        .map_or(39_000, |v| v.parse().unwrap());
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        "",
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        seed,
        StrategyArm::None,
        &Pb2Config::app_road(),
    )
    .unwrap();
    race.configure_venue_walls(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap();
    #[cfg(feature = "side-strip-witness")]
    let strip_on = std::env::args().nth(3).as_deref() == Some("strip");
    #[cfg(feature = "side-strip-witness")]
    if strip_on {
        race.enable_road_side_strip_for_tests();
    }
    #[cfg(feature = "side-strip-witness")]
    let mut strip_old = [(0, 0, false); 24];
    let mut longest = (0u32, 0usize, 0u64);
    let mut streak = [0u32; 24];
    let mut slow_causes = BTreeMap::<String, u32>::new();
    let mut severes = 0;
    let mut touches = 0;
    let mut clear_total = 0;
    let mut max_g = 0.0_f64;
    let mut deepest = (0.0_f64,0,0,0.0_f64,0.0_f64);
    let mut nonfinite = 0u32;
    let mut trains=0u32;
    let mut first_checked=false;
    while race.sim_tick() < limit {
        race.step(1);
        let tick = race.sim_tick();
        let world = race.world();
        let track = world.track();
        let cars = race.car_status();
        #[cfg(feature = "side-strip-witness")]
        if strip_on {
            for c in &cars {
                let i=c.car as usize;
                let d=world.driver(VehicleId(i)).unwrap();
                let (ins,outs,active)=d.road_side_strip_diagnostics();
                if (ins,outs,active)!=strip_old[i] {
                    strip_old[i]=(ins,outs,active);
                    println!("STRIP tick={tick} id={} s={:.3} t={:.3} enter={ins} exit={outs} active={active}",i+1,c.s,c.t);
                }
            }
        }
        for c in &cars {
            nonfinite += u32::from(![c.s,c.t,c.speed_mps].iter().all(|v|v.is_finite()));
            let (lo,hi) = world.racing_line_of(VehicleId(c.car as usize)).unwrap()
                .corridor().white_bounds(c.s);
            let out=(lo-c.t).max(c.t-hi);
            if out > deepest.0 {
                deepest=(out,tick,c.car+1,c.s,c.t);
                if out > 1.5 && tick%5==0 {
                    let d=world.driver(VehicleId(c.car as usize)).unwrap();
                    println!("EDGE {tick} #{} s={:.2} t={:.2} kmh={:.2} outside={:.3} strip={:?} target={:?} steer={:.3}",
                        c.car+1,c.s,c.t,c.speed_mps*3.6,out,Option::<f64>::None,d.target_restriction(),d.last_input().steer);
                }
            }
        }
        if !first_checked && cars.iter().any(|c|race.checker_result(c.car as usize).is_some()) {
            first_checked=true;
            println!("CHECKER {tick} leader={:?}",cars.iter().find(|c|c.position==1).map(|c|c.car+1));
        }
        if tick>1800 && !first_checked {
            trains += u32::from(cars.iter().any(|c| c.speed_mps<16.667 &&
                world.racing_line_of(VehicleId(c.car as usize)).unwrap().speed_profile().v_at(c.s)>27.8 &&
                cars.iter().filter(|o| {
                    let ds=track.signed_delta_s(c.s,o.s);
                    o.car!=c.car && (0.0..30.0).contains(&ds) && (o.t-c.t).abs()<2.0 && o.speed_mps<16.667
                }).count()>=2));
        }
        let force: Vec<_> = world
            .vehicles()
            .iter()
            .enumerate()
            .filter_map(|(i, car)| {
                world.last_vehicle_contact(VehicleId(i)).map(|load| {
                    (
                        i,
                        load.force.length() / (9.81 * car.vehicle.params().mass.total_kg),
                    )
                })
            })
            .collect();
        let peak = force.iter().map(|(_, g)| *g).fold(0.0_f64, f64::max);
        max_g = max_g.max(peak);
        touches += u32::from(!force.is_empty());
        if peak >= 1.2 {
            severes += 1;
            for (i, g) in force {
                let entry = &cars[i];
                let driver = world.driver(VehicleId(i)).unwrap();
                let plan = driver.plan();
                let pedal = driver.last_input();
                let em = driver.engagement_status();
                let closest = cars
                    .iter()
                    .enumerate()
                    .filter_map(|(j, c)| {
                        let ds = track.signed_delta_s(entry.s, c.s);
                        (j != i && ds.abs() < 15.0 && (c.t - entry.t).abs() < 4.0).then_some((
                            j + 1,
                            (100.0 * ds).round() / 100.0,
                            (100.0 * (c.t - entry.t)).round() / 100.0,
                            (c.speed_mps * 3.6).round(),
                        ))
                    })
                    .collect::<Vec<_>>();
                println!("HARD {tick} #{} s={:.2} t={:.2} kmh={:.2} g={g:.2} mode={:?} target={:?}/{:.2} brake={:.3} pedal={:?} owner={:?} em={}/{} near={closest:?}",
                    i+1,entry.s,entry.t,entry.speed_mps*3.6,driver.intent().mode,driver.target_restriction(),
                    plan.v_target*3.6,pedal.brake,driver.pedal_restrictions().brake,plan.offset.as_ref().map(|p|p.owner),
                    em.decision,em.return_decision);
            }
        }
        if tick < 1800 {
            continue;
        }
        for (i, c) in cars.iter().enumerate() {
            let id = VehicleId(i);
            let d = world.driver(id).unwrap();
            let line = world.racing_line_of(id).unwrap();
            let road = line.corridor().white_bounds(c.s);
            let profile = line.speed_profile().v_at(c.s);
            let clear = c.speed_mps < 16.667
                && profile > 27.8
                && c.t > road.0 + 0.65
                && c.t < road.1 - 0.65
                && !d.rejoin_status().0
                && !cars.iter().enumerate().any(|(j, o)| {
                    let ds = track.signed_delta_s(c.s, o.s);
                    j != i && ds > 0.0 && ds < 30.0 && (o.t - c.t).abs() <= 2.0
                });
            if !clear {
                if streak[i] >= 60 {
                    println!(
                        "END {tick} #{} held={} s={:.2} kmh={:.2} target={:?}",
                        i + 1,
                        streak[i],
                        c.s,
                        c.speed_mps * 3.6,
                        d.target_restriction()
                    );
                }
                streak[i] = 0;
                continue;
            }
            streak[i] += 1;
            clear_total += 1;
            if streak[i] > longest.0 {
                longest = (streak[i], i + 1, tick);
            }
            let e = d.engagement_status();
            let key = format!(
                "{:?}/{:?}/{}/{}",
                d.target_restriction(),
                d.intent().mode,
                e.decision,
                e.return_decision
            );
            *slow_causes.entry(key).or_default() += 1;
            if streak[i] == 1 || streak[i] % 60 == 0 {
                let donor = d.start_yield_debug().1.map_or(0, |id| id + 1);
                let near = cars
                    .iter()
                    .enumerate()
                    .filter_map(|(j, o)| {
                        let ds = track.signed_delta_s(c.s, o.s);
                        (j != i && ds.abs() <= 35.0).then_some((
                            j + 1,
                            (10.0 * ds).round() / 10.0,
                            (10.0 * (o.t - c.t)).round() / 10.0,
                            (o.speed_mps * 3.6).round(),
                        ))
                    })
                    .collect::<Vec<_>>();
                println!("SLOW {tick} #{} held={} s={:.2} t={:.2} kmh={:.2} profile={:.2} mode={:?} target={:?}/{:.2} safe={:.2} brake={:.3} owner={:?} em={}/{} original={:?} donor={donor} near={near:?}",
                    i+1,streak[i],c.s,c.t,c.speed_mps*3.6,profile*3.6,d.intent().mode,
                    d.target_restriction(),d.plan().v_target*3.6,d.plan().safe_v*3.6,d.last_input().brake,
                    d.plan().offset.as_ref().map(|p|p.owner),e.decision,e.return_decision,e.decision_opponent);
            }
        }
        if cars.iter().all(|c| race.checker_result(c.car as usize).is_some() || c.dnf_reason!=0) {
            // Don't conflate cool-down closing manoeuvres with race contacts.
            println!("ALL_RESULTS {tick}");
            break;
        }
        if tick % 6000 == 0 {
            println!("WINDOW {tick} touches={touches} strong={severes} maxg={max_g:.2} clear={clear_total} longest={longest:?}");
        }
    }
    println!("TOTAL touches={touches} strong={severes} maxg={max_g:.2} clear={clear_total} longest={longest:?}");
    let cars=race.car_status();
    println!("RESULT ticks={} finish={} dnf={} stops={} nonfinite={nonfinite} passes={} trains={trains} deepest={deepest:?}",
        race.sim_tick(), cars.iter().filter(|c|race.checker_result(c.car as usize).is_some()).count(),
        cars.iter().filter(|c|c.dnf_reason!=0).count(), cars.iter().map(|c|c.stops).sum::<u32>(),race.passes().len());
    for (key, n) in &slow_causes {
        println!("CAUSE {n} {key}");
    }
}
