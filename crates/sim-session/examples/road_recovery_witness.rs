//! Read-only post-contact ROAD witness. Use with the isolated deterministic
//! seed-42 brake-proof branch to obtain the recorded #12 state, then take
//! the exact native world out of race control and remove other actors from
//! perception and contacts. No teleport, steering override, or new recovery.
use sim_core::{VehicleId, World};
use sim_math::{wrap_angle, DetMath, Vec2};
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use sim_vehicle::WheelIndex;

const EGO: VehicleId = VehicleId(11);
const PEER: VehicleId = VehicleId(13);

#[derive(Clone, Copy)]
struct Footprint {
    center: Vec2,
    forward: Vec2,
    l: f64,
    w: f64,
}

impl Footprint {
    fn at(w: &World, id: VehicleId) -> Self {
        let car = &w.vehicles()[id.0].vehicle;
        let st = car.state();
        let d = car.params().dimensions;
        Self {
            center: st.position.xz(),
            forward: st.forward().xz().try_normalize().unwrap_or(Vec2::X),
            l: d.length * 0.5,
            w: d.width * 0.5,
        }
    }
    fn radius(self, axis: Vec2) -> f64 {
        self.forward.dot(axis).abs() * self.l + self.forward.perp().dot(axis).abs() * self.w
    }
    fn clearance(self, rhs: Self) -> f64 {
        let delta = rhs.center - self.center;
        [
            self.forward,
            self.forward.perp(),
            rhs.forward,
            rhs.forward.perp(),
        ]
        .into_iter()
        .map(|axis| delta.dot(axis).abs() - self.radius(axis) - rhs.radius(axis))
        .fold(f64::NEG_INFINITY, f64::max)
    }
}

fn pair_projection(w: &World, id: VehicleId, dt: f64, use_plan: bool) -> Footprint {
    let track = w.track();
    let e = &w.vehicles()[id.0];
    let st = e.vehicle.state();
    let coord = e.coord;
    let tr = track.frame_at(coord.s);
    let vs = st.velocity.dot(tr.tangent);
    let s = track.wrap_s(coord.s + dt * vs);
    let t_path = |s: f64| {
        let line = w.racing_line_of(id).unwrap().trajectory();
        let plan = w.driver(id).unwrap().plan();
        line.t_at(s) + plan.offset.map_or(0.0, |o| o.lateral.dt(track, s))
    };
    // Stock path delta is anchored at actual pose. Held ribbon uses the
    // current lateral offset. Both assume constant longitudinal speed;
    // this is geometric diagnosis, not a replacement solver/rollout.
    let at = |s: f64| {
        let t = coord.t
            + if use_plan {
                t_path(s) - t_path(coord.s)
            } else {
                0.0
            };
        track.track_to_world(sim_track::TrackCoord::new(s, t)).xz()
    };
    Footprint {
        center: at(s),
        forward: (at(track.wrap_s(s + 0.5)) - at(track.wrap_s(s - 0.5)))
            .try_normalize()
            .unwrap_or(Vec2::X),
        ..Footprint::at(w, id)
    }
}

fn pair(w: &World) {
    let tick = w.sim_tick();
    let a = Footprint::at(w, EGO);
    let b = Footprint::at(w, PEER);
    let ca = &w.vehicles()[EGO.0];
    let cb = &w.vehicles()[PEER.0];
    let vs_a = ca.vehicle.state().velocity.xz();
    let vs_b = cb.vehicle.state().velocity.xz();
    let horizon = [0.15, 0.3, 0.5, 0.75, 1.0];
    let linear = horizon.map(|dt| {
        Footprint {
            center: a.center + vs_a * dt,
            ..a
        }
        .clearance(Footprint {
            center: b.center + vs_b * dt,
            ..b
        })
    });
    let route = horizon
        .map(|dt| pair_projection(w, EGO, dt, true).clearance(pair_projection(w, PEER, dt, true)));
    let hold = horizon.map(|dt| {
        pair_projection(w, EGO, dt, false).clearance(pair_projection(w, PEER, dt, false))
    });
    let hold_14 = horizon
        .map(|dt| pair_projection(w, EGO, dt, true).clearance(pair_projection(w, PEER, dt, false)));
    let hold_12 = horizon
        .map(|dt| pair_projection(w, EGO, dt, false).clearance(pair_projection(w, PEER, dt, true)));
    println!("PAIR tick={tick} ds={:.6} dt={:.6} sat={:.8} linear={linear:?} route={route:?} hold={hold:?} hold_12={hold_12:?} hold_14={hold_14:?}",
        w.track().signed_delta_s(ca.coord.s,cb.coord.s),cb.coord.t-ca.coord.t,a.clearance(b));
    for (id, other) in [(EGO, PEER), (PEER, EGO)] {
        let e = &w.vehicles()[id.0];
        let st = e.vehicle.state();
        let s = e.coord.s;
        let f = w.track().frame_at(s);
        let d = w.driver(id).unwrap();
        let p = d.perceived();
        let plan = d.plan();
        let te = w.racing_line_of(id).unwrap().trajectory();
        let engag = d.engagement_status();
        let opp = d
            .traffic()
            .relative_cars(w.track())
            .find(|c| c.id as usize == other.0);
        let shape = |s| te.t_at(s) + plan.offset.map_or(0.0, |o| o.lateral.dt(w.track(), s));
        let cmd = w.last_tick_inputs()[id.0];
        let cp = w.last_vehicle_contact(id);
        let locally_visible = d
            .traffic()
            .relative_cars(w.track())
            .filter(|c| c.ds.abs() < 42.0)
            .map(|c| {
                (
                    c.id + 1,
                    c.ds,
                    c.t,
                    c.s_dot,
                    c.t_dot,
                    c.yaw_rel,
                    c.half_length,
                    c.half_width,
                )
            })
            .collect::<Vec<_>>();
        let close_routes = w
            .vehicles()
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let c_id = VehicleId(i);
                if c_id == id || w.is_withdrawn(c_id) {
                    return None;
                }
                let ds = w.track().signed_delta_s(s, c.coord.s);
                if ds.abs() > 33.0 {
                    return None;
                }
                let gaps = horizon.map(|dt| {
                    pair_projection(w, id, dt, true).clearance(pair_projection(w, c_id, dt, true))
                });
                let held = horizon.map(|dt| {
                    pair_projection(w, id, dt, false).clearance(pair_projection(w, c_id, dt, true))
                });
                Some((i + 1, ds, c.coord.t, gaps, held))
            })
            .collect::<Vec<_>>();
        println!("NEAR tick={tick} id={} side={:?} yield_dbg={:?} visible={locally_visible:?} forecast={close_routes:?}",id.0+1,d.side_clearance_debug(),d.start_yield_debug());
        println!("CAR tick={tick} id={} s={s:.6} t={:.6} yaw={:.6} omega={:.6} vs={:.6} vt={:.6} sp={:.6} tp={:.6} vp={:.6} mode={:?} road_reason={:?} own={:?} route_here={:.6} route_aim={:.6} target={:.6} vsafe={:.6} vtgt={:.6} target_aim={:.6} pedal={:.6}/{:.6} steer={:.6} engagement={:?}/{}/{}/{} target_off={:?} perceived_peer={:?} contact={cp:?} contributing_pedals={:?}",
            id.0+1, e.coord.t,wrap_angle(st.yaw()-(-f.tangent.z).datan2(f.tangent.x)),st.angular_velocity.y,
            st.velocity.dot(f.tangent),st.velocity.dot(f.lateral),
            p.s,p.t,p.speed,d.intent().mode,d.target_restriction(),
            plan.offset.map(|o|o.owner),shape(s),shape(plan.aim_s),plan.t_target,plan.safe_v,plan.v_target,plan.aim_s,
            cmd.throttle,cmd.brake,cmd.steer,engag.belief,engag.decision,engag.setup_decision,engag.return_decision,
            engag.target_offset,opp.map(|o|(o.ds,o.t,o.s_dot,o.t_dot,o.yaw_rel)),d.pedal_restrictions());
    }
}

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
    println!("STATE tick={} s={s:.8} t={t:.8} pos={:?} orient={:?} vel={:?} omega={:?} yaw={yaw:.7} v_yaw={psi_v:.7} vs={vs:.6} vt={vt:.6} speed={:.6} centre={:?} body_out={body_out:.6} mode={:?} owner={:?} reason={:?} rejoin={}/{} gate={} cap={thr_cap:.4} pedal={:.6}/{:.6} steer={:.6} gear={} yaw_p={:.6} s_p={:.6} t_p={:.6} v_p={:.6} contactg={cp:.6} limits=[{lo:.6},{hi:.6}] white=[{lo_p:.6},{hi_p:.6}] return_probe=[{ss:.6},{ta:.6}] supports={supports:?} peers={neighbors:?} perceived={strongest:?}",
        w.sim_tick(),state.position,state.orientation,state.velocity,state.angular_velocity,state.forward_speed(),
        track.surface_at(e.coord),d.intent().mode,d.plan().offset.as_ref().map(|p|p.owner),
        d.target_restriction(),plc.0,plc.1,blocked,command.throttle,command.brake,command.steer,command.gear,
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
    if ["held_pair", "stock_pair", "guard_pair"].contains(&mode.as_str()) {
        while r.sim_tick() < switch {
            r.step(1);
        }
        let mut w = r.into_diagnostic_world();
        pair(&w);
        if mode == "held_pair" {
            #[cfg(feature = "side-strip-witness")]
            {
                let e = &w.vehicles()[PEER.0];
                let (s, t) = (e.coord.s, e.coord.t);
                w.driver_mut_for_tests(PEER)
                    .unwrap()
                    .set_diagnostic_absolute_strip(s, t);
            }
            #[cfg(not(feature = "side-strip-witness"))]
            panic!("run with --features side-strip-witness");
        }
        if mode == "guard_pair" {
            #[cfg(feature = "side-strip-witness")]
            w.driver_mut_for_tests(PEER)
                .unwrap()
                .enable_road_side_strip_for_tests();
            #[cfg(not(feature = "side-strip-witness"))]
            panic!("run with --features side-strip-witness");
        }
        for _ in 0..180 {
            w.step_sim_tick();
            #[cfg(feature = "side-strip-witness")]
            if mode == "guard_pair" {
                let d = w.driver(PEER).unwrap();
                println!(
                    "GUARD tick={} status={:?}",
                    w.sim_tick(),
                    d.road_side_strip_diagnostics()
                );
            }
            pair(&w);
        }
    } else if mode == "contact" {
        while r.sim_tick() < 2805 {
            r.step(1);
            let tick = r.sim_tick();
            if (2000..2750).contains(&tick) && tick % 5 == 0 || tick >= 2750 {
                pair(r.world());
            }
        }
    } else if mode == "trace" {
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
        assert_eq!(mode, "isolate");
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
        for i in 0..w.vehicles().len() {
            if i != EGO.0 && !kept.contains(&i) {
                w.withdraw(VehicleId(i));
            }
        }
        for _ in 0..900 {
            w.step_sim_tick();
            if w.sim_tick() % 5 == 0 {
                sample(&w);
            }
        }
    }
}
