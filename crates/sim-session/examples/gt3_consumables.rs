//! Sample the five-lap Aoyama L_Expanded spectator race with venue walls enabled.
//! Run from any directory with Cargo: cargo run --release -p sim-session --example gt3_consumables -- [seconds_after_green] [seed]
//! CSV samples every car starting on the first completed tick after green, then once per second. Body speed and
//! consumables come directly from vehicle physics, before dashboard rounding. Wear runs 0..1.
use sim_session::{Pb2Config, PitCallPolicy, RaceSession, StrategyArm, TICKS_PER_S};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let seconds: u32 = args.next().as_deref().unwrap_or("30").parse()?;
    let seed: u64 = args.next().as_deref().unwrap_or("1812594824").parse()?;
    if args.next().is_some() {
        return Err("expected [seconds_after_green] [seed]".into());
    }

    // Matches the app FFI setup (mixed=3, follow-gap flags on, five-lap pit calls disabled).
    let config = Pb2Config {
        spectator_gt3: true,
        spectator_gt3_expanded: true,
        pit_call_policy: PitCallPolicy::Disabled,
        ..Pb2Config::app(true, 5)
    };
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        seed,
        StrategyArm::All,
        &config,
    )?;
    race.configure_venue_walls(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))?;
    while race.green_tick().is_none() {
        race.step(1);
    }
    let green = race.green_tick().unwrap();
    let mut csv = io::BufWriter::new(io::stdout().lock());
    writeln!(csv, "seconds_after_green,car_number,speed_mps,fuel_kg,fl_temp_c,fl_wear,fr_temp_c,fr_wear,rl_temp_c,rl_wear,rr_temp_c,rr_wear")?;
    for second in 0..=seconds {
        if second > 0 {
            race.step(TICKS_PER_S as u32);
        }
        let elapsed = (race.sim_tick() - green) as f64 / TICKS_PER_S;
        for (index, car) in race.world().vehicles().iter().enumerate() {
            let body = car.vehicle.state();
            let state = body.consumables.ok_or("GT3 consumables disabled")?;
            let fuel = state.fuel_kg.ok_or("GT3 fuel disabled")?;
            write!(
                csv,
                "{elapsed:.3},{},{:.4},{fuel:.6}",
                index + 1,
                body.velocity.length()
            )?;
            for tyre in state.tyres {
                write!(csv, ",{:.5},{:.9}", tyre.temp_c, tyre.wear)?;
            }
            writeln!(csv)?;
        }
    }
    csv.flush()?;
    Ok(())
}
