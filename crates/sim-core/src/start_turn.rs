//! Where the first corner of each course ends, by its shape (as the baked lines, never by name).
use crate::racing_line::track_hash;
use sim_track::Track;

struct Entry {
    /// [`track_hash`].
    track: u64,
    /// Distance from the start/finish line, see [`Track::set_start_turn_exit_m`].
    exit_m: f64,
    /// [`Track::set_asphalt_grip`].
    asphalt_grip: f64,
}

const ENTRIES: &[Entry] = &[
    // Aoyama Ring. The accepted races use 280 m. The line runs widest after the corner at 288 m.
    Entry {
        track: 0x78e69259156ca31f,
        exit_m: 280.0,
        asphalt_grip: 1.0,
    },
    // Hayakaze Speedway, measured on the circuits bake. Measure again when the line or shape changes.
    Entry {
        track: 0x17229e61b613b195,
        exit_m: 915.0,
        asphalt_grip: 1.0,
    },
    // Tsuzura Park: the baked lines run widest after corner one here. Measure again when the line or shape changes.
    Entry {
        track: 0x47dadcd39bc5ae44,
        exit_m: 230.0,
        asphalt_grip: 1.0,
    },
    // Akarimachi Street Circuit: dusty street asphalt.
    Entry {
        track: 0xbade358b65f1d2fc,
        exit_m: 280.0,
        asphalt_grip: 0.97,
    },
    // Yamabiko Ridge: the baked lines run widest here after corner one.
    Entry {
        track: 0x79d2b99b5193216f,
        exit_m: 640.0,
        asphalt_grip: 1.0,
    },
];

/// Gives a known course its values, unless the caller has set them. `World` does this itself; the
/// line bake calls it so that its speed plans use the same grip as the race.
pub fn attach_course_values(track: &mut Track) {
    let hash = track_hash(track);
    let Some(e) = ENTRIES.iter().find(|e| e.track == hash) else {
        return;
    };
    if track.start_turn_exit_m() == 0.0 {
        track.set_start_turn_exit_m(e.exit_m);
    }
    if track.asphalt_grip() == 1.0 {
        track.set_asphalt_grip(e.asphalt_grip);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::World;
    use sim_track::surface::SurfaceCondition;

    fn aoyama() -> sim_track::TrackDefinition {
        sim_track::track_from_json_str(include_str!(
            "../../../assets/tracks/aoyama_ring.track.json"
        ))
        .unwrap()
    }

    fn in_a_world(track: Track) -> f64 {
        World::with_surface_condition(track, SurfaceCondition::Dry)
            .track()
            .start_turn_exit_m()
    }

    #[test]
    fn the_value_goes_by_the_shape_not_the_name() {
        let mut def = aoyama();
        assert_eq!(in_a_world(Track::build(&def).unwrap()), 280.0);
        def.name = "Other Ring".into();
        assert_eq!(in_a_world(Track::build(&def).unwrap()), 280.0);
    }

    #[test]
    fn an_unlisted_shape_has_no_value_and_a_given_value_stays() {
        let mut def = aoyama();
        for p in &mut def.centerline {
            p.x *= 0.8;
            p.z *= 0.8;
        }
        assert_eq!(in_a_world(Track::build(&def).unwrap()), 0.0);
        let mut track = Track::build(&aoyama()).unwrap();
        track.set_start_turn_exit_m(123.0);
        assert_eq!(in_a_world(track), 123.0);
    }

    /// A course that can be raced on its baked lines must not silently end its grid columns at
    /// the line.
    #[test]
    fn every_course_with_a_baked_line_has_its_value() {
        for line in crate::baked_lines::LINES
            .iter()
            .chain(crate::hayakaze_bakes::LINES)
            .chain(crate::tsuzura_bakes::LINES)
            .chain(crate::akarimachi_bakes::LINES)
            .chain(crate::yamabiko_bakes::LINES)
        {
            let entry = ENTRIES.iter().find(|e| e.track == line.track);
            assert!(
                entry.is_some_and(|e| e.exit_m > 0.0),
                "no start turn value for track {:#018x}",
                line.track
            );
        }
    }
}
