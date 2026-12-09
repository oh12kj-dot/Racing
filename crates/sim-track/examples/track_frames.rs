//! APP1 M4: dumps the track's own geometry frames for the UE app's road mesh, so the drawn
//! surface is exactly the surface the cars drive on (`ground_frame_at`, the ground surface, interpolates linearly between
//! these stations). Rendering-side data only; the sim never reads it.
//!
//! cargo run --release -p sim-track --example track_frames -- assets/tracks/aoyama_ring.track.json assets/tracks/aoyama_ring.frames.json
use std::fmt::Write as _;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: track_frames <track.json> <out.json>");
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
        let _ = write!(
            out,
            "[{:.6},{:.6},{:.6},{:.6},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.4},{:.4},{:.9}]{}\n",
            s, f.position.x, f.position.y, f.position.z, f.lateral.x, f.lateral.y, f.lateral.z,
            f.normal.x, f.normal.y, f.normal.z, f.width_left, f.width_right, f.curvature,
            if i + 1 < knots.len() { "," } else { "" }
        );
    }
    out.push_str("]\n}\n");
    std::fs::write(&args[2], out).expect("write");
    eprintln!("{} frames, length {:.3} m -> {}", knots.len(), track.length(), args[2]);
}
