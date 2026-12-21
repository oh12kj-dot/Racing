// Experimental: never writes actuator requests or mandatory traffic caps.
use sim_line::PerformanceEnvelope;
use sim_vehicle::{VehicleParams, VehicleState, DrivetrainLayout, AIR_DENSITY, GRAVITY};

#[derive(Clone, Copy, Default)]
pub(crate) struct BrakeObservation {
    pub mu_ratio:f64,
    pub vertical_ratio:f64,
    pub front_split_extra:f64,
    pub rear_split_extra:f64,
    pub current_force:f64,
}

pub(crate) struct WheelBrakePlant {
    pub pedal_force:[f64;2],
    radius:[f64;2],
    driven:[f64;2],
    engine_torque:f64,
    max_engine_rpm:f64,
    limiter_rpm:f64,
    coast_ratio:f64,
    preload:f64,
    final_ratios:Vec<f64>,
    roll_front:f64,
    roll_overshoot:f64,
    pitch_overshoot:f64,
}
impl WheelBrakePlant {
    pub(crate) fn new(p:&VehicleParams)->Self {
        let f=p.brakes.max_torque_front+p.brakes.max_torque_rear;
        let sf=p.brakes.bias_front;
        let radius=[p.tyre.front.radius,p.tyre.rear.radius];
        let s=&p.suspension; let d=&p.dimensions; let m=&p.mass;
        let kfa=0.5*(s.spring_rate_front+2.0*s.arb_front)*d.track_front.powi(2);
        let kra=0.5*(s.spring_rate_rear+2.0*s.arb_rear)*d.track_rear.powi(2);
        let cfa=0.5*s.damper_bump_front.min(s.damper_rebound_front)*d.track_front.powi(2);
        let cra=0.5*s.damper_bump_rear.min(s.damper_rebound_rear)*d.track_rear.powi(2);
        let lf=d.wheelbase*(1.0-m.distribution_front);
        let lr=d.wheelbase*m.distribution_front;
        let kp=2.0*(s.spring_rate_front*lf*lf+s.spring_rate_rear*lr*lr);
        let cp=2.0*(s.damper_bump_front.min(s.damper_rebound_front)*lf*lf
            +s.damper_bump_rear.min(s.damper_rebound_rear)*lr*lr);
        let iroll=m.k_roll*m.total_kg*(d.width*d.width+d.height*d.height)/12.0;
        let ipitch=m.k_pitch*m.total_kg*(d.length*d.length+d.height*d.height)/12.0;
        let overshoot=|damping:f64,spring:f64,inertia:f64| {
            let z=damping/(2.0*(spring*inertia).sqrt());
            if z>=1.0 {1.0} else {1.0+(-std::f64::consts::PI*z/(1.0-z*z).sqrt()).exp()}
        };
        let driven=match p.drivetrain.layout {
            DrivetrainLayout::Rwd=>[0.,1.], DrivetrainLayout::Fwd=>[1.,0.],
            DrivetrainLayout::Awd=>[0.5,0.5], DrivetrainLayout::AwdCoupled{front_percent,front_max_percent}=>[f64::from(front_max_percent)*0.01,1.0-f64::from(front_percent)*0.01],
        };
        Self {
            pedal_force:[f*sf/radius[0],f*(1.0-sf)/radius[1]], radius, driven,
            engine_torque:p.engine.engine_brake_torque*p.drivetrain.driveline_efficiency,
            max_engine_rpm:p.engine.max_rpm,
            limiter_rpm:p.engine.limiter_rpm,
            coast_ratio:p.drivetrain.lsd_coast_ratio,
            preload:p.drivetrain.lsd_preload,
            final_ratios:p.drivetrain.gear_ratios.iter().map(|g|g*p.drivetrain.final_drive).collect(),
            roll_front:kfa/(kfa+kra), roll_overshoot:overshoot(cfa+cra,kfa+kra,iroll),
            pitch_overshoot:overshoot(cp,kp,ipitch),
        }
    }

    fn mu(env:&PerformanceEnvelope,fz:f64)->f64 {
        let factor=(1.0+env.load_sensitivity*(fz/env.fz_nominal_n-1.0)).max(0.2);
        env.mu*(1.0/factor).clamp(0.2,2.0)
    }

    fn engine_forces(&self,v:f64)->[f64;2] {
        let mut out=[0.0_f64;2];
        for j in 0..2 {
            if self.driven[j]==0.0 {continue;}
            let a=v/self.radius[j]*60.0/std::f64::consts::TAU;
            let axle=self.final_ratios.iter().filter_map(|ratio| {
                let rpm=a*ratio;
                (rpm<=self.limiter_rpm).then_some(self.engine_torque*(rpm/self.max_engine_rpm).clamp(0.0,1.5)*ratio*self.driven[j])
            }).fold(0.0,f64::max);
            out[j]=((0.5+self.coast_ratio)*axle+self.preload)/self.radius[j];
        }
        out
    }

    pub(crate) fn observe(&self,env:&PerformanceEnvelope,st:&VehicleState)->Option<BrakeObservation> {
        let w=&st.wheels;
        if w.iter().any(|x|!x.grounded || x.load<=0.0 || x.friction_limit<=0.0) {return None;}
        let mass=env.mass_kg; let speed=st.forward_speed().max(0.0);
        let actual_normal=w.iter().map(|x|x.load).sum::<f64>();
        let expected_normal=mass*GRAVITY+0.5*AIR_DENSITY*speed*speed*env.cl_a_total;
        let normal_ratio=(actual_normal/expected_normal).min(1.0);
        let mu_ratio=w.iter().map(|x|x.friction_limit/(x.load*Self::mu(env,x.load))).fold(1.0_f64,f64::min);
        let y=w.iter().map(|x|x.force_lat).sum::<f64>().abs()/mass;
        let projected=[mass*env.cg_height*y*self.roll_front/env.track_front,
                       mass*env.cg_height*y*(1.0-self.roll_front)/env.track_rear];
        // An observed imbalance larger than steady roll is a currently real
        // bank/kerb/dynamic residual. Keep it in the prediction, never credit lighter transfer.
        let front=(w[0].load-w[1].load).abs()*0.5;
        let rear=(w[2].load-w[3].load).abs()*0.5;
        let mut pressure=1.0_f64;
        let drag=self.engine_forces(speed);
        for i in 0..4 {
            let residual=(w[i].friction_limit.powi(2)-w[i].force_lat.powi(2)).max(0.0).sqrt();
            pressure=pressure.min((residual-drag[i/2]).max(0.0)/self.pedal_force[i/2]);
        }
        Some(BrakeObservation{mu_ratio,vertical_ratio:normal_ratio,
            front_split_extra:(front-projected[0]).max(0.0),
            rear_split_extra:(rear-projected[1]).max(0.0),
            current_force:pressure*2.0*(self.pedal_force[0]+self.pedal_force[1])/mass,
        })
    }

    pub(crate) fn coast_reserve(&self,env:&PerformanceEnvelope,
         a_budget:f64,v_fast:f64,kappa:f64,o:BrakeObservation)->f64 {
        let m=env.mass_kg;
        let m_g_n=m*GRAVITY*o.vertical_ratio;
        let q=0.5*AIR_DENSITY*v_fast*v_fast;
        let a_lat=v_fast*v_fast*kappa;
        let transfer=m*a_budget*env.cg_height/env.wheelbase*self.pitch_overshoot;
        // Do not give additional front capacity for transient load transfer;
        // rear capacity accounts for pitch taking load away.
        let ax=[m_g_n*env.distribution_front+q*env.cl_a_front,
                m_g_n*(1.0-env.distribution_front)+q*env.cl_a_rear-transfer];
        let split=[m*env.cg_height*a_lat*self.roll_front/env.track_front*self.roll_overshoot+o.front_split_extra,
                   m*env.cg_height*a_lat*(1.0-self.roll_front)/env.track_rear*self.roll_overshoot+o.rear_split_extra];
        let coast=self.engine_forces(v_fast);
        let mut p=1.0_f64;
        let sum=ax[0]+ax[1];
        for i in 0..2 {
            let inner=(ax[i]*0.5-split[i]).max(0.0);
            let outer=(ax[i]*0.5+split[i]).max(0.0);
            let c_in=Self::mu(env,inner)*o.mu_ratio*inner;
            let c_out=Self::mu(env,outer)*o.mu_ratio*outer;
            let lateral_util=(m*a_lat*ax[i].max(0.0))/(sum.max(1.0)*(c_in+c_out).max(1.0));
            let gx=c_in*(1.0-lateral_util*lateral_util).max(0.0).sqrt();
            p=p.min((gx-coast[i]).max(0.0)/self.pedal_force[i]);
        }
        // Do not claim engine braking as usable deceleration; allocate full
        // wheel torque to hold its grip reserve but only pressure-derived
        // service brake gets credited.
        p*2.0*(self.pedal_force[0]+self.pedal_force[1])/m
    }
}