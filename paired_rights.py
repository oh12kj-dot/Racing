from pathlib import Path
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text(encoding='utf-8')
needle='            let stock = assess(&planned_t);'
s=s.replace(needle,needle+'''
            static PARALLEL_PROBE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *PARALLEL_PROBE.get_or_init(|| std::env::var_os("RACING_PARALLEL_RIGHTS_TRACE").is_some())
                && self.road_grid && view_fresh && view.is_complete() && !any_hazard
                && pit_cmd.is_none() && rejoin_cmd.is_none() && retire.is_none() && eye_cmd.is_none()
                && obs.sim_tick % 6 == 0 && (270.0..460.0).contains(&s_p)
                && matches!(committed_offset, Some(crate::lateral::LateralPath::Lane(x)) if x.merge.is_none())
            {
                crate::start_ownership_witness::parallel_rights_probe(
                    obs, (s_p, perceived.t, v_p, psi_p), &planned_t,
                    &view.relative_cars(obs.track).collect::<Vec<_>>(),
                );
            }''',1)
p.write_text(s,encoding='utf-8')
p=Path('crates/sim-driver/src/start_ownership_witness.rs')
s=p.read_text(encoding='utf-8')
s += r'''

/// Symmetric local right to keep an already occupied strip in the presence of
/// a visible neighboring car. Only *this* car's convergence is tested; the
/// other car gets the same rule on its own observations. Never reads its plan.
fn closer_than_retaining(side: f64, own_stock: f64, own_keep: f64, peer_t: f64, reach: f64) -> bool {
    let offered_gap = side*(peer_t-own_stock);
    let keeping_gap = side*(peer_t-own_keep);
    offered_gap < reach && keeping_gap >= reach && keeping_gap-offered_gap > 0.15
}

#[test]
fn local_parallel_rights_mirror_and_release_on_departure() {
    // It is the inward proposal, not the side/rank or existence of the neighbor,
    // which threatens the previously separated corridors.
    assert!(closer_than_retaining(1.0,1.2,0.0,2.8,2.4));
    assert!(closer_than_retaining(-1.0,-1.2,0.0,-2.8,2.4));
    assert!(!closer_than_retaining(1.0,1.2,0.0,4.0,2.4));
    assert!(!closer_than_retaining(1.0,-0.2,0.0,2.8,2.4));
    // Both proposals blocked (real closing neighbor), not permission to waive brake.
    assert!(!closer_than_retaining(1.0,1.2,0.0,1.6,2.4));
}

pub(crate) fn parallel_rights_probe(
    obs: &crate::DriverObservation<'_>, ego: (f64,f64,f64,f64),
    stock: &dyn Fn(f64)->f64, peers:&[crate::PerceivedCar],
) {
    let (s,t,v,yaw)=ego;
    if v<=5.0{return;}
    const TMAX:f64=1.2;
    let span=(0.55*v).max(12.0);
    // Retain observed roadway heading, then ease its lateral slope to zero.
    // q stays in the occupied strip; never snap to the slot or reserve a lane.
    let initial=Jet{q:t,dq:yaw.tan(),ddq:0.0};
    let settled=Jet{q:t+0.5*span*initial.dq,dq:0.0,ddq:0.0};
    let keep=|d|bridge(initial,settled,span,d);
    let mut paint=f64::INFINITY;
    let mut blockers=0;
    let mut nearest_block=(u32::MAX,f64::INFINITY,0.0,0.0,0.0);
    let mut keep_conflict=(u32::MAX,f64::INFINITY);
    let mut most_shift:f64=0.0;
    let mut paired=false;
    for k in 0..=24 {
        let tm=k as f64*TMAX/24.0;
        let d=v*tm;
        let q=keep(d);
        let ego_s=obs.track.wrap_s(s+d);
        let f=obs.track.frame_at(ego_s);
        let stock_q=stock(ego_s);
        most_shift=most_shift.max((stock_q-q.q).abs());
        let (r,l)=obs.corridor.white_bounds(ego_s);
        paint=paint.min((q.q-r).min(l-q.q)
            -obs.ego_half_length*(q.dq.atan().abs()+0.10).sin()-0.35);
        for p in peers {
            let gap=p.ds+(p.s_dot-v)*tm;
            let pair_len=obs.ego_half_length+p.half_length+0.7;
            let side=(p.t-t).signum();
            let p_t=p.t+p.t_dot*tm;
            let reach=obs.ego_half_width+p.half_width
                +obs.ego_half_length*(q.dq.atan().abs()+0.10).sin()
                +p.half_length*(p.yaw_rel.abs()+0.10).sin()+0.30;
            // Ordinary launch mode can use only fresh observed parallel neighbors:
            // current trajectory need not move inward if the neighbor is pulling away.
            if gap.abs()<=pair_len+0.4*tm+1.0*tm*tm {
                let c=(p_t-q.q).abs()-reach-0.20*tm-0.50*tm*tm;
                if c<keep_conflict.1 { keep_conflict=(p.id+1,c); }
            }
            if p.ds.abs()>pair_len+5.0 || (p.t-t).abs()<reach || (p.t-t).abs()>5.6 { continue; }
            paired=true;
            if gap.abs()>pair_len+0.4*tm+1.0*tm*tm { continue; }
            if closer_than_retaining(side,stock_q,q.q,p_t,reach) {
                blockers+=1;
                let d_stock=side*(p_t-stock_q)-reach;
                if d_stock<nearest_block.1 {nearest_block=(p.id+1,d_stock,tm,stock_q,q.q);}
            }
        }
        // "Observe, don't certify": no active candidate from this sample
        // without an independent route-specific curvature/escape check.
        let _=f;
    }
    if paired || blockers>0 {
        eprintln!("PARARIGHTS,{},{},{s:.4},{t:.4},{v:.4},{blockers},{},{:.5},{:.3},{:.4},{:.4},{paint:.5},{},{:.5},{most_shift:.5}",
            obs.sim_tick,obs.ego_id+1,nearest_block.0,nearest_block.1,nearest_block.2,
            nearest_block.3,nearest_block.4,keep_conflict.0,keep_conflict.1);
    }
}
'''
p.write_text(s,encoding="utf-8")

