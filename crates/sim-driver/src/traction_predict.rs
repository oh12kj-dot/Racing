//! ROAD launch feedback experiment. Incremental pedal budget from rotational
//! impulse, contact reserve and an observed baseline drift; no model rollout.
#[derive(Clone,Copy,Debug)]
pub(crate) struct Wheel {
    pub slip: f64,
    pub old_slip: f64,
    pub angle: f64,
    pub old_angle: f64,
    pub forward_mps: f64,
    pub load: f64,
    pub fx: f64,
    pub fy: f64,
    pub friction_n: f64,
    pub radius: f64,
    pub inertia: f64,
    pub at_full_pedal_nm: f64,
}

#[derive(Clone,Copy,Debug)]
pub(crate) struct Window {
    pub sample_dt: f64,
    pub delay_s: f64,
    pub pedal_per_s: f64,
    pub kappa_peak: f64,
    pub alpha_peak: f64,
}

/// Pulse surcharge only. The baseline controller and all downstream urgent
/// bounds remain untouched. In the forecast we give no credit for increasing
/// tire reaction or chassis speed: any extra torque can spin only the wheel.
pub(crate) fn extra_pedal(w: Wheel,q: Window)->Option<f64>{
    if ![w.slip,w.old_slip,w.angle,w.old_angle,w.forward_mps,w.load,w.fx,w.fy,w.friction_n,w.radius,w.inertia,w.at_full_pedal_nm,q.sample_dt,q.delay_s,q.pedal_per_s,q.kappa_peak,q.alpha_peak].into_iter().all(f64::is_finite)
        || w.slip < 0. || w.load <=0. || w.fx <= 0. || w.friction_n<=0.
        || w.radius<=0. || w.inertia<=0. || w.forward_mps<sim_vehicle::tyre::LOW_SPEED_BLEND
        || w.at_full_pedal_nm<=0. || q.sample_dt<=0. || q.delay_s<=0.
        || q.pedal_per_s<=0. || q.kappa_peak<=0. || q.alpha_peak<=0. {return None;}
    let h=q.delay_s;
    // Normalized tire combined slip sigma must remain on the increasing branch.
    let angle_hi=w.angle.abs()+((w.angle.abs()-w.old_angle.abs())/q.sample_dt).max(0.)*h;
    let kappa_hi=q.kappa_peak*(1.0-(angle_hi/q.alpha_peak).powi(2)).max(0.0).sqrt();
    let raw_hi=w.slip+((w.slip-w.old_slip)/q.sample_dt).max(0.)*h;
    let reserve=((w.friction_n.powi(2)-w.fy.powi(2)).max(0.).sqrt()-w.fx).max(0.0);
    if raw_hi>=kappa_hi || reserve<=0.0 {return None;}
    let impulse_pedal_s=(kappa_hi-raw_hi)*w.forward_mps*w.inertia/(w.radius*w.at_full_pedal_nm);
    // With existing actuator slew a requested pedal increment x can inject
    // at most x*h - x*x/(2*r) during h, for 0<=x<=r*h.
    let max_ramp=q.pedal_per_s*h;
    let from_angular=if impulse_pedal_s >= 0.5 * max_ramp * h {
        max_ramp
    } else {
        max_ramp - (max_ramp.powi(2)-2.0*q.pedal_per_s*impulse_pedal_s).max(0.).sqrt()
    };
    let from_ellipse=reserve*w.radius/w.at_full_pedal_nm;
    Some(from_angular.min(from_ellipse).clamp(0.0,1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clean()->(Wheel,Window){
        (Wheel{slip:0.05,old_slip:0.05,angle:0.01,old_angle:0.01,forward_mps:9.,load:4000.,fx:2600.,fy:300.,friction_n:4000.,radius:0.32,inertia:1.7,at_full_pedal_nm:2600.},
         Window{sample_dt:1./60.,delay_s:6./60.,pedal_per_s:4.,kappa_peak:0.117,alpha_peak:0.18})
    }
    #[test] fn cold_clean_headroom_has_physical_bound(){
        let (w,q)=clean();
        let x=extra_pedal(w,q).unwrap();
        assert!(x>0. && x<0.1);
        let i=x*q.delay_s-x*x/(2.*q.pedal_per_s);
        let pk=(w.slip+w.at_full_pedal_nm*i*w.radius/(w.inertia*w.forward_mps))/q.kappa_peak;
        assert!(pk.powi(2)+(w.angle/q.alpha_peak).powi(2)<=1.+1e-12);
    }
    #[test] fn growing_and_combined_slip_are_vetoes(){
        let (w,q)=clean();
        assert!(extra_pedal(Wheel{old_slip:0.02,..w},q).is_none());
        assert!(extra_pedal(Wheel{angle:0.13,old_angle:0.11,..w},q).is_none());
    }
    #[test] fn no_load_no_dry_assumption_and_delay_tightens(){
        let (w,q)=clean();
        assert!(extra_pedal(Wheel{load:0.,..w},q).is_none());
        assert!(extra_pedal(Wheel{friction_n:2200.,..w},q).is_none());
        assert!(extra_pedal(w,Window{delay_s:q.delay_s*2.,..q}).unwrap()<extra_pedal(w,q).unwrap());
    }
}
