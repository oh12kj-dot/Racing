//! Stage 2 observation-only review. `penalty_review TAG F5|G5|R5|F8|G8|R8[W][C] SEED TICKS off|on [raw]`.
//! Fixed actual desktop-like preset, one simulation per invocation, no unrelated writes.
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::{
    collections::hash_map::DefaultHasher,
    fs::{self, File},
    hash::{Hash, Hasher},
    io::BufWriter,
    path::Path,
    time::Instant,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args().collect();
    if !(6..=9).contains(&a.len()) {
        return Err(
            "penalty_review TAG MODE SEED TICKS off|on [raw] [green120|full] [judge]".into(),
        );
    }
    let tag = &a[1];
    if tag.is_empty()
        || !tag
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        return Err("invalid TAG".into());
    }
    let seed: u64 = a[3].parse()?;
    let ticks: u32 = a[4].parse()?;
    let log = match a[5].as_str() {
        "off" => false,
        "on" => true,
        _ => return Err("expected off|on".into()),
    };
    let raw = a[6..].iter().any(|x| x == "raw");
    let green120 = a[6..].iter().any(|x| x == "green120");
    let full = a[6..].iter().any(|x| x == "full");
    let judge = a[6..].iter().any(|x| x == "judge");
    if judge && !log {
        return Err("judge requires on".into());
    }
    if green120 && full {
        return Err("green120 and full are exclusive".into());
    }
    if a[6..]
        .iter()
        .any(|x| x != "raw" && x != "green120" && x != "full" && x != "judge")
    {
        return Err("unknown option".into());
    }
    let (mode, damage) = a[2]
        .strip_suffix('C')
        .map_or((a[2].as_str(), false), |s| (s, true));
    let (mode, wet) = mode.strip_suffix('W').map_or((mode, false), |s| (s, true));
    // Exact product_digest cases, including legacy (no venue and unchanged
    // default config). Combined with the additional state hash in the same
    // run to avoid a second measuring executable or duplicate race.
    let product = mode.strip_prefix("prod_");
    let (mut cfg, spec, arm) = match mode {
        _ if product.is_some() => {
            let c = product.unwrap();
            let cfg = match c {
                "legacy" => Pb2Config::default(),
                "app5" => Pb2Config::app(true, 5).with_desktop_pits(),
                "gt3_5" | "gt3_5_rain" => Pb2Config::app_gt3(true, 5).with_desktop_pits(),
                "gt3_8" => Pb2Config::app_gt3(true, 8).with_desktop_pits(),
                "road" | "road_rain" => Pb2Config::app_road(),
                _ => return Err("unknown product case".into()),
            };
            if seed != 0x6C0A_0051 || ticks % 300 != 0 || wet || damage || green120 || full {
                return Err(
                    "product case requires original seed, no modifiers and exact 300-tick boundary"
                        .into(),
                );
            }
            (cfg, "gt_proto_a", StrategyArm::All)
        }
        "F5" | "F8" => (
            Pb2Config::app(false, mode[1..].parse()?),
            "formula_x",
            StrategyArm::All,
        ),
        "G5" | "G8" => (
            Pb2Config::app_gt3(true, mode[1..].parse()?),
            "gt_proto_a",
            StrategyArm::All,
        ),
        "R5" | "R8" => (
            Pb2Config::app_road_laps(mode[1..].parse()?),
            "road_supra",
            StrategyArm::None,
        ),
        _ => return Err("unknown mode".into()),
    };
    if product.is_none() {
        cfg.racecraft_v2 = true;
        cfg = cfg.with_desktop_pits();
    }
    cfg.incident_log = log;
    cfg.stewards = judge;
    if wet || product.is_some_and(|x| x.ends_with("rain")) {
        cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
    }
    let assets = Path::new("assets");
    let read = |name: &str| fs::read_to_string(assets.join(name));
    let mut r = RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json")?,
        &read(&format!("vehicles/{spec}.spec.json"))?,
        &read("tracks/aoyama_ring.pit.json")?,
        seed,
        arm,
        &cfg,
    )?;
    if product.is_none() {
        r.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
        r.configure_contact_consequence(damage);
    }
    let mut h = DefaultHasher::new();
    let mut product_hash = DefaultHasher::new();
    let mut elapsed = 0.0;
    // Record the same product-facing data for on/off; fixtures independently
    // compare contact samples and the actual physical state. Hashing and CSV
    // I/O are excluded from elapsed tickrate.
    let mut done = 0u32;
    let mut end = ticks;
    let mut terminal_at = None::<u32>;
    while done < end {
        // Inspect the start boundary exactly; then use fixed batches until
        // the earlier of the user-provided hard tick cap or green+120 seconds.
        let n = if green120 && r.green_tick().is_none() {
            1
        } else {
            (end - done).min(300)
        };
        let t = Instant::now();
        if log {
            r.try_step_with_contact_observation(n)
                .map_err(|e| format!("capture: {e:?}"))?;
        } else {
            r.step(n);
        }
        elapsed += t.elapsed().as_secs_f64();
        done += n;
        if green120 {
            if let Some(green) = r.green_tick() {
                end = end.min(green.saturating_add(7200) as u32);
            }
        }
        if done % 300 != 0 && done != end {
            continue;
        }
        let statuses = r.car_status();
        if full {
            let results = statuses
                .iter()
                .filter(|v| {
                    r.checker_crossing(v.car as usize).is_some()
                        || v.dnf_reason != sim_session::DNF_NONE
                })
                .count();
            if results == r.cars() {
                terminal_at.get_or_insert(done);
            }
            if terminal_at.is_some_and(|t| done >= t.saturating_add(600))
                && (!log || r.pending_contact_count() == 0)
            {
                end = done;
            }
        }
        let car_status = format!("{:?}", statuses);
        car_status.hash(&mut h);
        car_status.hash(&mut product_hash);
        for e in r.world().vehicles() {
            format!("{:?}", e.vehicle.state()).hash(&mut h);
        }
    }
    let passes = format!("{:?}", r.passes());
    passes.hash(&mut h);
    passes.hash(&mut product_hash);
    println!(
        "product_digest {:016x} pending_vehicle {} pending_ordered {}",
        product_hash.finish(),
        r.pending_vehicle_incident_count(),
        r.pending_ordered_incident_count()
    );
    println!("mode {} seed {seed} ticks {done} log {log} digest {:016x} elapsed_s {elapsed:.6} ticks_per_s {:.3} passes {} records {} views {} pending_contacts {}",a[2],h.finish(),done as f64/elapsed,r.passes().len(),r.incidents().len(),r.incident_views().len(),r.pending_contact_count());
    println!(
        "green_tick {:?} terminal_tick {}",
        r.green_tick(),
        r.world().sim_tick()
    );
    let n = r.cars();
    let checked = (0..n).filter(|&i| r.checker_crossing(i).is_some()).count();
    let dnf = r
        .car_status()
        .iter()
        .filter(|v| {
            r.checker_crossing(v.car as usize).is_none() && v.dnf_reason != sim_session::DNF_NONE
        })
        .count();
    println!("checked {checked} dnf {dnf} field {n} all_results_by {terminal_at:?}");
    if log {
        let out = Path::new("target/penalty-20261228").join(tag);
        fs::create_dir_all(&out)?;
        let writer = |file: &str| File::create_new(out.join(file)).map(BufWriter::new);
        r.write_incidents(writer("incidents.csv")?)?;
        r.write_incident_views(writer("views.csv")?)?;
        if judge {
            r.write_rulings(writer("rulings.csv")?)?;
            r.write_penalties(writer("penalties.csv")?)?;
            use std::io::Write;
            let mut official = writer("official.csv")?;
            let final_result = r.official_classification();
            writeln!(official,"status,car,original_position,position,laps,checker_tick,within_tick,penalty_seconds,remaining_warnings")?;
            for row in final_result.rows {
                writeln!(
                    official,
                    "{:?},{},{},{},{},{},{},{},{}",
                    final_result.status,
                    row.car,
                    row.original_position,
                    row.position,
                    row.laps,
                    row.checker_tick.map_or(String::new(), |x| x.to_string()),
                    row.within_tick.map_or(String::new(), |x| x.to_string()),
                    row.penalty_seconds,
                    row.remaining_warnings
                )?;
            }
            println!(
                "stewards rulings {} penalties {} investigations {} official {:?}",
                r.rulings().len(),
                r.penalties().len(),
                r.pending_investigation_count(),
                final_result.status
            );
        }
        if raw {
            r.write_contact_observations(writer("contacts.csv")?)?;
            r.write_vehicle_observations(writer("vehicles.csv")?)?;
        }
    }
    if full
        && (checked + dnf != n
            || terminal_at.is_none_or(|t| done < t.saturating_add(600))
            || (log && r.pending_contact_count() != 0))
    {
        return Err("full race or pending contact outcome window incomplete at tick cap".into());
    }
    Ok(())
}
