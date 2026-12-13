use std::{io::Write, path::Path, sync::Arc};
use sim_session::{RaceSession, Pb2Config, StrategyArm, RUN_RUNNING};
fn main() {
    let args: Vec<String>=std::env::args().collect();
    let laps: u32 = args[3].parse().unwrap();
    let seconds: u32=args[4].parse().unwrap();
    let seed: u64=args[5].parse().unwrap();
    for (i,where_) in args[1..3].iter().enumerate() {
        let root=Path::new(where_);
        let read = |file| std::fs::read_to_string(root.join(file)).expect("asset");
        let config=Pb2Config{ spectator_gt3:true,..Pb2Config::app(true,laps) };
        let mut race=RaceSession::new_with_config(&read("tracks/aoyama_ring.track.json"),
            &read("vehicles/gt_proto_a.spec.json"),&read("tracks/aoyama_ring.pit.json"),
            seed,StrategyArm::All,&config).unwrap();
        race.configure_venue_walls(&read("tracks/aoyama_ring.venue.json")).unwrap();
        race.set_step_pool(Some(Arc::new(sim_core::pool::StepPool::new(3))));
        let mut hash=0xcbf29ce484222325u64;
        let mut stops=0;
        let mut active=0;
        let mut result=Vec::new();
        let mut highest=0;
        for second in 0..seconds {
            race.step(60);
            result=race.car_status();
            let upd = |h: &mut u64,x:u64|{*h=(*h^x).wrapping_mul(0x100000001b3)};
            for s in &result {
                for f in [s.s,s.t,s.speed_mps] {upd(&mut hash,f.to_bits());}
                for f in [s.car,s.position,s.laps,s.stops,s.pit_phase,s.run_state,s.dnf_reason] {upd(&mut hash,f as u64);}
            }
            active=result.iter().filter(|s|s.laps<laps+1 && s.run_state==RUN_RUNNING).count();
            stops=result.iter().map(|s|s.stops).sum();
            highest=highest.max(result.iter().map(|s|s.laps).max().unwrap());
            if (second+1)%120==0 {
                eprintln!("case {i} +{} sec: finished={} stops={stops} leader_laps={highest}",second+1,result.iter().filter(|s|s.laps>=laps+1 && s.run_state==RUN_RUNNING).count());
            }
            if active==0 {break;}
        }
        let finished=result.iter().filter(|s|s.laps>=laps+1 && s.run_state==RUN_RUNNING).count();
        let dnf=result.iter().filter(|s|s.run_state!=RUN_RUNNING).count();
        let winner=result.iter().find(|s|s.position==1).map(|s|s.car);
        println!("case={i} laps={laps} seed={seed} end_tick={} finished={finished} active={active} dnf={dnf} stops={stops} leader_laps={highest} winner={winner:?} history={hash:016x}",race.sim_tick());
        std::io::stdout().flush().unwrap();
    }
}


