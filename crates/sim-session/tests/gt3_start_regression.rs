//! Native opening evidence. These tests exercise the spectator's actual
//! decisions/pedals without changing its physics, perception or route.
use sim_core::VehicleId;
use sim_driver::{projected_half_extents, LateralPath, TargetRestriction};
use sim_session::{Pb2Config, RaceSession, StrategyArm};

const PEER: VehicleId = VehicleId(0);
const EGO: VehicleId = VehicleId(1);
const HZ: u64 = 60;

fn dry_gt3(seed: u64, laps: u32) -> RaceSession {
    let assets = Pb2Config::app_gt3(true, laps).with_desktop_pits();
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        seed,
        StrategyArm::All,
        &assets,
    )
    .unwrap();
    race.configure_venue_walls(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap();
    race
}

#[derive(Debug)]
struct Event {
    tick: u64,
    absolute_tick: u64,
    route_tick: u64,
    s: f64,
    speed: f64,
    speed_target: f64,
    brake: f64,
    lateral_delta_v: f64,
    rear_delta_s: f64,
    projected_body_gap: f64,
    actual_body_gap: f64,
    path_paint_gap: f64,
    // Diagnostic nominal return to the solo line, not permission to take it.
    solo_paint_gap: f64,
    route: String,
    steer: f64,
}

fn opening(seed: u64, (from, through): (u64, u64)) -> Vec<Event> {
    let mut race = dry_gt3(seed, 5);
    let mut result = Vec::new();
    let mut last_route = None;
    let mut revision = 0;
    let mut old_yields = 0;
    for _ in 0..(through + 5 * HZ) {
        race.step(1);
        let Some(green) = race.green_tick() else {
            continue;
        };
        let tick = race.sim_tick() - green;
        if tick > through {
            break;
        }
        let world = race.world();
        let track = world.track();
        let driver = world.driver(EGO).unwrap();
        let plan = driver.plan();
        let route = plan.offset.map(|p| (p.owner, p.lateral));
        if route != last_route {
            last_route = route;
            revision = race.sim_tick();
        }
        let (yields, selected) = driver.start_yield_debug();
        let active = yields > old_yields && selected == Some(PEER.0 as u32);
        old_yields = yields;
        // A diagnostic ID alone can be stale; require a new decision this
        // tick and the selected cap to be binding, not ordinary safety.
        if tick < from
            || !active
            || driver.target_restriction() != TargetRestriction::StartYield
            || !driver.safe_bound().0.is_infinite()
        {
            continue;
        }

        let ego = &world.vehicles()[EGO.0];
        let peer = &world.vehicles()[PEER.0];
        let ego_state = ego.vehicle.state();
        let peer_state = peer.vehicle.state();
        let s = ego.coord.s;
        let t = ego.coord.t;
        let ey = track.frame_at(s);
        let py = track.frame_at(peer.coord.s);
        let eyaw = ego_state.yaw() - (-ey.tangent.z).atan2(ey.tangent.x);
        let pyaw = peer_state.yaw() - (-py.tangent.z).atan2(py.tangent.x);
        let ed = ego.vehicle.params().dimensions;
        let pd = peer.vehicle.params().dimensions;
        let (el, ew) = projected_half_extents(ed.length * 0.5, ed.width * 0.5, eyaw);
        let (pl, pw) = projected_half_extents(pd.length * 0.5, pd.width * 0.5, pyaw);
        let ego_sdot = ego_state.velocity.dot(ey.tangent);
        let peer_sdot = peer_state.velocity.dot(py.tangent);
        let ego_tdot = ego_state.velocity.dot(ey.lateral);
        let peer_tdot = peer_state.velocity.dot(py.lateral);
        let ds = track.signed_delta_s(s, peer.coord.s);
        let dt0 = peer.coord.t - t;
        let line = world.racing_line_of(EGO).unwrap().trajectory();
        let offset = |at| route.map_or(0.0, |(_, path)| path.dt(track, at));
        let error = t - line.t_at(s) - offset(s);
        let mut sweep_gap = f64::INFINITY;
        let mut paint = f64::INFINITY;
        let mut solo_paint = f64::INFINITY;
        for k in 0..=10 {
            let dt = k as f64 * 0.05;
            let at = track.wrap_s(s + ego_sdot * dt);
            let frame = track.frame_at(at);
            let held_t = line.t_at(at) + offset(at) + error;
            let solo = line.t_at(at) + error;
            let held_yaw = (line.heading_offset_at(at).tan()
                + route.map_or(0.0, |(_, path)| path.dt1(track, at)))
            .atan();
            let (_, held_w) = projected_half_extents(ed.length * 0.5, ed.width * 0.5, held_yaw);
            let (_, solo_w) =
                projected_half_extents(ed.length * 0.5, ed.width * 0.5, line.heading_offset_at(at));
            paint = paint
                .min((frame.width_left - held_t).min(frame.width_right + held_t) - held_w.max(ew));
            solo_paint = solo_paint
                .min((frame.width_left - solo).min(frame.width_right + solo) - solo_w.max(ew));
            let projected_t = peer.coord.t + peer_tdot * dt;
            let straight_t = t + ego_tdot * dt;
            let outside =
                (projected_t - held_t.max(straight_t)).max(held_t.min(straight_t) - projected_t);
            // Snapshot extrapolation is only diagnostic: allow bounded
            // relative acceleration; nearby tyres can turn faster still.
            let lateral = outside - (ew.max(held_w) + pw + 0.3 + 2.5 * dt * dt);
            let longitudinal =
                (ds + (peer_sdot - ego_sdot) * dt).abs() - (el + pl + 0.6 + 5.0 * dt * dt);
            sweep_gap = sweep_gap.min(lateral.max(longitudinal));
        }
        let input = world.last_tick_inputs()[EGO.0];
        result.push(Event {
            tick,
            absolute_tick: race.sim_tick(),
            route_tick: revision,
            s,
            speed: ego_state.forward_speed(),
            speed_target: plan.v_target,
            brake: input.brake,
            lateral_delta_v: peer_tdot - ego_tdot,
            rear_delta_s: ds,
            projected_body_gap: sweep_gap,
            actual_body_gap: dt0.abs() - ew - pw,
            path_paint_gap: paint,
            solo_paint_gap: solo_paint,
            route: match route {
                Some((owner, LateralPath::Lane(lane))) => {
                    format!("{owner:?} lane merge={:?}", lane.merge)
                }
                Some((owner, path)) => format!("{owner:?} offset_target={:.3}", path.target()),
                None => "solo".into(),
            },
            steer: input.steer,
        });
    }
    result
}

fn dump(seed: u64, e: &Event) {
    eprintln!(
        "G5/{seed} green_tick={} simulation_tick={} route_observed_changed_at={} s={:.3} speed={:.2} cap_owner=StartYield peer=1 final_target={:.2} brake={:.3} steer={:.4} ds={:.3} relative_lateral_v={:.3} lateral_now={:.3} body_sweep={:.3} paint_held={:.3} paint_solo={:.3} route={}",
        e.tick, e.absolute_tick, e.route_tick, e.s, e.speed * 3.6, e.speed_target * 3.6,
        e.brake, e.steer, e.rear_delta_s, e.lateral_delta_v, e.actual_body_gap,
        e.projected_body_gap, e.path_paint_gap, e.solo_paint_gap, e.route
    );
}

#[test]
#[ignore = "known open defect; opt in to reproduce the unnecessary brake on the current build"]
fn reproduce_start_yield_for_a_separate_path() {
    let events = opening(42, (750, 800));
    let event = events
        .iter()
        .filter(|e| {
            (330.0..=350.0).contains(&e.s) && e.projected_body_gap > 1.0 && e.path_paint_gap > 0.3
        })
        .max_by(|a, b| a.brake.total_cmp(&b.brake))
        .expect("clear-path observation");
    dump(42, event);
    assert!(
        event.brake > 0.45,
        "defect no longer reproduced; review before retiring diagnostic"
    );
}

#[test]
#[ignore = "pending regression for the known unnecessary brake; this is expected to fail until fixed"]
fn clear_gt3_launch_pair_does_not_brake_for_an_imaginary_crossing() {
    let events = opening(42, (750, 800));
    assert!(
        events.iter().all(|e| {
            if e.projected_body_gap > 1.0 && e.path_paint_gap > 0.3 && e.brake > 0.1 {
                dump(42, e);
                false
            } else {
                true
            }
        }),
        "StartYield applied physical brake although the committed path stayed clear"
    );
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "native production replay; run release mode"
)]
fn a_converging_gt3_launch_neighbour_is_not_an_open_path() {
    let events = opening(547197, (816, 850));
    let event = events
        .iter()
        .filter(|e| {
            (368.0..=397.0).contains(&e.s) && e.lateral_delta_v < -2.0 && e.projected_body_gap < 0.5
        })
        .max_by(|a, b| a.brake.total_cmp(&b.brake))
        .expect("actually converging neighbour control");
    dump(547197, event);
    assert!(
        event.brake > 0.2,
        "the genuinely converging case lost ordinary caution"
    );
}
