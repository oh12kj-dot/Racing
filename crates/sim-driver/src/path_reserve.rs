//! Time-aligned pair geometry and a relative stopping reserve.
//! Shadow only: does not select a pass, allocate a lane, or actuate pedals.
use crate::traffic_gate::projected_half_extents;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Provenance {
    Committed,
    ObservedBounded,
    #[cfg(test)]
    ArchiveOracle,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PoseSample {
    /// Unwrapped metres in the *same* local Frenet frame for both cars.
    pub s: f64,
    pub t: f64,
    pub v: f64,
    pub yaw: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PairSample {
    pub time: f64,
    pub ego: PoseSample,
    pub peer: PoseSample,
}

#[derive(Clone, Copy)]
pub(crate) struct VehicleBounds {
    pub half_length: f64,
    pub half_width: f64,
    /// Deliverable longitudinal deceleration at this horizon [m/s²].
    pub braking: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Assessment {
    Invalid,
    Uncertain,
    Clear,
    Reserve,
    BodyConflict,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PairAssessment {
    pub assessment: Assessment,
    pub first_risk_s: Option<f64>,
    pub smallest_reserve_m: Option<f64>,
    pub provenance: Provenance,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ShadowAssessment {
    pub common_reference: PairAssessment,
    pub lane_continuation: PairAssessment,
}

impl ShadowAssessment {
    pub fn combined(self) -> Assessment {
        use Assessment::*;
        match (self.common_reference.assessment,self.lane_continuation.assessment) {
            (Invalid, _) | (_, Invalid) => Invalid,
            (Clear,Clear) => Clear,
            (BodyConflict,BodyConflict) => BodyConflict,
            (Reserve,Reserve | BodyConflict) | (BodyConflict,Reserve) => Reserve,
            _ => Uncertain,
        }
    }
}


/// A soft preview is a request to retain longitudinal options, never a
/// collision fact or permission to steer. Uncorroborated disagreement stays
/// Uncertain; increasing closure under braking can corroborate it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClosingAdvice { Clear, Uncertain, PreserveGap }

pub(crate) fn closing_advice(
    forecast: ShadowAssessment, peer_ahead_m: f64, measured_closing_mps: f64,
    observed_decel_mps2: f64, prior_route_warning_s: f64,
) -> ClosingAdvice {
    use Assessment::*;
    if !(peer_ahead_m.is_finite() && measured_closing_mps.is_finite()
        && observed_decel_mps2.is_finite() && prior_route_warning_s.is_finite()) {
        return ClosingAdvice::Uncertain;
    }
    if peer_ahead_m <= 0.0 || forecast.combined()==Assessment::Clear {
        return ClosingAdvice::Clear;
    }
    if forecast.common_reference.assessment==BodyConflict
        && forecast.lane_continuation.assessment!=Invalid
        && forecast.common_reference.first_risk_s.is_some_and(|t| (0.15..=1.40).contains(&t))
        && measured_closing_mps>=2.75 && observed_decel_mps2>=2.0
        && prior_route_warning_s>=0.15 {
        ClosingAdvice::PreserveGap
    } else {
        ClosingAdvice::Uncertain
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReturnAdvice {
    ClearNow,
    WaitForSeparatingPeer,
    WaitForPassingPeer,
    StayOnKnownLane,
    NoVerifiedAlternative,
}

pub(crate) fn provisional_return_advice(
    returning: ShadowAssessment, holding: ShadowAssessment,
    peer_ds: f64, peer_relative_mps: f64, measured_direction_duration_s: f64,
    combined_half_lengths_m:f64, hold_time_s:f64,
) -> ReturnAdvice {
    // A "wait" is conditional on a live held path and repeat observation,
    // never a promise about the next action of a delayed peer.
    if ![peer_ds,peer_relative_mps,measured_direction_duration_s,combined_half_lengths_m,hold_time_s]
        .into_iter().all(f64::is_finite) {
        return ReturnAdvice::NoVerifiedAlternative;
    }
    let separation=peer_ds.signum()*peer_relative_mps;
    let pass_time=(combined_half_lengths_m+1.0-peer_ds)/peer_relative_mps.max(0.1);
    match (returning.combined(),holding.combined()) {
        (Assessment::Clear,_)=>ReturnAdvice::ClearNow,
        (Assessment::Invalid,_) | (_,Assessment::Invalid)=>ReturnAdvice::NoVerifiedAlternative,
        (_,Assessment::Clear) if hold_time_s>=0.8 && separation>=0.7 && measured_direction_duration_s>=0.35
            =>ReturnAdvice::WaitForSeparatingPeer,
        (_,Assessment::Clear) if peer_ds<0.0 && peer_relative_mps>=0.7 && measured_direction_duration_s>=0.35
            && (0.0..=2.0).contains(&pass_time) && pass_time+0.30<hold_time_s
            =>ReturnAdvice::WaitForPassingPeer,
        (_,Assessment::Clear) if hold_time_s>=0.8=>ReturnAdvice::StayOnKnownLane,
        _=>ReturnAdvice::NoVerifiedAlternative,
    }
}

/// A time headway that looks comfortable at approach speed can become a
/// physically narrow bumper gap in a shared braking wave. This number is
/// *not* an obstacle statement: the caller must show same-time swept lane
/// convergence independently before using it to reserve spacing.
pub(crate) fn compressed_bumper_reserve(
    forward_center_gap_m:f64, approach_speed_mps:f64, plausible_curve_speed_mps:f64,
    combined_half_lengths_m:f64, shakeout_margin_m:f64,
) -> Option<f64> {
    if ![forward_center_gap_m,approach_speed_mps,plausible_curve_speed_mps,
        combined_half_lengths_m,shakeout_margin_m].into_iter().all(f64::is_finite)
        || forward_center_gap_m<=0.0 || approach_speed_mps<=0.0
        || plausible_curve_speed_mps<=0.0 || plausible_curve_speed_mps>=approach_speed_mps
        || combined_half_lengths_m<=0.0 || shakeout_margin_m<0.0 {
        return None;
    }
    let nominal_headway=forward_center_gap_m/approach_speed_mps;
    Some(nominal_headway*plausible_curve_speed_mps-combined_half_lengths_m-shakeout_margin_m)
}

/// Read-only inference at the admission boundary. The candidate is the
/// actual stored path; peer hypotheses use only public line and observed pose.
#[derive(Clone,Copy,Debug)]
pub(crate) struct WavePreview {
    pub minimum_headway_reserve_m:f64,
    pub first_reference_overlap_s:Option<f64>,
    pub first_held_lane_overlap_s:Option<f64>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn admission_wave_preview(
    track:&sim_track::Track, profile:&sim_line::SpeedProfile, reference:&sim_line::Trajectory,
    path:&crate::lateral::LateralPath, start_s:f64, v:f64,
    peer:&crate::perception::PerceivedCar, ego_l:f64, ego_w:f64, wave_start:f64, wave_end:f64,
) -> Option<WavePreview> {
    use sim_math::Vec3;
    if !(wave_end>0.0 && wave_end<track.length()*0.5 && wave_start.is_finite()
        && peer.ds>0.0 && v>2.0 && peer.s_dot>1.0
        && [ego_l,ego_w,peer.half_length,peer.half_width].into_iter().all(|x|x>0.0 && x.is_finite())) {
        return None;
    }
    let ahead=track.wrap_s(start_s+peer.ds);
    let q_peer=peer.t-reference.t_at(ahead);
    let headway=peer.ds/v;
    let mut x=wave_start.max(0.0);
    let mut t=x/v;
    let mut low=f64::INFINITY;
    let mut hits=[None;2];
    let point=|s:f64,t:f64,yaw:f64| {
        let f=track.frame_at(s);
        let (sin,cos)=yaw.sin_cos();
        (f.position+f.lateral*t,
         f.tangent*cos+f.lateral*sin,
         f.lateral*cos-f.tangent*sin)
    };
    type Body=(Vec3,Vec3,Vec3);
    let swept=|(a0,ax0,ay0):Body,(b0,bx0,by0):Body,(a1,ax1,ay1):Body,(b1,bx1,by1):Body| {
        let mut enter=0.0_f64;
        let mut leave=1.0_f64;
        // Four body axes at each end; pad support by the actual change in
        // unit axes, then solve continuous relative-center overlap per axis.
        // This conservatively covers rotation within each short observed-wave
        // interval, rather than testing isolated, independent positions.
        let rotation=(ego_l*(ax1-ax0).length()+ego_w*(ay1-ay0).length()
            +peer.half_length*(bx1-bx0).length()+peer.half_width*(by1-by0).length())*0.5;
        for n in [ax0,ay0,bx0,by0,ax1,ay1,bx1,by1] {
            let sum=|ax:Vec3,ay:Vec3,bx:Vec3,by:Vec3| ego_l*ax.dot(n).abs()+ego_w*ay.dot(n).abs()
                +peer.half_length*bx.dot(n).abs()+peer.half_width*by.dot(n).abs();
            let radius=sum(ax0,ay0,bx0,by0).max(sum(ax1,ay1,bx1,by1))+rotation;
            let Some((in_axis,out_axis))=linear_band((b0-a0).dot(n),(b1-a1).dot(n),radius) else {return None;};
            enter=enter.max(in_axis);
            leave=leave.min(out_axis);
            if enter>leave {return None;}
        }
        Some(enter)
    };
    let mut previous=None;
    while x<=wave_end {
        let s=track.wrap_s(start_s+x);
        let local_v=profile.v_at(s).min(v).max(1.0);
        let gap=headway*local_v; // conditional matched-pace wave, not predicted peer truth
        let p=track.wrap_s(s+gap);
        let r=gap-ego_l-peer.half_length-0.50;
        low=low.min(r);
        let ego_t=reference.t_at(s)+path.dt(track,s);
        let ego_yaw=(reference.heading_offset_at(s).tan()+path.dt1(track,s)).atan();
        let ego=point(s,ego_t,ego_yaw);
        let following=point(p,reference.t_at(p)+q_peer,reference.heading_offset_at(p));
        let lane=point(p,peer.t,0.0);
        let opponents=[following,lane];
        if r<0.0 {
            let (before,prior_ego,prior_peers)=previous.unwrap_or((t,ego,opponents));
            for i in 0..2 {
                if hits[i].is_none() {
                    hits[i]=swept(prior_ego,prior_peers[i],ego,opponents[i]).map(|f|before+f*(t-before));
                }
            }
        }
        previous=Some((t,ego,opponents));
        let ds=(0.075*local_v).clamp(0.5,3.5);
        t+=ds/local_v;
        x+=ds;
    }
    Some(WavePreview {minimum_headway_reserve_m:low,first_reference_overlap_s:hits[0],first_held_lane_overlap_s:hits[1]})
}

/// Full candidate exit must account for the known forward and rear roster.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum ExitFinding { Clear, Occupied, Uncertain, Incomplete }

pub(crate) struct ExitPeer<'a> {
    pub id:u32,
    pub vehicle:VehicleBounds,
    /// Independent bounded public-line and observed lane continuations.
    pub branches:[&'a [PairSample];2],
}

/// Read-only candidate transaction guard. The caller supplies its relevant
/// expected peer IDs from a complete observation, independently of which
/// forecasts managed to be produced. No "best one available" fallback.
pub(crate) fn assess_every_exit(
    complete:bool, horizon:f64, ego:VehicleBounds, expected:&[u32],
    peers:&[ExitPeer<'_>], reaction:f64,
) -> ExitFinding {
    use ExitFinding::*;
    if !complete || !horizon.is_finite() || horizon<=0.0 || !vehicle_ok(ego)
        || !reaction.is_finite() || reaction<0.0 {
        return Incomplete;
    }
    let mut maybe=false;
    let mut occupied=false;
    for &id in expected {
        let mut found=peers.iter().filter(|p|p.id==id);
        let Some(p)=found.next() else {return Incomplete;};
        if found.next().is_some() || !vehicle_ok(p.vehicle) {return Incomplete;}
        let mut risk=0;
        for samples in p.branches {
            if samples.len()<2 || samples[0].time.abs()>1e-9
                || samples.last().is_none_or(|x| x.time+1e-9<horizon) {
                return Incomplete;
            }
            let forward=assess(samples,ego,p.vehicle,reaction,0.30,Provenance::ObservedBounded).assessment;
            let rear_samples:Vec<_>=samples.iter().map(|s|PairSample {time:s.time,ego:s.peer,peer:s.ego}).collect();
            let rear=assess(&rear_samples,p.vehicle,ego,reaction,0.30,Provenance::ObservedBounded).assessment;
            if forward==Assessment::Invalid || rear==Assessment::Invalid {return Incomplete;}
            if forward!=Assessment::Clear || rear!=Assessment::Clear {risk+=1;}
        }
        if risk==2 {occupied=true;}
        else if risk==1 {maybe=true;}
    }
    if occupied {Occupied} else if maybe {Uncertain} else {Clear}
}

fn pose_ok(x: PoseSample) -> bool {
    x.s.is_finite() && x.t.is_finite() && x.v.is_finite() && x.v >= 0.0 && x.yaw.is_finite()
}

fn vehicle_ok(x: VehicleBounds) -> bool {
    [x.half_length, x.half_width, x.braking].into_iter().all(|x| x.is_finite() && x > 0.0)
}

fn linear_band(a: f64, b: f64, extent: f64) -> Option<(f64, f64)> {
    let d = b - a;
    if d.abs() < 1e-12 {
        return (a.abs() < extent).then_some((0.0, 1.0));
    }
    let u0 = (-extent - a) / d;
    let u1 = (extent - a) / d;
    let enter = u0.min(u1).max(0.0);
    let leave = u0.max(u1).min(1.0);
    (enter < leave).then_some((enter, leave))
}

/// Evaluate one coherent trajectory pair, sampled at common timestamps. The two
/// paths must not splice independent lateral hypotheses within the same band.
/// A branch from bounded observations remains soft evidence: even a predicted
/// overlap cannot authorize rejecting emergency steering/braking. The current
/// hard collision law is outside this module and stays independently active.
/// Invalid/incomplete data never certifies that an occupied lane is safe.
pub(crate) fn assess(
    samples: &[PairSample],
    ego: VehicleBounds,
    peer: VehicleBounds,
    reaction_s: f64,
    lateral_margin: f64,
    provenance: Provenance,
) -> PairAssessment {
    let make = |assessment, first_risk_s, smallest_reserve_m| PairAssessment {
        assessment, first_risk_s, smallest_reserve_m, provenance,
    };
    if samples.len() < 2 || !vehicle_ok(ego) || !vehicle_ok(peer) || !reaction_s.is_finite()
        || reaction_s < 0.0 || !lateral_margin.is_finite() || lateral_margin < 0.0
    { return make(Assessment::Invalid, None, None); }

    let mut last = -1.0;
    let mut first = None;
    let mut reserve_min: Option<f64> = None;
    let mut contact = false;
    let mut previous: Option<(PairSample, f64, f64)> = None;
    for &sample in samples {
        let PairSample { time, ego: e, peer: p } = sample;
        if !time.is_finite() || time < 0.0 || time <= last || !pose_ok(e) || !pose_ok(p) {
            return make(Assessment::Invalid, None, None);
        }
        last = time;
        let (el, ew) = projected_half_extents(ego.half_length, ego.half_width, e.yaw);
        let (pl, pw) = projected_half_extents(peer.half_length, peer.half_width, p.yaw);
        let ds = p.s - e.s;
        let signed_t = p.t - e.t;
        let dt = signed_t.abs();
        if let Some((before, before_length, before_width)) = previous {
            // Swept linear center motion in a common station frame. End-body
            // envelopes are a forecast overlap indicator, not the OBB solver.
            let start_s = before.peer.s - before.ego.s;
            let start_t = before.peer.t - before.ego.t;
            if let (Some(a), Some(b)) = (linear_band(start_s, ds, before_length.max(el + pl)),
                linear_band(start_t, signed_t, before_width.max(ew + pw))) {
                let enter = a.0.max(b.0);
                if enter < a.1.min(b.1) {
                    contact = true;
                    let crossing = before.time + enter * (time - before.time);
                    first = Some(first.map_or(crossing, |seen: f64| seen.min(crossing)));
                }
            }
        }
        previous = Some((sample, el + pl, ew + pw));
        if dt >= ew + pw + lateral_margin {
            continue; // Close parallel or a real pass: no shared body corridor.
        }
        if dt < ew + pw && ds.abs() < el + pl {
            contact = true;
            first.get_or_insert(time);
        }
        if ds < 0.0 {
            continue; // A clear completed pass doesn't become a false forward lead.
        }
        let gap = ds - el - pl;
        let stopping = (e.v * reaction_s + e.v*e.v/(2.0*ego.braking)
            - p.v*p.v/(2.0*peer.braking)).max(0.0);
        let r = gap - stopping;
        reserve_min = Some(reserve_min.map_or(r, |old| old.min(r)));
        if r < 0.0 {
            first.get_or_insert(time);
        }
    }
    make(if contact { Assessment::BodyConflict } else if first.is_some() { Assessment::Reserve }
        else { Assessment::Clear }, first, reserve_min)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pose(s:f64,t:f64,v:f64) -> PoseSample { PoseSample { s,t,v,yaw:0.0 } }
    fn sample(time:f64,e:(f64,f64,f64),p:(f64,f64,f64)) -> PairSample {
        PairSample {time,ego:pose(e.0,e.1,e.2),peer:pose(p.0,p.1,p.2)}
    }
    fn eval(xs: &[PairSample], prov: Provenance) -> PairAssessment {
        let car=VehicleBounds {half_length:2.2,half_width:1.0,braking:13.0};
        assess(xs,car,car,0.22,0.35,prov)
    }
    #[test]
    fn parallel_launch_keeps_pace_despite_longitudinal_overlap_and_common_bend() {
        let x=[sample(0.0,(0.,-2.5,39.),(5.,2.8,38.5)),
               sample(0.4,(15.6,-1.3,39.),(20.4,4.0,38.5)),
               sample(0.8,(31.2,-0.2,39.),(35.8,5.1,38.5))];
        assert_eq!(eval(&x,Provenance::ObservedBounded).assessment,Assessment::Clear);
    }
    #[test]
    fn genuine_convergence_in_braking_zone_preserves_stopping_reserve() {
        // Rounded race trace at t601.0,601.5,602; early branch is in
        // physically plausible moving lanes, not an instantaneous snap.
        let x=[sample(0.0,(3112.,-5.92,68.),(3140.,-2.19,47.5)),
               sample(0.5,(3145.,-5.91,64.8),(3163.,-2.65,47.6)),
               sample(1.0,(3176.,-5.91,55.7),(3187.6,-3.55,45.5)),
               sample(1.2,(3186.,-5.92,52.4),(3196.,-3.90,44.3))];
        let r=eval(&x,Provenance::ObservedBounded);
        assert_eq!(r.assessment,Assessment::Reserve);
        assert_eq!(r.first_risk_s,Some(1.2));
        assert!(r.smallest_reserve_m.unwrap() < -30.0);
    }
    #[test]
    fn established_pass_can_cross_same_station_at_separate_times() {
        let x=[sample(0.0,(0.,-2.7,56.),(13.,0.3,44.)),
               sample(0.8,(45.,-2.7,56.),(48.,0.3,44.)),
               sample(1.6,(90.,-2.4,56.),(83.,0.4,44.)),
               sample(2.4,(134.,0.0,54.),(118.,0.4,44.))];
        assert_eq!(eval(&x,Provenance::Committed).assessment,Assessment::Clear);
    }
    #[test]
    fn mirror_and_common_translation_preserve_geometry() {
        let x=[sample(0.0,(0.,-4.,52.),(14.,-0.8,42.)),
               sample(0.7,(35.,-3.,50.),(44.,-2.5,40.))];
        let mut m=x;
        for s in &mut m { s.ego.s+=886.0; s.peer.s+=886.0; s.ego.t=-s.ego.t;s.peer.t=-s.peer.t; }
        assert_eq!(eval(&x,Provenance::Committed),eval(&m,Provenance::Committed));
    }
    #[test]
    fn disagreement_of_unshared_paths_neither_brakes_nor_certifies_pass() {
        let a=|assessment| PairAssessment {assessment,first_risk_s:None,
            smallest_reserve_m:None,provenance:Provenance::ObservedBounded};
        let combine=|one,two| ShadowAssessment {common_reference:a(one),lane_continuation:a(two)}.combined();
        assert_eq!(combine(Assessment::Clear,Assessment::BodyConflict),Assessment::Uncertain);
        assert_eq!(combine(Assessment::BodyConflict,Assessment::Reserve),Assessment::Reserve);
        assert_eq!(combine(Assessment::Clear,Assessment::Invalid),Assessment::Invalid);
    }
    #[test]
    fn crossing_between_samples_cannot_be_missed() {
        let x=[sample(0.0,(0.,-2.5,10.),(1.,2.5,10.)),
               sample(1.0,(10.,2.5,10.),(11.,-2.5,10.))];
        let r=eval(&x,Provenance::ObservedBounded);
        assert_eq!(r.assessment,Assessment::BodyConflict);
        assert!((r.first_risk_s.unwrap()-0.3).abs()<1e-10);
    }
    #[test]
    fn inconsistent_timestamp_cannot_claim_clearance() {
        let x=[sample(0.5,(0.,-5.,40.),(15.,4.,40.)),
               sample(0.5,(0.,-5.,40.),(15.,4.,40.))];
        assert_eq!(eval(&x,Provenance::ObservedBounded).assessment,Assessment::Invalid);
    }
    #[test]
    fn compressed_headway_distinguishes_safe_following_from_too_close() {
        let onset=|gap|compressed_bumper_reserve(gap,66.0,22.0,4.65,0.55).unwrap();
        assert!(onset(12.0) < -1.0);
        assert!(onset(23.5)>2.0);
        assert_eq!(compressed_bumper_reserve(-4.0,66.0,22.0,4.65,0.55),None);
        assert_eq!(compressed_bumper_reserve(12.0,45.0,45.0,4.65,0.55),None);
    }

    #[test]
    fn wave_uses_same_bend_pace_and_gap_but_only_flags_intersecting_body_paths() {
        use crate::{lateral::LateralPath,perception::PerceivedCar,planner::OffsetPath};
        use sim_line::{Corridor,PerformanceEnvelope,SpeedProfile,Trajectory};
        let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let track=sim_track::load_track(root.join("assets/tracks/aoyama_ring.track.json")).unwrap();
        let spec=sim_vehicle::VehicleParams::from_json_str(include_str!("../../../assets/vehicles/gt_proto_a.spec.json")).unwrap();
        let env=PerformanceEnvelope::from_params(&spec);
        let cor=Corridor::from_track(&track,2.0,1.0,0.2);
        let line=Trajectory::reference(&cor,&track,2.0);
        let pace=SpeedProfile::generate(&line,&track,&env,2.0);
        let s=2940.0;
        let peer=PerceivedCar{id:17,ds:8.0,t:line.t_at(s+8.0),s_dot:65.0,t_dot:0.0,
            yaw_rel:0.0,half_length:2.25,half_width:0.96};
        let sample=|q,p:&PerceivedCar| {
            let candidate=LateralPath::Offset(OffsetPath{start_s:s,start_offset:q,target:q,l_trans:60.0});
            admission_wave_preview(&track,&pace,&line,&candidate,s,66.0,p,2.25,0.96,250.0,355.0)
        };
        let overlap=sample(0.0,&peer).unwrap();
        let separate_offset=4.30;
        let left=sample(separate_offset,&peer).unwrap();
        for d in 250..=355 {
            let x=track.wrap_s(s+d as f64);
            let f=track.frame_at(x);
            let center=line.t_at(x)+separate_offset;
            let (_,body_half)=projected_half_extents(2.25,0.96,line.heading_offset_at(x));
            assert!((center+f.width_right).min(f.width_left-center)>body_half,"roadway {x} {center}");
        }
        assert!(overlap.minimum_headway_reserve_m<0.0);
        assert_eq!(overlap.minimum_headway_reserve_m,left.minimum_headway_reserve_m);
        assert!(overlap.first_reference_overlap_s.is_some(),"{overlap:?}");
        assert_eq!(left.first_reference_overlap_s,None,"{left:?}");
        assert_eq!(left.first_held_lane_overlap_s,None,"{left:?}");
        let already_passed=PerceivedCar {ds:-7.0,..peer};
        assert!(sample(separate_offset,&already_passed).is_none());
    }

    #[test]
    fn full_exit_uses_rear_and_front_and_rejects_missing_coverage() {
        let who=VehicleBounds {half_length:2.2,half_width:0.98,braking:12.0};
        let front=[sample(0.0,(0.0,3.2,29.0),(13.0,0.0,28.0)),
                   sample(1.0,(29.0,2.8,29.0),(41.0,0.0,28.0)),
                   sample(2.0,(58.0,2.6,29.0),(69.0,0.0,28.0))];
        let rear=[sample(0.0,(0.0,3.2,29.0),(-11.0,1.0,34.0)),
                   sample(1.0,(29.0,2.8,29.0),(23.0,1.5,34.0)),
                   sample(2.0,(58.0,2.6,29.0),(57.0,1.8,34.0))];
        let parallel=[sample(0.0,(0.0,3.2,29.0),(-11.0,-1.0,34.0)),
                   sample(1.0,(29.0,2.8,29.0),(23.0,-1.0,34.0)),
                   sample(2.0,(58.0,2.6,29.0),(57.0,-1.0,34.0))];
        let f=|| ExitPeer{id:20,vehicle:who,branches:[&front,&front]};
        let p=|branches| ExitPeer{id:40,vehicle:who,branches};
        let check=|peers:&[ExitPeer<'_>]|assess_every_exit(true,2.0,who,&[20,40],peers,0.28);
        assert_eq!(check(&[f()]),ExitFinding::Incomplete);
        assert_eq!(check(&[f(),p([&rear[..2],&rear[..]])]),ExitFinding::Incomplete);
        assert_eq!(check(&[f(),p([&rear,&rear])]),ExitFinding::Occupied);
        assert_eq!(check(&[f(),p([&parallel,&rear])]),ExitFinding::Uncertain);
        assert_eq!(check(&[f(),p([&parallel,&parallel])]),ExitFinding::Clear);
    }

    fn advice_fork(left:Assessment, right:Assessment, first:Option<f64>) -> ShadowAssessment {
        let f=|assessment| PairAssessment {assessment,first_risk_s:first,
            smallest_reserve_m:None,provenance:Provenance::ObservedBounded};
        ShadowAssessment {common_reference:f(left),lane_continuation:f(right)}
    }
    #[test]
    fn observed_braking_closure_can_support_a_soft_preview_but_never_guesses_parallel() {
        let warning=advice_fork(Assessment::BodyConflict,Assessment::Clear,Some(1.20));
        assert_eq!(closing_advice(warning,8.8,4.8,4.5,0.20),ClosingAdvice::PreserveGap);
        assert_eq!(closing_advice(warning,8.8,4.8,4.5,0.0),ClosingAdvice::Uncertain);
        assert_eq!(closing_advice(warning,8.8,0.3,4.5,0.45),ClosingAdvice::Uncertain);
        assert_eq!(closing_advice(warning,8.8,4.8,0.1,0.45),ClosingAdvice::Uncertain);
        assert_eq!(closing_advice(warning,-5.0,4.8,4.5,0.45),ClosingAdvice::Clear);
    }
    #[test]
    fn return_wait_requires_held_reserve_and_causal_separation() {
        let merge=advice_fork(Assessment::BodyConflict,Assessment::BodyConflict,Some(0.4));
        let keep=advice_fork(Assessment::Clear,Assessment::Clear,None);
        assert_eq!(provisional_return_advice(merge,keep,-4.3,10.0,0.4,4.8,3.0),ReturnAdvice::WaitForPassingPeer);
        assert_eq!(provisional_return_advice(merge,keep,-4.3,10.0,0.4,4.8,0.7),ReturnAdvice::NoVerifiedAlternative);
        assert_eq!(provisional_return_advice(merge,keep,-4.3,2.0,0.4,4.8,3.0),ReturnAdvice::StayOnKnownLane);
        assert_eq!(provisional_return_advice(merge,merge,5.3,10.0,0.4,4.8,3.0),ReturnAdvice::NoVerifiedAlternative);
    }

    /// Archived exact replay geometry, loaded only when expressly requested.
    /// Future archived samples here are an oracle test of the classifier, not
    /// evidence that a causal onboard predictor can forecast them yet.
    #[test]
    fn shadow_archive_pair_geometry() {
        let Ok(archive) = std::env::var("SHADOW_PAIR_ARCHIVE") else { return; };
        let path = std::path::Path::new(&archive);
        let ego: u32 = std::env::var("SHADOW_PAIR_EGO").unwrap().parse().unwrap();
        let peer: u32 = std::env::var("SHADOW_PAIR_PEER").unwrap().parse().unwrap();
        let start: f64 = std::env::var("SHADOW_PAIR_START").unwrap().parse().unwrap();
        let end: f64 = std::env::var("SHADOW_PAIR_END").unwrap().parse().unwrap();
        let mut data: std::collections::BTreeMap<u64, (f64, [Option<PoseSample>; 2])> = std::collections::BTreeMap::new();
        for line in std::fs::read_to_string(path).unwrap().lines().skip(1) {
            let row: Vec<_> = line.split(',').collect();
            if row.len() < 10 { continue; }
            let t: f64 = row[1].parse().unwrap();
            if t < start || t > end { continue; }
            let id = row[2].parse::<u32>().unwrap() + 1;
            if id != ego && id != peer { continue; }
            let frame = data.entry(row[0].parse().unwrap()).or_insert((t, [None, None]));
            frame.1[usize::from(id != ego)] = Some(PoseSample {
                s: row[5].parse().unwrap(),
                t: row[6].parse().unwrap(),
                v: row[7].parse::<f64>().unwrap().max(0.0),
                yaw: row[9].parse().unwrap(),
            });
        }
        let samples: Vec<_> = data.into_values().filter_map(|(t, [a,b])| {
            Some(PairSample { time: t-start, ego: a?, peer: b? })
        }).collect();
        let car=VehicleBounds {half_length:2.2,half_width:1.0,braking:13.0};
        let result=assess(&samples,car,car,0.22,0.35,Provenance::ArchiveOracle);
        eprintln!("oracle geometry archive={} n={} ego={} peer={} t0={} {:?}",
            archive,samples.len(),ego,peer,start,result);
        let expected = std::env::var("SHADOW_PAIR_EXPECT").unwrap();
        assert_eq!(format!("{:?}",result.assessment),expected);
    }

}
