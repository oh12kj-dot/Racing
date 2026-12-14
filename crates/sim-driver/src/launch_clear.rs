//! Optional launch power is admitted only into observable, proven space.
//! This is not a replacement for the safety or voluntary following relation.
//! No assumption that neighbouring cars return to the fastest trajectory.
use crate::perception::PerceivedCar;
use crate::traffic_gate::projected_half_extents;
use sim_line::SpeedProfile;
use sim_track::Track;

const SCAN_M: f64 = crate::attack::SCAN_STEP_M;
const MAX_PROOF_M: f64 = 350.0;
// Existing near-field uncertainty, not a model of the opponent's future intent.
const RIVAL_DRIFT_RESERVE_M: f64 = 1.0;
const EGO_TRACKING_RESERVE_M: f64 = 0.35;
const LONG_RESERVE_M: f64 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Clearance {
    #[default]
    Unchecked,
    Unknown,
    Occupied,
    Clear,
}

pub(crate) fn first_heavy_apex(track: &Track, profile: &SpeedProfile, s:f64) -> Option<f64> {
    crate::dive_limits::heavy_braking_zones(track,profile).into_iter()
        .filter_map(|zone| {
            let start = track.signed_delta_s(s,zone.start);
            let end = track.signed_delta_s(s,zone.apex);
            // A run already underway still belongs to the first proof.
            (end > 0.0 && end <= MAX_PROOF_M && start < end &&
             (start>=0.0 || track.signed_delta_s(zone.start,zone.apex)>0.0))
             .then_some((end,zone.apex))
        })
        .min_by(|a,b|a.0.total_cmp(&b.0)).map(|(_,apex)|apex)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn strip_status(
    complete: bool,
    end: Option<f64>,
    ego_t:f64,
    ego_hl:f64,
    ego_hw:f64,
    authored: &dyn Fn(f64)->Option<f64>,
    cars: impl Iterator<Item=PerceivedCar>,
) -> Clearance {
    if !complete || !ego_t.is_finite() { return Clearance::Unknown; }
    let Some(end) = end.filter(|&x| x>0.0 && x<=MAX_PROOF_M) else {
        return Clearance::Unknown;
    };
    // No assumption of continuous authorisation across a merge or unknown end.
    let n = (end/SCAN_M).ceil() as usize;
    let mut lo = ego_t;
    let mut hi = ego_t;
    for i in 0..=n {
        let Some(t) = authored((i as f64*SCAN_M).min(end)).filter(|t|t.is_finite()) else {
            return Clearance::Unknown;
        };
        lo = lo.min(t);
        hi = hi.max(t);
    }
    lo -= ego_hw + EGO_TRACKING_RESERVE_M;
    hi += ego_hw + EGO_TRACKING_RESERVE_M;
    let mut uncertain = false;
    for c in cars {
        if ![c.ds,c.t,c.t_dot,c.s_dot,c.yaw_rel,c.half_length,c.half_width]
            .into_iter().all(f64::is_finite) || c.half_length<=0.0 || c.half_width<=0.0 {
            uncertain = true;
            continue;
        }
        let (hl,hw) = projected_half_extents(c.half_length,c.half_width,c.yaw_rel);
        if c.ds+hl+ego_hl+LONG_RESERVE_M < 0.0 ||
            c.ds-hl-ego_hl-LONG_RESERVE_M > end {
            continue;
        }
        // No close-prediction waive for a side-looking or moving-out actor.
        // Without evidence of a steady strip, its route to the common corner
        // is unknown, so withhold this optional launch power.
        if c.s_dot < -0.5 || c.yaw_rel.abs() > 0.12 || c.t_dot.abs() > 0.20 {
            uncertain = true;
            continue;
        }
        // Take both the measured strip and its observed lateral trend. The
        // residual uncertainty is an envelope around the paired launch
        // corridor, not a claim to predict decisions after launch.
        let sh = c.t_dot*2.0;
        let left = c.t + sh.min(0.0) - hw - RIVAL_DRIFT_RESERVE_M;
        let right = c.t + sh.max(0.0) + hw + RIVAL_DRIFT_RESERVE_M;
        if left<=hi && right>=lo { return Clearance::Occupied; }
    }
    if uncertain { Clearance::Unknown } else { Clearance::Clear }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn car(ds:f64,t:f64,dv:f64) -> PerceivedCar {
        PerceivedCar {
            id:22,ds,t,s_dot:1.0,t_dot:dv,yaw_rel:0.0,half_length:2.34,half_width:1.0175
        }
    }
    fn check(c:PerceivedCar) -> Clearance {
        strip_status(true,Some(210.0),0.15,2.35,1.025,&|_|Some(0.15),[c].into_iter())
    }

    #[test]
    fn clear_strip_occ_right_left_and_far_front() {
        for sign in [-1.,1.] {
            assert_eq!(check(car(17.,0.15+sign*0.05,0.)),Clearance::Occupied);
            assert_eq!(check(car(17.,0.15+sign*4.3,0.)),Clearance::Clear);
            assert_eq!(check(car(0.,0.15+sign*1.70,0.)),Clearance::Occupied);
            assert_eq!(check(car(0.,0.15+sign*4.3,-sign*0.26)),Clearance::Unknown);
        }
        assert_eq!(check(car(211.,0.15,0.)),Clearance::Occupied);
        assert_eq!(check(car(221.,0.15,0.)),Clearance::Clear);
    }

    #[test]
    fn clear_strip_requires_fresh_visible_held_end() {
        assert_eq!(strip_status(false,Some(210.0),0.15,2.35,1.025,&|_|Some(0.15),
            std::iter::empty()),Clearance::Unknown);
        assert_eq!(strip_status(true,Some(210.0),0.15,2.35,1.025,&|ds|(ds<200.0).then_some(0.15),
            std::iter::empty()),Clearance::Unknown);
        assert_eq!(strip_status(true,None,0.15,2.35,1.025,&|_|Some(0.15),
            std::iter::empty()),Clearance::Unknown);
        // A clear side-by-side initial measurement cannot ignore the proven
        // curvature/width of the ego's future held path.
        assert_eq!(strip_status(true,Some(210.0),0.15,2.35,1.025,
            &|ds| Some((ds/85.0).min(1.0)*2.0+0.15),[car(17.,4.3,0.)].into_iter()),
            Clearance::Occupied);
    }

    #[test]
    fn clear_strip_vetoes_wet_24_nonclosing_overlap() {
        // Exact c8706f04 fixture, +0.333s: #24 t+.157, #22 ds16.007
        // and dt-1.715, moving away +.326km/h, no safety-cap owner.
        let lead = PerceivedCar { s_dot:(0.25025+0.326)/3.6,
            ..car(16.007,0.157-1.715,0.0) };
        assert_eq!(strip_status(true,Some(320.),0.157,2.35,1.025,&|_|Some(0.157),
            [lead].into_iter()),Clearance::Occupied);
    }
}
