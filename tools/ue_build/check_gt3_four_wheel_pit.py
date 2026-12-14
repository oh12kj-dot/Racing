"""Check a native eight-lap GT3 service capture (see spectator-pit-crew-animation.md)."""
from pathlib import Path
import sys


def read(path):
    return dict(line.split("=", 1) for line in path.read_text(encoding="utf-8-sig").splitlines() if "=" in line)


def audit(folder):
    def report(tag):
        return read(folder / ("crew.txt." + tag))

    for tag, expected_mask in (
        ("front", 3), ("front_new", 3), ("rear", 12), ("rear_new", 12),
        ("front_repeat", 3), ("other_front", 3), ("other_rear", 12),
    ):
        r = report(tag)
        assert int(r["selected_off_mask"]) == expected_mask, (tag, r)
        assert int(r["selected_workers"]) == 3, (tag, r)
        assert abs(float(r["selected_body_lift_cm"]) - 9.) < .05, (tag, r)
        assert abs(float(r["selected_hub_lift_cm"]) - 5.) < .05, (tag, r)
        assert float(r["gt3_selected_leg_gap_cm"]) >= 0., (tag, r)
        assert float(r["gt3_selected_axial_room_cm"]) >= 32., (tag, r)
        print(tag, expected_mask, r["gt3_selected_leg_gap_cm"], r["gt3_selected_axial_room_cm"])
    for tag in ("arrival", "signal", "clear"):
        r = report(tag)
        assert int(r["selected_off_mask"]) == 0, (tag, r)
        assert float(r["selected_body_lift_cm"]) == 0., (tag, r)
        assert float(r["selected_hub_lift_cm"]) == 0., (tag, r)
    assert report("front")["pose_hash"] == report("front_repeat")["pose_hash"]
    race = read(folder / "race.txt")
    assert race["cars"] == "24"
    assert race["starved_frames"] == "0" and race["non_finite"] == "0"
    print("four wheel detach/reattach, mirrored crews, original frames and repeat seek: OK")


if __name__ == "__main__":
    audit(Path(sys.argv[1]))
