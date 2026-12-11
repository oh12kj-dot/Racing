use sim_track::{
    venue::{BarrierSide, BarrierStrip},
    venue_surface::{SurfaceMesh, SurfaceQuad},
    PitLaneDef, Track,
};

/// Bake the same lane/bays sampled by Track::surface_at, split only for the renderer's s intervals.
pub fn pit_mesh(track: &Track, pit: PitLaneDef, walls: &[BarrierStrip]) -> Vec<SurfaceMesh> {
    let apron_walls: Vec<_> = walls
        .iter()
        .filter(|w| {
            w.id.starts_with("pit_outer_")
                || w.id == "pit_entry_wall_transition"
                || w.id == "pit_exit_wall_transition"
        })
        .collect();
    let length = track.length();
    let bay_start = (pit.box_first_s - pit.bay_lead_m).rem_euclid(length);
    let bay_end = (pit.box_s(pit.box_count - 1, length) + pit.bay_lead_m).rem_euclid(length);
    let world = |s: f64, t, h| {
        let f = track.ground_frame_at(s.rem_euclid(length));
        let p = f.position + f.lateral * t + f.normal * h;
        ([p.x, p.y, p.z], [f.normal.x, f.normal.y, f.normal.z])
    };
    let quad = |material, a, b, ta: [f64; 2], tb: [f64; 2], h| {
        let [pa, qa] = ta.map(|t| world(a, t, h));
        let [pb, qb] = tb.map(|t| world(b, t, h));
        SurfaceQuad {
            material,
            vertices: [pa.0, qa.0, pb.0, qb.0],
            normals: [pa.1, qa.1, pb.1, qb.1],
        }
    };
    let knots = track.geometry_knots();
    let mut meshes = Vec::new();
    let approach = apron_walls
        .iter()
        .map(|w| w.stations[0].s)
        .filter(|s| *s > 0.5 * length)
        .fold(pit.entry_start_s, f64::min);
    for (id, start, end) in [
        ("pit_before_sf", approach, length),
        ("pit_after_sf", 0.0, pit.exit_end_s),
    ] {
        let mut points = vec![start, end];
        points.extend(knots.iter().copied().filter(|s| start < *s && *s < end));
        points.extend(
            [bay_start, bay_end, pit.entry_start_s]
                .into_iter()
                .chain(
                    apron_walls
                        .iter()
                        .flat_map(|w| [w.stations[0].s, w.stations.last().unwrap().s]),
                )
                .filter(|s| start < *s && *s < end),
        );
        points.sort_by(f64::total_cmp);
        points.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let mut quads = Vec::new();
        for p in points.windows(2) {
            let (a, b) = (p[0], p[1]);
            let middle = (a + b) * 0.5;
            let is_bay =
                (middle - bay_start).rem_euclid(length) <= (bay_end - bay_start).rem_euclid(length);
            let bands = |s: f64| {
                let f = track.ground_frame_at(s.rem_euclid(length));
                let c = pit
                    .road_center_t(s.rem_euclid(length), length)
                    .expect("in pit road");
                let left = f.width_left;
                let right = -f.width_right;
                let lo = c - pit.lane_half_width;
                let hi = c + pit.lane_half_width;
                let outer = if is_bay {
                    hi.max(pit.box_t + pit.bay_half_width)
                } else {
                    hi
                };
                // Clip to both main-road edges so the racing surface and white lines keep their style.
                (
                    [lo.max(left), outer.max(left)],
                    [lo.min(right), hi.min(right)],
                    hi,
                )
            };
            if pit.on_road(middle, length) {
                let (al, ar, ah) = bands(a);
                let (bl, br, bh) = bands(b);
                for (u, v) in [(al, bl), (ar, br)] {
                    if u[1] > u[0] || v[1] > v[0] {
                        quads.push(quad("pit_asphalt", a, b, u, v, 0.003));
                        let paint = |x: [f64; 2], t: f64| {
                            [(t - 0.10).clamp(x[0], x[1]), t.clamp(x[0], x[1])]
                        };
                        let pa = paint(u, if is_bay { ah } else { u[1] });
                        let pb = paint(v, if is_bay { bh } else { v[1] });
                        if pa[1] > pa[0] || pb[1] > pb[0] {
                            quads.push(quad("pit_line", a, b, pa, pb, 0.012));
                        }
                    }
                }
            }
            // Draw the extension to the actual pit outer wall, including the tapered ends.
            if let Some(wall) = apron_walls
                .iter()
                .find(|w| w.stations[0].s <= middle && middle < w.stations.last().unwrap().s)
            {
                let apron = |s: f64| {
                    let f = track.ground_frame_at(s.rem_euclid(length));
                    let j = wall
                        .stations
                        .partition_point(|p| p.s < s)
                        .clamp(1, wall.stations.len() - 1);
                    let u = (s - wall.stations[j - 1].s)
                        / (wall.stations[j].s - wall.stations[j - 1].s);
                    let get = |i: usize| {
                        let p = wall.stations[i].bottom;
                        sim_math::Vec3::new(p[0], p[1], p[2]) + sim_math::Vec3::Y * 0.03
                    };
                    let edge = (get(j - 1) + (get(j) - get(j - 1)) * u - f.position).dot(f.lateral);
                    [f.width_left + 14.8, edge]
                };
                quads.push(quad("pit_verge", a, b, apron(a), apron(b), -0.031));
            }
        }
        for k in 0..pit.box_count {
            let s = pit.box_s(k, length);
            let low = pit.lane_t + pit.lane_half_width;
            let high = pit.box_t + pit.bay_half_width - 0.1;
            if start < s - 0.07 && s + 0.07 < end && low < high {
                quads.push(quad(
                    "pit_line",
                    s - 0.07,
                    s + 0.07,
                    [low, high],
                    [low, high],
                    0.012,
                ));
            }
        }
        meshes.push(SurfaceMesh {
            id: id.into(),
            side: BarrierSide::Left,
            start_s: start,
            end_s: end,
            overlay: true,
            quads,
        });
    }
    meshes
}
