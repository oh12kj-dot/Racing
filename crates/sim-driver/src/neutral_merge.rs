//! Read-only comparison of legal neutral first merges, not an extra driving policy.
use crate::driver::DriverObservation;
use crate::lateral::LateralPath;
use crate::perception::{PerceivedCar, PerceivedSelf};
use crate::traffic_gate::projected_half_extents;
use sim_line::PerformanceEnvelope;
use sim_math::DetMath;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Feasible {
    pub time: f64,
    pub room: f64,
    pub headway: f64,
    pub racing_time: f64,
    pub car: Option<u32>,
}
struct Context<'a,'b> {
    obs: &'a DriverObservation<'b>,
    p: &'a PerceivedSelf,
    e: &'a PerformanceEnvelope,
    c: &'a [PerceivedCar],
    reaction: f64,
    required_gap: f64,
    a_brake: f64,
    track_error: f64,
    corner_distance: f64,
}

impl Context<'_, '_> {
    fn score(&self, path: LateralPath) -> Result<Feasible, &'static str> {
        let tr = self.obs.track;
        let hp = self.obs.ego_half_length;
        let wp = self.obs.ego_half_width;
        let sc = self.p.s;
        let n = (self.corner_distance / 4.0).ceil() as usize;
        let step = self.corner_distance / n as f64;
        let mut along = Vec::with_capacity(n+1);
        let mut available = Vec::<f64>::with_capacity(n+1);
        let mut pace = Vec::<(f64,f64)>::with_capacity(n+1);
        let mut room = f64::INFINITY;
        for i in 0..=n {
            let ds = step*i as f64;
            let s = tr.wrap_s(sc + ds);
            let t = self.obs.trajectory.t_at(s) + path.dt(tr,s)
                + self.track_error*(1.0 - ds/28.0).max(0.0);
            let slope = self.obs.trajectory.heading_offset_at(s).dtan()+path.dt1(tr,s);
            let frame = tr.frame_at(s);
            let scale = 1.0 - frame.curvature * t;
            if scale < 0.55 || !slope.is_finite() { return Err("invalid_curve_coordinate"); }
            let yaw = (slope/scale).datan();
            let (a,b) = projected_half_extents(hp,wp,yaw);
            for l in [-a,0.0,a] {
                let (r,lft) = self.obs.corridor.white_bounds(tr.wrap_s(s+l));
                let t_body = t+l*yaw.dtan();
                let m = (t_body-r).min(lft-t_body)-(b-wp).max(0.0);
                room=room.min(m);
            }
            let caps = self.obs.speed_profile.v_at(s);
            let k = path.kappa_path(tr,self.obs.trajectory,s);
            let cap_path = if k.abs() > self.obs.trajectory.curvature_at(s).abs() {
                (0.95*self.e.max_lat_accel(caps,0.0,1.0,1.0)/k.abs().max(1e-5)).sqrt()
            } else { caps };
            along.push((ds, t, yaw, a,b, (scale*scale+slope*slope).sqrt()));
            available.push(caps.min(cap_path));
            pace.push((frame.banking,k));
        }
        if room < 0.35 { return Err("swept_paint"); }
        let decel=(self.a_brake*0.78).clamp(2.0,12.0);
        for i in (0..n).rev() {
            available[i]=available[i].min((available[i+1].powi(2) + 2.0*decel*step*along[i].5).sqrt());
        }
        if available[0]+0.30<self.p.speed { return Err("already_needs_brake"); }
        available[0] = self.p.speed;
        for i in 1..=n {
            let (bank,k)=pace[i-1];
            let a = self.e.drive_accel(available[i-1],bank,1.0,k).clamp(-0.5,7.0);
            available[i]=available[i].min((available[i-1].powi(2)+2.0*a*step*along[i].5).max(1.0).sqrt());
        }
        let mut time = 0.0;
        let mut headway = f64::INFINITY;
        let mut contest = vec![0.0_f64; self.c.len()];
        let mut current = vec![0.0_f64; self.c.len()];
        for i in 1..=n {
            let (ds,t,_,a,b,scale)=along[i];
            let v=available[i];
            let dt=(2.0*step*scale/(v+available[i-1]).max(1.0)).max(0.0);
            time+=dt;
            if time>2.6 {continue;}
            for (j,p) in self.c.iter().enumerate() {
                let (l,w)=projected_half_extents(p.half_length,p.half_width,p.yaw_rel);
                let dx=p.ds+p.s_dot*time-ds;
                let dy=(p.t+p.t_dot*time-t).abs();
                let side=b+w+0.5+0.20*time;
                let fore=a+l+0.65+0.42*time;
                if dx.abs()<fore && dy<side { return Err("swept_peer"); }
                if dx>0.0 && dy<side {
                    let closing = (v-p.s_dot).max(0.0);
                    let min_gap=(2.0+self.reaction*closing+0.5*closing.powi(2)/decel)
                        .max(self.required_gap*(closing/(v.max(10.0))).clamp(0.25,0.55));
                    headway=headway.min(dx-fore-min_gap);
                }
                // Pair is genuinely driveable side-by-side and saw real
                // progression from behind. Width alone does not count.
                let closes=p.ds>1.0 && p.ds-dx>=1.8 && dx.abs()<a+l
                    && dy>=side && dy<side+3.0;
                if closes {
                    current[j]+=dt;
                    contest[j]=contest[j].max(current[j]);
                } else { current[j]=0.0; }
            }
        }
        if headway < 0.0 { return Err("forward_headway"); }
        let (index,racing_time)=contest.iter().copied().enumerate()
            .max_by(|a,b|a.1.total_cmp(&b.1)).unwrap_or((0,0.0));
        Ok(Feasible {time,room,headway,racing_time,car:self.c.get(index)
            .filter(|_|racing_time>0.0).map(|p|p.id)})
    }
}

/// Require a sustained roadway bend rather than a tiny speed-profile
/// oscillation on the straight being mislabeled the next whole corner.
/// 0.3g at the current race pace is material; the thirty-metre clear
/// road keeps a one-frame curvature seam from winning the scan.
fn real_corner_exit(obs: &DriverObservation<'_>, p: &PerceivedSelf) -> Option<f64> {
    let mut substantial = 0usize;
    let mut clear = 0usize;
    let mut entered = false;
    let v = p.speed.max(25.0);
    let step = 4.0;
    for i in 0..=275 {
        let d = i as f64 * step;
        let k = obs.track.frame_at(obs.track.wrap_s(p.s + d)).curvature.abs();
        let load = k * v * v;
        if !entered {
            substantial = if load >= 0.30*9.81 {substantial+1} else {0};
            entered = substantial >= 4;
        } else {
            clear = if load < 0.18*9.81 {clear+1} else {0};
            if clear >= 8 {
                return Some((d - (clear-1) as f64*step).max(0.0));
            }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn inspect(
    obs: &DriverObservation<'_>, p: &PerceivedSelf, e: &PerformanceEnvelope,
    c: &[PerceivedCar], reaction: f64, gap: f64, brake: f64,
    held: LateralPath, merged: LateralPath,
) -> Result<(Result<Feasible, &'static str>,Result<Feasible, &'static str>), &'static str> {
    let error=p.t - obs.trajectory.t_at(p.s) - held.dt(obs.track,p.s);
    if error.abs()>0.35 { return Err("tracking"); }
    let length=real_corner_exit(obs,p).ok_or("no_physical_corner")?;
    if !(70.0..=1100.0).contains(&length) { return Err("corner_window"); }
    let ctx=Context {obs,p,e,c,reaction,required_gap:gap,a_brake:brake,track_error:error,corner_distance:length};
    Ok((ctx.score(held),ctx.score(merged)))
}
