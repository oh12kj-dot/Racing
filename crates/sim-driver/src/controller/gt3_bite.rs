//! Explicit opt-in: one real stationary release. Never changes engine output,
//! start-lane geometry, transmission timing, or a planner speed/brake rule.
use sim_math::{lerp, smoothstep};
use sim_vehicle::{powertrain::torque_at_rpm, DrivetrainLayout, VehicleParams, VehicleState};

pub(super) struct Bite {
    curve: Vec<[f64; 2]>,
    peak: f64,
    inertia: f64,
    wheel_inertia: f64,
    r: f64,
    ratio: f64,
    efficiency: f64,
    bias: f64,
    preload: f64,
    raw_live: bool,
    phase: Phase,
    pub(super) limit: Option<f64>,
    // Only clamp post-rate-limit extra authority, never change on stock paths.
    pub(super) previous_boost: bool,
}

#[derive(Clone, Copy)]
enum Phase { Waiting, Active(u64), Done }

impl Bite {
    pub(super) fn from_params(p: &VehicleParams) -> Option<Self> {
        if !matches!(p.drivetrain.layout, DrivetrainLayout::Rwd) { return None; }
        let drive = &p.drivetrain;
        let r = p.tyre.rear.radius;
        Some(Self {
            curve: p.engine.torque_curve.clone(),
            peak: p.engine.torque_curve.iter().map(|x|x[1]).fold(0.0,f64::max),
            inertia: p.engine.inertia,
            wheel_inertia: (p.tyre.wheel_inertia_factor*p.mass.unsprung_kg_per_wheel*r*r).max(1e-3),
            r, ratio: drive.gear_ratios[0] * drive.final_drive, efficiency: drive.driveline_efficiency,
            bias: drive.lsd_power_ratio, preload: drive.lsd_preload,
            raw_live: true, phase: Phase::Waiting, limit: None, previous_boost: false,
        })
    }

    pub(super) fn set_live(&mut self, live: bool) {
        self.raw_live = live;
        if !live && matches!(self.phase, Phase::Active(_)) { self.phase = Phase::Done; }
    }

    pub(super) fn sample(&mut self, tick: u64, v: &VehicleState, allowed: bool,
                         controller_gear: i8, stall_ticks: u32, perceived_speed: f64) {
        self.limit = None;
        if !self.raw_live { return; }
        let speed = v.forward_speed();
        let t0 = match self.phase {
            Phase::Done => return,
            Phase::Waiting if allowed && speed.abs() <= 0.20 && matches!(v.gear, 0 | 1) => {
                self.phase = Phase::Active(tick);
                tick
            }
            Phase::Waiting => { self.phase = Phase::Done; return; }
            Phase::Active(t) => t,
        };
        // A stopped fresh spawn is in neutral until the first control step.
        // Observe its release but leave the actual neutral->1 transition untouched.
        if tick == t0 && v.gear == 0 { return; }
        let sync = super::LAUNCH_SPEED_MS;
        if !allowed || controller_gear != 1 || v.gear != 1 || speed < -0.2 ||
            speed.max(perceived_speed) >= sync ||
            (tick-t0) as f64 * crate::SIM_DT >= super::LAUNCH_STALL_DWELL_S ||
            f64::from(stall_ticks.saturating_add(1)) * crate::SIM_DT >= super::LAUNCH_STALL_DWELL_S
        {
            self.phase = Phase::Done;
            return;
        }
        // Exact normal clutch input law, before full coupling, no anti-stall
        // ramp in this window. Own wheels sensed at the previous substep.
        let wheels = &v.wheels[2..];
        if v.angular_velocity.y.abs() > 0.15 || wheels.iter().any(|w| {
            !w.grounded || w.slip_ratio.abs() >= 0.035 ||
            ((w.spin * self.r - speed).abs() / speed.abs().max(2.5)) >= 0.07 ||
            w.friction_limit <= 0.0 || w.force_lat.abs() > 0.25*w.friction_limit
        }) { return; }
        let weakest = wheels.iter().map(|w| {
            (w.friction_limit.powi(2)-w.force_lat.powi(2)).max(0.0).sqrt()
        }).fold(f64::INFINITY,f64::min);
        // Reserve 30% of the previous-substep smaller wheel; charge even
        // maximum LSD bias/preload to the same weaker wheel.
        let axle = ((0.70*weakest*self.r-self.preload)/(0.5+self.bias)).max(0.0);
        // Conditional one-tick upper shaft speed: both drive torque and road
        // torque could, conservatively, spin the rear wheel in the same direction.
        let road_hi = wheels.iter().map(|w|w.friction_limit).fold(0.0,f64::max)*1.25*self.r;
        let wheel_max = (0.5+self.bias)*axle+self.preload;
        let spin_hi = (wheels[0].spin.max(wheels[1].spin).max(0.0)
            + (road_hi+wheel_max)/self.wheel_inertia*crate::SIM_DT)*self.ratio;
        let rad_to_rpm = 60.0/std::f64::consts::TAU;
        let rpm_upper = (spin_hi*rad_to_rpm).max(v.engine_rpm
            + crate::SIM_DT*self.peak/self.inertia*rad_to_rpm);
        // Blending toward the shaft cannot exceed either free engine or shaft
        // upper endpoint. Include curve breakpoints; RPM could also fall.
        let mut top = torque_at_rpm(&self.curve,rpm_upper);
        for pt in &self.curve { if pt[0]<=rpm_upper { top=top.max(pt[1]); } }
        let e = 1.0-super::LAUNCH_CLUTCH_BITE*(1.0-(perceived_speed/sync).clamp(0.0,1.0));
        if axle.is_finite() && top.is_finite() && top > 0.0 && e>0.0 {
            self.limit = Some((axle/(top*e*self.ratio*self.efficiency)).clamp(0.0,1.0));
        }
    }

    pub(super) fn cap(&self, stock: f64, speed: f64, brake: f64) -> f64 {
        if brake > 0.0 { return stock; }
        let Some(limit) = self.limit else { return stock; };
        // A single restrained ablation. Fade before the 3m/s bite is fully
        // coupled. No appeal to high-rpm gains, just certify unused authority.
        let toward = limit.min((stock+0.12).min(1.0)).max(stock);
        lerp(stock,toward,1.0-smoothstep(1.0,super::LAUNCH_SPEED_MS,speed))
    }
}
