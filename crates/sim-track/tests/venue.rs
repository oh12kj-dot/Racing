use sim_math::Vec3;
use sim_track::venue::{BarrierSide, BarrierStation, BarrierStrip, VenueSpec};
use sim_track::venue_sweep::BodySweep;

fn wall() -> BarrierStrip {
    BarrierStrip {
        id: "test_wall".into(),
        side: BarrierSide::Right,
        two_sided: false,
        keep_legacy_boards: false,
        stations: [-5.0, 0.0, 5.0]
            .into_iter()
            .enumerate()
            .map(|(i, z)| BarrierStation {
                s: i as f64 * 5.0,
                bottom: [0.0, 0.0, z],
                top: [0.0, 1.1, z],
                inward: [1.0, 0.0, 0.0],
            })
            .collect(),
    }
}

fn cross(z: f64) -> BodySweep {
    BodySweep {
        start: Vec3::new(8.0, 0.6, z),
        end: Vec3::new(-8.0, 0.6, z),
        heading: Vec3::X,
        half_length: 2.3,
        half_width: 1.0,
        half_height: 0.5,
    }
}

#[test]
fn crosses_wall_even_with_no_endpoint_overlap() {
    let walls = [wall()];
    let hit = cross(-2.0).first_hit(&walls).unwrap();
    assert!((hit.fraction - (8.0 - 2.3) / 16.0).abs() < 1e-12);
    assert_eq!(hit.inward, Vec3::X);
    assert_eq!(hit.segment, 0);
}

#[test]
fn glancing_contact_across_seam_is_reproducible() {
    let walls = [wall()];
    let sweep = BodySweep {
        start: Vec3::new(1.5, 0.6, -3.0),
        end: Vec3::new(0.5, 0.6, 3.0),
        heading: Vec3::Z,
        ..cross(0.0)
    };
    let hits: Vec<_> = (0..10)
        .map(|_| {
            let hit = sweep.first_hit(&walls).unwrap();
            (hit.fraction.to_bits(), hit.segment)
        })
        .collect();
    assert!(hits.windows(2).all(|p| p[0] == p[1]));
    assert_eq!(hits[0].0, 0.5_f64.to_bits());
}

#[test]
fn high_and_beyond_end_and_parallel_clearance_are_not_hits() {
    let walls = [wall()];
    assert!(cross(6.02).first_hit(&walls).is_none());
    let high = BodySweep {
        start: Vec3::new(8.0, 2.0, 0.0),
        end: Vec3::new(-8.0, 2.0, 0.0),
        ..cross(0.0)
    };
    assert!(high.first_hit(&walls).is_none());
    let parallel = BodySweep {
        start: Vec3::new(1.1, 0.6, -6.0),
        end: Vec3::new(1.1, 0.6, 6.0),
        heading: Vec3::Z,
        ..cross(0.0)
    };
    assert!(parallel.first_hit(&walls).is_none());
}

#[test]
fn aoyama_wall_matches_export_leaves_pit_and_racing_line_clear() {
    let definition = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let track = sim_track::Track::build(&definition).unwrap();
    let venue = VenueSpec::from_json(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap();
    let strips = venue.bake(&track).unwrap();
    let exported: serde_json::Value = serde_json::from_str(include_str!(
        "../../../assets/tracks/aoyama_ring.frames.json"
    ))
    .unwrap();
    let baked = serde_json::to_value(&strips).unwrap();
    let view = |v: &serde_json::Value| v.as_array().unwrap().len();
    assert_eq!(view(&exported["venue_barriers"]), view(&baked));
    assert_eq!(exported["venue_barriers"][0]["id"], baked[0]["id"]);
    assert_eq!(exported["venue_barriers"][0]["side"], baked[0]["side"]);
    let rendered = exported["venue_barriers"][0]["stations"]
        .as_array()
        .unwrap();
    assert_eq!(rendered.len(), strips[0].stations.len());
    for (drawn, exact) in rendered.iter().zip(&strips[0].stations) {
        assert!((drawn["s"].as_f64().unwrap() - exact.s).abs() < 1e-7);
        for (key, coords) in [
            ("bottom", exact.bottom),
            ("top", exact.top),
            ("inward", exact.inward),
        ] {
            for (axis, value) in coords.into_iter().enumerate() {
                let difference = drawn[key][axis].as_f64().unwrap() - value;
                assert!(difference.abs() < 1e-7, "{key}[{axis}]: {difference}");
            }
        }
    }
    assert_eq!(strips.len(), 18);
    let s = strips.iter().find(|b| b.id == "hairpin_outside").unwrap();
    assert_eq!(s.side, BarrierSide::Right);
    assert_eq!(s.stations.first().unwrap().s, 3300.0);
    assert_eq!(s.stations.last().unwrap().s, 3355.0);
    assert!(s.stations.windows(2).all(|p| p[1].s - p[0].s <= 0.51));
    let mid = &s.stations[s.stations.len() / 2];
    let bottom = Vec3::new(mid.bottom[0], mid.bottom[1], mid.bottom[2]);
    let n = Vec3::new(mid.inward[0], 0.0, mid.inward[2]);
    let center = bottom + Vec3::Y * 0.6;
    let into_wall = BodySweep {
        start: center + n * 5.0,
        end: center - n * 5.0,
        heading: -n,
        ..cross(0.0)
    };
    let hit = into_wall.first_hit(&strips).unwrap();
    assert_eq!(hit.barrier_id, "hairpin_outside");
    assert!(hit.fraction > 0.1 && hit.fraction < 0.5);
    assert!(hit.inward.dot(n) > 0.98);
    for k in [200.0, 3300.0, 3325.0, 3355.0, 3680.0] {
        let a = track.ground_frame_at(k).position + Vec3::Y * 0.6;
        let b = track.ground_frame_at(k + 0.4).position + Vec3::Y * 0.6;
        assert!(BodySweep {
            start: a,
            end: b,
            heading: b - a,
            ..cross(0.0)
        }
        .first_hit(&strips)
        .is_none());
    }
}

#[test]
fn rejects_invalid_interval_and_overlapping_same_side() {
    let definition = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let track = sim_track::Track::build(&definition).unwrap();
    let json = include_str!("../../../assets/tracks/aoyama_ring.venue.json");
    let bad = json.replace("3355.0", "10.0");
    assert!(VenueSpec::from_json(&bad).unwrap().bake(&track).is_err());
    let mut overlapping: serde_json::Value = serde_json::from_str(json).unwrap();
    let array = overlapping["barriers"].as_array_mut().unwrap();
    let mut copy = array[0].clone();
    copy["id"] = "second_wall".into();
    array.push(copy);
    assert!(VenueSpec::from_json(&overlapping.to_string())
        .unwrap()
        .bake(&track)
        .is_err());
}
#[test]
fn aoyama_venue_surface_quads_match_the_render_export() {
    let definition = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let track = sim_track::Track::build(&definition).unwrap();
    let spec = VenueSpec::from_json(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap();
    let mesh = spec.bake_surfaces(&track).unwrap().mesh(&track);
    let exported: serde_json::Value = serde_json::from_str(include_str!(
        "../../../assets/tracks/aoyama_ring.frames.json"
    ))
    .unwrap();
    let list = exported["venue_surfaces"].as_array().unwrap();
    assert_eq!(
        list.iter().filter(|s| s["overlay"] != true).count(),
        mesh.len()
    );
    for (json, surface) in list.iter().zip(mesh) {
        assert_eq!(json["id"], surface.id);
        let quads = json["quads"].as_array().unwrap();
        assert_eq!(quads.len(), surface.quads.len());
        for (actual, expected) in quads.iter().zip(surface.quads) {
            assert_eq!(actual["material"], expected.material);
            for (key, exact) in [
                ("vertices", expected.vertices),
                ("normals", expected.normals),
            ] {
                for (i, value) in exact.into_iter().enumerate() {
                    for (j, v) in value.into_iter().enumerate() {
                        assert!((actual[key][i][j].as_f64().unwrap() - v).abs() < 1e-7);
                    }
                }
            }
        }
    }
}

#[path = "../examples/support/pit_mesh.rs"]
mod pit_mesh;

#[test]
fn pit_render_export_and_wall_seams_match_the_source() {
    let def = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let track = sim_track::Track::build(&def).unwrap();
    let pit = sim_track::PitLaneDef::from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.pit.json"
    ))
    .unwrap();
    let walls = VenueSpec::from_json(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap()
    .bake(&track)
    .unwrap();
    let exported: serde_json::Value = serde_json::from_str(include_str!(
        "../../../assets/tracks/aoyama_ring.frames.json"
    ))
    .unwrap();
    for stem in ["main_straight_outer", "pit_outer", "pit_divider"] {
        let a = walls
            .iter()
            .find(|w| w.id == format!("{stem}_before_sf"))
            .unwrap()
            .stations
            .last()
            .unwrap();
        let b = walls
            .iter()
            .find(|w| w.id == format!("{stem}_after_sf"))
            .unwrap()
            .stations
            .first()
            .unwrap();
        assert_eq!(a.s, track.length());
        assert_eq!(b.s, 0.0);
        assert_eq!(a.bottom, b.bottom);
        assert_eq!(a.top, b.top);
    }
    let draw = exported["venue_barriers"].as_array().unwrap();
    for (actual, source) in draw.iter().zip(&walls) {
        assert_eq!(actual["id"], source.id);
        let points = actual["stations"].as_array().unwrap();
        assert_eq!(points.len(), source.stations.len());
        for (p, s) in points.iter().zip(&source.stations) {
            assert!((p["s"].as_f64().unwrap() - s.s).abs() < 1e-7);
            for (key, coords) in [("bottom", s.bottom), ("top", s.top), ("inward", s.inward)] {
                for (i, v) in coords.into_iter().enumerate() {
                    assert!((p[key][i].as_f64().unwrap() - v).abs() < 1e-7);
                }
            }
        }
    }
    let overlays = pit_mesh::pit_mesh(&track, pit, &walls);
    let list = exported["venue_surfaces"].as_array().unwrap();
    assert_eq!(list.len(), 10);
    for (actual, reference) in list.iter().filter(|s| s["overlay"] == true).zip(&overlays) {
        assert_eq!(actual["overlay"], true);
        let quads = actual["quads"].as_array().unwrap();
        assert_eq!(quads.len(), reference.quads.len());
        for (q, e) in quads.iter().zip(&reference.quads) {
            assert_eq!(q["material"], e.material);
            for (i, p) in e.vertices.iter().enumerate() {
                for (j, v) in p.iter().enumerate() {
                    assert!((q["vertices"][i][j].as_f64().unwrap() - v).abs() < 1e-7);
                }
            }
        }
    }
    // The collision layer (not merely the blue visual meshes) must leave
    // all garage portals open from their working bay. Check five paths per
    // garage, including those after the s/f seam.
    let front = pit.garage_front_t.unwrap();
    for box_index in 0..pit.box_count {
        let s = pit.box_s(box_index, track.length());
        for ds in [-3.5, -1.0, 0.0, 1.0, 3.5] {
            let f = track.ground_frame_at((s + ds).rem_euclid(track.length()));
            let at = |t| f.position + f.lateral * t + Vec3::Y * 0.6;
            let sweep = BodySweep {
                start: at(pit.box_t),
                end: at(front + 0.3),
                heading: f.lateral,
                ..cross(0.0)
            };
            assert!(
                sweep.first_hit(&walls).is_none(),
                "garage {box_index}, path {ds} obstructed"
            );
        }
    }
    // At the two openings the divider is absent; along the divider both paths are clear.
    for wall in walls.iter().filter(|w| w.two_sided) {
        let a = wall.stations.first().unwrap().s;
        let b = wall.stations.last().unwrap().s;
        assert!(a == 0.0 || a > pit.entry_start_s + 70.0);
        assert!(b == track.length() || b < pit.exit_end_s - 300.0);
        for st in &wall.stations {
            let s = st.s.rem_euclid(track.length());
            let white = track.ground_frame_at(s).width_left;
            assert!(
                pit.road_center_t(s, track.length()).unwrap() - pit.lane_half_width
                    > white + 2.25 + 0.45
            );
        }
    }
}

#[test]
fn perimeter_covers_both_sides_without_gaps_or_wall_jumps() {
    let def = sim_track::track_from_json_str(include_str!(
        "../../../assets/tracks/aoyama_ring.track.json"
    ))
    .unwrap();
    let track = sim_track::Track::build(&def).unwrap();
    let walls = VenueSpec::from_json(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap()
    .bake(&track)
    .unwrap();
    for side in [BarrierSide::Left, BarrierSide::Right] {
        let mut perimeter: Vec<_> = walls
            .iter()
            .filter(|w| w.side == side && !w.two_sided)
            .collect();
        perimeter.sort_by(|a, b| a.stations[0].s.total_cmp(&b.stations[0].s));
        assert_eq!(perimeter[0].stations[0].s, 0.0);
        assert_eq!(
            perimeter.last().unwrap().stations.last().unwrap().s,
            track.length()
        );
        for (a, b) in perimeter.iter().zip(perimeter.iter().cycle().skip(1)) {
            let last = a.stations.last().unwrap();
            let first = b.stations.first().unwrap();
            assert_eq!(last.s.rem_euclid(track.length()), first.s);
            for k in 0..3 {
                assert!(
                    (last.bottom[k] - first.bottom[k]).abs() < 1e-8,
                    "gap: {} {}",
                    a.id,
                    b.id
                );
                assert!(
                    (last.top[k] - first.top[k]).abs() < 1e-8,
                    "height jump: {} {}",
                    a.id,
                    b.id
                );
            }
        }
    }
    // The entire outer perimeter stays outside the racing boundaries, even on the
    // tight inside of the hairpin where a fixed offset would fold over itself.
    for wall in walls.iter().filter(|w| !w.two_sided) {
        for spot in &wall.stations {
            let f = track.ground_frame_at(spot.s);
            let p = Vec3::new(spot.bottom[0], spot.bottom[1] + 0.03, spot.bottom[2]);
            let t = (p - f.position).dot(f.lateral);
            let edge = if wall.side == BarrierSide::Left {
                f.width_left
            } else {
                f.width_right
            };
            assert!(t.abs() >= edge + 2.0 - 1e-7, "{} @ {}", wall.id, spot.s);
        }
    }
}
