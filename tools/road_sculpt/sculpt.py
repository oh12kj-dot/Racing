"""Solid-model road-car bodies: one implicit volume, one watertight skin.

Every body is the rounded intersection of measured top/side/end sheets plus a
glasshouse. Lamps, ducts, glass and shut lines are cut out of that single skin,
so neighbouring panels always share their edge and their shading normal.
Units: cm. x forward from the axle midpoint, y to the car's right, z up.
Only y>=0 is modelled; the app mirrors it.
"""
import os
os.environ.setdefault('OPENBLAS_NUM_THREADS', '2')
import numpy as np
from scipy.interpolate import PchipInterpolator, Akima1DInterpolator
from scipy.ndimage import gaussian_filter1d, spline_filter, map_coordinates
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components

# ---------------------------------------------------------------- curves
def curve(pts, smooth=0., kind='pchip'):
    """pts: [(u, value), ...] -> callable, constant beyond the ends."""
    if np.isscalar(pts): return lambda u, v=float(pts): np.full(np.shape(u), v)
    p = np.array(sorted(pts), float)
    if len(p) == 1: return lambda u, v=p[0, 1]: np.full(np.shape(u), v)
    f = PchipInterpolator(p[:, 0], p[:, 1]) if kind == 'pchip' else (Akima1DInterpolator(p[:, 0], p[:, 1], method='makima') if kind == 'akima' else (lambda u: np.interp(u, p[:, 0], p[:, 1])))
    a, b = p[0, 0], p[-1, 0]
    if smooth:
        g = np.arange(a-8*smooth, b+8*smooth, .5); t = gaussian_filter1d(f(np.clip(g, a, b)), smooth/.5, mode='nearest')
        return lambda u: np.interp(u, g, t)
    return lambda u: f(np.clip(u, a, b))

def ease(t): t = np.clip(t, 0, 1); return t*t*(3-2*t)
def bell(t): return np.exp(-np.square(t))

class Sheet:
    """w(u, v) from feature lines; each line is (v along u, w along u)."""
    def __init__(self, u, v, lines, su=3., sv=2., step=1., extrapolate=False, raw=False, sym=None):
        if sym:   # 'u' or 'v' is the distance from the centre line: work on both halves, so that the middle of the car has no fold
            m = 24.; k = int(m/step); f = lambda b: [(-q, w) for q, w in b if q > 0]+list(b); U0 = (u[0]-(m if sym == 'u' else 0), u[1]); V0 = (v[0]-(m if sym == 'v' else 0), v[1])
            L = [(f(a), f(b)) for a, b in lines] if sym == 'u' else lines+[([(q, -w) for q, w in a], b) for a, b in lines if max(w for _, w in a) > 0]
            S = Sheet(U0, V0, L, su, sv, step, extrapolate, True); self.u0, self.v0, self.h = u[0], v[0], step
            self.U, self.V, self.T = (S.U[k:], S.V, S.T[k:]) if sym == 'u' else (S.U, S.V[k:], S.T[:, k:])
            if not raw: self.bake()
            return
        self.u0, self.v0, self.h = u[0], v[0], step
        U, V = np.arange(u[0], u[1]+step, step), np.arange(v[0], v[1]+step, step)
        L = [(curve(a)(U), curve(b)(U)) for a, b in lines]
        T = np.empty((len(U), len(V)))
        for i in range(len(U)):
            k = np.array([l[0][i] for l in L]); w = np.array([l[1][i] for l in L])
            o = np.argsort(k); k, w = k[o], w[o]; keep = np.r_[True, np.diff(k) > .05]; k, w = k[keep], w[keep]
            f = PchipInterpolator(k, w); T[i] = f(np.clip(V, k[0], k[-1]))
            if extrapolate:
                d = f.derivative(); T[i] += d(k[0])*np.minimum(V-k[0], 0)+d(k[-1])*np.maximum(V-k[-1], 0)
        if su: T = gaussian_filter1d(T, su/step, axis=0, mode='nearest')
        if sv: T = gaussian_filter1d(T, sv/step, axis=1, mode='nearest')
        self.U, self.V, self.T = U, V, T
        if not raw: self.bake()
    def add(self, fn):
        self.T = self.T+fn(self.U[:, None], self.V[None, :]); self.bake(); return self
    def bake(self):
        gu, gv = np.gradient(self.T, self.h)
        self.c = spline_filter(self.T, order=3, mode='nearest')
        self.s = 1/np.sqrt(1+np.minimum(gu*gu+gv*gv, 9.))
    def _ix(self, u, v): return np.stack([(u-self.u0)/self.h, (v-self.v0)/self.h])
    def __call__(self, u, v):
        u, v = np.broadcast_arrays(u, v); s = u.shape
        return map_coordinates(self.c, self._ix(u.ravel(), v.ravel()), order=3, prefilter=False, mode='nearest').reshape(s)
    def scale(self, u, v):
        u, v = np.broadcast_arrays(u, v); s = u.shape
        return map_coordinates(self.s, self._ix(u.ravel(), v.ravel()), order=1, mode='nearest').reshape(s)

def rint(a, b, r):
    """Intersection with an exact fillet of radius r."""
    return np.minimum(np.maximum(a, b)+0*r, -r)*(np.maximum(a, b) < -r) + np.where(np.maximum(a, b) < -r, 0,
        np.hypot(np.maximum(a+r, 0), np.maximum(b+r, 0))-r)
def smin(a, b, k):
    h = np.maximum(k-np.abs(a-b), 0)/k; return np.minimum(a, b)-h*h*k*.25

# ---------------------------------------------------------------- skin
class Skin:
    def __init__(self, field, box, h=2.):
        self.f = field; self.h = h
        x = np.arange(box[0], box[1]+h, h); y = np.arange(-1.5*h, box[3]+h, h)+h; y -= .0
        y = np.arange(-.5*h, box[3]+h, h); z = np.arange(box[4], box[5]+h, h)
        F = np.empty((len(x), len(y), len(z)), np.float32)
        for i in range(0, len(x), 24):
            X, Y, Z = np.meshgrid(x[i:i+24], np.abs(y), z, indexing='ij'); F[i:i+24] = field(X, Y, Z)
        self._nets(F, x, y, z, h)
        self._loose()
        for _ in range(3): self._relax()
        self.project(3)
        self.L = np.zeros(len(self.T), int)
    def _loose(self):
        """Drop crumbs of surface that are not joined to the body (they float in front of a wheel)."""
        n = len(self.V); T = self.T; k = connected_components(coo_matrix((np.ones(2*len(T)), (T[:, [0, 1]].ravel(), T[:, [1, 2]].ravel())), shape=(n, n)), directed=False)[1][T[:, 0]]
        c = np.bincount(k); small = c[k] < 400
        if small.any(): print('   dropped loose surface:', small.sum(), 'triangles near', self.V[T[small]].mean((0, 1)).round(0)); self.T = T[~small]; self.compact()
    def _nets(self, F, x, y, z, h):
        S = F < 0; c = np.zeros(tuple(n-1 for n in F.shape), int); acc = np.zeros(c.shape+(3,)); cnt = np.zeros(c.shape)
        for a in range(3):
            A = [slice(None)]*3; B = [slice(None)]*3; A[a] = slice(None, -1); B[a] = slice(1, None)
            f0, f1 = F[tuple(A)], F[tuple(B)]; m = (f0 < 0) != (f1 < 0); t = np.where(m, f0/np.where(m, f0-f1, 1), 0)
            o = [k for k in range(3) if k != a]
            for d0 in (0, 1):
                for d1 in (0, 1):
                    s = [slice(None)]*3; s[o[0]] = slice(d0, F.shape[o[0]]-1+d0); s[o[1]] = slice(d1, F.shape[o[1]]-1+d1)
                    mm = m[tuple(s)]; cnt += mm; acc[..., a] += np.where(mm, t[tuple(s)], 0); acc[..., o[0]] += mm*d0; acc[..., o[1]] += mm*d1
        use = cnt > 0; idx = -np.ones(c.shape, int); idx[use] = np.arange(use.sum())
        I = np.argwhere(use); V = np.array([x[0], y[0], z[0]])+h*(I+acc[use]/cnt[use][:, None]); V[I[:, 1] == 0, 1] = 0.
        Q = []
        for a in range(3):
            o = [k for k in range(3) if k != a]; A = [slice(None)]*3; B = [slice(None)]*3; A[a] = slice(None, -1); B[a] = slice(1, None)
            for k in o: A[k] = B[k] = slice(1, -1)
            s0, s1 = S[tuple(A)], S[tuple(B)]; e = np.argwhere(s0 != s1); inside0 = s0[tuple(e.T)]
            g = e.copy(); g[:, o[0]] += 1; g[:, o[1]] += 1
            def cell(d0, d1):
                q = g.copy(); q[:, o[0]] -= d0; q[:, o[1]] -= d1; return idx[tuple(q.T)]
            q = np.stack([cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)], 1); q = q[(q >= 0).all(1)] if (q < 0).any() else q
            flip = inside0 if a != 1 else ~inside0
            q = np.where(flip[:, None], q, q[:, ::-1]); Q.append(q)
        Q = np.concatenate(Q); d = np.linalg.norm(V[Q[:, 0]]-V[Q[:, 2]], axis=1) < np.linalg.norm(V[Q[:, 1]]-V[Q[:, 3]], axis=1)
        self.V = V; self.T = np.concatenate([np.where(d[:, None], Q[:, [0, 1, 2]], Q[:, [0, 1, 3]]), np.where(d[:, None], Q[:, [0, 2, 3]], Q[:, [1, 2, 3]])])
        n = self.normal(V[self.T].mean(1)); g = np.cross(V[self.T[:, 1]]-V[self.T[:, 0]], V[self.T[:, 2]]-V[self.T[:, 0]])
        bad = (n*g).sum(1) < 0; self.T[bad] = self.T[bad][:, ::-1]          # T winds counter-clockwise about +normal (right-handed cross)
    def F(self, P): return self.f(P[:, 0], np.abs(P[:, 1]), P[:, 2])
    def grad(self, P, e=.35):
        g = np.empty_like(P)
        for a in range(3):
            d = np.zeros(3); d[a] = e; g[:, a] = (self.F(P+d)-self.F(P-d))/(2*e)
        return g
    def normal(self, P, e=.35):
        g = self.grad(P, e); g[np.abs(P[:, 1]) < 1e-6, 1] = 0; return g/np.maximum(np.linalg.norm(g, axis=1), 1e-9)[:, None]
    def project(self, n=2, which=None):
        i = np.arange(len(self.V)) if which is None else which
        for _ in range(n):
            P = self.V[i]; g = self.grad(P); c = P[:, 1] == 0; g[c, 1] = 0
            d = (self.F(P)/np.maximum((g*g).sum(1), .05))[:, None]*g; l = np.linalg.norm(d, axis=1)[:, None]
            self.V[i] = P-d*np.minimum(1, 1.5/np.maximum(l, 1e-9))
    def _relax(self):
        E = np.concatenate([self.T[:, [0, 1]], self.T[:, [1, 2]], self.T[:, [2, 0]]]); E = np.concatenate([E, E[:, ::-1]])
        c = self.V[:, 1] == 0; k = ~(c[E[:, 0]] & ~c[E[:, 1]]); E = E[k]
        n = np.bincount(E[:, 0], minlength=len(self.V)); S = np.stack([np.bincount(E[:, 0], self.V[E[:, 1], a], len(self.V)) for a in range(3)], 1)
        self.V += .6*(S/np.maximum(n, 1)[:, None]-self.V); self.V[c, 1] = 0; self.project(2)

    # ---- topology edits
    def _split(self, cutA, cutB, pos):
        """Split edges (cutA[i],cutB[i]) at pos[i]; conforming."""
        n = len(self.V); lo, hi = np.minimum(cutA, cutB), np.maximum(cutA, cutB); K = lo.astype(np.int64)*(1 << 32)+hi
        o = np.argsort(K); K = K[o]; self.V = np.concatenate([self.V, pos[o]]); T = self.T
        def look(a, b):
            k = np.minimum(a, b).astype(np.int64)*(1 << 32)+np.maximum(a, b); j = np.minimum(np.searchsorted(K, k), len(K)-1); return np.where(K[j] == k, n+j, -1)
        M = np.stack([look(T[:, 0], T[:, 1]), look(T[:, 1], T[:, 2]), look(T[:, 2], T[:, 0])], 1); c = (M >= 0).sum(1)
        out, lab = [T[c == 0]], [self.L[c == 0]]
        def put(t, l): out.append(t); lab.append(l)
        i = np.where(c == 1)[0]; r = M[i].argmax(1); t = np.stack([T[i, (r+k) % 3] for k in range(3)], 1); m = M[i, r]
        put(np.stack([t[:, 0], m, t[:, 2]], 1), self.L[i]); put(np.stack([m, t[:, 1], t[:, 2]], 1), self.L[i])
        i = np.where(c == 2)[0]; r = (M[i].argmin(1)+1) % 3; t = np.stack([T[i, (r+k) % 3] for k in range(3)], 1); a, b = M[i, r], M[i, (r+1) % 3]
        # cut edges: t0-t1 (a), t1-t2 (b); corner t1 is isolated
        put(np.stack([a, t[:, 1], b], 1), self.L[i])
        s = np.linalg.norm(self.V[a]-self.V[t[:, 2]], axis=1) < np.linalg.norm(self.V[b]-self.V[t[:, 0]], axis=1)
        put(np.where(s[:, None], np.stack([t[:, 0], a, t[:, 2]], 1), np.stack([t[:, 0], a, b], 1)), self.L[i])
        put(np.where(s[:, None], np.stack([a, b, t[:, 2]], 1), np.stack([t[:, 0], b, t[:, 2]], 1)), self.L[i])
        i = np.where(c == 3)[0]
        for q in ((0, None), (1, None), (2, None)):
            k = q[0]; put(np.stack([T[i, k], M[i, k], M[i, (k+2) % 3]], 1), self.L[i])
        put(M[i], self.L[i])
        self.T = np.concatenate(out); self.L = np.concatenate(lab)
    def edges(self): 
        E = np.sort(np.concatenate([self.T[:, [0, 1]], self.T[:, [1, 2]], self.T[:, [2, 0]]]), axis=1); return np.unique(E, axis=0)
    def refine(self, near, least=None):
        """Halve edges longer than `least` for which near(P) holds at both ends."""
        m = near(self.V); E = self.edges(); l = np.linalg.norm(self.V[E[:, 0]]-self.V[E[:, 1]], axis=1); E = E[m[E[:, 0]] & m[E[:, 1]] & (l > (least or .55*self.h))]
        if not len(E): return
        P = self.V[E].mean(1); n = len(self.V); self._split(E[:, 0], E[:, 1], P); self.project(2, np.arange(n, len(self.V)))
    def even(self, near, deg=2., least=.4):
        """Halve edges in near(P) whose interpolated normal is more than `deg` off halfway along: the highlight on a narrow wall is drawn from them."""
        E = self.edges(); m = near(self.V); E = E[m[E[:, 0]] & m[E[:, 1]]]
        if not len(E): return
        l = np.linalg.norm(self.V[E[:, 0]]-self.V[E[:, 1]], axis=1); E = E[l > least]; a, b = self.normal(self.V[E[:, 0]]), self.normal(self.V[E[:, 1]]); P = self.V[E].mean(1); k = a+b; k /= np.maximum(np.linalg.norm(k, axis=1), 1e-9)[:, None]
        E = E[((self.normal(P)*k).sum(1) < np.cos(np.radians(deg))) & (np.abs(P[:, 1]) > .01)]
        if len(E): n = len(self.V); self._split(E[:, 0], E[:, 1], self.V[E].mean(1)); self.project(2, np.arange(n, len(self.V)))
    def rims(self):
        """Vertices on the outline between two labels."""
        T = self.T; E = np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1); L = np.tile(self.L, 3); k = E[:, 0].astype(np.int64)*len(self.V)+E[:, 1]; o = np.argsort(k, kind='stable'); k, L, E = k[o], L[o], E[o]
        d = (k[1:] == k[:-1]) & (L[1:] != L[:-1]); r = np.zeros(len(self.V), bool); r[E[1:][d].ravel()] = True; return r
    def cut(self, s, ok, tol=.16, dirs=None):
        """Insert the zero set of s(P) where ok(P). Returns nothing; edges now follow s=0."""
        for _ in range(2):
            E = self.edges(); l = np.linalg.norm(self.V[E[:, 0]]-self.V[E[:, 1]], axis=1); near = np.full(len(self.V), 9.); np.minimum.at(near, E[:, 0], l); np.minimum.at(near, E[:, 1], l)   # never pull a vertex past its neighbour where the mesh is fine
            a = s(self.V); m = ok(self.V); w = np.where(m & (np.abs(a) < np.minimum(tol*self.h, .4*near)) & (np.abs(a) > 1e-7) & ~self.rims())[0]   # an outline that is already there keeps its shape
            if len(w):   # pull close vertices onto the line instead of leaving slivers
                P = self.V[w]; g = np.stack([(s(P+d)-s(P-d))/.2 for d in np.eye(3)*.1], 1); n = self.normal(P); g -= (g*n).sum(1)[:, None]*n
                c = P[:, 1] == 0; g[c, 1] = 0; q = (g*g).sum(1); st = -(a[w]/np.maximum(q, .2))[:, None]*g; self.V[w] = P+st*(np.linalg.norm(st, axis=1) < .5*self.h)[:, None]; self.project(1, w)
        a = s(self.V); a[np.abs(a) < .02] = 0; m = ok(self.V); E = self.edges(); x, y = a[E[:, 0]], a[E[:, 1]]
        E = E[(x*y < 0) & m[E[:, 0]] & m[E[:, 1]] & (np.abs(x-y) < 3*self.h)]
        if not len(E): return
        p, q = self.V[E[:, 0]].copy(), self.V[E[:, 1]].copy(); fp = s(p)
        for _ in range(14):
            c = (p+q)/2; fc = s(c); l = fc*fp > 0; p[l] = c[l]; fp = np.where(l, fc, fp); q[~l] = c[~l]
        n = len(self.V); self._split(E[:, 0], E[:, 1], (p+q)/2); self.project(1, np.arange(n, len(self.V)))
    def label(self, s, ok, lab, over=(0,)):
        c = self.V[self.T].mean(1); k = (s(c) < 0) & ok(c) & np.isin(self.L, over); self.L[k] = lab; return k.sum()
    def region(self, s, ok, lab, over=(0,), refine=0, band=3., least=None):
        for _ in range(refine): self.refine(lambda P: ok(P) & (np.abs(s(P)) < band), least)
        self.cut(s, ok); return self.label(s, ok, lab, over)
    def compact(self):
        u, i = np.unique(self.T, return_inverse=True); self.V = self.V[u]; self.T = i.reshape(-1, 3)
    # ---- queries
    def cast(self, O, D, far=160., step=1.):
        """First hit from outside along D for each origin; NaN when it misses."""
        O = np.asarray(O, float); D = np.broadcast_to(np.asarray(D, float), O.shape); t = np.arange(0, far, step); P = np.full(O.shape, np.nan)
        f = self.F((O[:, None]+t[None, :, None]*D[:, None]).reshape(-1, 3)).reshape(len(O), -1); hit = (f < 0).any(1); k = (f < 0).argmax(1)
        i = np.where(hit & (k > 0))[0]; lo, hi = t[k[i]-1], t[k[i]]
        for _ in range(16):
            m = (lo+hi)/2; g = self.F(O[i]+m[:, None]*D[i]) < 0; hi = np.where(g, m, hi); lo = np.where(g, lo, m)
        P[i] = O[i]+((lo+hi)/2)[:, None]*D[i]; return P

# ---------------------------------------------------------------- 2-D outlines
VIEW = {'side': (0, 2, 1), 'front': (1, 2, 0), 'rear': (1, 2, 0), 'top': (0, 1, 2)}
DIR = {'side': np.array([0, -1., 0]), 'front': np.array([-1., 0, 0]), 'rear': np.array([1., 0, 0]), 'top': np.array([0, 0, -1.])}
def fillet(p, r, n=6):
    p = np.asarray(p, float); out = []; r = np.broadcast_to(r, len(p))
    for i in range(len(p)):
        a, b, c = p[i-1], p[i], p[(i+1) % len(p)]; u, v = a-b, c-b; lu, lv = np.linalg.norm(u), np.linalg.norm(v); u, v = u/lu, v/lv
        d = min(r[i], .48*lu, .48*lv)
        for t in np.linspace(0, 1, n): out.append((1-t)**2*(b+u*d)+2*t*(1-t)*b+t*t*(b+v*d))
    return np.array(out)
def smooth_loop(p, n=80):
    """Closed Catmull-Rom loop."""
    p = np.asarray(p, float); m = len(p); t = np.linspace(0, m, n, endpoint=False); i = t.astype(int); u = (t-i)[:, None]
    a, b, c, d = p[(i-1) % m], p[i % m], p[(i+1) % m], p[(i+2) % m]
    return .5*(2*b+(c-a)*u+(2*a-5*b+4*c-d)*u*u+(-a+3*b-3*c+d)*u**3)
def poly_sd(poly):
    a = np.asarray(poly, float); b = np.roll(a, -1, 0); e = b-a; l2 = (e*e).sum(1)+1e-12
    def f(q):
        out = np.empty(len(q))
        for i in range(0, len(q), 20000):
            w = q[i:i+20000, None]-a[None]; t = np.clip((w*e).sum(-1)/l2, 0, 1); d = np.sqrt(((w-t[..., None]*e)**2).sum(-1).min(1))
            y, x = q[i:i+20000, 1][:, None], q[i:i+20000, 0][:, None]; c = (a[:, 1] > y) != (b[:, 1] > y)
            ins = (c & (x < (b[:, 0]-a[:, 0])*(y-a[:, 1])/np.where(np.abs(b[:, 1]-a[:, 1]) < 1e-12, 1e-12, b[:, 1]-a[:, 1])+a[:, 0])).sum(1) % 2 == 1
            out[i:i+20000] = np.where(ins, -d, d)
        return out
    return f
def in_view(poly, view):
    f = poly_sd(poly); i, j, _ = VIEW[view]; return lambda P: f(P[:, [i, j]])
def line_sd(pts, view):
    """Signed distance to an open polyline and the arc position."""
    a = np.asarray(pts, float); e = a[1:]-a[:-1]; l = np.linalg.norm(e, axis=1); s0 = np.r_[0, np.cumsum(l)]; i, j, _ = VIEW[view]
    def f(P):
        q = P[:, [i, j]]; w = q[:, None]-a[None, :-1]; t0 = (w*e).sum(-1)/(l*l); t = np.clip(t0, 0, 1); d = np.sqrt(((w-t[..., None]*e)**2).sum(-1)); k = d.argmin(1); n = np.arange(len(q))
        c = e[k, 0]*w[n, k, 1]-e[k, 1]*w[n, k, 0]; return np.where(c >= 0, 1, -1)*d[n, k], s0[k]+t[n, k]*l[k], ~((k == 0) & (t0[n, k] < -1e-6) | (k == len(l)-1) & (t0[n, k] > 1+1e-6))   # only the two ends are open; the outside of a bend still belongs to the line
    return f, s0[-1]
def spline(pts, n=60):
    p = np.asarray(pts, float); t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]; u = np.linspace(0, t[-1], n)
    if len(p) == 2: return np.stack([np.interp(u, t, p[:, k]) for k in range(p.shape[1])], 1)
    return np.stack([Akima1DInterpolator(t, p[:, k], method='makima')(u) for k in range(p.shape[1])], 1)

# ---------------------------------------------------------------- output
class Out:
    """Triangle soup per finish. T winds counter-clockwise about the outward normal."""
    def __init__(self): self.part = {}
    def add(self, finish, V, N, T):
        if len(T) == 0: return
        T = np.asarray(T, int).reshape(-1, 3); V, N = np.asarray(V, float), np.asarray(N, float); u, i = np.unique(T, return_inverse=True); T = i.reshape(-1, 3); V, N = V[u], N[u]
        g = np.cross(V[T[:, 1]]-V[T[:, 0]], V[T[:, 2]]-V[T[:, 0]]); bad = (g*N[T].mean(1)).sum(1) < 0; T = T.copy(); T[bad] = T[bad][:, ::-1]
        self.part.setdefault(finish, []).append((V, N, T))
    def merged(self):
        out = {}
        for k, l in self.part.items():
            o = np.cumsum([0]+[len(v) for v, _, _ in l]); out[k] = (np.concatenate([v for v, _, _ in l]), np.concatenate([n for _, n, _ in l]), np.concatenate([t+a for (_, _, t), a in zip(l, o)]))
        return out
    def strip(self, finish, rings, normals, closed=False):
        """rings: list of (n,3) rows joined in order."""
        R = np.array(rings); N = np.array(normals); m, n = R.shape[:2]; i = np.arange(n if closed else n-1); j = (i+1) % n; T = []
        for k in range(m-1): T += [np.stack([k*n+i, k*n+j, (k+1)*n+i], 1), np.stack([k*n+j, (k+1)*n+j, (k+1)*n+i], 1)]
        T = np.concatenate(T); ok = ~np.isnan(R.reshape(-1, 3)[T]).any((1, 2)); self.add(finish, np.nan_to_num(R.reshape(-1, 3)), N.reshape(-1, 3), T[ok])
    def tube(self, finish, C, r, n=10, up=(0, 0, 1), flat=1.):
        C = np.asarray(C, float); t = np.gradient(C, axis=0); t /= np.maximum(np.linalg.norm(t, axis=1), 1e-9)[:, None]; a = np.cross(t, up); e = np.linalg.norm(a, axis=1) < .05; a[e] = np.cross(t[e], (.31, .95, .05)); a /= np.linalg.norm(a, axis=1)[:, None]; b = np.cross(a, t)
        th = np.linspace(0, 2*np.pi, n, endpoint=False); r = np.broadcast_to(r, len(C))
        R = [C[:, :]+r[:, None]*(np.cos(q)*a+flat*np.sin(q)*b) for q in th]; N = [np.cos(q)*a+np.sin(q)*b for q in th]
        R.append(R[0]); N.append(N[0]); self.strip(finish, R, N)
    def ribbon(self, finish, C, n, w, ridge=0.):
        """Flat band facing n; ridge lifts its middle for a moulded look."""
        C = np.asarray(C, float); n = np.broadcast_to(np.asarray(n, float), C.shape); t = np.gradient(C, axis=0); t /= np.maximum(np.linalg.norm(t, axis=1), 1e-9)[:, None]; b = np.cross(n, t); b /= np.maximum(np.linalg.norm(b, axis=1), 1e-9)[:, None]
        w = np.broadcast_to(w, len(C))[:, None]
        if ridge: self.strip(finish, [C-b*w/2, C+n*ridge, C+b*w/2], [n-b*.7, n, n+b*.7])
        else: self.strip(finish, [C-b*w/2, C+b*w/2], [n, n])

def flat_shaded(V, T):
    P = V[T].reshape(-1, 3); g = np.cross(P[1::3]-P[::3], P[2::3]-P[::3]); g /= np.maximum(np.linalg.norm(g, axis=1), 1e-9)[:, None]; return P, np.repeat(g, 3, 0), np.arange(len(P)).reshape(-1, 3)

def emit_label(sk, out, lab, finish, shift=None, N=None):
    k = sk.L == lab; V = sk.V if shift is None else sk.V+shift; out.add(finish, V, sk.normal(sk.V) if N is None else N, sk.T[k])

def border(sk, lab, near=None):
    """Directed border edges of a label with the inward direction at each vertex; `near` keeps only true outline points."""
    T = sk.T[np.isin(sk.L, lab)]; E = np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]); K = {(a, b) for a, b in E}; B = np.array([(a, b) for a, b in E if (b, a) not in K])
    if near is not None: B = B[near(sk.V[B[:, 0]]) & near(sk.V[B[:, 1]])]
    B = B[~((sk.V[B[:, 0], 1] == 0) & (sk.V[B[:, 1], 1] == 0))]; i, j = np.unique(B, return_inverse=True); j = j.reshape(-1, 2); P = sk.V[i]; n = sk.normal(P)
    d = np.zeros_like(P); e = P[j[:, 1]]-P[j[:, 0]]   # not normalised: a tiny edge must not steer the lip
    for k in (0, 1): np.add.at(d, j[:, k], np.cross(n[j[:, k]], e))
    d[P[:, 1] == 0, 1] = 0; d /= np.maximum(np.linalg.norm(d, axis=1), 1e-9)[:, None]; return i, j, P, n, d

def pocket(sk, out, lab, direction, depth, lip=.6, rim='paint', wall='black', floor='black', taper=0., steps=4, near=None):
    """Rolled edge, side wall and floor behind a label. Gives every opening real thickness."""
    i, j, P, n, d = border(sk, lab, near); D = np.asarray(direction, float); R, N = [P], [n]
    for q in np.linspace(0, np.pi/2, steps+1)[1:]: R.append(P+d*lip*np.sin(q)+D*lip*(1-np.cos(q))); N.append(n*np.cos(q)+d*np.sin(q))
    def quads(A, NA, B, NB, f):
        m = len(P); T = np.concatenate([np.stack([j[:, 0], j[:, 1], m+j[:, 0]], 1), np.stack([j[:, 1], m+j[:, 1], m+j[:, 0]], 1)]); out.add(f, np.concatenate([A, B]), np.concatenate([NA, NB]), T)
    for k in range(steps): quads(R[k], N[k], R[k+1], N[k+1], rim)
    f = d-(d@D)[:, None]*D; f /= np.maximum(np.linalg.norm(f, axis=1), 1e-9)[:, None]   # the wall runs along D, so its normal is square to it
    quads(R[-1], f, P+d*(lip+taper)+D*depth, f, wall)
    if floor: emit_label(sk, out, lab, floor, D*depth)

def flowing(pts, corner=50., step=1.5):
    """Curve through hand-picked points; turns sharper than `corner` degrees stay corners."""
    p = np.asarray(pts, float); e = np.diff(p, axis=0); e /= np.linalg.norm(e, axis=1)[:, None]
    if len(p) < 4 or len(p) > 30: return p
    c = np.r_[0, np.where((e[1:]*e[:-1]).sum(1) < np.cos(np.radians(corner)))[0]+1, len(p)-1]; out = [p[:1]]
    for i, k in zip(c[:-1], c[1:]): q = p[i:k+1]; out.append(spline(q, max(2, int(np.linalg.norm(np.diff(q, axis=0), axis=1).sum()/step)))[1:])
    return np.concatenate(out)
def gap(sk, pts, view, ok, over=(0,)):
    """Insert a shut line now; open_gaps() widens it after all cuts."""
    f, L = line_sd(flowing(pts), view); near = lambda P: ok(P) & f(P)[2] & (np.abs(f(P)[0]) < 4*sk.h)
    sk.cut(lambda P: f(P)[0], near, tol=.12); sk.__dict__.setdefault('gaps', []).append((f, L, ok, over, view))
def open_gaps(sk, out, w=.19, depth=.7, finish='gap'):
    for f, L, ok, over, view in sk.__dict__.get('gaps', []):
        s, t, seg = f(sk.V); w0 = np.where((np.abs(s) >= .03) & (np.abs(s) < .2) & seg & ok(sk.V) & ~sk.rims() & (sk.V[:, 1] > 0))[0]   # later refinement put these beside the line: back onto it, or the seam breaks
        if len(w0):
            for _ in range(2): P = sk.V[w0]; n = sk.normal(P); g = np.stack([(f(P+d)[0]-f(P-d)[0])/.2 for d in np.eye(3)*.1], 1); g -= (g*n).sum(1)[:, None]*n; sk.V[w0] = P-(f(P)[0]/np.maximum((g*g).sum(1), .2))[:, None]*g
            s, t, seg = f(sk.V)
        on = (np.abs(s) < .035) & seg & ok(sk.V); T = sk.T; own = np.isin(sk.L, over); E = np.concatenate([T[own][:, [0, 1]], T[own][:, [1, 2]], T[own][:, [2, 0]]]); K = {(a, b) for a, b in E}
        ch = np.array([(a, b) for a, b in E if on[a] and on[b] and (b, a) in K and a < b])
        if not len(ch): continue
        breaks = (np.bincount(ch.ravel()) == 1).sum()//2; (print('   seam in %d pieces near' % breaks, sk.V[ch[0, 0]].round(0)) if breaks > 1 else None)
        v, j = np.unique(ch, return_inverse=True); j = j.reshape(-1, 2); cnt = np.bincount(j.ravel()); P = sk.V[v]; n = sk.normal(P)
        g = np.stack([(f(P+d)[0]-f(P-d)[0])/.2 for d in np.eye(3)*.1], 1); g -= (g*n).sum(1)[:, None]*n; g[P[:, 1] == 0, 1] = 0; g /= np.maximum(np.linalg.norm(g, axis=1), 1e-9)[:, None]
        W = np.where((cnt == 1) & (P[:, 1] > .01) & (np.minimum(t[v], L-t[v]) < 2), .0, w)[:, None]; m = len(sk.V); sk.V = np.concatenate([sk.V, P+g*W]); sk.V[v] = P-g*W
        look = np.full(m, -1); look[v] = m+np.arange(len(v)); c = f(sk.V[T].mean(1))[0]
        # side from the original (unmoved) centroid
        O = sk.V.copy(); O[v] = P; O[m:] = P; c = f(O[T].mean(1))[0]; k = (c > 0) & own; sk.T[k] = np.where(look[T[k]] >= 0, look[T[k]], T[k])
        B = P-n*depth; A0, A1 = P-g*W, P+g*W; M = len(P)
        for X, G in ((A0, g), (A1, -g)): out.add(finish, np.concatenate([X, B]), np.concatenate([G*.6+n*.4]*2), np.concatenate([np.stack([j[:, 0], j[:, 1], M+j[:, 0]], 1), np.stack([j[:, 1], M+j[:, 1], M+j[:, 0]], 1)]))

def surface_line(sk, pts, view, n=40, lift=0., smooth=True, start=None):
    """3-D polyline on the skin under a drawing in one view."""
    p = spline(pts, n) if smooth else np.stack([np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(pts)), np.array(pts, float)[:, k]) for k in (0, 1)], 1)
    i, j, a = VIEW[view]; O = np.empty((n, 3)); O[:, i], O[:, j] = p[:, 0], p[:, 1]; O[:, a] = {'side': 130., 'front': 270., 'rear': -300., 'top': 160.}[view] if start is None else start
    P = sk.cast(O, DIR[view]); return P+lift*np.nan_to_num(sk.normal(np.nan_to_num(P)))

def pattern(sk, out, poly, view, segs, depth, w, finish, margin=.5, ridge=.25, start=None):
    """Bars or mesh: 2-D segments clipped to the outline and hung behind the skin."""
    sd = poly_sd(poly); i, j, a = VIEW[view]; D = DIR[view]
    for s in segs:
        s = np.asarray(s, float); L = np.linalg.norm(np.diff(s, axis=0), axis=1).sum(); n = max(2, int(L/1.4)+1); p = np.stack([np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(s)), s[:, k]) for k in (0, 1)], 1)
        q = np.concatenate([np.linspace(p[k], p[k+1], 5)[:-1] for k in range(n-1)]+[p[-1:]]); ins = sd(q) < -margin
        if ins.sum() < 2: continue
        O = np.empty((len(q), 3)); O[:, i], O[:, j] = q[:, 0], q[:, 1]; O[:, a] = {'side': 130., 'front': 270., 'rear': -300., 'top': 160.}[view] if start is None else start
        P = sk.cast(O, D)+D*depth; P[~ins] = np.nan; run = np.split(np.arange(len(q)), np.where(np.diff((~np.isnan(P[:, 0])).astype(int)) != 0)[0]+1)
        for r in run:
            if len(r) > 1 and not np.isnan(P[r[0], 0]): out.ribbon(finish, P[r][::2] if len(r) > 6 and (len(r)-1) % 2 == 0 else P[r], -D, w, ridge)

def hexes(box, size, squash=1.):
    """Edges of a hexagonal net covering box=(u0,u1,v0,v1)."""
    out = []; dx, dy = size*np.sqrt(3), size*1.5*squash
    for r in range(int((box[3]-box[2])/dy)+3):
        for c in range(int((box[1]-box[0])/dx)+3):
            x, y = box[0]+dx*(c+.5*(r % 2)), box[2]+dy*r; a = np.pi/2+np.arange(4)*np.pi/3
            h = np.stack([x+size*np.cos(a), y+size*np.sin(a)*squash], 1); out += [h[0:2], h[1:3], h[2:4]]
    return out

# ---------------------------------------------------------------- car-level helpers
# Wheel arches: hub x, hub z, arch radius, half width of the car at the lip. The lip covers the tyre (half track + half tread + 4 mm), never wider than the published car.
WINGS = {'supra': ((123.5, 33., 36.6, 92.7), (-123.5, 33.8, 36.9, 92.7)), 'z': ((127.5, 34.3, 38.6, 90.9), (-127.5, 33.8, 38.2, 92.3)), 'mustang': ((135.95, 34.3, 37.4, 92.6), (-135.95, 35.1, 38.3, 95.75)), 'm2': ((137.35, 34.2, 37.8, 94.4), (-137.35, 34.6, 37.6, 94.4)),
 'cayman': ((122.8, 33.3, 36.4, 88.5), (-123.9, 34.3, 37.9, 90.)), 'r8': ((132.5, 33., 36.2, 94.9), (-132.5, 34.4, 37.3, 96.)), 'gtr': ((139., 35.5, 37.4, 92.7), (-139., 35.4, 37.4, 94.7)), 'civic': ((136.75, 31.7, 35.4, 94.5), (-136.75, 31.7, 35.4, 94.4)),
 'gr86': ((126.6, 30.9, 35.4, 87.2), (-127.6, 30.9, 33.8, 88.6)), 'zr1': ((136.15, 33.65, 37.6, 98.3), (-136.15, 35.3, 39.4, 101.2)), 'camaro': ((140.55, 33.28, 36.8, 95.2), (-140.55, 33.88, 37.1, 95.2)), 'db11': ((140.25, 35.8, 37.6, 96.3), (-140.25, 35.9, 37.6, 97.4)), 'f296': ((130., 34., 36.9, 94.9), (-130., 36.1, 38.6, 95.7)), 'lt765': ((133.5, 32.7, 36.2, 94.4), (-133.5, 34.55, 37.6, 96.4)), 'revuelto': ((138.95, 34.3, 36.9, 99.6), (-138.95, 36.9, 38.9, 101.6)), 'mc20': ((135., 34.2, 36.6, 96.7), (-135., 34.75, 37.2, 98.2))}
def flared(name, f, reach=30.):
    """The fits smooth the swelling of the wings away; push the flank out round each arch until the lip covers the tyre."""
    ease = lambda t: np.clip(t, 0, 1)**3*(10-15*np.clip(t, 0, 1)+6*np.clip(t, 0, 1)**2); W = []
    for x0, z0, r, y0 in WINGS.get(name, ()):
        t = np.radians(np.arange(0, 181, 6.)); y = np.arange(60., 112., .25); P = np.stack([(x0+(r+1.5)*np.cos(t))[:, None]+0*y, 0*t[:, None]+y, (z0+(r+1.5)*np.sin(t))[:, None]+0*y], -1); v = np.asarray(f(P[..., 0], P[..., 1], P[..., 2])) < 0
        s = np.where(v.any(1), y[len(y)-1-np.argmax(v[:, ::-1], 1)], 60.); d = np.clip(y0-s, 0, 7)*ease(np.sin(t)/.62); W.append((x0, z0, r, np.degrees(t), gaussian_filter1d(d, 1.6, mode='nearest'))); print('   wing at %.0f pushed out by up to %.1f cm' % (x0, d.max()))
    def g(x, y, z):
        D = 0.
        for x0, z0, r, a, d in W:
            q = np.hypot(x-x0, z-z0); D = D+np.interp(np.degrees(np.arctan2(z-z0, x-x0)), a, d, left=0, right=0)*(1-ease((q-r-2.)/reach))*ease((q-r+14.)/10.)  # nothing inside the wheel well: the angle is undefined at the hub
        return f(x, y-D*ease((y-42.)/36.), z)
    return g if W else f
class Car:
    def __init__(self, name, field, box, cams, h=3.1, fold=9.):
        self.n = name; self.cam = cams; self.sk = Skin(flared(name, field), box, h); self.o = Out(); self.next = 1; self.lab = {}
        for t in (fold, fold, fold): self.fold(t)
        for f, view, w in getattr(field, 'steps', []):   # mesh edges along the foot and the top of every drawn step, or its rim is a saw-tooth
            if view not in ('front', 'rear'): continue
            i, j, _ = VIEW[view]; s = 1 if view == 'front' else -1; d = lambda P: f(P[:, [i, j]]); ok = lambda P: (P[:, 0]*s > 150) & (self.sk.normal(P)[:, 0]*s > .15)
            for least in (1.4, .9, .9): self.sk.refine(lambda P: ok(P) & (d(P) < 1.) & (d(P) > -w-1.), least)
            for k in (0., -.25, -.5, -.75, -1.): self.sk.cut(lambda P: d(P)-k*w, lambda P: ok(P) & (np.abs(d(P)-k*w) < 1.5), tol=.1)
            for _ in range(3): self.sk.even(lambda P: ok(P) & (d(P) < .8) & (d(P) > -w-.8))
    def fold(self, deg):
        """Halve edges along which the skin turns: between the two ends, or in between (a narrow lip with equal normals on both sides)."""
        sk = self.sk; E = sk.edges(); n = sk.normal(sk.V); a, b = n[E[:, 0]], n[E[:, 1]]; c = (a*b).sum(1); l = np.linalg.norm(sk.V[E[:, 0]]-sk.V[E[:, 1]], axis=1); m = a+b; m /= np.maximum(np.linalg.norm(m, axis=1), 1e-9)[:, None]; P = sk.V[E].mean(1); g = sk.grad(P); q = np.maximum(np.linalg.norm(g, axis=1), .2)
        E = E[((c < np.cos(np.radians(deg))) | ((g*m).sum(1)/q < np.cos(np.radians(.6*deg))) & (np.abs(P[:, 1]) > .01) | (np.abs(sk.F(P))/q > .08)) & (l > .3*sk.h)]
        if len(E): k = len(sk.V); sk._split(E[:, 0], E[:, 1], sk.V[E].mean(1)); sk.project(2, np.arange(k, len(sk.V)))
        # a reflection is drawn from normals interpolated along the edge: halve it wherever that is more than 1.5 degrees off, or highlights look torn
        E = sk.edges(); n = sk.normal(sk.V); m = n[E[:, 0]]+n[E[:, 1]]; m /= np.maximum(np.linalg.norm(m, axis=1), 1e-9)[:, None]; P = sk.V[E].mean(1); g = sk.grad(P); q = np.maximum(np.linalg.norm(g, axis=1), .2); l = np.linalg.norm(sk.V[E[:, 0]]-sk.V[E[:, 1]], axis=1)
        E = E[((g*m).sum(1)/q < np.cos(np.radians(1.5))) & (np.abs(P[:, 1]) > .01) & (l > .8)]
        if len(E): k = len(sk.V); sk._split(E[:, 0], E[:, 1], sk.V[E].mean(1)); sk.project(2, np.arange(k, len(sk.V)))
    def trace(self, photo, px, grid=None):
        """Photo pixels -> points on the skin, folded to y>=0. grid=(x0,y0,scale) undoes an enlargement."""
        c = self.cam[photo]; p = np.asarray(px, float)
        if grid: p = p/grid[2]+np.array(grid[:2])
        v = np.stack([(p[:, 0]-c.size[0]/2)/c.q[6], (p[:, 1]-c.size[1]/2)/c.q[6], np.ones(len(p))], 1)@c.R; v /= np.linalg.norm(v, axis=1)[:, None]
        far = max(0., float(np.linalg.norm(c.C))-700.); S = c.C+v*(far if far > 200 else 0.)   # long lenses start beyond the ray length
        P = self.sk.cast(S, v, far=1100, step=1.5); bad = np.isnan(P[:, 0])
        for k in np.where(bad)[0]:  # just past the outline: closest approach of the ray, so the count is kept
            q = S[k]+v[k]*np.arange(150, 1100, 1.)[:, None]; f = self.sk.f(q[:, 0], np.abs(q[:, 1]), q[:, 2]); m = int(np.argmin(f)); P[k] = q[m]
            if f[m] > 4: print('   trace misses by %.1f cm' % f[m], photo, np.asarray(px)[k].tolist())
        P[:, 1] = np.abs(P[:, 1]); return P
    def region(self, name, poly, view, ok, over=('',), refine=1, band=2.5, least=None, limit=None):
        """limit: a second signed distance; an outline drawn in one view ends there where the skin turns out of that view."""
        k = self.lab.setdefault(name, len(self.lab)+1); ov = [0 if a == '' else self.lab[a] for a in over]; i, j, _ = VIEW[view]
        if view == 'top': ok_ = ok; ok = lambda p: ok_(p) & (p[:, 2] > 45)   # not the underside as well
        poly = np.asarray(poly); poly = poly[:, [i, j]] if poly.shape[1] == 3 else poly; f = in_view(poly, view); s = (lambda P: np.maximum(f(P), limit(P))) if limit else f; n = self.sk.region(s, ok, k, ov, refine, band, least)
        if n == 0: print('   EMPTY region', name)
        return poly
    def pocket(self, name, view, depth, **k): pocket(self.sk, self.o, self.lab[name], DIR[view] if isinstance(view, str) else view, depth, **k)
    def skin(self, name, finish, shift=0.): emit_label(self.sk, self.o, self.lab[name] if name else 0, finish, None if not shift else self.sk.normal(self.sk.V)*shift)
    def gap(self, pts, view, ok, over=('',)):
        i, j, _ = VIEW[view]; pts = np.asarray(pts); gap(self.sk, pts[:, [i, j]] if pts.shape[1] == 3 else pts, view, ok, [0 if a == '' else self.lab[a] for a in over])
    def drop(self, name): k = self.sk.L != self.lab[name]; self.sk.T = self.sk.T[k]; self.sk.L = self.sk.L[k]
    def arches(self, spec, ymin=55, depth=30., lip=1.1, liner='black', inner=40., rear=-32.):
        for i, (x, z, r) in enumerate(spec):
            t = np.linspace(0, 2*np.pi, 96, endpoint=False); n = 'arch%d' % i
            self.region(n, np.stack([x+r*np.cos(t), z+r*np.sin(t)], 1), 'side', lambda P: P[:, 1] > ymin, over=('', *[a for a in self.lab if not a.startswith('arch')]), refine=1); self.pocket(n, 'side', depth, lip=lip, wall=liner, floor=None, near=lambda P: (np.abs(np.hypot(P[:, 0]-x, P[:, 2]-z)-r) < 1.) | (P[:, 1] < ymin+3)); self.drop(n)   # not the folds inside the wheel opening
            # close the wheelhouse inboard of the tyre, or daylight shows through from the other side
            a = rear if x < 0 else -32.; q = np.radians(np.linspace(a, 180-a, 60)); s = np.stack([np.cos(q), 0*q, np.sin(q)], 1); R = r-lip-.15; at = lambda y, k: np.array([x, y, z])+s*k
            self.o.strip(liner, [at(ymin+16., R), at(inner, R)], [-s, -s]); self.o.strip(liner, [at(inner, R), at(inner, .1)], [np.tile([0, 1., 0], (60, 1))]*2)
    def lines(self, photo, px, view, finish, w, depth, ridge=.2, grid=None, n=30, smooth=True):
        """Lamp element drawn on the photo and hung behind the lens."""
        P = self.trace(photo, px, grid); P = spline(P, n) if smooth else np.concatenate([np.linspace(P[k], P[k+1], 8) for k in range(len(P)-1)]); D = DIR[view] if isinstance(view, str) else np.asarray(view, float); self.o.ribbon(finish, P+D*depth, -D, w, ridge); return P
def loft(o, finish, secs, closed_ends=True, crease=.75):
    """Closed sections (each an (n,3) loop) joined and capped, wound outward by signed volume."""
    S = np.array(secs, float); m, n = S.shape[:2]; V = S.reshape(-1, 3); i = np.arange(n); j = (i+1) % n; T = []
    for k in range(m-1): T += [np.stack([k*n+i, k*n+j, (k+1)*n+i], 1), np.stack([k*n+j, (k+1)*n+j, (k+1)*n+i], 1)]
    if closed_ends:  # fold the loop onto itself so thin concave sections cap cleanly
        for b, f in ((0, 1), ((m-1)*n, 0)):
            a, z = 0, n-1; q = []
            while z-a > 1: q.append((a, a+1, z)); a += 1; (q.append((a, z-1, z)) if z-a > 1 else None); z -= 1
            q = b+np.array(q); T.append(q[:, ::-1] if f else q)
    T = np.concatenate(T); c = V.mean(0); A = V[T]-c
    if np.einsum('ij,ij->', A[:, 0], np.cross(A[:, 1], A[:, 2])) < 0: T = T[:, ::-1]
    P, N, F = flat_shaded(V, T)
    key = np.round(P, 3); u, inv = np.unique(key, axis=0, return_inverse=True); inv = inv.ravel(); order = np.argsort(inv); M = N.copy(); st = np.r_[0, np.where(np.diff(inv[order]))[0]+1, len(inv)]
    for a, b in zip(st[:-1], st[1:]):
        q = order[a:b]; W = (N[q]@N[q].T > crease).astype(float); M[q] = W@N[q]
    M /= np.maximum(np.linalg.norm(M, axis=1), 1e-9)[:, None]; o.add(finish, P, M, F)
def wing_section(c, th, camber, n=14):
    """Unit aerofoil loop as (chordwise, vertical); leading edge at 0."""
    t = np.linspace(0, 1, n); s = .5-.5*np.cos(np.pi*t); y = th*2.6*(.2969*np.sqrt(s)-.126*s-.3516*s*s+.2843*s**3-.1015*s**4); m = -camber*4*s*(1-s)
    return np.concatenate([np.stack([s, m+y], 1), np.stack([s, m-y], 1)[-2:0:-1]])*c

# ---------------------------------------------------------------- lettering, badges, cabin lining
GLYPH = {'P': [[(-.9, -1), (-.9, 1), (.7, 1), (.95, .76), (.95, .34), (.7, .12), (-.9, .12)]], 'O': [[(-.65, -1), (-.95, -.71), (-.95, .71), (-.65, 1), (.65, 1), (.95, .71), (.95, -.71), (.65, -1), (-.65, -1)]],
 'R': [[(-.9, -1), (-.9, 1), (.7, 1), (.95, .76), (.95, .34), (.7, .12), (-.9, .12)], [(.1, .12), (.99, -1)]], 'C': [[(.91, .98), (-.59, .98), (-.93, .68), (-.93, -.67), (-.59, -.98), (.91, -.98)]],
 'V': [[(-.95, 1), (0, -1), (.95, 1)]], 'I': [[(0, 1), (0, -1)]], 'S': [[(.9, .95), (-.6, .95), (-.93, .65), (-.93, .3), (-.6, .03), (.6, .03), (.93, -.27), (.93, -.65), (.6, -.95), (-.9, -.95)]], '2': [[(-.9, .95), (.6, .95), (.93, .65), (.93, .3), (.6, .03), (-.6, .03), (-.93, -.27), (-.93, -.95), (.93, -.95)]], '0': [[(-.65, -1), (-.95, -.71), (-.95, .71), (-.65, 1), (.65, 1), (.95, .71), (.95, -.71), (.65, -1), (-.65, -1)]], 'N': [[(-.9, -1), (-.9, 1), (.9, -1), (.9, 1)]], 'E': [[(.91, -1), (-.88, -1), (-.88, 1), (.91, 1)], [(-.88, .02), (.62, .02)]], 'T': [[(-1, .94), (1, .94)], [(0, .94), (0, -.98)]], 'Z': [[(-.95, .97), (.95, .97), (-.95, -.97), (.95, -.97)]],
 '1': [[(-.55, .55), (0, 1), (0, -1)]], 'L': [[(-.85, 1), (-.85, -.97), (.9, -.97)]], 'A': [[(-.95, -1), (0, 1), (.95, -1)], [(-.6, -.35), (.6, -.35)]], 'M': [[(-.95, -1), (-.95, 1), (0, -.3), (.95, 1), (.95, -1)]],
 'Y': [[(-.95, 1), (0, .05), (.95, 1)], [(0, .05), (0, -1)]], 'G': [[(.92, .95), (-.57, .95), (-.95, .64), (-.95, -.68), (-.61, -.95), (.92, -.95), (.92, -.05), (.17, -.05)]],
 '8': [[(-.6, .05), (-.9, .35), (-.9, .75), (-.6, 1), (.6, 1), (.9, .75), (.9, .35), (.6, .05), (-.6, .05), (-.95, -.3), (-.95, -.75), (-.6, -1), (.6, -1), (.95, -.75), (.95, -.3), (.6, .05)]],
 '6': [[(.85, 1), (-.5, 1), (-.93, .6), (-.93, -.7), (-.6, -1), (.6, -1), (.93, -.7), (.93, -.2), (.6, .1), (-.93, .1)]]}
def frame(sk, at, view, side=1):
    """Seat of a badge: point on the skin, reading direction, up and outward normal."""
    i, j, a = VIEW[view]; O = np.zeros(3); O[i], O[j] = at; O[a] = {'side': 130.*side, 'front': 270., 'rear': -300., 'top': 160.}[view]; D = DIR[view]*(side if view == 'side' else 1)
    P = sk.cast(O[None], D)[0]; n = sk.normal(P[None])[0] if P[1] >= 0 else sk.normal(P[None]*[1, -1, 1])[0]*[1, -1, 1]
    if abs(P[1]) < 1e-6: n[1] = 0; n /= np.linalg.norm(n)
    u = {'front': (0, -1., 0), 'rear': (0, 1., 0), 'top': (0, 1., 0), 'side': (1.*side, 0, 0)}[view]; u = np.array(u); u = np.array([0, 1., 0]) if view == 'top' and at[0] < 0 else u
    if view == 'top' and at[0] > 0: u = np.array([0, -1., 0])
    u = u-n*(u@n); u /= np.linalg.norm(u); v = np.cross(u, n); v = v if v[2] > 0 or (abs(v[2]) < .3 and v[0]*np.sign(-P[0]) > 0) else -v; return P, u, v, n
def lift(sk, Q, n, reach=4.):
    """Drop points onto the skin along -n."""
    S = np.sign(Q[:, 1:2]); return sk.cast(Q+n*reach, -n, far=reach*2.5, step=.25)
def word(c, text, at, view, h, adv, finish='steel', r=.17, side=1, slant=0., wide=1., rise=.12, edge=None):
    """Raised stroke lettering seated point by point on the skin; not mirrored."""
    P, u, v, n = frame(c.sk, at, view, side)
    for k, ch in enumerate(text):
        for s in GLYPH.get(ch, []):
            s = np.array(s, float); q = np.concatenate([np.linspace(s[i], s[i+1], 4)[:-1] for i in range(len(s)-1)]+[s[-1:]]); x = adv*(k-(len(text)-1)/2)+(q[:, 0]*wide+slant*q[:, 1])*h/2; Q = lift(c.sk, P+x[:, None]*u+(q[:, 1]*h/2)[:, None]*v, n)
            if view in ('front', 'rear'): i, j, a_ = VIEW[view]; S = np.zeros((len(x), 3)); S[:, 1] = at[0]+x*u[1]/abs(u[1]); S[:, 2] = at[1]+q[:, 1]*h/2*abs(v[2]); S[:, 0] = 270. if view == 'front' else -270.; Q = c.sk.cast(S, DIR[view])   # keeps the line level on a curved panel
            if np.isnan(Q).any(): print('   word off skin', text, ch); continue
            keep = np.r_[True, np.linalg.norm(np.diff(Q, axis=0), axis=1) > 1e-3]; Q = Q[keep]
            if edge: c.o.tube(edge+'*', Q+n*rise*.4, r*1.55, 6, up=n, flat=.6)
            c.o.tube(finish+'*', Q+n*rise, r, 6, up=n, flat=.8)
def badge(c, at, view, w, ratio):
    """Record a seat for a run-length emblem: frame plus skin height on a 9x7 grid."""
    P, u, v, n = frame(c.sk, at, view); H = np.zeros((9, 7))
    for a in range(9):
        Q = P+u*w*(a/8-.5)+v*w*ratio*(np.arange(7)/6-.5)[:, None]; L = lift(c.sk, Q, n); H[a] = np.nan_to_num(((L-Q)@n))
    c.__dict__.setdefault('badges', []).append((P, u, v, n, w, w*ratio, H)); print('   badge', np.round(P, 1), 'relief', np.round(np.ptp(H), 2))
def wipers(c, base, tips, finish='black', lifted=1.1):
    """Two parked arms and blades lying on the windscreen; plan-view points (x, y) signed."""
    for (b, e0, e1) in base:
        q = np.array([np.linspace(e0, e1, 16)[:, 0], np.linspace(e0, e1, 16)[:, 1], np.full(16, 170.)]).T; P = c.sk.cast(q, DIR['top']); n = c.sk.normal(P*[1, 1, 1]); n[:, 1] *= np.sign(P[:, 1])*np.sign(n[:, 1])*np.sign(n[:, 1])
        c.o.tube(finish+'*', P+[0, 0, .5], .42, 6); m = P[7]+[0, 0, lifted]; B = c.sk.cast(np.array([[b[0], b[1], 170.]]), DIR['top'])[0]; c.o.tube(finish+'*', np.array([B+[0, 0, .3], B+[0, 0, 1.6], (B+m)/2+[0, 0, 1.4], m]), .62, 6)
def liner(c, x0, x1, zmin, finish='hide', t=1.7):
    """Headlining: the solid greenhouse skin again from the inside."""
    sk = c.sk; g = sk.V[sk.T].mean(1); k = (sk.L == 0) & (g[:, 0] > x0) & (g[:, 0] < x1) & (g[:, 2] > zmin); n = sk.normal(sk.V); c.o.add(finish, sk.V-n*t, -n, sk.T[k])
def hexflat(box, R, squash=1.):
    """Honeycomb with level tops, as on the wide lower grilles; box=(y0,y1,z0,z1)."""
    out = []; dx, dz = 1.5*R, np.sqrt(3)*R*squash; a = np.arange(7)*np.pi/3
    for c in range(-1, int((box[1]-box[0])/dx)+2):
        for r in range(-1, int((box[3]-box[2])/dz)+2):
            h = np.stack([box[0]+dx*c+R*np.cos(a), box[2]+dz*(r+.5*(c % 2))+R*np.sin(a)*squash], 1); out += [h[0:2], h[1:3], h[2:4]]
    return out
def ring_loop(o, finish, C, D, u, v, w, h, pw, width, ridge=.25, n=40):
    """Closed rounded-rectangle light guide centred at C, facing -D."""
    t = np.linspace(0, 2*np.pi, n+1); a = np.sign(np.cos(t))*np.abs(np.cos(t))**pw; b = np.sign(np.sin(t))*np.abs(np.sin(t))**pw; P = C+np.outer(a*w, u)+np.outer(b*h, v); T = np.roll(P[:-1], -1, 0)-np.roll(P[:-1], 1, 0); T = np.r_[T, T[:1]]; T /= np.linalg.norm(T, axis=1)[:, None]; B = np.cross(-D, T); o.strip(finish, [P-B*width/2, P-D*ridge, P+B*width/2], [-D-B*.7, np.tile(-D, (n+1, 1)), -D+B*.7])
def pipe(o, C, r, length=16., n=29, finish='steel'):
    """Polished tail pipe pointing backwards."""
    t = np.linspace(0, 2*np.pi, n); C = np.asarray(C, float); d = np.stack([0*t, np.cos(t), np.sin(t)], 1); X = np.array([1., 0, 0])
    o.strip(finish, [C+d*r+X*length, C+d*r+X*.5, C+d*(r-.3), C+d*(r-.75)+X*.4, C+d*(r-.9)+X*6], [d, d-X*.4, np.tile(-X, (n, 1)), -d-X*.4, -d]); o.strip('inlet', [C+d*(r-.9)+X*6, C+d*.01+X*6], [np.tile(-X, (n, 1))]*2)
