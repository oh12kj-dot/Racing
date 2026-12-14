use sim_core::VehicleId;
use sim_driver::{DriverMode, TargetRestriction};
use sim_session::{Pb2Config, RaceSession, StrategyArm};

fn main() {
    let seed = std::env::args()
        .nth(1)
        .map_or(1812594824, |s| s.parse().unwrap());
    let limit = std::env::args()
        .nth(2)
        .map_or(46500, |s| s.parse().unwrap());
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/road_supra.spec.json"),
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
    let mut local = 0u32;
    let mut all_lane = 0u32;
    let mut streak = [0u32; 24];
    let mut best = (0, 0, 0);
    let mut all_abort = 0u32;
    while race.sim_tick() < limit {
        race.step(1);
        let tick = race.sim_tick();
        let world = race.world();
        let cars = race.car_status();
        let track = world.track();
        for c in &cars {
            let i = c.car as usize;
            let id = VehicleId(i);
            let d = world.driver(id).unwrap();
            let em = d.engagement_status();
            let p = d.perceived();
            let plan = d.plan();
            let line = world.racing_line_of(id).unwrap();
            let profile = line.speed_profile().v_at(c.s);
            let (lo, hi) = line.corridor().white_bounds(c.s);
            let case = tick >= 900
                && c.dnf_reason == 0
                && c.laps < 6
                && c.run_state == 0
                && !d.rejoin_status().0
                && d.intent().mode == DriverMode::FreeAir
                && d.target_restriction() == TargetRestriction::EngagementAbort
                && em.decision == "release_yield";
            if case {
                all_abort += 1;
            }
            let ds = |s| track.signed_delta_s(c.s, s);
            let ahead = cars
                .iter()
                .filter(|o| o.car != c.car && o.dnf_reason == 0 && ds(o.s) > 0.0 && ds(o.s) < 30.0)
                .collect::<Vec<_>>();
            let qualifying = case
                && c.speed_mps >= 0.0
                && c.speed_mps < 16.667
                && profile > 27.8
                && c.t > lo + 0.65
                && c.t < hi - 0.65
                && !ahead.iter().any(|o| (o.t - c.t).abs() <= 2.0);
            if !qualifying {
                if streak[i] >= 30 {
                    println!(
                        "END tick={tick} id={} duration={} s={:.6}",
                        i + 1,
                        streak[i],
                        c.s
                    );
                }
                streak[i] = 0;
                continue;
            }
            local += 1;
            all_lane += u32::from(ahead.is_empty());
            streak[i] += 1;
            best = best.max((streak[i], i + 1, tick));
            if streak[i] == 1 || streak[i] % 15 == 0 {
                let nearby = cars
                    .iter()
                    .filter_map(|o| {
                        let ds = ds(o.s);
                        (o.car != c.car && ds.abs() < 60.0).then_some((
                            o.car + 1,
                            (100. * ds).round() / 100.,
                            o.t,
                            o.speed_mps,
                        ))
                    })
                    .collect::<Vec<_>>();
                let perceived = d
                    .traffic()
                    .relative_cars(track)
                    .filter(|o| o.ds.abs() < 60.0)
                    .map(|o| (o.id + 1, o.ds, o.t, o.s_dot, o.yaw_rel, o.half_length))
                    .collect::<Vec<_>>();
                let path = plan.offset.map(|o| {
                    (
                        o.owner,
                        o.lateral.start_s(),
                        o.lateral.span(),
                        o.lateral.target(),
                        o.lateral.dt(track, p.s),
                        o.lateral.is_complete(track, p.s),
                    )
                });
                println!("EGO tick={tick} id={} n={} lap={} s={:.6} t={:.6} speed={:.6} profile={profile:.6} p_s={:.6} p_t={:.6} p_v={:.6} p_heading={:.6} profile_p={:.6} target={:.6} safe={:.6} peer={:?} release_offset={:?} return={} snapshot_age={:?} path={path:?} local_count={} all_count={} pedal={:.5}/{:.5} nearby={nearby:?} perceived={perceived:?}",
                    i+1,streak[i],c.laps,c.s,c.t,c.speed_mps,p.s,p.t,p.speed,p.heading_error,
                    line.speed_profile().v_at(p.s),plan.v_target,plan.safe_v,em.decision_opponent.map(|i|i+1),
                    em.target_offset,em.return_decision,d.traffic().snapshot().age_ticks(),
                    ahead.iter().filter(|o|(o.t-c.t).abs()<=2.0).count(),ahead.len(),d.last_input().throttle,d.last_input().brake);
            }
        }
        if !cars.is_empty() && cars.iter().all(|c| c.laps >= 6 || c.dnf_reason != 0) {
            break;
        }
        if tick % 6000 == 0 {
            println!("WINDOW tick={tick} local={local} all_lane={all_lane} best={best:?} abort_free={all_abort}");
        }
    }
    let cars = race.car_status();
    println!("RESULT seed={seed} ticks={} local={local} all_lane={all_lane} best={best:?} abort_free={all_abort} display_crossing={} passes={}",
        race.sim_tick(),cars.iter().filter(|c|c.laps >= 6).count(),race.passes().len());
}
