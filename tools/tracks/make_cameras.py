"""APP1 M4: places the trackside long-lens cameras for the UE app (PLAN APP1 §3 M4).

Reads the track frames written by `cargo run --release -p sim-track --example track_frames`
and writes `assets/tracks/<name>.cameras.json`: one rig every SPACING_M of arc length, on the
outside of the coming corner (the side a TV rig would stand on), CLEARANCE_M beyond the road
edge, HEIGHT_M above the local road surface. `s`, `t` (+t = left, CLAUDE.md §6), height and a
nominal focal length per camera; the app pans and zooms to the car it is following.

    python -I tools/tracks/make_cameras.py assets/tracks/aoyama_ring.frames.json assets/tracks/aoyama_ring.cameras.json
"""
import json
import math
import sys

SPACING_M = 230.0
LOOKAHEAD_M = 160.0     # judge the "coming corner" over this much track after the camera
CLEARANCE_M = 22.0      # beyond the road edge
HEIGHT_M = 7.0          # above the local road surface
FOCAL_MM = 200.0        # nominal; the app sets the zoom from the distance to the car
START_OFFSET_M = 60.0   # first rig just after the start/finish line


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    with open(sys.argv[1], encoding="utf-8") as fh:
        data = json.load(fh)
    fields = data["fields"]
    idx = {k: i for i, k in enumerate(fields)}
    frames = data["frames"]
    length = data["length"]
    s_list = [f[idx["s"]] for f in frames]

    def frame_near(s):
        s %= length
        lo, hi = 0, len(s_list) - 1
        while lo < hi:
            mid = (lo + hi + 1) // 2
            if s_list[mid] <= s:
                lo = mid
            else:
                hi = mid - 1
        return frames[lo]

    cams = []
    n = int(length // SPACING_M)
    for k in range(n):
        s = (START_OFFSET_M + k * SPACING_M) % length
        # Mean curvature over the look-ahead: > 0 is a left-hand corner, whose outside is right.
        samples = [frame_near(s + d)[idx["curvature"]] for d in range(0, int(LOOKAHEAD_M), 5)]
        kappa = sum(samples) / len(samples)
        f = frame_near(s)
        if kappa > 1e-4:
            side = "right"
            t = -(f[idx["width_right"]] + CLEARANCE_M)
        else:
            side = "left"
            t = f[idx["width_left"]] + CLEARANCE_M
        cams.append({
            "id": k,
            "s": round(s, 3),
            "t": round(t, 3),
            "height": HEIGHT_M,
            "focal_mm": FOCAL_MM,
            "side": side,
            "mean_curvature": round(kappa, 6),
        })

    out = {
        "source": sys.argv[1].replace("\\", "/"),
        "generator": "tools/tracks/make_cameras.py",
        "spacing_m": SPACING_M,
        "clearance_m": CLEARANCE_M,
        "height_m": HEIGHT_M,
        "note": "t is lateral (+ = left of travel); height is above the road surface at s",
        "cameras": cams,
    }
    with open(sys.argv[2], "w", encoding="utf-8", newline="\n") as fh:
        json.dump(out, fh, indent=1)
        fh.write("\n")
    print(f"{len(cams)} cameras -> {sys.argv[2]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
