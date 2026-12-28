"""Cameras for photographs of a single-seater: the projection, and one joint solve for all photos of a car.

    py tools/diagnostics/formula_mesh/camera.py solve MEASUREMENT_DIR     landmarks.csv -> cameras.csv, points_cm.csv

Photo frame: X forward, Y towards the camera's side of the car (its left), Z up, cm; origin on the road midway between the
axles. The app's body frame has +Y to the right. landmarks.csv: car,view,photo_id,name,x_px,y_px,sigma_px. Names that start
with "centre." lie on the centre line; "NAME@far" is the point NAME on the other side of the car. "tyre.*" rows are the outer edges of the tyres (TYRES below). photos.csv gives the
focal length in pixels and a first guess of yaw and pitch.
"""
import csv
import sys
from pathlib import Path

import numpy as np

A = np.linspace(0, 2 * np.pi, 721)[:-1]
TYRES = ("tyre.near_front.left", "tyre.near_front.right", "tyre.near_front.top", "tyre.near_rear.left", "tyre.near_rear.right",
         "tyre.near_rear.top", "tyre.far_front.top", "tyre.far_rear.top", "tyre.far_front.left", "tyre.far_front.right",
         "tyre.far_rear.left", "tyre.far_rear.right")
WHEEL = {True: (35.25, 14., 81.), False: (35.5, 18.75, 76.25)}  # radius, half width, distance from the centre line


def tyre(front, x, side, steer=0.):
    r, w, y = WHEEL[front]
    p = np.array([(-w, 24), (-w, 30), (-w + .45, r - 2.2), (-w + 1.2, r - .8), (-w + 2.4, r - .2), (-w + 4, r), (0, r), (w - 4, r),
                  (w - 2.4, r - .2), (w - 1.2, r - .8), (w - .45, r - 2.2), (w, 30), (w, 24)])
    q = np.stack([np.outer(p[:, 1], np.cos(A)).ravel(), np.repeat(p[:, 0], len(A)), np.outer(p[:, 1], np.sin(A)).ravel()], 1)
    c, s = np.cos(steer), np.sin(steer)
    return np.stack([q[:, 0] * c - q[:, 1] * s, q[:, 0] * s + q[:, 1] * c, q[:, 2]], 1) + np.array([x, side * y, r])


def axes(yaw, pitch, roll):
    """Right, up and car-to-camera. Yaw 0 is the straight side view with the nose to the left; positive: from ahead."""
    to = np.array([np.sin(yaw) * np.cos(pitch), np.cos(yaw) * np.cos(pitch), np.sin(pitch)])
    right = np.array([-np.cos(yaw), np.sin(yaw), 0.])
    up = np.cross(to, right)
    up *= np.sign(up[2])
    c, s = np.cos(roll), np.sin(roll)
    return c * right + s * up, -s * right + c * up, to


def project(p, cam, focal):
    """cam: yaw, pitch, roll, distance, u0, v0 (radians, cm, px)."""
    r, u, t = axes(*cam[:3])
    q = p - np.array([0, 0, 48.])
    d = cam[3] - q @ t
    return np.stack([cam[4] + focal * (q @ r) / d, cam[5] - focal * (q @ u) / d], 1)


def lift(p, heave):
    """The body on its springs: front and rear height offsets at the axles."""
    p = p.copy()
    p[:, 2] += (heave[0] + heave[1]) / 2 + (heave[0] - heave[1]) * p[:, 0] / 340
    return p


def rows(path):
    with open(path, encoding="utf-8") as f:
        return list(csv.DictReader(f))


def load(folder):
    """photo_id -> dict(cam=9 values, focal, wheelbase)."""
    keys = ("yaw_deg", "pitch_deg", "roll_deg", "distance_cm", "u0_px", "v0_px", "steer_deg", "heave_front_cm", "heave_rear_cm")
    out = {}
    for r in rows(Path(folder) / "cameras.csv"):
        v = np.array([float(r[k]) for k in keys])
        v[[0, 1, 2, 6]] = np.radians(v[[0, 1, 2, 6]])
        out[r["photo_id"]] = dict(cam=v, focal=float(r["focal_px"]), wheelbase=float(r["wheelbase_cm"]))
    return out


def solve(folder):
    from scipy.optimize import least_squares
    folder = Path(folder)
    photos = {r["photo_id"]: r for r in rows(folder / "photos.csv") if r["solve"] == "1"}
    marks = [r for r in rows(folder / "landmarks.csv") if r["photo_id"] in photos]
    pid = list(photos)
    names = list(dict.fromkeys(r["name"].removesuffix("@far") for r in marks if not r["name"].startswith("tyre.")))
    obs = [(pid.index(r["photo_id"]), names.index(r["name"].removesuffix("@far")), float(r["x_px"]), float(r["y_px"]), float(r["sigma_px"]))
           for r in marks if not r["name"].startswith("tyre.")]
    oc, on, ou, ov, sig = map(np.array, zip(*obs))
    side = np.array([[1., -1. if r["name"].endswith("@far") else 1., 1.] for r in marks if not r["name"].startswith("tyre.")])
    box = np.full((len(pid), len(TYRES)), np.nan)
    for r in marks:
        if r["name"] in TYRES:
            box[pid.index(r["photo_id"]), TYRES.index(r["name"])] = float(r["x_px" if r["name"].endswith(("left", "right")) else "y_px"])
    focal = np.array([float(photos[k]["focal_px"]) for k in pid])
    centre = np.array([n.startswith("centre.") for n in names])

    def wheels(c, f, wb):
        def edge(front, side):
            q = project(tyre(front, wb / 2 if front else -wb / 2, side, c[6] if front else 0.), c[:6], f)
            return q[:, 0].min(), q[:, 0].max(), q[:, 1].min()
        a, b, e, h = edge(True, 1), edge(False, 1), edge(True, -1), edge(False, -1)
        return np.array([*a, *b, e[2], h[2], *e[:2], *h[:2]])

    n = 9 * len(pid)

    def residual(q, pixels=False):
        cams, wb, x = q[:n].reshape(-1, 9), q[n], q[n + 1:].reshape(-1, 3)
        out, px = [], np.zeros((len(obs), 2))
        for i, c in enumerate(cams):
            m = oc == i
            px[m] = project(lift(x[on[m]] * side[m], c[7:]), c[:6], focal[i]) - np.stack([ou[m], ov[m]], 1)
            s = focal[i] / c[3]
            out.append((px[m] / (s * .45 * sig[m][:, None])).ravel())
            w = (wheels(c, focal[i], wb) - box[i]) / (s * .8)
            out += [w[~np.isnan(w)], [c[6] / .05, c[7] / 1.5, c[8] / 1.5, c[2] / .06]]
        out += [[(wb - 340) / 15], x[centre, 1] / .3, (x[~centre, 1] - 50) / 60]
        return px if pixels else np.concatenate(out)

    # A camera moves only its own photo's residuals and a point only its own, so one step per kind of unknown is enough.
    cam_of, point_of = [], []
    for i in range(len(pid)):
        m, k = oc == i, int((~np.isnan(box[i])).sum()) + 4
        cam_of += [i] * (2 * m.sum() + k)
        point_of += [*np.repeat(on[m], 2), *[-1] * k]
    cam_of = np.array(cam_of + [-1] * (1 + len(names)))
    point_of = np.array(point_of + [-1, *np.flatnonzero(centre), *np.flatnonzero(~centre)])

    def jacobian(q):
        base, step = residual(q), 1e-6 * np.maximum(np.abs(q), scale)
        J = np.zeros((len(base), len(q)))
        for first, width, owner in ((0, 9, cam_of), (n + 1, 3, point_of)):
            r = np.flatnonzero(owner >= 0)
            for k in range(width):
                at = np.arange(first + k, n if first == 0 else len(q), width)
                t = q.copy()
                t[at] += step[at]
                c = first + k + width * owner[r]
                J[r, c] = (residual(t) - base)[r] / step[c]
        t = q.copy()
        t[n] += step[n]
        J[:, n] = (residual(t) - base) / step[n]
        return J

    q = []
    for i, k in enumerate(pid):
        y, p, w = float(photos[k]["yaw0_deg"]), float(photos[k]["pitch0_deg"]), box[i]
        s = (w[4] - w[0]) / (405 * np.cos(np.radians(y)) + 20 * abs(np.sin(np.radians(y))))
        q += [np.radians(y), np.radians(p), 0, focal[i] / s, (w[0] + w[4]) / 2, (w[2] + w[5]) / 2 + 22 * s, 0, 0, 0]
    q = np.array(q + [340.] + [v for c in centre for v in (0, 0 if c else 50, 50)])
    scale = np.concatenate([np.tile([.05, .05, .05, 300, 200, 200, .05, 1, 1], len(pid)), [10], np.full(3 * len(names), 20.)])
    for f in (5., 1.5):
        r = least_squares(residual, q, jacobian, x_scale=scale, loss="soft_l1", f_scale=f, max_nfev=60)
        q = r.x
    se = np.sqrt(np.diag(np.linalg.pinv(r.jac.T @ r.jac)))
    px, cams, wb, x = residual(q, True), q[:n].reshape(-1, 9), q[n], q[n + 1:].reshape(-1, 3)
    print(f"wheelbase {wb:.1f} +- {se[n]:.1f} cm")
    with open(folder / "cameras.csv", "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow("photo_id focal_px yaw_deg pitch_deg roll_deg distance_cm u0_px v0_px steer_deg heave_front_cm heave_rear_cm wheelbase_cm points median_pct p90_pct verdict".split())
        for i, k in enumerate(pid):
            c = cams[i]
            e = np.hypot(*px[oc == i].T) / (533 * focal[i] / c[3]) * 100  # of the length of the car
            med, p90 = np.median(e), np.percentile(e, 90)
            ok = "pass" if med <= .4 and p90 <= .8 else "FAIL"
            print(f"{k}: yaw {np.degrees(c[0]):.1f} pitch {np.degrees(c[1]):.1f} points {len(e)} median {med:.2f}% p90 {p90:.2f}% {ok}")
            deg = np.degrees(c[[0, 1, 2]])
            w.writerow([k, f"{focal[i]:.3f}", *(f"{v:.5f}" for v in deg), f"{c[3]:.3f}", f"{c[4]:.3f}", f"{c[5]:.3f}", f"{np.degrees(c[6]):.4f}",
                        f"{c[7]:.4f}", f"{c[8]:.4f}", f"{wb:.4f}", len(e), f"{med:.3f}", f"{p90:.3f}", ok])
    with open(folder / "points_cm.csv", "w", newline="", encoding="utf-8") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow("name x_car_cm x_model_cm y_cm z_cm se_x se_y se_z photos photo_ids confidence worst_residual_cm".split())
        for j, name in enumerate(names):
            m = on == j
            err = (np.hypot(*px[m].T) / (focal[oc[m]] / cams[oc[m], 3])).max()
            t = np.array([axes(*cams[i][:3])[2] for i in oc[m]])
            apart = np.degrees(np.arccos(np.clip((t @ t.T).min(), -1, 1)))  # MEASURE-ROAD.md: 25 degrees for high confidence
            w.writerow([name, *(f"{v:.2f}" for v in (x[j, 0], to_model(x[j, 0], wb), x[j, 1], x[j, 2])), *(f"{v:.2f}" for v in se[n + 1 + 3 * j:n + 4 + 3 * j]),
                        m.sum(), " ".join(pid[i] for i in oc[m]), "high" if apart > 25 and err < 2 else "low", f"{err:.2f}"])


def to_model(x, wb):
    """The car's X to the app's 340 cm wheelbase: lengths ahead of and behind the axles are kept, the rest is scaled."""
    f = wb / 2
    return 170 + x - f if x > f else x - 170 + f if x < -f else x * 170 / f


def from_model(p, wb):
    p, x, f = p.copy(), p[:, 0], wb / 2
    p[:, 0] = np.where(x > 170, x - 170 + f, np.where(x < -170, x + 170 - f, x * f / 170))
    return p


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] != "solve":
        sys.exit(__doc__)
    solve(sys.argv[2])
