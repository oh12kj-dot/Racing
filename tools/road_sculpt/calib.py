"""Recover photo cameras and landmark positions (cm, car axes) from picks.

Picks: {photo: {name: (px, py)}}. A name ending in "-" is the left (y<0) twin
of the same landmark, so every photo that shows both sides constrains depth.
Known: {name: (x, y, z)} with None for the unknown components.
"""
import numpy as np
from scipy.optimize import least_squares

def rot(yaw, pitch, roll):
    # camera forward/right/down rows in car axes
    cy, sy, cp, sp = np.cos(yaw), np.sin(yaw), np.cos(pitch), np.sin(pitch)
    f = np.array([cy*cp, sy*cp, sp])
    r = np.array([-sy, cy, 0.])           # +y is the car's right; looking +x, right is +y
    d = np.cross(f, r); d = d if d[2] < 0 else -d
    c, s = np.cos(roll), np.sin(roll)
    return np.stack([r*c + d*s, d*c - r*s, f])

class Cam:
    def __init__(self, q, size):           # q = x,y,z,yaw,pitch,roll,f
        self.q, self.size = np.asarray(q, float), size
        self.R, self.C = rot(*self.q[3:6]), self.q[:3]
    def project(self, P):
        v = (np.asarray(P, float) - self.C) @ self.R.T
        w = np.maximum(v[..., 2], 1.)
        return np.stack([self.size[0]/2 + self.q[6]*v[..., 0]/w, self.size[1]/2 + self.q[6]*v[..., 1]/w], -1), v[..., 2]

def undistort(px, size, k):
    """Undo barrel distortion: k is the shift at half the picture width, as a fraction of the distance from the centre."""
    p = np.asarray(px, float); c = np.array(size)/2.; d = p-c; return c+d*(1+k*((d/c[0])**2).sum(-1, keepdims=True))

def solve(picks, known, sizes, guess, focal, sigma_known=.6, verbose=True, free_focal=(), span=()):
    photos = list(picks)
    names = sorted({n.rstrip('-') for d in picks.values() for n in d})
    unk = []
    P0 = np.zeros((len(names), 3))
    for i, n in enumerate(names):
        k = known.get(n, (None,)*3)
        for a in range(3):
            v = k[a]
            if v is None or isinstance(v, tuple):   # tuple = start value only
                P0[i, a] = v[0] if v else (0., 60., 60.)[a]
                unk.append((i, a))
            else: P0[i, a] = v
    ui = np.array(unk)
    def unpack(v):
        P = P0.copy(); P[ui[:, 0], ui[:, 1]] = v[:len(ui)]
        cams = {p: Cam([*v[len(ui)+7*k:len(ui)+7*k+6], (focal.get(p, 15000.) if isinstance(focal, dict) else focal)*np.exp(v[len(ui)+7*k+6])], sizes[p]) for k, p in enumerate(photos)}
        return P, cams
    def res(v):
        P, cams = unpack(v); r = []
        for k, p in enumerate(photos):
            for n, uv in picks[p].items():
                X = P[names.index(n.rstrip('-'))].copy()
                if n.endswith('-'): X[1] = -X[1]
                q, w = cams[p].project(X)
                r += list((q-np.array(uv))*([1., 0.] if n[:3] in ("flF", "flR") else [0., 1.] if n in ("roofF", "roofR") else 1.)/ (1.5*sizes[p][0]/1024))   # flF/flR: widest point of the body, height unknown; roofF/roofR: its top, whose picked column means nothing
            r.append(v[len(ui)+7*k+6]/(.35 if p in free_focal else .04))
        for a, b, d in span: r.append((P[names.index(a), 0]-P[names.index(b), 0]-d)/.4)   # published overall length
        r += list((v[:len(ui)]-P0[ui[:, 0], ui[:, 1]])/200.)
        return np.array(r)
    v0 = np.concatenate([P0[ui[:, 0], ui[:, 1]], *[[*guess[p], 0.] for p in photos]])
    s = least_squares(res, v0, loss='soft_l1', x_scale='jac', max_nfev=800)
    P, cams = unpack(s.x)
    if verbose:
        for p in photos:
            e = []
            for n, uv in picks[p].items():
                X = P[names.index(n.rstrip('-'))]*([1, -1, 1] if n.endswith('-') else [1, 1, 1])
                e.append((np.hypot(*(cams[p].project(X)[0]-uv)), n))
            print(p, 'cam', np.round(cams[p].q[:3]), 'deg', np.round(np.degrees(cams[p].q[3:6]), 1), 'f', round(cams[p].q[6]),
                  'median px %.1f' % np.median([a for a, _ in e]), 'worst', [(n, round(a, 1)) for a, n in sorted(e)[::-1][:4]])
        seen = {n: sum(n in d or n+'-' in d for d in picks.values()) for n in names}
        for i, n in enumerate(names): print('  %-12s %7.1f %7.1f %7.1f  photos=%d' % (n, *P[i], seen[n]))
    return dict(zip(names, P)), cams
