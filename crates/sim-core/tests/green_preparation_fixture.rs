use sim_core::{ControlInput, DriverModel, RacingLine, VehicleId, World};
use sim_math::{Rng, Vec3};
use sim_track::load_track;
use sim_vehicle::VehicleParams;

fn spec(text: &str) -> VehicleParams {
    VehicleParams::from_json_str(text).unwrap()
}
fn speed(w: &World, j: usize) -> f64 {
    let e = &w.vehicles()[j];
    e.vehicle
        .state()
        .velocity
        .dot(w.track().frame_at(e.coord.s).tangent)
}
fn yaw_relative(w: &World, j: usize) -> f64 {
    let e = &w.vehicles()[j];
    let f = w.track().frame_at(e.coord.s);
    let y = e.vehicle.state().yaw() - (-f.tangent.z).atan2(f.tangent.x);
    y.sin().atan2(y.cos())
}
fn body(w: &World, j: usize) -> (f64, f64) {
    let c = &w.vehicles()[j].vehicle.params().dimensions;
    let h = yaw_relative(w, j);
    (
        0.5 * (c.length * h.cos().abs() + c.width * h.sin().abs()),
        0.5 * (c.width * h.cos().abs() + c.length * h.sin().abs()),
    )
}

fn obb_separation(a: &sim_core::VehicleEntry, b: &sim_core::VehicleEntry) -> f64 {
    let (pa, pb) = (a.vehicle.state(), b.vehicle.state());
    let (ad, bd) = (
        &a.vehicle.params().dimensions,
        &b.vehicle.params().dimensions,
    );
    let front = |orientation: sim_math::Quat| {
        let p = orientation * Vec3::X;
        let n = (p.x * p.x + p.z * p.z).sqrt();
        Vec3::new(p.x / n, 0., p.z / n)
    };
    let (af, bf) = (front(pa.orientation), front(pb.orientation));
    let (ar, br) = (Vec3::new(-af.z, 0., af.x), Vec3::new(-bf.z, 0., bf.x));
    let dp = pb.position - pa.position;
    [af, ar, bf, br]
        .into_iter()
        .map(|axis| {
            dp.dot(axis).abs()
                - 0.5
                    * (ad.length * axis.dot(af).abs()
                        + ad.width * axis.dot(ar).abs()
                        + bd.length * axis.dot(bf).abs()
                        + bd.width * axis.dot(br).abs())
        })
        .fold(f64::NEG_INFINITY, f64::max)
}
#[derive(Debug)]
struct Metric {
    request: Option<f64>,
    fallback: Option<f64>,
    separate: Option<f64>,
    throttle: Option<f64>,
    durable: Option<f64>,
    pass: Option<f64>,
    clear_min: f64,
    contact_ticks: u32,
    impulse: f64,
    advance: f64,
    obb_after: f64,
    non_asphalt_ticks: u32,
    speed_at_req: f64,
    speed_before_clear: f64,
}
fn run(prep: bool, emergency: Option<f64>, gap: f64, v0: f64, lead_v: f64, rear: bool) -> Metric {
    let track = load_track(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let mut w = World::new(track);
    let crest = spec(include_str!("../../../assets/vehicles/gt3_crest.spec.json"));
    let flare = spec(include_str!("../../../assets/vehicles/gt3_flare.spec.json"));
    let s0 = 3696.;
    w.attach_racing_line(RacingLine::generate(
        w.track(),
        &crest,
        RacingLine::DEFAULT_STEP_M,
    ));
    w.set_attack_commits_enabled(true);
    w.set_aero_wake_enabled(true);
    w.set_follow_gap_fix(true, true);
    w.configure_venue_walls(Some(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    )))
    .unwrap();
    let initial_t = w.racing_line().unwrap().trajectory().t_at(s0);
    let lead_t = w.racing_line().unwrap().trajectory().t_at(s0 + gap);
    let model = DriverModel {
        reaction_time: 0.20,
        error_rate: 0.0,
        spatial_awareness: 1.0,
        consistency: 1.,
        ..DriverModel::balanced()
    };
    let id = w
        .spawn_with_driver_rolling(
            crest.clone(),
            s0,
            initial_t,
            model.clone(),
            Rng::from_seed(21),
            v0,
        )
        .unwrap();
    w.spawn_with_driver_rolling(
        flare,
        s0 + gap,
        lead_t,
        model.clone(),
        Rng::from_seed(22),
        lead_v,
    )
    .unwrap();
    if rear {
        let rear_t = w.racing_line().unwrap().trajectory().t_at(s0 - 37.);
        w.spawn_with_driver_rolling(crest, s0 - 37., rear_t, model, Rng::from_seed(23), v0 - 1.0)
            .unwrap();
    }
    let mut m = Metric {
        request: None,
        fallback: None,
        separate: None,
        throttle: None,
        durable: None,
        pass: None,
        clear_min: 1e9,
        contact_ticks: 0,
        impulse: 0.,
        advance: 0.,
        obb_after: 1e9,
        non_asphalt_ticks: 0,
        speed_at_req: 0.,
        speed_before_clear: 0.,
    };
    let mut run = 0;
    w.driver_mut_for_tests(id)
        .unwrap()
        .experimental_green_preparation(prep);
    for tick in 0..(60 * 9) {
        let tm = tick as f64 / 60.;
        let (e, l) = (w.vehicles()[0].coord, w.vehicles()[1].coord);
        let (ve, vl) = (speed(&w, 0).max(0.), speed(&w, 1).max(0.));
        let (ea, ew) = body(&w, 0);
        let (la, lw) = body(&w, 1);
        let ds = w.track().signed_delta_s(e.s, l.s);
        let dy = (e.t - l.t).abs();
        let cleared = dy >= ew + lw + 0.35;
        let projection = ds - ea - la;
        if m.separate.is_none() && !cleared {
            m.clear_min = m.clear_min.min(ds - ea - la);
        }
        if m.request.is_some() && m.separate.is_none() {
            m.speed_before_clear = m.speed_before_clear.max(ve);
        }
        if tm > 0.45 && cleared && m.separate.is_none() && ds >= -(ea + la) {
            m.separate = Some(tm);
        }
        if ds < -(ea + la + 1.) && m.pass.is_none() {
            m.pass = Some(tm);
        }
        let err = lead_v - vl;
        let command = ControlInput {
            steer: (-0.18 * (lead_t - l.t) + 1.3 * yaw_relative(&w, 1)).clamp(-0.17, 0.17),
            throttle: if emergency.is_none_or(|t| tm < t) {
                (0.10 + err * 0.27).clamp(0., 1.)
            } else {
                0.
            },
            brake: if emergency.is_some_and(|t| tm >= t) {
                if vl > 1. {
                    0.88
                } else {
                    0.25
                }
            } else {
                (-0.15 * err).clamp(0., 0.55)
            },
            gear: 3,
            ..Default::default()
        };
        let (n, imp) =
            w.fixture_commands_contacts(&[None, Some(command)], VehicleId(0), |track, cars| {
                if m.separate.is_some() {
                    m.obb_after = m.obb_after.min(obb_separation(&cars[0], &cars[1]));
                }
                if cars.iter().any(|car| {
                    let frame = track.frame_at(car.coord.s);
                    let y0 = car.vehicle.state().yaw() - (-frame.tangent.z).atan2(frame.tangent.x);
                    let d = &car.vehicle.params().dimensions;
                    let hl = 0.5 * (d.length * y0.cos().abs() + d.width * y0.sin().abs());
                    let hw = 0.5 * (d.width * y0.cos().abs() + d.length * y0.sin().abs());
                    [-hl, 0., hl].into_iter().any(|dx| {
                        [-hw, 0., hw].into_iter().any(|dy| {
                            track.surface_at(sim_track::TrackCoord::new(
                                track.wrap_s(car.coord.s + dx),
                                car.coord.t + dy,
                            )) != sim_track::SurfaceKind::Asphalt
                        })
                    })
                }) {
                    m.non_asphalt_ticks += 1;
                }
            });
        m.contact_ticks += n;
        m.impulse += imp;
        if w.driver(id).unwrap().green_preparation_status().0 && m.request.is_none() {
            m.request = Some(tm);
            m.speed_at_req = ve;
        }
        if w.driver(id).unwrap().green_preparation_status().2 && m.fallback.is_none() {
            m.fallback = Some(tm);
        }
        let inputs = w.last_tick_inputs()[0];
        if m.separate.is_some() && inputs.throttle >= 0.45 && inputs.brake < 0.05 {
            if m.throttle.is_none() {
                m.throttle = Some(tm);
            }
            run += 1;
        } else {
            run = 0;
        }
        if run >= 36 && m.durable.is_none() {
            m.durable = Some(tm - 35. / 60.);
        }
        if tick % 30 == 0 && std::env::var_os("GREEN_FIX_TRACE").is_some() {
            println!("{prep} {emergency:?} {tm:0.2} ego={:0.2},{:0.2},{:0.2} lead={:0.2},{:0.2},{:0.2} gap={projection:0.2} clear={cleared} pedal={:0.2}/{:0.2} mode={:?}",e.s,e.t,ve,l.s,l.t,vl,inputs.throttle,inputs.brake,w.driver(id).unwrap().engagement_status().decision);
        }
    }
    assert_eq!(w.tick(), 60 * 9 * 4);
    m.advance = w.track().signed_delta_s(s0, w.vehicles()[0].coord.s);
    m
}

#[test]
fn green_preparation_fixture() {
    let stock = run(false, None, 38., 24., 20., false);
    let candidate = run(true, None, 38., 24., 20., false);
    println!("clean positive: {stock:?} -> {candidate:?}");
    assert!(stock.pass.is_none());
    let request = candidate
        .request
        .expect("live relative preparation admits this safe case");
    let side = candidate.separate.expect("real footprints separate");
    assert!(side > request && candidate.throttle.unwrap() >= side && candidate.pass.is_some());
    assert!(candidate.fallback.is_none());
    assert!(candidate.speed_before_clear <= candidate.speed_at_req + 0.35);
    assert!(candidate.clear_min >= 1.25 && candidate.obb_after > 0.35);
    assert!(candidate.advance > stock.advance + 30.);
    for time in [1.20, 2.60] {
        let control = run(false, Some(time), 38., 24., 20., false);
        let emergency = run(true, Some(time), 38., 24., 20., false);
        println!("actual emergency at {time}: {control:?} -> {emergency:?}");
        assert!(emergency.request.unwrap() < time && emergency.fallback.unwrap() > time);
        assert!(emergency.clear_min >= 1.25 && emergency.obb_after > 0.35);
        assert_eq!(emergency.contact_ticks, 0);
        assert_eq!(emergency.non_asphalt_ticks, 0);
    }
    let rear_stock = run(false, None, 38., 24., 20., true);
    let rear_candidate = run(true, None, 38., 24., 20., true);
    println!("rear-peer negative: {rear_stock:?} -> {rear_candidate:?}");
    assert!(rear_candidate.request.is_none());
    assert_eq!(
        rear_candidate.advance.to_bits(),
        rear_stock.advance.to_bits()
    );
    for item in [stock, candidate, rear_stock, rear_candidate] {
        assert_eq!(item.contact_ticks, 0);
        assert_eq!(item.non_asphalt_ticks, 0);
        assert_eq!(item.impulse, 0.);
    }
}

#[test]
fn slow_queue_trials() {
    for (gap, ego, lead) in [(16.,12.,11.),(13.,11.,10.),(12.,9.,9.),(15.,7.,6.5)] {
        let no = run(false, None, gap, ego, lead, false);
        let go = run(true, None, gap, ego, lead, false);
        println!("gap {gap} ego {ego} lead {lead}: {no:?} -> {go:?}");
        let blocked = run(true, Some(2.6), gap, ego, lead, false);
        println!("brake: {blocked:?}");
    }
}
#[test]
fn slow_train_fixture() {
    for (v0, gaps) in [(11.0, [0.,16.,31.,46.,61.]), (9.0,[0.,15.,28.,40.,52.]), (12.,[0.,15.,27.,39.,51.])] {
        for (prep, flank) in [(false,false),(true,false),(true,true)] {
            let track = load_track(concat!(env!("CARGO_MANIFEST_DIR"),"/../../assets/tracks/aoyama_ring.track.json")).unwrap();
            let mut w=World::new(track);
            let crest = spec(include_str!("../../../assets/vehicles/gt3_crest.spec.json"));
            let flare = spec(include_str!("../../../assets/vehicles/gt3_flare.spec.json"));
            w.attach_racing_line(RacingLine::generate(w.track(), &crest, RacingLine::DEFAULT_STEP_M));
            w.set_attack_commits_enabled(true);
            w.set_aero_wake_enabled(true);
            w.set_follow_gap_fix(true,true);
            w.configure_venue_walls(Some(include_str!("../../../assets/tracks/aoyama_ring.venue.json"))).unwrap();
            let s0=3733.;
            let t0=w.racing_line().unwrap().trajectory().t_at(s0);
            let model = DriverModel{reaction_time:0.2,error_rate:0.,spatial_awareness:0.95,consistency:1.0,..DriverModel::balanced()};
            let mut start = vec![];
            for (i,d) in gaps.into_iter().enumerate() {
               let s=s0-d;
               let spec=if i%2==0 {&crest} else {&flare};
               let initial_t=w.racing_line().unwrap().trajectory().t_at(s);
               let id=w.spawn_with_driver_rolling(spec.clone(),s,initial_t,model.clone(),Rng::from_seed(245+i as u64*39),v0).unwrap();
               start.push(s);
               w.driver_mut_for_tests(id).unwrap().experimental_green_preparation(prep && i!=0);
            }
            if flank {
                w.spawn_with_driver_rolling(crest.clone(),s0-22.,t0-3.1,model.clone(),Rng::from_seed(45),v0+5.).unwrap();
            }
            let mut x0=[false;5];
            let mut passes=[None;5];
            let mut impact=0.;
            let mut min_car_separation=1.0e9_f64;
            let mut out=0;
            for tick in 0..720 {
               let l=w.vehicles()[0].coord;
               let vl=speed(&w,0);
               let err=v0-vl;
               let lc=ControlInput{steer:(-0.18*(t0-l.t)+1.3*yaw_relative(&w,0)).clamp(-0.17,0.17), throttle:(0.10+err*0.27).clamp(0.,1.),brake:(-0.15*err).clamp(0.,0.55), gear:3,..Default::default()};
               let (_,imp)=w.fixture_commands_contacts(&[Some(lc)], VehicleId(1), |track, cars| {
                   for (i,c) in cars.iter().enumerate() {
                       for other in cars.iter().skip(i+1) {min_car_separation=min_car_separation.min(obb_separation(c,other));}
                       if track.surface_at(c.coord) != sim_track::SurfaceKind::Asphalt {out+=1;}
                   }
               });
               impact+=imp;
               let l=w.vehicles()[0].coord;
               for (i,car) in w.vehicles().iter().enumerate().take(5).skip(1) {
                   x0[i] |= w.driver(VehicleId(i)).unwrap().green_preparation_status().0;
                   if w.track().signed_delta_s(l.s,car.coord.s) > 6.5 && passes[i].is_none() {passes[i]=Some(tick as f64/60.);}
               }
            }
            println!("v0={v0}, gaps={gaps:?}, prep={prep}, flank={flank}, admits={x0:?} passes={passes:?} minsep={min_car_separation:.2} force={impact:.2} out={out}, advance={:?}", w.vehicles().iter().take(5).enumerate().map(|(i,c)| c.coord.s-start[i]).collect::<Vec<_>>());
        }
    }
}