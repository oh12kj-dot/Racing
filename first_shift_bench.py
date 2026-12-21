from pathlib import Path
p=Path('crates/sim-session/examples/drive_review.rs')
s=p.read_text(encoding='utf8')
prefix=s[s.index('fn race('):s.index('fn main(')]
out='''//! Isolated matched-control GT3 first-upshift counterfactual. Unchanged native World.
use sim_core::{ground::TrackGround, VehicleId, PHYSICS_DT};
use sim_session::{RaceSession, Pb2Config, StrategyArm, CARS};
use sim_vehicle::{AeroWake, Vehicle, WheelIndex};
use std::path::Path;

'''+prefix+'''
fn raw(v: &Vehicle, w: WheelIndex) -> f64 {
    let s = v.state();
    let radius = v.params().tyre_radius(w);
    let point = v.wheel_world_transform(w).0-s.up()*radius;
    let ground = (s.velocity+s.angular_velocity.cross(point-s.position)).dot(s.forward());
    (s.wheels[w as usize].spin*radius-ground)/ground.abs().max(sim_vehicle::tyre::LOW_SPEED_BLEND)
}
fn step(v: &mut Vehicle, input: &sim_vehicle::ControlInput, ground: &mut TrackGround<'_>,
        wake: AeroWake) {
    if let Some(c) = ground.track().world_to_track(v.state().position, ground.hint()) {
        ground.set_hint(c.s);
    }
    v.step_with_wake(input, ground, PHYSICS_DT, wake);
}
fn wheel_envelope(v: &Vehicle) -> bool {
    let p=v.params();
    let peak=(std::f64::consts::FRAC_PI_2/p.tyre.cx).tan()/p.tyre.bx;
    [WheelIndex::RearLeft,WheelIndex::RearRight].into_iter().all(|w| {
        let s=&v.state().wheels[w as usize];
        s.grounded && raw(v,w).abs()<=peak && s.slip_ratio.abs()<=peak && s.grip_usage<1.0
    })
}
struct Case { start:u64, arms:[Vehicle;2], speeds:[Option<u64>;2], eq:f64, advanced:u32}
fn main()->Result<(),Box<dyn std::error::Error>> {
    let a:Vec<_>=std::env::args().collect();
    let mode=a.get(1).map_or("G5",String::as_str);
    let seed=a.get(2).map_or(Ok(42),|s|s.parse())?;
    let assets=Path::new(a.get(3).map_or("assets",String::as_str));
    let surface=if mode.starts_with('W') {sim_track::surface::SurfaceCondition::LightRainWithWets}
                else {sim_track::surface::SurfaceCondition::Dry};
    let mut race=race(mode,seed,assets)?;
    while race.green_tick().is_none() {race.step(1);}
    let mut cases:[Option<Case>;CARS]=std::array::from_fn(|_|None);
    let mut onethou=[None;CARS];
    let mut phase=[1;CARS];
    let mut metadata=[0u64;CARS];
    println!("seed,mode,id,tick,sub,arm,start,command,actual,timer,limiter,rpm,shaft,v,th,br,clutch,steer,raw_l,raw_r,relax_l,relax_r,fx_l,fx_r");
    for t in 1..=720u64 {
        let before=race.world();
        for id in 0..CARS {
            let v=&before.vehicles()[id].vehicle;
            let s=v.state();
            let old=before.last_tick_inputs()[id];
            let shift_rpm=0.95*v.params().engine.limiter_rpm;
            let traction=wheel_envelope(v);
            let getting_through_corner=old.steer.abs()>old.steer.abs().min(0.05)
               || before.track().frame_at(before.vehicles()[id].coord.s).curvature.abs()>0.001;
            let possible=s.gear==1 && old.gear==1 && old.clutch==0.0
               && old.brake==0.0 && >0.0_f64<old.throttle && traction && !getting_through_corner;
            if s.gear==1 && old.clutch==0.0 && s.engine_rpm>=shift_rpm && !possible {
                metadata[id]+=1;
            }
            if possible && s.engine_rpm>=shift_rpm && cases[id].is_none() && phase[id]==1 {
                cases[id]=Some(Case{start:t,arms:[v.clone(),v.clone()],speeds:[None;2],eq:0.0,advanced:0});
                phase[id]=2;
            }
        }
        race.step(1);
        let world=race.world();
        for id in 0..CARS {
            let v=&world.vehicles()[id].vehicle;
            let plan=world.last_tick_inputs()[id];
            let truth=v.state();
            if onethou[id].is_none() && truth.forward_speed()*3.6>=100.0 {onethou[id]=Some(t);}
            let Some(m)=cases[id].as_mut() else {continue};
            if t>m.start+100 {continue;}
            // Only eligible first 1->2 command; no different brake, throttle, clutch or steer.
            // Keep gear 2 until stock catches up, unless native input is a brake (negative).
            let shift_now=plan.gear==1 && plan.clutch==0. && plan.brake==0.
                && plan.throttle>0. && m.advanced==0;
            let mut test=plan;
            if shift_now {m.advanced=1;}
            if m.advanced>0 && test.gear==1 {test.gear=2; m.advanced+=1;}
            let wake=world.aero_wake(VehicleId(id)).unwrap_or(AeroWake::NEUTRAL);
            for (arm,(car,input)) in m.arms.iter_mut().zip([plan,test]).enumerate() {
                let mut g=TrackGround::with_condition(world.track(),None,surface);
                for j in 1..=4 {
                    step(car,&input,&mut g,wake);
                    let q=car.state(); let speed=q.forward_speed()*3.6;
                    if speed>=100. && m.speeds[arm].is_none() {m.speeds[arm]=Some((t-1)*4+j);}
                    let (timer,limiter,shaft)=car.gear_bench_data();
                    let l=&q.wheels[WheelIndex::RearLeft as usize];let r=&q.wheels[WheelIndex::RearRight as usize];
                    println!("{seed},{mode},{},{t},{j},{arm},{},{},{},{timer:.8},{limiter},{:.4},{shaft:.4},{speed:.8},{:.8},{:.8},{:.8},{:.8},{:.7},{:.7},{:.7},{:.7},{:.5},{:.5}",
                        id+1,m.start,input.gear,q.gear,q.engine_rpm,input.throttle,input.brake,input.clutch,
                        input.steer,raw(car,WheelIndex::RearLeft),raw(car,WheelIndex::RearRight),
                        l.slip_ratio,r.slip_ratio,l.force_long,r.force_long);
                }
                if arm==0 {m.eq=m.eq.max((car.state().forward_speed()-truth.forward_speed()).abs());}
            }
        }
    }
    for (i,m) in cases.into_iter().enumerate() {
        if let Some(m)=m {eprintln!("case {} start={} 1_to_2_adv_count={} t100_sub={:?} stock_speed_error_ms={:.6} blocked={} real_t100={:?}",
            i+1,m.start,m.advanced.saturating_sub(1),m.speeds,m.eq,metadata[i],onethou[i]);}
        else {eprintln!("case {} no qualifying window, blocked={}, real_t100={:?}",i+1,metadata[i],onethou[i]);}
    }
    Ok(())
}
'''
out=out.replace('&& >0.0_f64<old.throttle','&& old.throttle>0.0').replace('old.steer.abs()>old.steer.abs().min(0.05)','old.steer.abs()>0.05')
Path('crates/sim-session/examples/gt3_first_shift_bench.rs').write_text(out,encoding='utf8')
p=Path('crates/sim-vehicle/src/vehicle.rs')
s=p.read_text(encoding='utf8')
anchor='    /// Pit service'
assert anchor in s
i=s.index('    pub fn state(&self)')
i=s.index('\n    }',i)+len('\n    }')
s=s[:i]+'''

    /// Read-only timer and shaft diagnostics used by the first-shift replay bench.
    pub fn gear_bench_data(&self) -> (f64,bool,f64) {
        let ratio=self.powertrain.total_ratio(&self.params);
        let rpm=(self.state.wheels[2].spin+self.state.wheels[3].spin)*0.5*ratio*60.0/std::f64::consts::TAU;
        (self.powertrain.shift_timer,self.powertrain.limiter_active,rpm)
    }
'''+s[i:]
p.write_text(s,encoding='utf8')
