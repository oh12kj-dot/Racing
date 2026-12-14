//! Read-only post-contact ROAD witness. Use with the isolated deterministic
//! seed-42 brake-proof branch to obtain the recorded #12 state, then take
//! the exact native world out of race control and remove other actors from
//! perception and contacts. No teleport, steering override, or new recovery.
use sim_core::{VehicleId, World};
use sim_math::{wrap_angle, DetMath};
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use sim_vehicle::WheelIndex;

const EGO: VehicleId = VehicleId(11);
fn sample(w: &World) {
    let e = &w.vehicles()[EGO.0];
    let state = e.vehicle.state();
    let track = w.track();
    let tr = track.frame_at(e.coord.s);
    let s = e.coord.s;
    let t = e.coord.t;
    let yaw_t = (-tr.tangent.z).datan2(tr.tangent.x);
    let yaw = wrap_angle(state.yaw() - yaw_t);
    let vs = state.velocity.dot(tr.tangent);
    let vt = state.velocity.dot(tr.lateral);
    let psi_v = vt.datan2(vs);
    let d = w.driver(EGO).unwrap();
    let plc = d.rejoin_status();
    let (thr_cap, blocked) = d.rejoin_telemetry();
    let cp = w.last_vehicle_contact(EGO).map_or(0.0, |f| {
        f.force.length() / (9.81 * e.vehicle.params().mass.total_kg)
    });
    let p = d.perceived();
    let path = w.racing_line_of(EGO).unwrap();
    let (lo, hi) = path.corridor().limit_bounds(s);
    let (lo_p, hi_p) = path.corridor().white_bounds(s);
    let body = e.vehicle.params().dimensions;
    let extent = body.length * 0.5 * yaw.dsin().abs() + body.width * 0.5 * yaw.dcos().abs();
    // Positive means the *whole* footprint is outside even the legal limit.
    // This is not distance beyond the painted white line.
    let body_out = (lo - t - extent).max(t - hi - extent);
    let look = 20.0_f64.max(2.0 * (lo_p - t).max(t - hi_p).max(0.0));
    let ss = track.wrap_s(s + look);
    let (la, ha) = path.corridor().limit_bounds(ss);
    // Diagnostic estimate of an inward corridor, not a new rejoin target.
    let ta = if t < 0.5 * (lo + hi) {
        la + body.width * 0.5
    } else {
        ha - body.width * 0.5
    };
    let strongest = d
        .traffic()
        .relative_cars(track)
        .filter(|a| a.ds.abs() < 150.0)
        .map(|a| (a.id + 1, a.ds, a.t, a.s_dot))
        .collect::<Vec<_>>();
    let neighbors = w
        .vehicles()
        .iter()
        .enumerate()
        .filter_map(|(id, v)| {
            if id == EGO.0 || w.is_withdrawn(VehicleId(id)) {
                return None;
            }
            let ds = track.signed_delta_s(s, v.coord.s);
            if ds.abs() > 150.0 {
                return None;
            }
            let tt = (100.0 * v.coord.t).round() / 100.0;
            Some((
                id + 1,
                (100. * ds).round() / 100.,
                tt,
                (100. * v.vehicle.state().forward_speed()).round() / 100.,
            ))
        })
        .collect::<Vec<_>>();
    let supports = WheelIndex::ALL.map(|wi| {
        let ws = state.wheels[wi as usize];
        e.vehicle.last_wheel_ground(wi).map_or(
            (
                ws.grounded,
                String::from("Air"),
                0.0,
                0.0,
                ws.load,
                ws.slip_ratio,
                ws.slip_angle,
                ws.steer_angle,
            ),
            |g| {
                let c = track.world_to_track(g.point, Some(s));
                (
                    ws.grounded,
                    format!("{:?}", track.surface_at(c)),
                    c.t,
                    g.grip,
                    ws.load,
                    ws.slip_ratio,
                    ws.slip_angle,
                    ws.steer_angle,
                )
            },
        )
    });
    let command = w.last_tick_inputs()[EGO.0];
    println!("STATE tick={} s={s:.8} t={t:.8} pos={:?} orient={:?} vel={:?} omega={:?} yaw={yaw:.7} v_yaw={psi_v:.7} vs={vs:.6} vt={vt:.6} speed={:.6} centre={:?} body_out={body_out:.6} mode={:?} owner={:?} reason={:?} rejoin={}/{} gate={} cap={thr_cap:.4} pedal={:.6}/{:.6} steer={:.6} gear={} rpm={:.3} clutch={:.6} yaw_p={:.6} s_p={:.6} t_p={:.6} v_p={:.6} contactg={cp:.6} limits=[{lo:.6},{hi:.6}] white=[{lo_p:.6},{hi_p:.6}] return_probe=[{ss:.6},{ta:.6}] supports={supports:?} peers={neighbors:?} perceived={strongest:?}",
        w.sim_tick(),state.position,state.orientation,state.velocity,state.angular_velocity,state.forward_speed(),
        track.surface_at(e.coord),d.intent().mode,d.plan().offset.as_ref().map(|p|p.owner),
        d.target_restriction(),plc.0,plc.1,blocked,command.throttle,command.brake,command.steer,command.gear,state.engine_rpm,command.clutch,
        wrap_angle(p.heading_error+path.trajectory().heading_offset_at(p.s)),p.s,p.t,p.speed);
}
fn make() -> RaceSession {
    let mut r = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/road_supra.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        42,
        StrategyArm::None,
        &Pb2Config::app_road(),
    )
    .unwrap();
    r.configure_venue_walls(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap();
    r
}
fn main() {
    let mode = std::env::args().nth(1).unwrap_or("trace".into());
    let switch = std::env::args()
        .nth(2)
        .map_or(3000, |s| s.parse::<u64>().unwrap());
    let kept: Vec<_> = std::env::args()
        .skip(3)
        .map(|s| s.parse::<usize>().unwrap().checked_sub(1).unwrap())
        .collect();
    let mut r = make();
    if mode == "trace" {
        while r.sim_tick() < 3600 {
            r.step(1);
            let t = r.sim_tick();
            if (2774..=2869).contains(&t)
                || (2934..=2940).contains(&t)
                || (2870..=3600).contains(&t) && t % 5 == 0
            {
                sample(r.world());
            }
        }
    } else {
        assert!(mode == "isolate" || mode == "candidate");
        while r.sim_tick() < switch {
            r.step(1);
        }
        let mut w = r.into_diagnostic_world();
        let retained = kept.iter().map(|i| i + 1).collect::<Vec<_>>();
        println!(
            "SWITCH tick={switch} ego={} retained={retained:?}",
            EGO.0 + 1
        );
        sample(&w);
        if mode == "candidate" {
            #[cfg(feature = "recovery-witness")]
            w.driver_mut_for_tests(EGO)
                .unwrap()
                .set_road_gravel_slide_for_tests(true);
            #[cfg(not(feature = "recovery-witness"))]
            panic!("build with --features recovery-witness for candidate probes");
        }
        for i in 0..w.vehicles().len() {
            if i != EGO.0 && !kept.contains(&i) {
                w.withdraw(VehicleId(i));
            }
        }
        let duration = std::env::var("ROAD_RECOVERY_TICKS")
            .ok()
            .map_or(900, |s| s.parse::<u64>().unwrap());
        for _ in 0..duration {
            w.step_sim_tick();
            if w.sim_tick() % 5 == 0 {
                sample(&w);
            }
        }
    }
}
