"""Read-only, same-time footprint screen for a known Aoyama return witness.

Example: python tools/audit_return_footprints.py target/exp/TRIAL.csv 10 12 92 102

Dimensions are those of the expanded spectator GT3 grid. The output is an
axis-projected body estimate, not mesh overlap or permission to accelerate.
The route, steering, grip and observed-traffic checks remain separate.
"""
import argparse
import csv
from dataclasses import dataclass
import json
import math
from pathlib import Path

STYLES = ("crest", "flare", "ridge", "mesa", "ion", "ridge")
HZ = 60
PADDING_M = 0.30
REAR_BUMPER_M = 2.0


@dataclass(frozen=True)
class Pose:
    s: float
    t: float
    heading: float
    paint: float
    speed: float
    brake: float
    decision: str
    phase: str
    mode: str

    def extents(self, car):
        hl, hw = car
        sine = abs(math.sin(self.heading))
        cosine = abs(math.cos(self.heading))
        return hl * cosine + hw * sine, hl * sine + hw * cosine


def dimensions(assets, car):
    name = "gt3_" + STYLES[(car - 1) % len(STYLES)] + ".spec.json"
    d = json.loads((assets / "vehicles" / name).read_bytes())["dimensions"]
    return d["length"] / 2, d["width"] / 2


def read(file, window, ids):
    frames = {}
    with file.open(encoding="utf-8-sig", newline="") as csv_file:
        for r in csv.DictReader(csv_file):
            tick = int(r["tick"])
            if tick > window[1]:
                break
            car = int(r["car"])
            if tick < window[0] or car not in ids:
                continue
            p = [float(r[k]) for k in ("s", "t", "heading", "paint", "v", "br")]
            if not all(map(math.isfinite, p)):
                raise ValueError(f"non-finite car {car} at tick {tick}")
            frame = frames.setdefault(tick, {})
            if car in frame:
                raise ValueError(f"duplicate car {car} at tick {tick}")
            frame[car] = Pose(*p, r["attack"], r["return"], r["mode"])
    for tick, frame in frames.items():
        if set(frame) != ids:
            raise ValueError(f"missing frame match at tick {tick}")
    return frames


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("csv", type=Path)
    p.add_argument("ego", choices=range(1, 25), type=int)
    p.add_argument("rear", choices=range(1, 25), type=int)
    p.add_argument("start", type=float)
    p.add_argument("end", type=float)
    p.add_argument("--assets", type=Path, default=Path("assets"))
    p.add_argument("--all", action="store_true", help="print all matching frames")
    a = p.parse_args()
    if a.ego == a.rear or not all(map(math.isfinite, (a.start, a.end))) or not 0 <= a.start < a.end:
        p.error("expected distinct cars and a positive clipped window")
    try:
        frames = read(a.csv, (round(a.start * HZ), round(a.end * HZ)), {a.ego, a.rear})
        ego, rear = dimensions(a.assets, a.ego), dimensions(a.assets, a.rear)
    except (OSError, ValueError, KeyError, csv.Error) as err:
        p.error(str(err))
    ready = []
    first = None
    count = 0
    for tick, pair in frames.items():
        x, y = pair[a.ego], pair[a.rear]
        if abs(x.s - y.s) > 100:
            p.error("snapshot not local; clip strictly to one corner (wrap not supported)")
        l, w = x.extents(ego)
        r_l, r_w = y.extents(rear)
        bumper = x.s - y.s - l - r_l
        side = abs(x.t - y.t) - w - r_w
        paint = x.paint - w
        ok = paint >= PADDING_M and (bumper >= REAR_BUMPER_M or side >= PADDING_M)
        if x.phase == "path_in_motion":
            text = f"+{tick/HZ:.3f}s bumper={bumper:+.3f} side={side:+.3f} paint={paint:+.3f}m " \
                   f"v={x.speed:.2f}/{y.speed:.2f}km/h br={x.brake:.3f}/{y.brake:.3f}"
            if first is None:
                first = text
            if x.mode == "FreeAir" and x.decision == "release_yield":
                count += 1
                if a.all:
                    print(text, "passes coarse screen" if ok else "below margin")
                if ok:
                    ready.append(text)
    print("first motion:", first or "not observed")
    print(f"free-air moving-return frames={count}, with static reserves={len(ready)}")
    if ready:
        print("first coarse pass:", ready[0])


if __name__ == "__main__":
    main()
