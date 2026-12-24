use sim_core::VehicleId;
use sim_session::{Pb2Config, RaceSession, StrategyArm};
use sim_track::surface::SurfaceCondition;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().collect();
    let seed: u64 = args[1].parse()?;
    let laps: u32 = args[2].parse()?;
    let seconds: u32 = args[3].parse()?;
    let wet = args[4] == "wet";
    let read = |file: &str| std::fs::read_to_string(std::path::Path::new("assets").join(file));
    if !matches!(laps, 5 | 8) {
        return Err("expected 5 or 8 laps".into());
    }
    let mut config = Pb2Config::app_gt3(true, laps).with_desktop_pits();
    config.surface_condition = if wet {
        SurfaceCondition::LightRainWithWets
    } else {
        SurfaceCondition::Dry
    };
    let mut race = RaceSession::new_with_config(
        &read("tracks/aoyama_ring.track.json")?,
        &read("vehicles/gt_proto_a.spec.json")?,
        &read("tracks/aoyama_ring.pit.json")?,
        seed,
        StrategyArm::All,
        &config,
    )?;
    race.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")?)?;
    println!("seed={seed} laps={laps} wet={wet}");
    let mut low = 0;
    let mut contact = 0;
    let mut contact_peak: f64 = 0.;
    let mut leader_s = 0;
    for tick in 1..=60 * seconds {
        race.step(1);
        for i in 0..24 {
            if let Some(force) = race
                .world()
                .last_vehicle_contact(VehicleId(i))
                .map(|w| w.force.length())
            {
                contact += usize::from(force >= 1000.);
                contact_peak = contact_peak.max(force);
            }
        }
        if tick % 12 != 0 {
            continue;
        }
        let status = race.car_status();
        if race.green_tick().is_some_and(|g| u64::from(tick) > g + 600) {
            low += status
                .iter()
                .filter(|x| {
                    x.pit_phase == 0 && x.run_state == 0 && x.laps <= laps && x.speed_mps < 16.67
                })
                .count();
        }
        let full = status.iter().filter(|c| c.laps > laps).count();
        let lead = status.iter().find(|c| c.position == 1).unwrap();
        if lead.laps + 1 > leader_s {
            leader_s = lead.laps + 1;
            println!(
                "lap_cross in sim={}s completed_with_grid={} car={} last_lap={:.2}",
                f64::from(tick) / 60.,
                lead.laps,
                lead.car + 1,
                lead.last_lap_s
            );
        }
        if tick % 3600 == 0 || tick == 60 * seconds || full == 24 {
            println!("t={}s all_distance={} passes={} stops={} low_car_samples={} heavy_contact_car_ticks={} peak_n={:.0}",
                f64::from(tick)/60., full, race.passes().len(), status.iter().map(|s|s.stops).sum::<u32>(), low, contact, contact_peak);
        }
        if tick == 60 * seconds || full == 24 {
            println!("entry_laps={:?}", race.pit_entry_laps());
            println!(
                "car_laps={:?}",
                status.iter().map(|s| s.laps).collect::<Vec<_>>()
            );
            println!(
                "car_dnf={:?}",
                status.iter().map(|s| s.dnf_reason).collect::<Vec<_>>()
            );
            println!(
                "stops_by_car={:?}",
                status.iter().map(|s| s.stops).collect::<Vec<_>>()
            );
            break;
        }
    }
    Ok(())
}
