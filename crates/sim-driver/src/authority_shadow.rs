//! Off-default shadow contract: a pointwise clip never becomes a route identity by itself.
//! This stores no AI commands; the caller supplies independent swept, grip, and tracking evidence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind { Preview, Overlap, Edge, ExplicitRoom }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Obligation { pub kind: Kind, pub peer: Option<u32>, pub side: i8 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase { Hold, Proposed, Certified, Protect }

/// Results must certify the SAME route/pace at the CURRENT observation, not the old route.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Proof {
    pub frame: u64,
    pub sample: Option<u64>,
    pub joined: bool,
    pub swept: bool,
    pub grip: bool,
    pub wheel: bool,
    // A physically needed change outlasts a purely social projection on this snapshot.
    pub need_across_response: bool,
}
impl Proof {
    fn valid(self, frame:u64,sample:Option<u64>)->bool {
        sample.is_some() && self.sample==sample && self.frame==frame && self.joined && self.swept && self.grip && self.wheel && self.need_across_response
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Input {
    pub frame:u64,
    pub sample:Option<u64>,
    pub fresh:bool,
    pub hazard:bool,
    pub wanted:f64,
    pub clipped:f64,
    pub route:u64,
    pub proposal:Option<Obligation>,
    pub proof:Proof,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Observation {
    pub immediate_clip:f64,
    pub phase:Phase,
    pub route:u64,
    pub pending:Option<Obligation>,
    pub commit_requested:bool,
    pub soft_pace_allowed:bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Shadow {
    route:u64,
    pending:Option<(Obligation,u64,u64,u64)>,
}
impl Shadow {
    pub(crate) fn step(&mut self,i:Input)->Observation {
        // This is the route actually committed by the native owner, never a request.
        if i.route!=self.route {
            self.route=i.route;
            self.pending=None;
        }
        let mut phase=Phase::Hold;
        let mut requested=false;
        if i.hazard || !i.fresh || i.sample.is_none() {
            phase=Phase::Protect;
            self.pending=None;
        } else if let Some(p)=i.proposal.filter(|_|i.wanted!=i.clipped) {
            // Two independent consecutive observations revoke one-frame ownership churn.
            // Duration cannot trump a bad certificate and there is no wait on immediate clipping.
            let consecutive=self.pending.is_some_and(|(old,n,route,epoch)|
                old==p && route==i.route && n.checked_add(1)==Some(i.frame)
                    && i.sample.is_some_and(|s| s>epoch));
            let proof=i.proof.valid(i.frame,i.sample);
            if consecutive && proof {
                phase=Phase::Certified;
                requested=true;
            } else if p.kind!=Kind::Preview && !proof {
                phase=Phase::Protect;
            } else {
                phase=Phase::Proposed;
            }
            // An unproved preview can't lend persistence to a later proof except as a new proposal.
            self.pending=proof.then_some((p,i.frame,i.route,i.sample.unwrap_or(0)));
        } else {
            self.pending=None;
        }
        Observation { immediate_clip:i.clipped, phase, route:self.route,
            pending:i.proposal,commit_requested:requested,
            // A proposed/certified lateral request is not a speed-channel authority.
            soft_pace_allowed:false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(n:u64,kind:Kind,peer:Option<u32>,w:f64,c:f64)->Input {
        Input{frame:n,sample:Some(n.saturating_sub(1)),fresh:true,hazard:false,wanted:w,clipped:c,route:1,
          proposal:Some(Obligation{kind,peer,side:-1}),proof:Proof::default()}
    }
    fn prove(i:&mut Input) {
        i.proof=Proof{frame:i.frame,sample:i.sample,joined:true,swept:true,grip:true,wheel:true,need_across_response:true};
    }
    #[test]
    fn road_57631_stock_lookahead_clips_but_does_not_commit() {
        let mut a=Shadow::default();
        let x=a.step(f(26034,Kind::Preview,Some(10),-1.01647,-1.11127));
        let y=a.step(f(26035,Kind::Preview,Some(10),-1.04483,-1.13253));
        assert_eq!((x.phase,y.phase),(Phase::Proposed,Phase::Proposed));
        assert_eq!(x.immediate_clip,-1.11127);
        assert_eq!(y.immediate_clip,-1.13253);
        assert_eq!(x.route,y.route);
        assert!(!x.soft_pace_allowed && !y.commit_requested);
    }
    #[test]
    fn road_57631_pilot_reverse_switch_preserves_local_clip() {
        let mut a=Shadow::default();
        assert_eq!(a.step(f(26034,Kind::Preview,Some(10),-1.01647,-1.01647)).phase,Phase::Hold);
        let x=a.step(f(26259,Kind::Preview,Some(10),3.27077,3.25404));
        assert_eq!(x.phase,Phase::Proposed);
        assert_eq!(x.immediate_clip,3.25404);
        assert!(!x.commit_requested);
    }
    #[test]
    fn true_sustained_overlap_can_propose_commit_not_a_pace_lease() {
        let mut a=Shadow::default();
        let mut x=f(10,Kind::Overlap,Some(21),0.,-0.8);
        prove(&mut x);
        assert!(!a.step(x).commit_requested);
        x.frame+=1; x.sample=Some(10); prove(&mut x);
        let y=a.step(x);
        assert!(y.commit_requested && y.phase==Phase::Certified);
        assert!(!y.soft_pace_allowed);
        assert_eq!(y.immediate_clip,-0.8);
        // Caller acceptance is a distinct event and native committed route only changes on observation.
        assert_eq!(y.route,1);
        x.frame+=1;x.route=2;x.sample=Some(11);prove(&mut x);
        assert!(!a.step(x).commit_requested);
    }
    #[test]
    fn a_genuine_edge_acts_immediately_even_when_new_proposal_is_impossible() {
        let mut a=Shadow::default();
        let i=f(77,Kind::Edge,None,7.4,6.2);
        let y=a.step(i);
        assert_eq!(y.phase,Phase::Protect);
        assert_eq!(y.immediate_clip,6.2);
        assert!(!y.commit_requested);
    }
    #[test]
    fn dropped_frame_stale_proof_and_peer_swap_do_not_transfer_authority() {
        let mut a=Shadow::default();
        let mut x=f(10,Kind::ExplicitRoom,Some(21),0.,-0.6);prove(&mut x);
        a.step(x);x.frame=12;prove(&mut x);assert!(!a.step(x).commit_requested);
        x.frame=13;prove(&mut x);x.proposal.as_mut().unwrap().peer=Some(22);
        assert!(!a.step(x).commit_requested);
        x.frame=14;x.fresh=false;prove(&mut x);
        assert_eq!(a.step(x).phase,Phase::Protect);
        x.frame=15;x.fresh=true;
        assert!(!a.step(x).commit_requested);
    }
    #[test]
    fn repeated_snapshot_cannot_certify_a_new_proposal() {
        let mut a=Shadow::default();
        let mut x=f(10,Kind::Overlap,Some(21),0.,-0.8);
        prove(&mut x);a.step(x);
        x.frame+=1;prove(&mut x);
        assert!(!a.step(x).commit_requested);
        x.frame+=1;x.sample=Some(11);prove(&mut x);
        assert!(a.step(x).commit_requested);
    }
}
