/// Detached geometry fixture, used with rustc --test; not connected to Driver.
/// Coordinates and velocities share one local world-oriented track frame.
#[derive(Clone,Copy)]
pub(crate) struct Body {
    pub(crate) center: [f64;2],
    pub(crate) forward: [f64;2],
    pub(crate) half: [f64;2],
    pub(crate) vel: [f64;2],
}
fn dot(a: [f64;2], b: [f64;2]) -> f64 { a[0]*b[0]+a[1]*b[1] }
fn sub(a: [f64;2], b: [f64;2]) -> [f64;2] {[a[0]-b[0],a[1]-b[1]]}
fn right(a: [f64;2]) -> [f64;2] {[a[1],-a[0]]}
fn center_after(a: Body, t: f64) -> [f64;2] { [a.center[0]+a.vel[0]*t,a.center[1]+a.vel[1]*t] }
fn separating_margin(a: Body, b: Body, a_dt: f64, b_dt: f64) -> f64 {
    let d=sub(center_after(b,b_dt),center_after(a,a_dt));
    [a.forward,right(a.forward),b.forward,right(b.forward)].iter().copied().map(|axis| {
        let extent=|p:Body| dot(axis,p.forward).abs()*p.half[0]
            + dot(axis,right(p.forward)).abs()*p.half[1];
        dot(axis,d).abs()-extent(a)-extent(b)
    }).fold(f64::NEG_INFINITY,f64::max)
}
pub(crate) fn rear_conflict(a: Body, b: Body, tangent: [f64;2]) -> Option<f64> {
    let d=sub(b.center,a.center);
    if dot(d,tangent)>=0.0 || dot(a.vel,tangent)>=-0.35 ||
        dot(b.vel,b.vel)>0.25*0.25 || dot(d,sub(a.vel,b.vel))<=0.0 {
        return None;
    }
    (0..=32).map(|i| f64::from(i)*0.025)
        .find(|&t| separating_margin(a,b,t,t)<=0.12)
}
pub(crate) fn forward_clear_frozen(a: Body, b: Body) -> bool {
    if a.forward[0]<0.45{return false;}
    [0_f64,0.25,0.5,1.0,1.5,2.0,2.5,3.0].into_iter().all(|d|{
        let shifted=Body{center:[a.center[0]+d*a.forward[0],a.center[1]+d*a.forward[1]],..a};
        separating_margin(shifted,b,0.,0.)>=0.35
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn witness() -> (Body,Body) {
        (Body{center:[0.,0.], forward:[-0.96583174245,-0.25916991583],
            half:[2.151462,1.025], vel:[-2.198760373,-1.094000217]},
         Body{center:[-6.527587685,-1.326293670],forward:[0.99206253,0.12574552],
            half:[2.5033165,1.025],vel:[0.01999794,-0.00300023]})
    }
    #[test]
    fn powered_rearward_roll_reaches_the_stopped_car_but_braking_can_stop_short() {
        let (a,b)=witness();
        assert_eq!(rear_conflict(a,b,[1.,0.]),Some(0.75));
        assert!(separating_margin(a,b,0.80,0.80)<0.0);
        let speed=dot(a.vel,a.vel).sqrt();
        for (lag,dec) in [(0.18_f64,5.0_f64),(0.25,4.0),(0.35,4.0)] {
            let clear=(0..=150).map(|n| {
                let t=f64::from(n)*0.01;
                let u=(t-lag).clamp(0.,speed/dec);
                let travel=t.min(lag)+u-0.5*dec/speed*u*u;
                separating_margin(a,b,travel,t)
            }).fold(f64::INFINITY,f64::min);
            assert!(clear>0.25,"lag {lag} dec {dec} margin {clear}");
        }
    }
    #[test]
    fn excludes_moving_away_and_unrelated_driving() {
        let (a,b)=witness(); let f=[1.,0.];
        assert_eq!(rear_conflict(Body{vel:[-a.vel[0],-a.vel[1]],..a},b,f),None);
        assert_eq!(rear_conflict(Body{vel:[0.,0.],..a},b,f),None);
        assert_eq!(rear_conflict(a,Body{vel:[1.,0.],..b},f),None);
        assert_eq!(rear_conflict(a,Body{center:[1.,0.],..b},f),None);
        assert_eq!(rear_conflict(a,Body{center:[b.center[0],b.center[1]+6.],..b},f),None);
        // Reverse gear is irrelevant: same body-axis direction, different station velocity.
        assert_eq!(rear_conflict(Body{forward:[1.,0.],vel:[2.,0.],..a},b,f),None);
    }
}
