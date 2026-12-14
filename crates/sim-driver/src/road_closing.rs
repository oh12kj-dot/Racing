use crate::perception::PerceivedCar;
use crate::SIM_DT;

/// Closing-traffic history from the same delayed/noisy snapshot as the driver.
/// Never reads future commands or chooses an opponent by race position.
#[derive(Clone, Copy, Debug, Default)]
struct Motion {
    tick: Option<u64>,
    speed: f64,
    accel: f64,
}

#[derive(Default)]
pub(crate) struct RoadClosingForecast {
    cars: [Motion; 32],
}

impl RoadClosingForecast {
    pub(crate) fn observe(&mut self, sample_tick: u64, car: PerceivedCar) -> f64 {
        let Some(hist) = self.cars.get_mut(car.id as usize) else { return 0.0 };
        let v = car.s_dot.max(0.0);
        if let Some(old_tick) = hist.tick {
            let age = sample_tick.saturating_sub(old_tick);
            if age == 0 {
                return hist.accel;
            }
            if age <= 24 {
                let dt = age as f64 * SIM_DT;
                let rate = ((v - hist.speed) / dt).clamp(-13.0, 8.0);
                hist.accel += (rate - hist.accel) * (dt / 0.22).clamp(0.0, 1.0);
            } else {
                hist.accel = 0.0; // different or discontinuous observation
            }
        }
        hist.tick = Some(sample_tick);
        hist.speed = v;
        hist.accel
    }
}

pub(crate) struct OwnClosing {
    pub lateral: f64,
    pub speed: f64,
    pub yaw: f64,
    pub length: f64,
    pub width: f64,
    pub response_s: f64,
    pub available_decel: f64,
}

/// Additional pedal demand for a closing body which actually occupies our
/// projected route. This is a *relative* stopping calculation: it does not
/// put a speed target or absolute speed cap on a free/parallel vehicle.
pub(crate) fn demand(
    own: &OwnClosing,
    lead: PerceivedCar,
    lead_accel: f64,
    planned_lateral: impl Fn(f64) -> f64,
) -> f64 {
    if lead.ds <= 0.0 || lead.ds > (own.speed * 1.50).max(27.0) || own.yaw.abs() > 0.42 {
        return 0.0;
    }
    let closing = own.speed * own.yaw.cos() - lead.s_dot.max(0.0);
    let decel_lead = (-lead_accel).clamp(0.0, 5.8);
    if closing < 0.50 && (closing < 0.0 || decel_lead < 1.4) {
        return 0.0;
    }
    let tau = own.response_s.clamp(0.30, 0.85);
    let body_len = lead.half_length * lead.yaw_rel.cos().abs()
        + lead.half_width * lead.yaw_rel.sin().abs();
    let gap = lead.ds - own.length - body_len;
    let closing_after = (closing + decel_lead * tau).max(0.0);
    let latency_cost = (closing * tau + 0.5 * decel_lead * tau * tau).max(0.0);
    let bound_horizon = (gap / closing_after.max(0.60)).clamp(tau, tau + 0.65);
    let body_width = own.width * own.yaw.cos().abs() + own.length * own.yaw.sin().abs()
        + lead.half_width * lead.yaw_rel.cos().abs() + lead.half_length * lead.yaw_rel.sin().abs();
    let near_side=lead.t + lead.t_dot*(bound_horizon*0.55) - planned_lateral(bound_horizon*0.55);
    let late_side=lead.t + lead.t_dot*bound_horizon - planned_lateral(bound_horizon);
    let now_side=lead.t-own.lateral;
    // A partial overlap now but a departing lead can be cleared without a
    // brake. A parallel neighbour cannot create a ghost following target.
    let real_overlap = late_side.abs() < body_width + 0.14 && (
        near_side.abs() < body_width + 0.14 || now_side.abs() < body_width
    );
    if !real_overlap {
        return 0.0;
    }
    let remaining = (gap - 0.82 - latency_cost).max(0.35);
    let need = decel_lead + 0.5 * closing_after * closing_after / remaining;
    if need <= 1.4 || (gap > latency_cost + closing_after*1.15 + 1.75) {
        return 0.0;
    }
    let available=own.available_decel.clamp(3.0,9.0);
    (need/available).clamp(0.0,0.76)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn car(ds:f64,t:f64,s_dot:f64,t_dot:f64)->PerceivedCar {
        PerceivedCar {id:1,ds,t,s_dot,t_dot,yaw_rel:0.0,half_length:2.3,half_width:0.95}
    }
    #[test]
    fn rear_compression_demands_a_real_overlap_and_a_closing_rate() {
        let own = OwnClosing {
            lateral:0.0,speed:14.0,yaw:0.0,length:2.3,width:0.95,response_s:0.43,available_decel:6.4,
        };
        let stationary_route=|_|0.0;
        assert!(demand(&own,car(7.0,0.1,11.0,0.0),-2.5,stationary_route)>0.35);
        assert_eq!(demand(&own,car(7.0,4.1,11.0,0.0),-2.5,stationary_route),0.0);
        assert_eq!(demand(&own,car(7.0,0.1,11.0,5.0),-2.5,stationary_route),0.0);
        assert_eq!(demand(&own,car(7.0,0.1,15.0,0.0),0.0,stationary_route),0.0);
        assert_eq!(demand(&own,car(26.0,0.1,11.0,0.0),-2.5,stationary_route),0.0);
    }
}
