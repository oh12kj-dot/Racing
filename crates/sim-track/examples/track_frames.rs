//! APP1 M4: dumps the track's own geometry frames for the UE app's road mesh, so the drawn
//! surface is exactly the surface the cars drive on (`ground_frame_at`, the ground surface, interpolates linearly between
//! these stations). Rendering-side data only; the sim never reads it.
//!
//! cargo run --release -p sim-track --example track_frames -- assets/tracks/aoyama_ring.track.json assets/tracks/aoyama_ring.frames.json
use std::fmt::Write as _;
#[path = "support/pit_mesh.rs"]
mod pit_mesh;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if !(3..=4).contains(&args.len()) {
        eprintln!("usage: track_frames <track.json> <out.json> [venue.json]");
        std::process::exit(2);
    }
    let track = sim_track::load_track(&args[1]).expect("load track");
    let mut knots = track.geometry_knots();
    knots.retain(|s| *s < track.length());
    let mut out = String::new();
    let _ = write!(
        out,
        "{{\n\"source\": \"{}\",\n\"length\": {:.9},\n\"start_finish_s\": {:.9},\n\"fields\": [\"s\", \"x\", \"y\", \"z\", \"lat_x\", \"lat_y\", \"lat_z\", \"nrm_x\", \"nrm_y\", \"nrm_z\", \"width_left\", \"width_right\", \"curvature\"],\n\"frames\": [\n",
        args[1].replace(std::path::MAIN_SEPARATOR, "/"),
        track.length(),
        track.start_finish_s()
    );
    for (i, s) in knots.iter().enumerate() {
        let f = track.ground_frame_at(*s);
        let _ =
            write!(
            out,
            "[{:.6},{:.6},{:.6},{:.6},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.4},{:.4},{:.9}]{}\n",
            s, f.position.x, f.position.y, f.position.z, f.lateral.x, f.lateral.y, f.lateral.z,
            f.normal.x, f.normal.y, f.normal.z, f.width_left, f.width_right, f.curvature,
            if i + 1 < knots.len() { "," } else { "" }
        );
    }
    out.push(']');
    // The existing two-argument command must not silently drop authored geometry.
    let input = std::path::Path::new(&args[1]);
    let sibling = input
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_suffix(".track.json"))
        .map(|name| input.with_file_name(format!("{name}.venue.json")))
        .filter(|p| p.is_file());
    let explicit = args.get(3).map(std::path::PathBuf::from);
    if let Some(path) = explicit.or(sibling) {
        let source = std::fs::read_to_string(path).expect("read venue");
        let venue = sim_track::venue::VenueSpec::from_json(&source).expect("parse venue");
        let strips = venue.bake(&track).expect("bake venue");
        let mut surfaces = venue
            .bake_surfaces(&track)
            .expect("bake venue surfaces")
            .mesh(&track);
        if let Some(pit_path) = input
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".track.json"))
            .map(|name| input.with_file_name(format!("{name}.pit.json")))
            .filter(|path| path.is_file())
        {
            let json = std::fs::read_to_string(pit_path).expect("read pit");
            let pit = sim_track::PitLaneDef::from_json_str(&json).expect("parse pit");
            assert!(pit.is_valid(track.length()) && pit.box_count > 0);
            // This scene spans S/F. Other tracks are not required to opt into Aoyama's pit detail.
            if input
                .file_name()
                .is_some_and(|name| name == "aoyama_ring.track.json")
            {
                surfaces.extend(pit_mesh::pit_mesh(&track, pit, &strips));
            }
        }
        let _ = write!(
            out,
            ",\n\"venue_barriers\": {},\n\"venue_surfaces\": {}",
            serde_json::to_string(&strips).unwrap(),
            serde_json::to_string(&surfaces).unwrap()
        );
    }
    out.push_str("\n}\n");
    std::fs::write(&args[2], out).expect("write");
    eprintln!(
        "{} frames, length {:.3} m -> {}",
        knots.len(),
        track.length(),
        args[2]
    );
}
