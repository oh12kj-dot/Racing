//! GT3 desktop-preset behavior audit. Run cargo run --release -p sim-session --example drive_stage_check -- <seed> <laps> <out.csv> [asset_dir] [lines.csv|-] [dry|wet]
use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{Pb2Config, RaceSession, StrategyArm, CARS};
use std::io::{BufWriter, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args().collect();
    let seed = a[1].parse()?;
    let laps: u32 = a[2].parse()?;
    let assets = std::path::Path::new(a.get(4).map(String::as_str).unwrap_or("assets"));
    let read = |p: &str| std::fs::read_to_string(assets.join(p));
    let mut cfg = Pb2Config::app_gt3(true, laps).with_desktop_pits();
    match a.get(6).map(String::as_str) {
        None | Some("dry") => {}
        Some("wet") => {
            cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets
        }
        Some(_) => return Err("expected dry or wet".into()),
    }
    let mut r = RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json")?,
        &read("vehicles/gt_proto_a.spec.json")?,
        &read("tracks/aoyama_ring.pit.json")?,
        seed,
        StrategyArm::All,
        &cfg,
    )?;
    r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    // Optional static planning inputs, extracted before the world advances.
    if let Some(path) = a.get(5).filter(|path| path.as_str() != "-") {
        let w = r.world();
        let length = w.track().length();
        let mut out = BufWriter::new(std::fs::File::create(path)?);
        writeln!(out, "car,station,length,line_t,profile_v,wl,wr,kappa")?;
        for car in 0..5 {
            let line = w.racing_line_of(VehicleId(car)).unwrap();
            let count = length.ceil() as usize;
            for i in 0..=count {
                let at = if i == count { length } else { i as f64 };
                let f = w.track().frame_at(at);
                writeln!(
                    out,
                    "{car},{at:.8},{length:.8},{:.8},{:.8},{:.8},{:.8},{:.10}",
                    line.trajectory().t_at(at),
                    line.speed_profile().v_at(at),
                    f.width_left,
                    f.width_right,
                    f.curvature
                )?;
            }
        }
    }
    let mut file = BufWriter::new(std::fs::File::create(&a[3])?);
    writeln!(file,"tick,sec,car,position,lap,s,t,v,kappa,ref,heading,steer,brake,throttle,mode,target,path,edge,lead,leadgap,leadrel,lap_time,incident,run,pit,vref,path_kind,aim_t,aim_s,merge_m,merge_reason,blocked_ticks,owner,offset_origin,offset_start,offset_target,wanted,side_clamped,requested,active_avoid,attack_phase,opponent_id,decision,setup,limiter,gate,force_n,beta,yaw,fl,fr,rl,rr,target_mps,target_restriction,throttle_restriction,brake_restriction,avoid_gap_mps,return_decision,fuel_kg,wear_fl,wear_fr,wear_rl,wear_rr,stops,gear,body_out_m")?;
    let mut green = None;
    loop {
        r.step(3);
        let w = r.world();
        if green.is_none() {
            green = r.green_tick();
        }
        let Some(g) = green else { continue };
        let tick = w.sim_tick();
        let sec = (tick - g) as f64 / 60.;
        let st = r.car_status();
        let inc = r.track_incidents();
        let track = w.track();
        let len = track.length();
        for i in 0..CARS {
            let c = &st[i];
            let d = w.driver(VehicleId(i)).unwrap();
            let f = track.frame_at(c.s);
            let fw = w.vehicles()[i].vehicle.state().forward();
            let hd = (fw.x * f.tangent.z - fw.z * f.tangent.x)
                .atan2(fw.x * f.tangent.x + fw.z * f.tangent.z);
            let line = w.racing_line_of(VehicleId(i)).unwrap();
            let ctrl = d.last_input();
            let p = d.plan();
            let (kind, aim_t, aim_s) = match p.offset {
                Some(o) => (
                    match o.lateral {
                        LateralPath::Lane(l) if l.merge.is_none() => "HeldStart",
                        LateralPath::Lane(_) => "StartMerge",
                        LateralPath::Share(_) => "Share",
                        LateralPath::Offset(_) => "Offset",
                        LateralPath::Settling(_) => "Settling",
                    },
                    o.aim_t,
                    p.aim_s,
                ),
                None => ("Reference", p.t_target, p.aim_s),
            };
            let (owner, off_org, off_start, off_target) =
                p.offset.map_or(("None".into(), 0., 0., 0.), |o| {
                    (
                        format!("{:?}", o.owner),
                        o.path.start_s,
                        o.path.start_offset,
                        o.path.target,
                    )
                });
            let (wanted, side, request) = d.side_clearance_debug();
            let avoid = d.intent().avoidance.is_some() as u8;
            let engagement = d.engagement();
            let phase = engagement.map_or("None".into(), |b| format!("{:?}", b.phase));
            let opponent = engagement.map_or(-1, |b| b.opponent as i32);
            let (dbg, ticks) = d.lane_debug();
            let (merge_m, _, merge_reason) = dbg.unwrap_or((-1., 0., 0));
            let mut lead = -1i32;
            let mut gap = 1000.;
            let mut rel = 0.;
            for (j, o) in st.iter().enumerate() {
                let ds = (o.s - c.s).rem_euclid(len);
                if i != j && ds < gap && (o.t - c.t).abs() < 2.2 && o.pit_phase == 0 {
                    lead = j as i32;
                    gap = ds;
                    rel = c.speed_mps - o.speed_mps;
                }
            }
            let status = d.engagement_status();
            let (decision, setup) = (status.decision, status.setup_decision);
            let limiter = d.limiter_debug().0;
            let gate = d.rejoin_telemetry().1;
            let target = d.target_restriction();
            let pedals = d.pedal_restrictions();
            let avoid_gap = d
                .avoid_gap_speed()
                .map(|v| format!("{v:.6}"))
                .unwrap_or_default();
            let body = w.vehicles()[i].vehicle.state();
            let beta = body.velocity.dot(body.right()).atan2(body.forward_speed());
            let yaw = body.angular_velocity.y;
            let consumables = body.consumables.ok_or("GT3 consumables unavailable")?;
            let [fl, fr, rl, rr] = consumables.tyres.map(|t| t.temp_c);
            let [wfl, wfr, wrl, wrr] = consumables.tyres.map(|t| t.wear);
            let fuel = consumables.fuel_kg.ok_or("GT3 fuel unavailable")?;
            let return_decision = status.return_decision;
            let dims = &w.vehicles()[i].vehicle.params().dimensions;
            let extent = 0.5 * (dims.length * hd.sin().abs() + dims.width * hd.cos().abs());
            let body_out = (c.t - f.width_left).max(-c.t - f.width_right) - extent;
            let force = w
                .last_vehicle_contact(VehicleId(i))
                .map_or(0., |c| c.force.length_squared().sqrt());
            writeln!(file,"{tick},{sec:.3},{i},{},{},{:.4},{:.5},{:.5},{:.7},{:.5},{hd:.6},{:.6},{:.4},{:.4},{:?},{:.5},{},{:.4},{lead},{gap:.3},{rel:.3},{:.5},{},{},{},{:.4},{kind},{aim_t:.5},{aim_s:.3},{merge_m:.2},{merge_reason},{ticks},{owner},{off_org:.2},{off_start:.4},{off_target:.4},{wanted:.4},{side:.4},{request:.4},{avoid},{phase},{opponent},{decision},{setup},{limiter},{gate},{force:.1},{beta:.5},{yaw:.5},{fl:.2},{fr:.2},{rl:.2},{rr:.2},{:.6},{target:?},{:?},{:?},{avoid_gap},{return_decision},{fuel:.5},{wfl:.7},{wfr:.7},{wrl:.7},{wrr:.7},{},{},{body_out:.5}",
                c.position,c.laps,c.s,c.t,c.speed_mps,f.curvature,line.trajectory().t_at(c.s),ctrl.steer,ctrl.brake,ctrl.throttle,d.intent().mode,p.t_target,p.offset.is_some() as u8,
                (f.width_left-c.t).min(f.width_right+c.t),c.last_lap_s,inc[i] as u8,c.run_state,c.pit_phase,d.gap_speeds().0,p.v_target,pedals.throttle,pedals.brake,c.stops,ctrl.gear)?;
        }
        if sec > 120. * laps as f64 + 60.
            || st
                .iter()
                .all(|c| (c.laps > laps && c.last_lap_s.is_finite()) || c.run_state != 0)
        {
            for event in r.passes() {
                eprintln!(
                    "pass tick={} car={} opponent={}",
                    event.tick,
                    event.car,
                    event.opponent.map_or(-1, |i| i as i32)
                );
            }
            eprintln!(
                "seed={seed} sec={sec:.2} passed={} last={:?}",
                r.passes().len(),
                st.iter()
                    .map(|c| (c.car, c.position, c.laps, c.last_lap_s))
                    .collect::<Vec<_>>()
            );
            break;
        }
    }
    Ok(())
}
