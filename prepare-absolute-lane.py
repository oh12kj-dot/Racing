from pathlib import Path
def upd(name,f):
 p=Path('crates/sim-driver/src')/name
 p.write_text(f(p.read_text(encoding='utf-8')),encoding='utf-8',newline='\n')
def lat(s):
 m='    /// Distance from the lane start [m]: unwrapped over a lap'
 j=s.index(m)
 s=s[:j]+'''    /// Recovery holds an absolute track-frame lane, not a constant offset
    /// from a reference racing line that may sweep the full road.
    pub(crate) fn hold_absolute(
        track: &Track, trajectory: &Trajectory, corridor: &Corridor,
        s0: f64, t_lane: f64, half_width: f64,
    ) -> Self {
        let mut samples=[0.;LANE_SAMPLES];
        let mut gs=[0.;LANE_SAMPLES];
        for k in 0..LANE_SAMPLES {
            let s=track.wrap_s(s0+k as f64*LANE_DS_M);
            let t_ref=trajectory.t_at(s);
            let (r,l)=corridor.limit_bounds(s);
            let lo=r+half_width+LANE_MARGIN_M;
            let hi=l-half_width-LANE_MARGIN_M;
            let lane=if lo<=hi {t_lane.clamp(lo,hi)}else{(lo+hi)*0.5};
            samples[k]=t_ref;
            gs[k]=lane-t_ref;
        }
        Self{s0,t_lane,length:track.length(),lapped:false,samples,gs,merge:None}
    }

'''+s[j:]
 return s
upd('lateral.rs',lat)
def plan(s):
 m='    pub(crate) fn anchor_recovered_lane('
 j=s.index(m); k=s.index('    ///',j+len(m))
 s=s[:j]+'''    pub(crate) fn anchor_recovered_lane(
        &mut self, track:&Track, trajectory:&Trajectory, corridor:&Corridor, s:f64,t:f64
    ) {
        self.lateral=Some(LateralPath::Lane(LanePath::hold_absolute(
            track,trajectory,corridor,s,t,self.ego_half_width,
        )));
        self.owner=PathOwner::SideClearance;
        self.start_s0=None;
    }

    pub(crate) fn release_recovered_lane(
        &mut self, track:&Track, s:f64, target:f64, v:f64, reaction:f64,
        envelope:&PerformanceEnvelope
    ) {
        if self.owner==PathOwner::SideClearance {
            if let Some(LateralPath::Lane(mut lp))=self.lateral {
                if lp.merge.is_none() {
                    let x=lp.x(track,s);
                    let l=offset_transition_length(target-lp.g(x).0,v,reaction,envelope);
                    lp.merge=Some(LaneMerge{x_m:x,l_m:l,target});
                    self.lateral=Some(LateralPath::Lane(lp));
                }
            }
        }
    }

    pub(crate) fn cancel_recovered_lane(&mut self) {
        if self.owner==PathOwner::SideClearance && matches!(self.lateral,Some(LateralPath::Lane(_))) {
            self.lateral=None;
            self.owner=PathOwner::Scenario;
        }
    }

'''+s[k:]
 s=s.replace('''                if lp.is_complete(track, s) {
                    self.lateral = None;
                    self.owner = PathOwner::Scenario;
                } else if lp.merge.is_none() {''','''                if lp.is_complete(track, s) {
                    self.lateral = if self.owner==PathOwner::SideClearance {
                        lp.merge.map(|m|LateralPath::Offset(OffsetPath{
                            start_s:s,start_offset:m.target,target:m.target,l_trans:CONSTANT_HOLD_SPAN_M,
                        }))
                    } else {None};
                    self.owner = PathOwner::Scenario;
                } else if lp.merge.is_none() && self.owner==PathOwner::Scenario {''')
 return s
upd('planner.rs',plan)
def driver(s):
 s=s.replace('self.planner.anchor_recovered_lane(s,stabilise.t-obs.trajectory.t_at(s));','''self.planner.anchor_recovered_lane(obs.track,obs.trajectory,obs.corridor,s,stabilise.t);''')
 s=s.replace('''        } else if rejoin_cmd.is_some() || pit_cmd.is_some() || retire.is_some() {
            self.recovery_lane=None;
        }''','''        } else if rejoin_cmd.is_some() || pit_cmd.is_some() || retire.is_some() {
            self.recovery_lane=None;
            self.planner.cancel_recovered_lane();
        }''')
 s=s.replace('''            if target_owner==PathOwner::Avoidance || !stabilise.within_limits {
                self.recovery_lane=None;
                (target_offset,target_owner)''','''            if target_owner==PathOwner::Avoidance || !stabilise.within_limits {
                self.recovery_lane=None;
                self.planner.release_recovered_lane(obs.track,s_p,target_offset,v_p,self.model.reaction_time,envelope);
                (target_offset,target_owner)''')
 s=s.replace('''                if age>=75 && hold.quiet>=24 {
                    self.recovery_lane=None;''','''                if age>=75 && hold.quiet>=24 {
                    self.recovery_lane=None;
                    self.planner.release_recovered_lane(obs.track,s_p,target_offset,v_p,self.model.reaction_time,envelope);''')
 s=s.replace('''                    (hold_t-t_ref,PathOwner::SideClearance)''','''                    (hold_t-t_ref,PathOwner::SideClearance)''')
 return s
upd('driver.rs',driver)
