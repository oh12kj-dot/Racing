//! Shadow-only physically partitioned lateral traffic forecast.
//! This module does not change the active Gate T or any actuator.
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Band {pub lo:f64,pub hi:f64}
impl Band {
    fn clip(self,lo:f64,hi:f64)->Option<Self>{
        let out=Self{lo:self.lo.max(lo),hi:self.hi.min(hi)};
        (out.lo<=out.hi).then_some(out)
    }
    pub(crate) fn overlaps(self,x:f64,w:f64)->bool {
        self.lo<=x+w && self.hi>=x-w
    }
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Forecast {
    pub native: Band,
    pub road: Option<Band>,
    pub runout_left: Option<Band>,
    pub runout_right: Option<Band>,
    pub rejoin: Option<Band>,
    pub in_reaction:bool,
}
impl Forecast {
    pub(crate) fn overlaps(self,x:f64,w:f64)->bool {
        if self.in_reaction { return self.native.overlaps(x,w); }
        [self.road,self.runout_left,self.runout_right,self.rejoin].into_iter().flatten()
            .any(|i|i.overlaps(x,w))
    }
}
#[derive(Clone,Copy)]
pub(crate) struct Sample {
    pub t:f64, pub t_dot:f64, pub speed_s:f64,
    pub ref_t0:f64, pub ref_t1:f64, pub ref_t_slope:f64,
    pub current_road:(f64,f64), pub future_road:(f64,f64),
    pub lead:f64, pub reaction:f64, pub uncertainty:f64,
    pub lateral_limit:f64, pub runout_limit:f64,
}

/// Track-following and runoff are distinct hypotheses with a shared hard
/// body/geometry margin in the caller. The actor is never removed. The
/// initial reaction window preserves the original entire linear band.
pub(crate) fn forecast(w:Sample)->Forecast {
    let t=w.lead.max(0.0);
    let delay=w.reaction.max(0.0);
    let uncertainty=w.uncertainty.max(0.0);
    let constant=w.t+w.t_dot*t;
    let native=Band{lo:constant-uncertainty,hi:constant+uncertainty};
    let old=(w.current_road.0,w.current_road.1);
    let (l,h)=w.future_road;
    let on_before=(old.0..=old.1).contains(&w.t);
    // Road-following centre starts exactly at measured t and rate relative to
    // the spline, waits for reaction, then eases the relative rate down with
    // zero rate-step. Peak smoothstep derivative imposes the minimum duration.
    let q0=w.t-w.ref_t0;
    let qdot=w.t_dot-w.ref_t_slope*w.speed_s;
    let tau=(1.5*qdot.abs()/w.lateral_limit.max(1e-6)).max(delay.max(1e-6));
    let u=((t-delay).max(0.0)/tau).min(1.0);
    let q=q0+qdot*t.min(delay)+qdot*tau*(u-u*u*u+0.5*u*u*u*u);
    let guide=w.ref_t1+q;
    let dynamic=Band{lo:constant-0.5*w.lateral_limit*t*t,
                     hi:constant+0.5*w.lateral_limit*t*t};
    let guide_band=Band{lo:guide-uncertainty,hi:guide+uncertainty};
    let road=if on_before {
        guide_band.clip(l,h).and_then(|x|x.clip(dynamic.lo,dynamic.hi))
            .or_else(||native.clip(l,h))
    } else {None};
    // Runout initially follows the observed velocity, not a fictitious
    // teleport to the white line. Physically less lateral authority on runoff
    // limits re-entry without making an outside actor invisible.
    let runout_left=native.clip(f64::NEG_INFINITY,l);
    let runout_right=native.clip(h,f64::INFINITY);
    let rejoin=if !on_before {
        let r=0.5*w.runout_limit*t*t;
        // For an already outside actor integrate the real signed rate and
        // require the ground motion to be able to touch the usable footprint.
        let feasible=Band{lo:constant-r,hi:constant+r};
        feasible.clip(l,h)
    } else if native.lo<l || native.hi>h {
        // Earliest possible edge arrival from the observed state, assuming
        // maximum outward acceleration and *without* banking/rejoin credit.
        let arrival=|distance:f64,rate:f64|{
            let a=w.lateral_limit.max(1e-6);
            (-rate+(rate*rate+2.0*a*distance.max(0.0)).sqrt())/a
        };
        let left_t=arrival(w.t-old.0,-w.t_dot);
        let right_t=arrival(old.1-w.t,w.t_dot);
        let d_left=0.5*w.runout_limit*(t-left_t).max(0.0).powi(2);
        let d_right=0.5*w.runout_limit*(t-right_t).max(0.0).powi(2);
        if native.lo<l && native.hi>h {Some(Band{lo:l,hi:h})}
        else if native.lo<l {Some(Band{lo:l,hi:(l+d_left).min(h)})}
        else {Some(Band{lo:(h-d_right).max(l),hi:h})}
    } else {None};
    Forecast{native,road,runout_left,runout_right,rejoin,in_reaction:t<=delay}
}

#[cfg(test)]
mod tests {
    use super::*;
    fn base()->Sample {
        Sample{t:3.3328097,t_dot:3.457972,speed_s:41.40325,ref_t0:3.2,ref_t1:-2.65,
            ref_t_slope:0.035,current_road:(-6.0,6.0),future_road:(-6.45,6.45),
            lead:3.4333333,reaction:0.24,uncertainty:11.7877778,lateral_limit:10.0,runout_limit:4.0}
    }
    #[test] fn reaction_window_same() {
        let mut x=base(); x.lead=0.12; x.uncertainty=x.lead*x.lead;
        let f=forecast(x);
        for i in -15..=15 { assert_eq!(f.overlaps(f64::from(i),3.0),f.native.overlaps(f64::from(i),3.0)); }
    }
    #[test] fn leaves_runout_and_rejoin_visible() {
        let f=forecast(base()); assert!(f.road.is_some());
        assert!(f.runout_right.is_some());
        assert!(f.rejoin.is_some());
        assert!(f.overlaps(15.205,1.0));
        let mut x=base(); x.t=8.265; x.t_dot=-1.5; x.lead=0.8; x.uncertainty=0.64;
        let f=forecast(x); assert!(f.road.is_none()); assert!(f.rejoin.is_some());
        assert!(f.overlaps(7.28,1.0)); assert!(f.overlaps(8.2,1.0));
    }
    #[test] fn near_lane_control_not_removed() {
        let mut x=base(); x.t=-6.1526; x.ref_t0=-6.05; x.ref_t1=-6.10;
        x.t_dot=-0.2; x.ref_t_slope=0.0; x.lead=0.283;
        x.uncertainty=x.lead*x.lead;
        assert!(forecast(x).overlaps(-5.88284,2.0396+1.0));
        x.t=-6.19825; x.lead=0.25;
        assert!(forecast(x).overlaps(-5.951,1.96325+1.0));
    }
}
