"""Corner table from the track curvature (docs/commentary-phase456.md 2.1). Reference implementation:
the UE code in CornerTable.h must produce the same table (compared through the voice_corner trace lines).

Usage: py -I corner_table.py [frames.json]   prints the table and checks it against tools/ue_build/corner_reference.json
"""
from __future__ import annotations
import json, math, sys
from pathlib import Path

BOX_M = 40.0
ENTER = 1 / 250.0
LEAVE = 0.6 / 250.0
GAP_M = 40.0
MIN_TURN_DEG = 25.0
HAIRPIN_DEG = 150.0
ESSES_GAP_M = 60.0
FAST_R = 100.0
MAX_CORNERS = 10
APPROACH_M = 150.0
EXIT_M = 150.0
KINDS = ["Fast", "Medium", "Hairpin", "Esses"]


def table(s, kappa, length):
    """s: station arc lengths (ascending, spacing ~constant), kappa: curvature (left positive)."""
    n = len(s)
    ds = length / n
    # 1. box average over BOX_M, wrapping around the lap.
    half = max(1, int(round(BOX_M / ds / 2)))
    smooth = []
    for i in range(n):
        acc = 0.0
        for j in range(-half, half + 1):
            acc += kappa[(i + j) % n]
        smooth.append(acc / (2 * half + 1))
    # 2. segments with hysteresis on |kappa|, starting from a point outside any corner so wrapping is clean.
    start = min(range(n), key=lambda i: abs(smooth[i]))
    segs, cur = [], None
    for k in range(n):
        i = (start + k) % n
        a = abs(smooth[i])
        if cur is None:
            if a >= ENTER:
                cur = [k, k, 1 if smooth[i] > 0 else -1]
        else:
            same = (smooth[i] > 0) == (cur[2] > 0)
            if a >= LEAVE and same:
                cur[1] = k
            elif a >= ENTER and not same:
                segs.append(cur); cur = [k, k, 1 if smooth[i] > 0 else -1]
            elif a < LEAVE:
                segs.append(cur); cur = None
    if cur:
        segs.append(cur)
    # join same-sign segments separated by a short gap
    merged = []
    for sg in segs:
        if merged and merged[-1][2] == sg[2] and (sg[0] - merged[-1][1]) * ds < GAP_M:
            merged[-1][1] = sg[1]
        else:
            merged.append(sg)
    out = []
    for k0, k1, sign in merged:
        idx = [(start + k) % n for k in range(k0, k1 + 1)]
        turn = abs(sum(kappa[i] for i in idx) * ds)
        deg = math.degrees(turn)
        if deg < MIN_TURN_DEG:
            continue
        apex = max(idx, key=lambda i: abs(smooth[i]))
        out.append(dict(s0=s[idx[0]], s1=s[idx[-1]], apex=s[apex], dir=sign, turn_deg=deg,
                        min_r=1 / max(1e-9, abs(smooth[apex]))))
    out.sort(key=lambda c: c["apex"])
    out = out[:MAX_CORNERS]
    for i, c in enumerate(out):
        c["id"] = i + 1
        c["kind"] = 2 if c["turn_deg"] >= HAIRPIN_DEG else (0 if c["min_r"] >= FAST_R else 1)
    for a, b in zip(out, out[1:] + out[:1]):
        gap = (b["s0"] - a["s1"]) % length
        if a["dir"] != b["dir"] and gap <= ESSES_GAP_M and a["kind"] != 2 and b["kind"] != 2:
            a["kind"] = b["kind"] = 3
    return out


def load(path):
    j = json.load(open(path, encoding="utf-8"))
    f = j["fields"]
    si, ki = f.index("s"), f.index("curvature") if "curvature" in f else len(f) - 1
    rows = j["frames"]
    return [r[si] for r in rows], [r[ki] for r in rows], j["length"]


def main():
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2] / "assets/tracks/aoyama_ring.frames.json"
    s, k, length = load(path)
    t = table(s, k, length)
    for c in t:
        print(f"T{c['id']} s0={c['s0']:.0f} s1={c['s1']:.0f} apex={c['apex']:.0f} dir={'L' if c['dir'] > 0 else 'R'} "
              f"turn={c['turn_deg']:.0f} R={c['min_r']:.0f} kind={KINDS[c['kind']]}")
    ref = Path(__file__).with_name("corner_reference.json")
    if ref.exists():
        want = json.load(open(ref, encoding="utf-8"))
        assert len(want) == len(t), (len(want), len(t))
        for w, c in zip(want, t):
            assert abs(w["s0"] - c["s0"]) <= 20 and abs(w["s1"] - c["s1"]) <= 20 and abs(w["apex"] - c["apex"]) <= 20, (w, c)
            assert w["dir"] == c["dir"] and w["kind"] == KINDS[c["kind"]], (w, c)
        print("corner_table: matches corner_reference.json")


if __name__ == "__main__":
    main()
