use sim_core::VehicleId;
use sim_driver::LateralPath;
use sim_session::{Pb2Config, RaceSession, StrategyArm};

fn main() {
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        "",
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        3, StrategyArm::None, &Pb2Config::app_road(),
    ).unwrap();
    race.configure_venue_walls(include_str!("../../../assets/tracks/aoyama_ring.venue.json")).unwrap();
    while race.sim_tick() < 3550 {
        race.step(1);
        let tick = race.sim_tick();
        if tick % 10 != 0 { continue }
        let w = race.world();
        let track = w.track();
        for slot in [6,8,10,19] {
            let id = VehicleId(slot);
            let c = &w.vehicles()[slot];
            if !(910.0..=1016.0).contains(&c.coord.s) { continue }
            let d = w.driver(id).unwrap();
            let line = w.racing_line_of(id).unwrap();
            let traj = line.trajectory();
            let Some(path) = d.plan().offset.as_ref().map(|p| &p.lateral) else { continue };
            let kind = match path {
                LateralPath::Lane(p) if p.merge.is_none() => "HeldLane",
                LateralPath::Lane(_) => "MergingLane",
                LateralPath::Offset(_) => "Offset",
                LateralPath::Settling(_) => "Settling",
            };
            let a = d.perceived().s;
            let peak = (1..=10).map(|j|track.wrap_s(a+5.0*j as f64))
                .max_by(|&a,&b|path.kappa_path(track,traj,a).abs().total_cmp(&path.kappa_path(track,traj,b).abs())).unwrap();
            let point = |s: f64| {
                let f = track.frame_at(s);
                f.position + f.lateral*(traj.t_at(s)+path.dt(track,s))
            };
            let p = point(peak-0.5);
            let q = point(peak);
            let r = point(peak+0.5);
            let a0=q-p; let b0=r-q; let c0=r-p;
            let ground = |p:sim_math::Vec3| (p.x*p.x+p.z*p.z).sqrt();
            let geom = 2.0*(a0.x*b0.z-a0.z*b0.x).abs()/(ground(a0)*ground(b0)*ground(c0));
            println!("{tick} #{} s={:.2} t={:.2} kmh={:.2} cap={:?}/{:.2} safety={:?} owner={:?} {kind} merge={:?} peak_s={peak:.2} k_mod={:.4} k_world={geom:.4} k_base={:.4} k_track={:.4} ref={:.2} off={:.2} slope={:.4} off_curv={:.4} next={:.2}/{:.2}/{:.2}",
                slot+1,c.coord.s,c.coord.t,c.vehicle.state().velocity.length()*3.6,d.target_restriction(),
                d.plan().v_target*3.6,d.safe_bound(),d.plan().offset.as_ref().map(|p|p.owner),d.lane_debug().0,
                path.kappa_path(track,traj,peak),traj.curvature_at(peak),track.frame_at(peak).curvature,traj.t_at(peak),
                path.dt(track,peak),path.dt1(track,peak),path.dt2(track,peak),
                traj.t_at(peak-4.0)+path.dt(track,peak-4.0),
                traj.t_at(peak)+path.dt(track,peak),
                traj.t_at(peak+4.0)+path.dt(track,peak+4.0));
        }
    }
}
