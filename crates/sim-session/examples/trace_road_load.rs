use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let seed = args[0].parse().unwrap();
    let limit = args.get(1).map_or(18_000, |x| x.parse().unwrap());
    let mut r = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        "",
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        seed,
        StrategyArm::None,
        &Pb2Config::app_road(),
    ).unwrap();
    r.configure_venue_walls(include_str!("../../../assets/tracks/aoyama_ring.venue.json")).unwrap();

    let mut last_high = 0u64;
    let mut window = [0u64; 2];
    let mut peak = 0.0_f64;
    while r.sim_tick() < limit {
        r.step(1);
        let tick = r.sim_tick();
        let w = r.world();
        let forces = w.vehicles().iter().enumerate().filter_map(|(i, car)| {
            w.last_vehicle_contact(VehicleId(i)).map(|hit| {
                (i, hit.force.length()/(9.81*car.vehicle.params().mass.total_kg))
            })
        }).collect::<Vec<_>>();
        if !forces.is_empty() { window[0] += 1; }
        let gm = forces.iter().map(|(_,g)| *g).fold(0.0_f64, f64::max);
        peak = peak.max(gm);
        if gm >= 1.2 {
            window[1] += 1;
            if last_high == 0 || tick.saturating_sub(last_high) > 60 || gm >= 4.0 {
                for &(i,g) in &forces {
                    let id = VehicleId(i);
                    let car = &w.vehicles()[i];
                    let d = w.driver(id).unwrap();
                    let near = w.vehicles().iter().enumerate().filter_map(|(j, oth)| {
                        let ds=w.track().signed_delta_s(car.coord.s,oth.coord.s);
                        let dt=oth.coord.t-car.coord.t;
                        (j!=i && ds.abs()<12.0 && dt.abs()<5.0).then_some((j+1,ds,dt,oth.vehicle.state().velocity.length()*3.6))
                    }).collect::<Vec<_>>();
                    println!("LOAD {tick} #{} {g:.2}g s={:.2} t={:.2} v={:.2} brake={:.3} target={:?} owner={:?} pedal={:?} near={near:?}",
                        i+1,car.coord.s,car.coord.t,car.vehicle.state().velocity.length()*3.6,
                        d.last_input().brake,d.target_restriction(),d.plan().offset.map(|p|p.owner),d.pedal_restrictions());
                }
            }
            last_high = tick;
        }
        if tick % 1200 == 0 || tick == limit {
            println!("WINDOW {tick} contact={} high_load={} peak={peak:.2}g",window[0],window[1]);
            window = [0;2]; peak=0.0;
        }
    }
}
