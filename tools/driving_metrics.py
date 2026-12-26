"""Racecraft metrics M1-M5, safety and flow from drive_review CSV + log (step 6, 10 Hz).

    py tools/driving_metrics.py ARM_DIR [-j JOBS] [--out FILE]

ARM_DIR holds <mode>/<seed>/race.csv and race.log. Writes ARM_DIR/metrics.json (one entry per race,
with the occurrences of M2, M3 and the group losses) and prints one table row per mode.
The definitions are fixed in docs/driving/baseline.md; do not change them between arms.
"""
import argparse
import csv
import json
import re
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np

CARS, DT, LAP_M = 24, 0.1, 4138.9
# Speed [km/h] of one car alone per 10 m, from solo_hash (laps 2-5, cars 1 and 12).
SOLO = json.loads(Path(__file__).with_name("driving_solo_pace.json").read_text())
STATIONS = [300, 500, 700, 900, 1000]
BRAKE_ZONES = {"T2": 1400, "T3": 1790, "Hairpin": 3175, "Final": 3505}
# Location names by station: [from, to) of each name.
PLACES = [("T1", 0, 250), ("S1-straight", 250, 1300), ("T2", 1300, 1700), ("T3", 1700, 2100),
          ("Back", 2100, 3050), ("Hairpin", 3050, 3450), ("Final", 3450, 3750), ("Main", 3750, 9999)]
BAND_M, GAP_S = 1.5, 1.0
CAR_CAUSES = {"TrafficSafety", "FollowingGap", "BrakingAvoidanceGap", "StaleTraffic", "StartYield",
              "AbortFeasibility", "LeadBraking", "EngagementAbort", "GreenPreparation"}
CAR_PEDALS = {"SafetyFeedForward", "OverlapSafety", "GreenPreparation"}
TRYING = {"Attack", "Alongside", "Complete"}
TEXT = {"restriction", "thSource", "brSource", "mode", "attack", "setup", "return", "phase", "owner",
        "pathKind", "avoid"}


def load(path):
    with open(path, newline="") as f:
        rows = csv.reader(f)
        head = next(rows)
        rows = list(rows)
    cols = list(zip(*rows))
    tick = np.array(cols[0], dtype=np.int64)
    car = np.array(cols[1], dtype=np.int64) - 1
    frame = tick // 6 - tick[0] // 6
    n = int(frame[-1]) + 1
    d = {}
    for name, col in zip(head, cols):
        if name in TEXT:
            a = np.full((n, CARS), "", dtype=object)
            a[frame, car] = col
        else:
            a = np.full((n, CARS), np.nan)
            a[frame, car] = np.array(col, dtype=float)
        d[name] = a
    d["time"] = (np.arange(n) + tick[0] // 6) * DT
    return d


def runs(mask, bridge=0):
    """[start, end) of the true runs; gaps up to `bridge` frames are joined."""
    e = np.flatnonzero(np.diff(np.concatenate(([0], mask.astype(np.int8), [0]))))
    out = []
    for a, b in zip(e[::2], e[1::2]):
        if out and a - out[-1][1] <= bridge:
            out[-1][1] = int(b)
        else:
            out.append([int(a), int(b)])
    return out


def band(ts):
    """(most cars in a 1.5 m band, std of t, number of 1.5 m bands covering every car)."""
    ts = np.sort(np.asarray(ts))
    if len(ts) == 0:
        return 0, 0.0, 0
    most = max(int(np.searchsorted(ts, t + BAND_M, "right")) - i for i, t in enumerate(ts))
    bands, end = 0, -np.inf
    for t in ts:
        if t > end:
            bands, end = bands + 1, t + BAND_M
    return most, float(ts.std()), bands


def line_offset(d):
    """t of the body centre less the usual line there (the race's median t from lap 2, 10 m bins):
    two cars in one lane are at the same offset, also where the line crosses the road."""
    t = d["t"] + d["cx"] * np.sin(d["heading"])
    bins = np.where(np.isfinite(d["s"]), d["s"], 0).astype(int) // 10
    use = np.isfinite(t) & (d["lap"] >= 2) & (d["pit"] == 0)
    n = bins.max() + 1
    line = np.array([np.median(t[use & (bins == b)]) if (use & (bins == b)).any() else np.nan
                     for b in range(n)])
    ok = np.isfinite(line)
    line = np.interp(np.arange(n), np.flatnonzero(ok), line[ok])
    return t - np.interp(np.where(np.isfinite(d["s"]), d["s"], 0) / 10 - 0.5, np.arange(n), line)


def place(u):
    s = u % LAP_M
    return next(n for n, a, b in PLACES if a <= s < b)


def analyse(d, log, mode):
    t, s, v = d["time"], d["s"], d["v"] / 3.6
    n = len(t)
    # Distance from the start line, unwrapped: negative on the grid.
    u = np.full_like(s, np.nan)
    for c in range(CARS):
        ok = np.flatnonzero(np.isfinite(s[:, c]))
        if len(ok):
            x = s[ok, c]
            step = np.diff(x)
            step -= LAP_M * np.round(step / LAP_M)
            first = x[0] - (LAP_M if d["lap"][ok[0], c] == 0 and x[0] > LAP_M / 2 else 0)
            u[ok, c] = first + np.concatenate(([0], np.cumsum(step)))
    h, hl, hw, cx = d["heading"], d["hl"], d["hw"], d["cx"]
    bs, bt = u + cx * np.cos(h), d["t"] + cx * np.sin(h)  # body centre
    ex = hl * np.abs(np.cos(h)) + hw * np.abs(np.sin(h))
    ey = hl * np.abs(np.sin(h)) + hw * np.abs(np.cos(h))
    track = np.isfinite(u) & (d["pit"] == 0)
    free = np.fmin(np.fmin(d["fpCap"], d["fpCorner"]), np.fmin(d["fpHorizon"], d["fpPace"])) / 3.6

    def crossing(c, x):
        """Fractional frame at which car c first passes distance x."""
        k = np.flatnonzero((u[1:, c] >= x) & (u[:-1, c] < x))
        return k[0] + (x - u[k[0], c]) / (u[k[0] + 1, c] - u[k[0], c]) if len(k) else np.nan

    def at(a, c, k):
        i = int(k)
        return a[i, c] + (k - i) * (a[i + 1, c] - a[i, c])

    out = {}
    # ---- M1
    m1 = {}
    laps = int(np.nanmax(d["lap"]))
    marks = [(f"s{x}", 1, x) for x in STATIONS]
    marks += [(z, k, x) for k in range(1, laps + 1) for z, x in BRAKE_ZONES.items()]
    for name, lap, x in marks:
        ks = [(c, crossing(c, x + (lap - 1) * LAP_M)) for c in range(CARS)]
        ts = [at(d["t"], c, k) for c, k in ks if np.isfinite(k) and track[int(k), c]]
        m1[f"L{lap}-{name}"] = band(ts)
    out["m1"] = m1

    # ---- leads: the nearest car ahead whose body overlaps the ego's lane (bodies +0.3 m)
    lead = np.full((n, CARS), -1)
    gap = np.full((n, CARS), np.inf)
    alongside_s, blocked = 0.0, 0
    ds_all = bs[:, None, :] - bs[:, :, None]  # [frame, ego, other]
    ds_all -= LAP_M * np.round(ds_all / LAP_M)
    dt_all = np.abs(bt[:, None, :] - bt[:, :, None])
    lane = line_offset(d)
    dl_all = np.abs(lane[:, None, :] - lane[:, :, None])
    both = track[:, None, :] & track[:, :, None]
    both[:, range(CARS), range(CARS)] = False
    sx = ex[:, None, :] + ex[:, :, None]
    sy = ey[:, None, :] + ey[:, :, None]
    with np.errstate(invalid="ignore"):
        cand = np.where(both & (ds_all > 0) & (dl_all < sy + 0.3), ds_all - sx, np.inf)
        lead = np.where(np.isfinite(cand).any(2), cand.argmin(2), -1)
        gap = np.maximum(cand.min(2), 0) / np.maximum(v, 2.0)
        overlap = both & (np.abs(ds_all) < sx)
        # ---- M4
        edge = dt_all - sy
        side = overlap & (edge >= 0) & (edge <= 1.5)
    first60 = t <= 60
    alongside_s = float(side[first60].sum() / 2 * DT)
    grid = d["pos"][0]
    ends = np.array([crossing(c, LAP_M) for c in range(CARS)])
    rank = np.argsort(np.argsort(np.where(np.isfinite(ends), ends, 1e9))) + 1
    out["m4"] = {"alongside_s": alongside_s, "shuffle": float(np.abs(grid - rank).sum()),
                 "bands_first_braking": m1["L1-T2"][2]}

    # ---- M2
    follow = track & (lead >= 0) & (gap <= GAP_S)
    lead_v = np.take_along_axis(v, np.maximum(lead, 0), 1)
    # The follower's own free pace at the place where the car ahead is (its median over the race,
    # 10 m bins, at most what one car alone really reaches): a car ahead that merely brakes first for the corner is not a slower car.
    bins = (np.where(np.isfinite(s), s, 0) // 10).astype(int)
    pace = np.full((CARS, bins.max() + 1), np.nan)
    for c in range(CARS):
        good = np.isfinite(free[:, c]) & track[:, c]
        order = np.argsort(bins[good, c], kind="stable")
        b, start = np.unique(bins[good, c][order], return_index=True)
        pace[c, b] = [np.median(x) for x in np.split(free[good, c][order], start[1:])]
    wet = "W" in mode
    solo = np.array(SOLO[{"W": "G"}.get(mode[0], mode[0]) + ("wet" if wet else "dry")]) / 3.6
    pace[:, :len(solo)] = np.fmin(pace[:, :len(solo)], solo[:pace.shape[1]])
    at_lead = pace[np.arange(CARS), np.take_along_axis(bins, np.maximum(lead, 0), 1)]
    with np.errstate(invalid="ignore"):
        faster = follow & (at_lead >= lead_v + 2.0)
    size = np.zeros((n, CARS), dtype=int)
    for k in np.flatnonzero(follow.any(1)):
        root = np.arange(CARS)
        for c in np.flatnonzero(follow[k]):
            seen = 0
            r = c
            while follow[k, r] and seen < CARS:
                r, seen = lead[k, r], seen + 1
            root[c] = r
        size[k] = np.bincount(root, minlength=CARS)[root]
    queue = faster & (size >= 3)
    episodes, never = [], []
    for c in range(CARS):
        for a, b in runs(queue[:, c], 5):
            if b - a >= 50:
                episodes.append([c + 1, float(t[a]), float(queue[a:b, c].sum() * DT), float(u[a, c])])
        for j in range(CARS):
            for a, b in runs(faster[:, c] & (lead[:, c] == j), 5):
                if b - a < 100:
                    continue
                w = slice(a, min(b + 10, n))
                tried = any(p in TRYING for p in d["phase"][w, c])
                with np.errstate(invalid="ignore"):
                    out_of_lane = (np.abs(ds_all[w, c, j]) < 60) & (dl_all[w, c, j] > sy[w, c, j])
                if not tried and not out_of_lane.any() and not overlap[w, c, j].any():
                    never.append([c + 1, j + 1, float(t[a]), (b - a) * DT, float(u[a, c])])
    out["m2"] = {"queue_s": sum(e[2] for e in episodes),
                 "queue_after30_s": sum(e[2] for e in episodes if e[1] >= 30),
                 "never_n": len(never), "never_s": sum(e[3] for e in never),
                 "episodes": episodes, "never": never}

    # ---- M3
    cause = np.isin(d["restriction"].astype(str), list(CAR_CAUSES))
    cause |= np.isin(d["brSource"].astype(str), list(CAR_PEDALS))
    # A brake that the driver's own free speed asks for (a corner) is not a car's.
    with np.errstate(invalid="ignore"):
        cause &= free >= v
    braking = track & (d["br"] >= 0.10)
    needless = []
    total = 0
    for c in range(CARS):
        for a, b in runs(braking[:, c] & cause[:, c]):
            total += 1
            # Had the ego kept its speed along the path it really drove, would its body (+0.3 m
            # aside, +2 m ahead) have met a car that was ahead of it, within 2 s?
            path = slice(a, min(a + 80, n))
            keep = np.isfinite(bs[path, c])
            order = np.maximum.accumulate(bs[path, c][keep])
            path_t, half = bt[path, c][keep], ey[path, c][keep] + 0.3
            m = min(21, n - a)
            x = bs[a, c] + v[a, c] * DT * np.arange(m)
            y, r = np.interp(x, order, path_t), np.interp(x, order, half)
            w = slice(a, a + m)
            off = LAP_M * np.round((bs[a] - bs[a, c]) / LAP_M)
            ds = bs[w] - off - x[:, None]
            with np.errstate(invalid="ignore"):
                meet = (ds < sx[w, c] + 2.0) & (np.abs(bt[w] - y[:, None]) < r[:, None] + ey[w])
                hit = bool((meet & track[w] & (ds[0] > 0)).any())
            if not hit:
                k = np.arange(a, b)
                rs = d["restriction"][k, c]
                needless.append({"car": c + 1, "t": float(t[a]), "s": float(u[a, c] % LAP_M),
                                 "lap": int(d["lap"][a, c]), "dur": (b - a) * DT,
                                 "lost": float(np.nanmax([v[a, c] - v[min(b, n - 1), c], 0])),
                                 "max_br": float(d["br"][k, c].max()),
                                 "restriction": max(set(rs), key=list(rs).count),
                                 "br_source": d["brSource"][a, c],
                                 "peer": int(d["rpeer"][a, c]), "i": int(a), "n": int(b - a)})
    with np.errstate(invalid="ignore"):
        slow = track & (d["v"] >= 25) & (d["v"] <= 80) & (free * 3.6 > 100)
    group = np.zeros((n, CARS), dtype=bool)
    for k in np.flatnonzero(slow.sum(1) >= 3):
        cs = np.flatnonzero(slow[k])
        near = np.abs(ds_all[k][np.ix_(cs, cs)]) <= 100
        near[range(len(cs)), range(len(cs))] = True
        group[k, cs[near.sum(1) >= 3]] = True
    held = [r for c in range(CARS) for r in runs(group[:, c]) if r[1] - r[0] >= 10]
    out["m3"] = {"n": len(needless), "s": sum(x["dur"] for x in needless),
                 "lost": sum(x["lost"] for x in needless), "car_brakes": total,
                 "slow_group_n": len(runs(group.any(1), 5)),
                 "slow_group_s": sum(b - a for a, b in held) * DT, "items": needless}

    # ---- M5
    passes, attempts = [], 0
    for i in range(CARS):
        for j in range(CARS):
            if i == j:
                continue
            x = bs[:, i] - bs[:, j]
            lim = sx[:, i, j]
            ok = track[:, i] & track[:, j]
            with np.errstate(invalid="ignore"):
                state = np.where(~ok, 0, np.where(x <= -lim, 1, np.where(x >= lim, 3, 2)))
            prev = 0
            k0 = 0
            for k in np.flatnonzero(np.diff(state, prepend=-9)):
                st = state[k]
                if st == 2 and prev == 1:
                    e = next((q for q in range(k, min(k + 3, n)) if state[q] != 2), None)
                    attempts += e is None
                    k0 = k
                if st == 3 and prev in (1, 2) and k0 is not None:
                    w = state[k:k + 50]
                    if (w[:10] == 3).all() and np.isin(w, (3, 2, 0)).all() and np.nanmin(
                            np.where(w == 0, np.inf, x[k:k + 50])) > 0 and v[k, j] > 10 / 3.6:
                        p = slice(max(0, k - 80), k + 1)
                        with np.errstate(invalid="ignore"):
                            ratio = np.nanmin(v[p, j] / np.maximum(free[p, j], 1.0))
                        slip = bool(np.nanmin(d["paint"][p, j]) < 0
                                    or np.nanmax(np.abs(h[p, j])) > 0.3)
                        passes.append({"car": i + 1, "over": j + 1, "t": float(t[k]),
                                       "place": place(u[k, i]), "lap": int(d["lap"][k, i]),
                                       "mistake": slip, "ratio": float(ratio)})
                    k0 = None
                if st == 1:
                    k0 = k
                prev = st if st else prev
    late = [p for p in passes if p["t"] > 60]
    where = {}
    for p in late:
        where[p["place"]] = where.get(p["place"], 0) + 1
    out["m5"] = {"passes": len(passes), "passes_after60": len(late), "attempts": int(attempts),
                 "share": len(passes) / max(attempts, 1), "where": where,
                 "after_mistake": sum(p["mistake"] for p in late), "items": passes}

    # ---- safety and flow
    last = [x for x in log.splitlines() if x.startswith("m=")][-1]
    f = {k: float(x) for k, x in re.findall(r"(\w+)=(-?[\d.]+)", last)}
    out["safety"] = {k: f[k] for k in ("chk", "dnf", "bad", "hit", "hitTicks", "hard", "peak",
                                       "score", "off", "spin", "stuck", "fastslow")}
    big, seen = 0, {}
    for x in log.splitlines():
        if x.startswith("impact"):
            w = x.split()
            kn = float(re.search(r"hit=([\d.]+)", x).group(1))
            if kn > 100:
                big += float(w[1]) - seen.get(w[2], -9) > 1
                seen[w[2]] = float(w[1])
    out["safety"]["over100kN"] = int(big)
    order = [x for x in log.splitlines() if x.startswith("order")][-1]
    stops = json.loads(order.split("stops ")[1])
    entry = [int(x) for x in re.search(r"pits \[(.*?)\]", order).group(1).split(",")]
    out["safety"]["pits_ok"] = sum(a >= 1 and 3 <= e <= 5 for a, e in zip(stops, entry))
    green = float(t[0]) - DT
    lap_t, losses = {}, {}
    for c in range(CARS):
        ks = [crossing(c, k * LAP_M) for k in range(laps + 1)]
        for k in range(1, laps):
            if np.isfinite(ks[k]) and np.isfinite(ks[k + 1]):
                a, b = int(ks[k]), int(ks[k + 1])
                if (d["pit"][a:b + 1, c] == 0).all():
                    lap_t[(c, k + 1)] = (ks[k + 1] - ks[k]) * DT
    alive = [np.flatnonzero(np.isfinite(u[:, c]))[-1] for c in range(CARS)
             if np.nanmax(d["lap"][:, c]) >= laps]
    out["flow"] = {"win": f.get("win"), "last": float(t[max(alive)]) if alive else None,
                   "median_lap": float(np.median(list(lap_t.values()))),
                   "mean_lap": float(np.mean(list(lap_t.values())))}
    # Group loss: one lap (2-5) on which 5 or more cars are over 3 s slower than their own median.
    for c in range(CARS):
        mine = [x for (q, _), x in lap_t.items() if q == c]
        for (q, k), x in lap_t.items():
            if q == c and k <= 5 and x - np.median(mine) > 3:
                losses.setdefault(k, []).append([c + 1, round(float(x - np.median(mine)), 2)])
    out["group_loss"] = {k: x for k, x in losses.items() if len(x) >= 5}
    return out


def one(path):
    try:
        return analyse(load(path / "race.csv"), (path / "race.log").read_text(), path.parent.name)
    except Exception as e:
        raise RuntimeError(f"{path}: {e!r}") from e


def summary(rs):
    mean = lambda f: float(np.mean([f(r) for r in rs]))
    row = {"races": len(rs)}
    for x in STATIONS:
        row[f"band{x}"] = mean(lambda r: r["m1"][f"L1-s{x}"][0])
    row["bandBrakeL2+"] = mean(lambda r: np.mean(
        [q[0] for k, q in r["m1"].items() if k[3:] in BRAKE_ZONES and k[:2] != "L1"]))
    row["queue_s"] = mean(lambda r: r["m2"]["queue_s"])
    row["queue30_s"] = mean(lambda r: r["m2"]["queue_after30_s"])
    row["never_n"] = mean(lambda r: r["m2"]["never_n"])
    row["never_s"] = mean(lambda r: r["m2"]["never_s"])
    for k in ("n", "s", "lost", "car_brakes", "slow_group_n", "slow_group_s"):
        row["m3_" + k] = mean(lambda r: r["m3"][k])
    for k in ("alongside_s", "shuffle", "bands_first_braking"):
        row["m4_" + k] = mean(lambda r: r["m4"][k])
    for k in ("passes", "passes_after60", "attempts", "share", "after_mistake"):
        row["m5_" + k] = mean(lambda r: r["m5"][k])
    for k in rs[0]["safety"]:
        row[k] = mean(lambda r: r["safety"][k])
    for k in ("win", "last", "median_lap", "mean_lap"):
        row[k] = mean(lambda r: r["flow"][k] or np.nan)
    row["group_loss_n"] = mean(lambda r: len(r["group_loss"]))
    return row


def main():
    p = argparse.ArgumentParser()
    p.add_argument("arm", type=Path)
    p.add_argument("-j", type=int, default=6)
    p.add_argument("--out", type=Path)
    a = p.parse_args()
    paths = sorted(x.parent for x in a.arm.glob("*/*/done"))
    with ProcessPoolExecutor(a.j) as pool:
        res = dict(zip([f"{x.parent.name}/{x.name}" for x in paths], pool.map(one, paths)))
    (a.out or a.arm / "metrics.json").write_text(json.dumps(res))
    modes = {}
    for k, r in res.items():
        modes.setdefault(k.split("/")[0], []).append(r)
    table = {m: summary(rs) for m, rs in modes.items()}
    names = list(next(iter(table.values())))
    print("metric".ljust(24) + "".join(m.rjust(10) for m in table))
    for k in names:
        print(k.ljust(24) + "".join(f"{table[m][k]:10.2f}" for m in table))


if __name__ == "__main__":
    main()
