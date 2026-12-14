use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{Pb2Config, RaceSession, StrategyArm};

fn main() {
    let seed = std::env::args().nth(1).map_or(3, |v| v.parse().unwrap());
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/road_supra.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        seed,
        StrategyArm::None,
        &Pb2Config::app_road().with_desktop_pits(),
    ).unwrap();
    race.configure_venue_walls(include_str!("../../../assets/tracks/aoyama_ring.venue.json")).unwrap();
    println!("tick,id,peer,s,t,v,target,safe,cap,brake,steer,kind,owner,planned_here,planned_06,planned_125,reference,peer_ds,peer_dt,peer_sd,peer_td,age,donor,car_force_g");
    while race.sim_tick() < 2600 {
        race.step(1);
        let Some(green) = race.green_tick() else { continue };
        let tick = race.sim_tick() - green;
        if !(1840..=2300).contains(&tick) { continue; }
        let world = race.world();
        let track = world.track();
        for (i, other) in [(1,3),(3,1),(3,5),(5,3)] {
            let car = &world.vehicles()[i];
            let driver = world.driver(VehicleId(i)).unwrap();
            let g = world.last_vehicle_contact(VehicleId(i)).map_or(0.0, |f| {
                f.force.length() /(9.81*car.vehicle.params().mass.total_kg)
            });
            if tick % 5 != 0 && g == 0.0 { continue; }
            let plan = driver.plan();
            let ego = driver.perceived();
            let Some(peer) = driver.traffic().relative_cars(track).find(|c| c.id as usize==other)
                else {continue};
            let line = world.racing_line_of(VehicleId(i)).unwrap().trajectory();
            let kind = plan.offset.as_ref().map_or("Free", |p| match &p.lateral {
                LateralPath::Lane(l) if l.merge.is_none() => "Held",
                LateralPath::Lane(_) => "Merge",
                LateralPath::Offset(_) => "Offset",
                LateralPath::Settling(_) => "Settling",
            });
            let planned = |sec:f64| {
                let s = track.wrap_s(ego.s+sec*ego.speed);
                line.t_at(s)+plan.offset.as_ref().map_or(0.0,|p| p.lateral.dt(track,s))
            };
            println!("{tick},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:?},{:.3},{:.4},{kind},{:?},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{},{:.3}",
                i+1,other+1,car.coord.s,car.coord.t,car.vehicle.state().velocity.length(),
                plan.v_target,plan.safe_v,driver.target_restriction(),driver.last_input().brake,driver.last_input().steer,
                plan.offset.as_ref().map(|p|p.owner), planned(0.0),planned(0.6),planned(1.25),line.t_at(ego.s),
                peer.ds,peer.t-ego.t,peer.s_dot,peer.t_dot,driver.traffic().snapshot().age_ticks().unwrap_or_default(),
                driver.start_yield_debug().1.map_or(0,|j|j+1),g);
        }
    }
}
