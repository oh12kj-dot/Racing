//! Export the raw, same-tick evidence; this is not an incident decision CSV.
use super::{BlueYieldObservation, ContactSample, IncidentLog, VehicleObservation};
use std::io::{self, Write};
use super::incident_events::{self, Certainty, EventKind};

fn optional<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

/// Export every recorded positive-force pair in its original tick order.
pub(crate) fn write_contacts(mut out: impl Write, log: &IncidentLog) -> io::Result<()> {
    writeln!(out, "tick,a,b,substep,force_n,closing_mps,depth_m,point_x,point_y,point_z,normal_x,normal_y,normal_z,force_a_x,force_a_y,force_a_z,force_b_x,force_b_y,force_b_z,local_x_a,local_x_b,length_a,length_b,signed_delta_s")?;
    for timed in log.samples() {
        let ContactSample {
            a,
            b,
            substep,
            force_n,
            closing_mps,
            depth_m,
            point,
            normal,
            force_a,
            force_b,
            local_x_a,
            local_x_b,
            length_a,
            length_b,
            signed_delta_s,
        } = timed.sample;
        writeln!(out, "{},{a},{b},{substep},{force_n},{closing_mps},{depth_m},{},{},{},{},{},{},{},{},{},{},{},{},{local_x_a},{local_x_b},{length_a},{length_b},{signed_delta_s}", timed.tick, point[0],point[1],point[2],normal[0],normal[1],normal[2],force_a[0],force_a[1],force_a[2],force_b[0],force_b[1],force_b[2])?;
    }
    Ok(())
}

/// Export input evidence; empty optional fields mean unknown, never false.
pub(crate) fn write_vehicles(mut out: impl Write, log: &IncidentLog) -> io::Result<()> {
    writeln!(out, "tick,car,s,t,lap,speed_mps,forward_speed_mps,heading_error,yaw_rate,wheel_fl_inside,wheel_fr_inside,wheel_rl_inside,wheel_rr_inside,center_on_track,rejoin_active,blue_yield,blue_target,rank,first_corner,contact_this_tick,retired")?;
    for e in log.vehicle_evidence() {
        let VehicleObservation {
            tick,
            car,
            s,
            t,
            lap,
            speed_mps,
            forward_speed_mps,
            heading_error,
            yaw_rate,
            wheel_inside,
            center_on_track,
            rejoin_active,
            blue_yield,
            rank,
            first_corner,
            contact_this_tick,
            retired,
        } = e.observation;
        let (blue, target) = match blue_yield {
            BlueYieldObservation::Unknown => ("unknown", String::new()),
            BlueYieldObservation::NotYielding => ("no", String::new()),
            BlueYieldObservation::YieldingTo(id) => ("yes", id.to_string()),
        };
        writeln!(
            out,
            "{tick},{car},{},{},{lap},{},{},{},{},{},{},{},{},{},{},{blue},{target},{},{},{},{}",
            optional(s),
            optional(t),
            optional(speed_mps),
            optional(forward_speed_mps),
            optional(heading_error),
            optional(yaw_rate),
            optional(wheel_inside[0]),
            optional(wheel_inside[1]),
            optional(wheel_inside[2]),
            optional(wheel_inside[3]),
            optional(center_on_track),
            optional(rejoin_active),
            optional(rank),
            optional(first_corner),
            optional(contact_this_tick),
            optional(retired)
        )?;
    }
    Ok(())
}

/// Export observed start candidates, preserving uncertain onset intervals.
pub(crate) fn write_vehicle_event_candidates(mut out: impl Write, log: &IncidentLog) -> io::Result<()> {
    let mut starts = Vec::new();
    for car in 0..log.car_count {
        starts.extend(incident_events::extract(log.vehicle_evidence(), car)
            .map_err(|_| io::Error::other("invalid event evidence order"))?);
    }
    let kind_key = |kind| match kind { EventKind::Spin => 0, EventKind::FourWheelsOff => 1, EventKind::Stopped => 2, EventKind::Retired => 3 };
    starts.sort_by_key(|e| (e.latest, kind_key(e.kind), e.car));
    writeln!(out, "detected_tick,car,kind,earliest_tick,certainty")?;
    for e in starts {
        let kind = match e.kind { EventKind::Spin => "spin", EventKind::FourWheelsOff => "four_wheels_off", EventKind::Stopped => "stopped", EventKind::Retired => "retired" };
        let certainty = match e.certainty { Certainty::Certain => "certain", Certainty::Possible => "possible" };
        writeln!(out, "{},{},{},{},{}", e.latest, e.car, kind, optional(e.earliest), certainty)?;
    }
    Ok(())
}
