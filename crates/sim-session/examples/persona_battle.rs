//! Targeted, real race replay. Only the selected driver's tactical traits change at the
//! specified tick; the full calibrated field, physical state, traffic and delay are retained.
use sim_core::VehicleId;
use sim_driver::DriverModel;
use sim_session::{persona_lineup, personas, Pb2Config, RaceSession, StrategyArm};
use std::io::{self, BufWriter, Write};

fn tactical(m: DriverModel) -> [f64; 5] {
    [
        m.aggression,
        m.risk_tolerance,
        m.overtaking_skill,
        m.defending_skill,
        m.racecraft,
    ]
}

/// Compare the actual all-seat production wiring with the historical battle costs.
fn field_run(
    mut race: RaceSession,
    candidate: bool,
    duration: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    let n = race.cars();
    if !candidate {
        for id in 0..n {
            race.set_battle_policy_for_tests(id, false);
        }
    }
    assert!((0..n).all(|i| race
        .world()
        .driver(VehicleId(i))
        .unwrap()
        .persona_battle_enabled()
        == candidate));
    race.capture_battle_contacts_for_tests();
    while race.green_tick().is_none() {
        race.step(1);
    }
    let green = race.green_tick().unwrap();
    let mut launch = vec![None; n];
    let mut stopped = vec![0_u64; n];
    let mut max_stopped = vec![0_u64; n];
    let mut stopped_ticks = 0_u64;
    let mut guard = std::collections::BTreeMap::<String, u64>::new();
    let mut choices = [0_u64; 4];
    let mut contact_samples = 0_u64;
    let mut peak = 0_f64;
    let mut impulse = 0_f64;
    let mut peak_pair = (0, 0, 0);
    let mut w = BufWriter::new(io::stdout().lock());
    writeln!(
        w,
        "tick,car,rank,s,t,v,th,br,steer,kind,rival,restrict,safe_peer"
    )?;
    while race.sim_tick() - green < duration {
        race.step(1);
        let tick = race.sim_tick() - green;
        let world = race.world();
        for &(substep, a, b, force) in world.battle_contacts_for_tests() {
            contact_samples += 1;
            impulse += force / 240.;
            if force > peak {
                peak = force;
                peak_pair = (tick, a + 1, b + 1);
            }
            let va = &world.vehicles()[a];
            let vb = &world.vehicles()[b];
            eprintln!("contact tick={tick} raw_physics_tick={substep} pair={}/{} force_kn={:.6} end_tick_s={:.3}/{:.3} end_tick_v={:.3}/{:.3}",
                a+1,b+1,force/1000.,va.coord.s,vb.coord.s,va.vehicle.state().forward_speed(),vb.vehicle.state().forward_speed());
        }
        let sample = tick % 60 == 0 || tick == 1 || tick == duration;
        let ranks = if sample {
            race.classification()
        } else {
            Vec::new()
        };
        for (i, v) in world.vehicles().iter().enumerate() {
            let speed = v.vehicle.state().forward_speed();
            let d = world.driver(VehicleId(i)).unwrap();
            let restriction = format!("{:?}", d.target_restriction());
            *guard.entry(restriction.clone()).or_default() += 1;
            if launch[i].is_none() && speed >= 100. / 3.6 {
                launch[i] = Some(tick);
            }
            if tick > 20 * 60 && speed.abs() < 5. / 3.6 {
                stopped[i] += 1;
                stopped_ticks += 1;
                max_stopped[i] = max_stopped[i].max(stopped[i]);
            } else {
                stopped[i] = 0;
            }
            if sample {
                let input = world.last_tick_inputs()[i];
                let t = d.racecraft_trace();
                writeln!(
                    w,
                    "{tick},{},{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{},{},{},{}",
                    i + 1,
                    ranks.iter().position(|&x| x == i).unwrap() + 1,
                    v.coord.s,
                    v.coord.t,
                    speed,
                    input.throttle,
                    input.brake,
                    input.steer,
                    t.kind,
                    t.rival,
                    restriction,
                    d.safe_bound().1.map_or(0, |id| id + 1)
                )?;
            }
        }
    }
    for i in 0..n {
        for (total, val) in choices.iter_mut().zip(
            race.world()
                .driver(VehicleId(i))
                .unwrap()
                .racecraft_counters()
                .chosen,
        ) {
            *total += u64::from(val);
        }
    }
    eprintln!("FIELD policy={} ticks={} samples={} peak_kn={:.6} peak_tick={} peak_pair={}/{} total_impulse_ns={:.6} launch_ticks={:?} stopped_ticks_after_20s={} longest_stopped_ticks={:?} chosen={:?} restrictions={:?} order={:?} passes={}",
        if candidate {"new"} else {"old"},duration,contact_samples,peak/1000.,peak_pair.0,peak_pair.1,peak_pair.2,
        impulse,launch,stopped_ticks,max_stopped,choices,guard,race.classification(),race.passes().len());
    for p in race.passes() {
        eprintln!(
            "pass {:.3} {} {}",
            (p.tick.saturating_sub(green)) as f64 / 60.,
            p.car + 1,
            p.opponent.map_or(0, |id| id + 1)
        );
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    if !(8..=9).contains(&a.len()) {
        return Err("persona_battle G5|R5|F5 seed first-second duration-second car peer baseline|attacker|wall|metronome|tactician".into());
    }
    let seed: u64 = a[2].parse()?;
    let start = (a[3].parse::<f64>()? * 60.0).round() as u64;
    let end = start + (a[4].parse::<f64>()? * 60.0).round() as u64;
    let car: usize = a[5].parse::<usize>()? - 1;
    let peer_id: usize = a[6].parse::<usize>()? - 1;
    let (mut cfg, spec, arm) = match a[1].as_str() {
        "G5" => (Pb2Config::app_gt3(true, 5), "gt_proto_a", StrategyArm::All),
        "R5" => (Pb2Config::app_road_laps(5), "road_supra", StrategyArm::None),
        "F5" => (Pb2Config::app(false, 5), "formula_x", StrategyArm::All),
        _ => return Err("class".into()),
    };
    cfg.racecraft_v2 = true;
    cfg.personas = Some(seed);
    let cfg = cfg.with_desktop_pits();
    let seats = persona_lineup(&cfg, None, seed).ok_or("seats")?;
    let seat = &seats[car];
    let read = |path: &str| std::fs::read_to_string(format!("assets/{path}"));
    let mut race = RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json")?,
        &read(&format!("vehicles/{spec}.spec.json"))?,
        &read("tracks/aoyama_ring.pit.json")?,
        seed,
        arm,
        &cfg,
    )?;
    race.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    race.configure_contact_consequence(false);
    if let Some(mode) = a
        .get(8)
        .map(String::as_str)
        .filter(|m| matches!(*m, "field-old" | "field-new"))
    {
        assert_eq!(start, 0);
        return field_run(race, mode == "field-new", end);
    }
    // Construct the real named field, but use the historical policy before the branch.
    for id in 0..race.cars() {
        race.set_battle_policy_for_tests(id, false);
    }
    let mut w = BufWriter::new(io::stdout().lock());
    writeln!(w, "tick,s,t,v,peer_s,peer_t,peer_v,evals,kind,rival,why,chosen_r,chosen_l,asked_r,asked_l,options,road_refused,path_refused,other_refused,keep_time,keep_score,line_time,best_score,best_kind,hit,meets,gained,pay_need,pay_gain,pay_side,pay_share,th,br,steer,restrict,force,mode,field_peak_kn,pair_a,pair_b,rank,peer_rank,body_margin,heading,safe_peer,lap_credit,cover_gate,cover_score")?;
    // Independent replays must agree on every preceding field pose/velocity and input bit.
    // This is not a serializer of all private driver state; the pre-branch code is identical
    // and deterministic, with no test hook executed before the boundary.
    let mut fingerprint = 14695981039346656037u64;
    while race
        .green_tick()
        .is_none_or(|g| race.sim_tick() - g < start)
    {
        race.step(1);
        let world = race.world();
        for (vehicle, input) in world.vehicles().iter().zip(world.last_tick_inputs()) {
            let s = vehicle.vehicle.state();
            let mut add = |n: u64| {
                fingerprint ^= n;
                fingerprint = fingerprint.wrapping_mul(1099511628211);
            };
            for value in [
                s.position.x,
                s.position.y,
                s.position.z,
                s.orientation.x,
                s.orientation.y,
                s.orientation.z,
                s.orientation.w,
                s.velocity.x,
                s.velocity.y,
                s.velocity.z,
                s.angular_velocity.x,
                s.angular_velocity.y,
                s.angular_velocity.z,
                s.engine_rpm,
                vehicle.coord.s,
                vehicle.coord.t,
                input.throttle,
                input.brake,
                input.steer,
                input.clutch,
            ] {
                add(value.to_bits());
            }
            add(input.gear as u64);
            add(u64::from(input.drs));
            add(s.gear as u64);
            for wheel in &s.wheels {
                add(wheel.spin.to_bits());
                add(wheel.compression.to_bits());
                add(wheel.load.to_bits());
            }
            if let Some(c) = &s.consumables {
                for tyre in &c.tyres {
                    add(tyre.temp_c.to_bits());
                    add(tyre.wear.to_bits());
                }
                add(c.fuel_kg.map_or(u64::MAX, f64::to_bits));
            }
        }
    }
    eprintln!("prebranch={fingerprint:016x} raw_tick={}", race.sim_tick());
    let base = *race.world().driver(VehicleId(car)).ok_or("driver")?.model();
    let base_traits = tactical(base);
    let alt = if a[7] == "baseline" {
        base_traits
    } else {
        let target = personas::TYPES
            .iter()
            .find(|p| p.key == a[7])
            .ok_or("type")?;
        // Same person's deterministic variation; retain the observed day-form residual.
        let old = tactical(personas::people()[seat.pool]);
        let new = tactical(
            personas::people_of(|p| {
                if p == seat.pool {
                    target
                } else {
                    &personas::TYPES[usize::from(personas::ASSIGNMENT[p])]
                }
            })[seat.pool],
        );
        let scale = if a[1] == "R5" {
            [0.8, 0.75, 1., 1., 1.]
        } else {
            [1.; 5]
        };
        std::array::from_fn(|i| (base_traits[i] + scale[i] * (new[i] - old[i])).clamp(0., 1.))
    };
    eprintln!(
        "pool={} original={} actual={:?} alternative={:?} raw_tick={} state={:?}",
        seat.pool,
        personas::TYPES[seat.persona].key,
        base_traits,
        alt,
        race.sim_tick(),
        race.world().vehicles()[car].vehicle.state()
    );
    race.replace_battle_traits_for_tests(car, alt);
    race.set_battle_policy_for_tests(car, a.get(8).is_some_and(|s| s == "candidate"));
    race.capture_battle_contacts_for_tests();
    let green = race.green_tick().ok_or("green")?;
    while race.sim_tick() - green < end {
        race.step(1);
        let world = race.world();
        let v = &world.vehicles()[car];
        let peer = &world.vehicles()[peer_id];
        let d = world.driver(VehicleId(car)).ok_or("driver")?;
        let trace = d.racecraft_trace();
        let ct = d.racecraft_counters();
        let input = world.last_tick_inputs()[car];
        let pairs = world.battle_contacts_for_tests();
        let peak = pairs.iter().max_by(|a, b| a.3.total_cmp(&b.3));
        let force = pairs
            .iter()
            .filter(|p| p.1 == car || p.2 == car)
            .map(|p| p.3 / 1000.)
            .fold(0., f64::max);
        for &(substep, a, b, f) in pairs {
            eprintln!(
                "contact tick={} raw_physics_tick={substep} pair={}/{} force_kn={:.6}",
                race.sim_tick() - green,
                a + 1,
                b + 1,
                f / 1000.
            );
        }
        let rank = race.classification();
        let rank_of = |id| rank.iter().position(|&i| i == id).map_or(0, |i| i + 1);
        let s = v.vehicle.state();
        let frame = world.track().frame_at(v.coord.s);
        let forward = s.forward();
        let tangent = frame.tangent;
        let heading = (forward.x * tangent.z - forward.z * tangent.x)
            .atan2(forward.x * tangent.x + forward.z * tangent.z);
        let b = v.vehicle.params().collision_box();
        let half = heading.cos().abs() * b.width * 0.5
            + heading.sin().abs() * (b.length * 0.5 + b.center_x.abs());
        let margin = (frame.width_left - v.coord.t).min(v.coord.t + frame.width_right) - half;
        writeln!(w, "{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{},{},{},{},{:.4},{:.4},{:.4},{:.4},{},{},{},{},{:.6},{:.6},{:.6},{:.6},{},{:.6},{},{},{:.6},{:.6},{:.3},{:.6},{:.6},{:.6},{:.6},{:?},{:.6},{:?},{:.6},{},{},{},{},{:.6},{:.6},{},{},{},{:.6}",
            race.sim_tick()-green,v.coord.s,v.coord.t,v.vehicle.state().forward_speed(),
            peer.coord.s,peer.coord.t,peer.vehicle.state().forward_speed(),ct.evals,trace.kind,trace.rival,trace.why,
            trace.chosen.0,trace.chosen.1,trace.asked.0,trace.asked.1,trace.options,trace.refused[0],trace.refused[1],trace.refused[2],
            trace.keep_time,trace.keep_score,trace.line_time,trace.best_score,trace.best_kind,trace.hit,trace.meets,trace.gained,
            trace.unpaid.0,trace.unpaid.1,trace.unpaid.2,trace.unpaid.3,input.throttle,input.brake,input.steer,
            d.target_restriction(),force,d.intent().mode,peak.map_or(0.,|p|p.3/1000.),
            peak.map_or(0,|p|p.1+1),peak.map_or(0,|p|p.2+1),rank_of(car),rank_of(peer_id),margin,heading,
            d.safe_bound().1.map_or(0,|id|id+1),v.laps_completed,trace.cover_gate,trace.cover_score)?;
    }
    for p in race.passes() {
        if p.car == car || p.opponent == Some(car) {
            eprintln!(
                "pass {:.3} {} {}",
                (p.tick.saturating_sub(green)) as f64 / 60.,
                p.car + 1,
                p.opponent.map_or(0, |id| id + 1)
            );
        }
    }
    Ok(())
}
