from pathlib import Path
q=Path('crates/sim-driver/src')
p=q/'planner.rs';s=p.read_text(encoding='utf-8')
a='''        // --- 1. '''
i=s.index(a)
helpers='''        let physical_offset = |p: &LateralPath, station: f64| {
            if self.owner == PathOwner::Engagement {
                crate::lateral::realised_engagement_point(
                    track, trajectory, corridor, self.ego_half_width, p, station,
                ).0
            } else { p.dt(track, station) }
        };
        let physical_kappa = |p: &LateralPath, station: f64| {
            if self.owner == PathOwner::Engagement {
                crate::lateral::realised_engagement_kappa(
                    track, trajectory, corridor, self.ego_half_width, p, station,
                )
            } else { p.kappa_path(track, trajectory, station) }
        };

'''
# Capture copy fields, no immutable self borrow extends into planner mutations.
helpers=helpers.replace('        let physical_offset','        let shape_owner=self.owner;\n        let shape_half_width=self.ego_half_width;\n        let physical_offset',1).replace('if self.owner ==','if shape_owner ==').replace('corridor, self.ego_half_width','corridor, shape_half_width')
s=s[:i]+helpers+s[i:]
for a,b in [('Some(p) => t_ref + p.dt(track, s),','Some(p) => t_ref + physical_offset(p,s),'),
 ('Some(p) => p.kappa_path(track, trajectory, s),','Some(p) => physical_kappa(p,s),'),
 ('let kappa_path_i = p.kappa_path(track, trajectory, s_i);','let kappa_path_i = physical_kappa(p,s_i);'),
 ('let aim_t_raw = trajectory.t_at(aim_s) + p.dt(track, aim_s);','let aim_t_raw = trajectory.t_at(aim_s) + physical_offset(&p,aim_s);')]:
 assert s.count(a)>=1,(a,s.count(a));s=s.replace(a,b)
p.write_text(s,encoding='utf-8')
p=q/'controller.rs';s=p.read_text(encoding='utf-8')
a='''    ) -> ControlInput {
        // ================='''
assert s.count(a)==1
b='''    ) -> ControlInput {
        self.update_realised(plan,perceived,stabilise,trajectory,track,state,rng,own_aero_wake,None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update_realised(
        &mut self, plan:&Plan, perceived:&PerceivedSelf, stabilise:&PerceivedSelf,
        trajectory:&Trajectory,track:&Track,state:&DriverState,rng:&mut Rng,own_aero_wake:AeroWake,
        geometry:Option<(&sim_line::Corridor,f64)>,
    )->ControlInput {
        let current_point=|po:&crate::planner::PlanOffset,s:f64| {
            if let Some((corridor,hw))=geometry.filter(|_|po.owner==crate::lateral::PathOwner::Engagement) {
                crate::lateral::realised_engagement_point(track,trajectory,corridor,hw,&po.lateral,s)
            } else { (po.lateral.dt(track,s),po.lateral.dt1(track,s),po.lateral.dt2(track,s),false) }
        };
        let current_kappa=|po:&crate::planner::PlanOffset,s:f64| {
            if let Some((corridor,hw))=geometry.filter(|_|po.owner==crate::lateral::PathOwner::Engagement) {
                crate::lateral::realised_engagement_kappa(track,trajectory,corridor,hw,&po.lateral,s)
            } else { po.lateral.kappa_path(track,trajectory,s) }
        };
        // ================='''
s=s.replace(a,b)
for a,b in [
 ('Some(po) => po.lateral.kappa_path(track, trajectory, perceived.s),','Some(po) => current_kappa(po,perceived.s),'),
 ('(h.dtan() + po.lateral.dt1(track, stabilise.s)).datan() - h','(h.dtan() + current_point(po,stabilise.s).1).datan() - h'),
 ('po.lateral.kappa_path(track, trajectory, stabilise.s);','current_kappa(po,stabilise.s);'),
 ('Some(po) => po.lateral.kappa_path(track, trajectory, s_ff),','Some(po) => current_kappa(po,s_ff),'),
 ('t_path += po.lateral.dt(track, stabilise.s);','t_path += current_point(po,stabilise.s).0;'),
 ('trajectory.t_at(aim_s) + po.lateral.dt(track, aim_s)','trajectory.t_at(aim_s) + current_point(po,aim_s).0'),
 ('Some(po) => po.lateral.kappa_path(track, trajectory, s_b),','Some(po) => current_kappa(po,s_b),')]:
 assert s.count(a)==1,(a,s.count(a));s=s.replace(a,b)
p.write_text(s,encoding='utf-8')
p=q/'driver.rs';s=p.read_text(encoding='utf-8')
a='''        let mut input = self.controller.update('''
assert s.count(a)==1;s=s.replace(a,a.replace('update(','update_realised('))
i=s.index('        let mut input = self.controller.update_realised(')
j=s.index('            obs.own_aero_wake,',i)+len('            obs.own_aero_wake,')
s=s[:j]+'\n            Some((obs.corridor,obs.ego_half_width)),'+s[j:]
a='        let committed_offset = self.last_plan.offset.map(|o| o.lateral);'
assert s.count(a)==1
s=s.replace(a,a+'''
        let committed_owner=self.last_plan.offset.map(|o|o.owner);
        let realised_last=|p:&LateralPath,s:f64| {
            if committed_owner==Some(PathOwner::Engagement) {
                crate::lateral::realised_engagement_point(
                    obs.track,obs.trajectory,obs.corridor,obs.ego_half_width,p,s).0
            }else{p.dt(obs.track,s)}
        };''')
a='committed_offset.map_or(0.0, |p| p.dt(obs.track, s))'
assert s.count(a)>=1
s=s.replace(a,'committed_offset.map_or(0.0, |p| realised_last(&p,s))')
p.write_text(s,encoding='utf-8')
