/// Reader-derived, gradually withdrawable permission to close up into a tow.
/// Uses the ordinary driver context; it supplies a desired headway only.
/// Tracking, aero/draft, committed pass and hard emergency caps are unchanged.
#[derive(Default, Debug)]
pub(crate) struct TowPermission {
    lead: Option<u32>,
    withdrawn: f64,
}

#[derive(Debug, Copy, Clone)]
pub(crate) struct TowWitness {
    /// Complete fresh reachable roster; absent/uncertain is not clear.
    pub complete: bool,
    /// Meter deficit against conservative ordinary braking capacity.
    pub front_deficit_m: f64,
    /// Relative margin behind under gradual withdrawal, if known.
    pub rear_margin_m: f64,
    /// Retain the constraint until after the brake/approach, not one point.
    pub public_decel: bool,
}

impl TowWitness {
    pub(crate) fn requested(self, speed: f64) -> f64 {
        if !self.complete { return 1.0; }
        if !self.public_decel { return 0.0; }
        (self.front_deficit_m / (speed * 0.18).max(2.0)).clamp(0.0, 1.0)
    }
}

impl TowPermission {
    pub(crate) fn step(&mut self, leader: Option<u32>, stock_h: f64, ordinary_h: f64,
        v: f64, dt: f64, witness: TowWitness,
    ) -> f64 {
        let Some(id) = leader else {
            self.lead = None; self.withdrawn = 0.;
            return stock_h;
        };
        let target=witness.requested(v);
        if self.lead != Some(id) {
            // Do not jump headway while bumper-to-bumper.
            self.lead=Some(id);
        }
        let rear_factor=(witness.rear_margin_m / (v*0.26).max(2.)).clamp(0.10,1.);
        // Grade restored spacing both upward and downward, rather than
        // toggling from short tow to the normal follow mode in one tick.
        let delta=(target-self.withdrawn).clamp(-0.55*dt,0.85*rear_factor*dt);
        self.withdrawn=(self.withdrawn+delta).clamp(0.,1.);
        stock_h + self.withdrawn*(ordinary_h-stock_h).max(0.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn witness(front_deficit_m:f64,rear_margin_m:f64,public_decel:bool)->TowWitness {
        TowWitness {complete:true,front_deficit_m,rear_margin_m,public_decel}
    }
    #[test]
    fn stable_clear_straight_preserves_drafting_bitwise() {
        let mut p=TowPermission::default();
        for _ in 0..100 {
            assert_eq!(p.step(Some(19),0.05,0.65,63.,1./60.,witness(0.,120.,false)),0.05);
        }
    }
    #[test]
    fn repeated_approach_restores_non_tow_gap_without_one_tick_jump() {
        let mut p=TowPermission::default();
        let risk=witness(18.,45.,true);
        let first=p.step(Some(2),0.05,0.65,60.,1./60.,risk);
        assert!(first>0.05 && first<0.065);
        for _ in 0..100 { p.step(Some(2),0.05,0.65,60.,1./60.,risk); }
        assert!(p.step(Some(2),0.05,0.65,60.,1./60.,risk)>0.60);
    }
    #[test]
    fn rear_tight_reduces_restoration_slew() {
        let mut open=TowPermission::default(); let mut tight=TowPermission::default();
        let a=open.step(Some(3),0.05,0.6,60.,1./60.,witness(12.,40.,true));
        let b=tight.step(Some(3),0.05,0.6,60.,1./60.,witness(12.,2.,true));
        assert!(a>b && b>0.05);
    }
    #[test]
    fn releasing_peer_has_no_residual_at_all() {
        let mut p=TowPermission::default();
        p.step(Some(3),0.05,0.65,63.,1./60.,witness(19.,22.,true));
        assert_eq!(p.step(None,0.05,0.65,63.,1./60.,witness(19.,22.,true)),0.05);
    }
}
