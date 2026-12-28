//! Export the raw, same-tick evidence; this is not an incident decision CSV.
use super::incident_events::{self, Certainty, EventKind};
use super::{BlueYieldObservation, ContactSample, IncidentLog, VehicleObservation};
use std::io::{self, Write};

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
        writeln!(out, "{},{a},{b},{substep},{force_n},{closing_mps},{depth_m},{},{},{},{},{},{},{},{},{},{},{},{},{local_x_a},{local_x_b},{length_a},{length_b},{}", timed.tick, point[0],point[1],point[2],normal[0],normal[1],normal[2],force_a[0],force_a[1],force_a[2],force_b[0],force_b[1],force_b[2],optional(signed_delta_s))?;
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
pub(crate) fn write_vehicle_event_candidates(
    mut out: impl Write,
    log: &IncidentLog,
) -> io::Result<()> {
    let mut starts = Vec::new();
    for car in 0..log.car_count {
        starts.extend(
            incident_events::extract(log.vehicle_evidence(), car)
                .map_err(|_| io::Error::other("invalid event evidence order"))?,
        );
    }
    let kind_key = |kind| match kind {
        EventKind::Spin => 0,
        EventKind::FourWheelsOff => 1,
        EventKind::Stopped => 2,
        EventKind::Retired => 3,
    };
    starts.sort_by_key(|e| (e.latest, kind_key(e.kind), e.car));
    writeln!(out, "detected_tick,car,kind,earliest_tick,certainty")?;
    for e in starts {
        let kind = match e.kind {
            EventKind::Spin => "spin",
            EventKind::FourWheelsOff => "four_wheels_off",
            EventKind::Stopped => "stopped",
            EventKind::Retired => "retired",
        };
        let certainty = match e.certainty {
            Certainty::Certain => "certain",
            Certainty::Possible => "possible",
        };
        writeln!(
            out,
            "{},{},{},{},{}",
            e.latest,
            e.car,
            kind,
            optional(e.earliest),
            certainty
        )?;
    }
    Ok(())
}

fn write_event_header(mut out: impl Write, views: bool) -> io::Result<()> {
    if views {
        write!(out, "observed_tick,phase,")?;
    }
    write!(out,"id,kind,car,opponent,detected_start_tick,earliest_start_tick,end_tick,latest_end_tick,uncertain,peak_force_n,max_closing_mps,threshold_tick,initial_substep,peak_tick,peak_substep,fastest_tick,fastest_substep,damage_end_tick,alongside_30,initial_signed_delta_s")?;
    for prefix in ["a", "b"] {
        for field in [
            "before_tick",
            "before_s",
            "before_t",
            "before_rank",
            "rejoin",
            "center_on_track",
            "blue_yield_to",
            "blue_yield_known",
            "first_corner",
            "lateral_towards_m",
            "max_braking_drop_mps",
            "hard_brake",
            "rear_contact_tick",
            "rear_contact_substep",
            "rear_unknown_closing_mps",
            "rear_closing_mps",
            "recent_self_loss",
            "spin_in_window",
            "wheels_off_in_window",
            "retired_in_window",
            "worst_rank",
            "worst_rank_tick",
            "rank_loss_two",
        ] {
            write!(out, ",{prefix}_{field}")?;
        }
    }
    writeln!(out)
}

fn write_event(mut out: impl Write, e: &super::IncidentEvent) -> io::Result<()> {
    let kind = match e.kind {
        super::IncidentKind::Contact => "contact",
        super::IncidentKind::Spin => "spin",
        super::IncidentKind::FourWheelsOff => "four_wheels_off",
        super::IncidentKind::Stopped => "stopped",
        super::IncidentKind::Retired => "retired",
    };
    write!(
        out,
        "{},{kind},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
        e.id,
        e.car,
        optional(e.opponent),
        e.start_tick,
        optional(e.earliest_start_tick),
        optional(e.end_tick),
        optional(e.latest_end_tick),
        e.uncertain,
        optional(e.peak_force_n),
        optional(e.max_closing_mps),
        optional(e.threshold_tick),
        optional(e.initial_substep),
        optional(e.peak_tick),
        optional(e.peak_substep),
        optional(e.fastest_tick),
        optional(e.fastest_substep)
    )?;
    if let Some(f) = e.contact_features {
        write!(
            out,
            ",{},{},{}",
            f.damage_end_tick,
            optional(f.alongside_30),
            optional(f.initial_signed_delta_s)
        )?;
        for r in f.car {
            for value in [
                optional(r.before_tick),
                optional(r.before_s),
                optional(r.before_t),
                optional(r.before_rank),
                optional(r.rejoin),
                optional(r.center_on_track),
                optional(r.blue_yield_to),
                r.blue_yield_known.to_string(),
                optional(r.first_corner),
                optional(r.lateral_towards_m),
                optional(r.max_braking_drop_mps),
                optional(r.hard_brake),
                optional(r.rear_contact_tick),
                optional(r.rear_contact_substep),
                optional(r.rear_unknown_closing_mps),
                optional(r.rear_closing_mps),
                optional(r.recent_self_loss),
                optional(r.spin_in_window),
                optional(r.wheels_off_in_window),
                optional(r.retired_in_window),
                optional(r.worst_rank),
                optional(r.worst_rank_tick),
                optional(r.rank_loss_two),
            ] {
                write!(out, ",{value}")?;
            }
        }
    } else {
        for _ in 0..(3 + 46) {
            write!(out, ",")?;
        }
    }
    writeln!(out)
}

/// Final events from the complete observed-time updates, including those held
/// back from the published queue by an older still-open episode. Sort once by
/// detection key without copying the large feature payloads.
pub(crate) fn write_incidents(mut out: impl Write, log: &IncidentLog) -> io::Result<()> {
    write_event_header(&mut out, false)?;
    let mut completed = log
        .incident_views()
        .iter()
        .filter(|v| v.phase == super::ViewPhase::Complete)
        .map(|v| &v.event)
        .collect::<Vec<_>>();
    completed.sort_unstable_by_key(|e| (e.start_tick, e.kind, e.car, e.opponent));
    for e in completed {
        write_event(&mut out, e)?;
    }
    Ok(())
}

pub(crate) fn write_incident_views(mut out: impl Write, log: &IncidentLog) -> io::Result<()> {
    write_event_header(&mut out, true)?;
    for v in log.incident_views() {
        write!(out, "{},{},", v.observed_tick, v.phase as u32)?;
        write_event(&mut out, &v.event)?;
    }
    Ok(())
}
