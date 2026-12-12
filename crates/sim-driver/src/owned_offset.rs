//! Construct a continuous prospective offset correction once, rather than
//! independently clipping aim, yaw feed-forward, and collision forecasts.
const MAX_NODES: usize = 192;
const STEP_M: f64 = 5.0;
const CURVATURE_REGULARIZER: f64 = 1800.0;
const ITERATIONS: usize = 640;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Correction {
    step: f64,
    count: usize,
    knots: [Knot; MAX_NODES],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Knot { q: f64, d: f64, d2: f64 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Fit {
    Unchanged,
    // This capacity is no larger than the existing planner LanePath variant.
    Corrected(Correction),
    Infeasible,
}

impl Correction {
    /// Evaluate the fitted *delta*: raw desired path + this correction is the
    /// one continuous owned curve. Return-anchor fields are 0 at both ends.
    pub(crate) fn at(&self, distance: f64) -> (f64,f64,f64) {
        let span=self.step*(self.count-1) as f64;
        if distance<=0.0 || distance>=span {return (0.0,0.0,0.0);}
        let x=distance/self.step;
        let k=(x.floor() as usize).min(self.count-2);
        let u=x-k as f64;
        let a=self.knots[k]; let b=self.knots[k+1];
        let x0=a.q; let x1=a.d*self.step; let x2=0.5*a.d2*self.step*self.step;
        let z=b.q-x0-x1-x2;
        let d=b.d*self.step-x1-2.0*x2;
        let c=b.d2*self.step*self.step-2.0*x2;
        let x3=10.0*z-4.0*d+0.5*c;
        let x4=-15.0*z+7.0*d-c;
        let x5=6.0*z-3.0*d+0.5*c;
        let q=x0+u*(x1+u*(x2+u*(x3+u*(x4+u*x5))));
        let dq=(x1+u*(2.0*x2+u*(3.0*x3+u*(4.0*x4+u*5.0*x5))))/self.step;
        let d2q=(2.0*x2+u*(6.0*x3+u*(12.0*x4+u*20.0*x5)))/(self.step*self.step);
        (q,dq,d2q)
    }
}

/// Sample physical lower/upper offset bounds in m **relative to the same
/// raw path**, over the whole advertised hold. Provide padding in those
/// bounds for speed/yaw uncertainty; this fit is not a geometry/traffic
/// certificate and must still pass the final swept checks.
pub(crate) fn fit(
    length: f64,
    mut limits: impl FnMut(f64) -> (f64, f64),
) -> Fit {
    if !length.is_finite() || length<4.0*STEP_M {return Fit::Infeasible;}
    let n=(length/STEP_M).ceil() as usize+1;
    if n>MAX_NODES {return Fit::Infeasible;}
    let step=length/(n-1) as f64;
    let mut bs=[(0.0,0.0);MAX_NODES]; let mut x=[0.0;MAX_NODES];
    let mut altered=false;
    for i in 0..n {
        let (lo,hi)=limits(step*i as f64);
        if !lo.is_finite() || !hi.is_finite() || lo>hi {return Fit::Infeasible;}
        if (i<2||i+2>=n) && !(lo<=0.0 && 0.0<=hi) {
            return Fit::Infeasible; // cannot put a discontinuity on an acquisition or return
        }
        bs[i]=(lo,hi);
        x[i]=0.0_f64.clamp(lo,hi);
        altered |= x[i]!=0.0;
    }
    if !altered {return Fit::Unchanged;}
    for _ in 0..ITERATIONS {
        let mut movement: f64=0.0;
        for i in (2..n-2).chain((2..n-2).rev()) {
            // Coordinate minimizer of L2 delta plus squared second differences.
            // Projection enforces bounds during each solve, not when driving it.
            let d2_neighbours=x[i-2]-4.0*x[i-1]-4.0*x[i+1]+x[i+2];
            let old=x[i];
            let y=(-CURVATURE_REGULARIZER*d2_neighbours/(1.0+6.0*CURVATURE_REGULARIZER))
                .clamp(bs[i].0,bs[i].1);
            x[i]=y;
            movement=movement.max((y-old).abs());
        }
        if movement<1e-8 {break;}
    }
    let mut knots=[Knot::default();MAX_NODES];
    for i in 1..n-1 {
        knots[i]=Knot{q:x[i],d:(x[i+1]-x[i-1])/(2.0*step),
            d2:(x[i+1]-2.0*x[i]+x[i-1])/(step*step)};
    }
    Fit::Corrected(Correction{step,count:n,knots})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_inside_route_is_unmodified() {
        assert!(matches!(fit(380.0,|_|(-1.0,1.0)),Fit::Unchanged));
    }

    #[test]
    fn later_corridor_restriction_is_tapered_before_operations_reach_it() {
        let window=|s:f64|(-3.0,if (260.0..=300.0).contains(&s){-1.0}else{2.0});
        let Fit::Corrected(c)=fit(420.0,window)else{panic!("fitted path");};
        assert!(c.at(245.0).0< -0.20,"taper must start early: {:?}",c.at(245.0));
        for k in 260..=300 {assert!(c.at(k as f64).0<= -0.95);}
        assert_eq!(c.at(0.0),(0.,0.,0.));
        assert_eq!(c.at(420.0),(0.,0.,0.));
        for k in 0..4200 {
            let s=k as f64*0.1;
            let (_,d,d2)=c.at(s);
            assert!(d.abs()<0.12&&d2.abs()<0.016,"s{:.2} {:?} ",s,c.at(s));
        }
    }

    #[test]
    fn infeasible_boundary_does_not_snap_pose_or_drop_the_return_anchor() {
        assert!(matches!(fit(420.0,|s|if s>415.0 {(-2.,-1.)}else{(-2.,1.)}),Fit::Infeasible));
        assert!(matches!(fit(420.0,|s|if s<5.0 {(0.5,1.)}else{(-2.,1.)}),Fit::Infeasible));
    }
}
