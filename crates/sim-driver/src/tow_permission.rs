/// Reader-derived, gradually withdrawable permission to close up into a tow.
/// Uses the ordinary driver context; it supplies a desired headway only.
/// Tracking, aero/draft, committed pass and hard emergency caps are unchanged.
#[derive(Default, Debug)]
pub(crate) struct TowPermission {
    lead: Option<u32>,
    withdrawn: f64,
    pending: bool,
    recert_s: f64,
    added: f64,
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

impl TowPermission {
    pub(crate) fn step(&mut self, leader: Option<u32>, stock_h: f64, ordinary_h: f64,
        v: f64, dt: f64, eligible_tow: bool, witness: TowWitness,
    ) -> f64 {
        let Some(id) = leader else {
            *self = Self::default();
            return stock_h;
        };
        if self.lead != Some(id) {
            // Do not jump headway while bumper-to-bumper.
            self.lead=Some(id);
            self.recert_s=0.;
            self.pending=false;
        }
        let rear_factor=(witness.rear_margin_m / (v*0.26).max(2.)).clamp(0.,1.);
        if eligible_tow && witness.complete && witness.public_decel && witness.front_deficit_m > 1.0 {
            self.pending=true;
            self.recert_s=0.;
        } else if self.pending && witness.complete && !witness.public_decel
            && witness.front_deficit_m <= -0.8 && witness.rear_margin_m > 2.
        {
            self.recert_s += dt;
            if self.recert_s >= 0.55 {self.pending=false;}
        } else {
            self.recert_s=0.;
        }
        let target=if self.pending {
            (witness.front_deficit_m / (v * 0.18).max(2.)).clamp(self.withdrawn,1.)
        } else {0.0};
        // Grade restored spacing both upward and downward, rather than
        // toggling from short tow to the normal follow mode in one tick.
        let delta=(target-self.withdrawn).clamp(-0.55*dt,0.85*rear_factor*dt);
        self.withdrawn=(self.withdrawn+delta).clamp(0.,1.);
        let offer=if eligible_tow {
            self.withdrawn*(ordinary_h-stock_h).max(0.)
        } else {0.};
        // The extra historical contribution returns gently when the old
        // pressure subtype changes. A negative rear proof cannot increase it.
        self.added += (offer-self.added).clamp(-0.55*dt,0.65*rear_factor*dt);
        stock_h + self.added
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
            assert_eq!(p.step(Some(19),0.05,0.65,63.,1./60.,true,witness(0.,120.,false)),0.05);
        }
    }
    #[test]
    fn repeated_approach_restores_non_tow_gap_without_one_tick_jump() {
        let mut p=TowPermission::default();
        let risk=witness(18.,45.,true);
        let first=p.step(Some(2),0.05,0.65,60.,1./60.,true,risk);
        assert!(first>0.05 && first<0.065);
        for _ in 0..100 { p.step(Some(2),0.05,0.65,60.,1./60.,true,risk); }
        assert!(p.step(Some(2),0.05,0.65,60.,1./60.,true,risk)>0.60);
    }
    #[test]
    fn rear_tight_reduces_restoration_slew() {
        let mut open=TowPermission::default(); let mut tight=TowPermission::default();
        let a=open.step(Some(3),0.05,0.6,60.,1./60.,true,witness(12.,40.,true));
        let b=tight.step(Some(3),0.05,0.6,60.,1./60.,true,witness(12.,2.,true));
        assert!(a>b && b>0.05);
    }
    #[test]
    fn no_certified_reserve_does_not_restore_tow_just_because_public_braking_ends() {
        let mut p=TowPermission::default();
        let running=|p:&mut TowPermission, w| p.step(Some(2),0.05,0.65,60.,1./60.,true,w);
        for _ in 0..100 {running(&mut p,witness(20.,40.,true));}
        assert!(running(&mut p,witness(12.,40.,false)) > 0.45);
        for _ in 0..90 {running(&mut p,witness(12.,40.,false));}
        assert!(running(&mut p,witness(12.,40.,false)) > 0.45);
        for _ in 0..200 {running(&mut p,witness(-5.,40.,false));}
        assert_eq!(running(&mut p,witness(-5.,40.,false)),0.05);
    }
    #[test]
    fn no_new_ordinary_pressure_penalty_without_actual_tow() {
        let mut p=TowPermission::default();
        for _ in 0..100 {
            assert_eq!(p.step(Some(3),0.15,0.7,45.,1./60.,false,witness(25.,40.,true)),0.15);
        }
    }
    #[test]
    fn releasing_peer_has_no_residual_at_all() {
        let mut p=TowPermission::default();
        p.step(Some(3),0.05,0.65,63.,1./60.,true,witness(19.,22.,true));
        assert_eq!(p.step(None,0.05,0.65,63.,1./60.,true,witness(19.,22.,true)),0.05);
    }
}
