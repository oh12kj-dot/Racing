"""Station-defined car volume that can be fitted to photographs.

A Body holds six sheets (top, side, front, rear, gtop, gside) as feature lines, exactly like the
hand-made cars. fit() moves the station values so that rays through traced silhouettes graze the
volume and points triangulated from two photographs lie on it. Positions along each line stay put.
"""
import calib
import json, os, copy, numpy as np
from scipy.ndimage import spline_filter, gaussian_filter1d
from sculpt import Sheet, curve, rint, smin, spline, ease
from render import photo_cams
NAMES = ('top', 'side', 'front', 'rear', 'gtop', 'gside')
SPAN = {'top': ((-245, 250), (0, 105)), 'side': ((-245, 250), (0, 115)), 'front': ((0, 105), (0, 110)), 'rear': ((0, 105), (0, 120)), 'gtop': ((-245, 250), (0, 105)), 'gside': ((-245, 250), (55, 150))}
SMOOTH = {'top': (8., 4.), 'side': (8., 3.5), 'front': (4.5, 2.), 'rear': (4.5, 2.), 'gtop': (6., 4.), 'gside': (8., 4.)}   # close to the station spacing: less shows every station as a ripple in the reflections
class Body:
    def __init__(self, lines, floor, rs, kb, gr, rf=2.4, rrr=1.8, gx=125., gz=72., smooth={}, grear=4., span={}):
        self.span = {**SPAN, **span}
        self.lines = {n: [([tuple(p) for p in a], [tuple(p) for p in b]) for a, b in lines[n]] for n in NAMES}; self.sm = {**SMOOTH, **smooth}; self.extra = []; self.soft = None
        self.floor, self.rs, self.kb, self.gr = floor, rs, kb, gr; self.rf, self.rr, self.gx, self.gz, self.grear = curve(rf), curve(rrr), gx, gz, grear; self.sheet = {n: self.make(n) for n in NAMES}
    def make(self, n): return Sheet(*self.span[n], self.mirrored(n), *self.sm[n])
    def mirrored(self, n):   # the car is symmetric, so every sheet over y crosses the middle square
        L = self.lines[n]
        if n in ('top', 'gtop'): return L+[([(u, -v) for u, v in a], b) for a, b in L if a[0][1] > 0]
        if n in ('front', 'rear'): return [([(-u, v) for u, v in a[::-1] if u > 0]+a, [(-u, w) for u, w in b[::-1] if u > 0]+b) for a, b in L]
        return L
    def nose(self, back=20., down=13., y0=58., y1=76.):
        """Join bonnet and front face by one curve in every lengthwise section: leaves the bonnet `back` cm behind their corner and meets the face `down` cm below it.

        Fitted on their own the two sheets keep a step or a ridge where they cross, and that shows as a line right across the bonnet."""
        T, F = self.sheet['top'], self.sheet['front']; ys = F.U; X, Z = T.U, F.V; dT, dF = np.zeros_like(T.T), np.zeros_like(F.T); w = 1-ease((ys-y0)/(y1-y0))
        for i, y in enumerate(ys):
            if w[i] <= 0: break
            zt, xf = T(X, np.full(len(X), y)), F(np.full(len(Z), y), Z); k = np.flatnonzero((X > 130) & (X > np.interp(zt, Z, xf)))
            if not len(k): continue
            xc = X[k[0]]; zc = zt[k[0]]; a, b = xc-back, zc-down; p, q = np.interp(a, X, zt), np.interp(b, Z, xf); sa = (np.interp(a+1.5, X, zt)-np.interp(a-1.5, X, zt))/3; sb = (np.interp(b+1.5, Z, xf)-np.interp(b-1.5, Z, xf))/3
            z_ = (p+sa*(q-sb*b-a))/(1-sa*sb); z_ = np.clip(z_, b+1, p+.3); x_ = np.clip(q+sb*(z_-b), a+1, q+.3)   # where the two tangents meet
            t = np.linspace(0, 1, 81)[:, None]; C = (1-t)**2*[a, p]+2*t*(1-t)*np.array([x_, z_])+t**2*[q, b]; D = np.gradient(C, axis=0); j = int(np.argmin(np.abs(D[:, 0]+D[:, 1]))); j = min(max(j, 2), 78)   # change over where the curve leans 45 degrees
            n = np.where(X <= a, zt, np.interp(X, C[:j+1, 0], C[:j+1, 1])); m = X > C[j, 0]; n[m] = C[j, 1]+np.clip(D[j, 1]/max(D[j, 0], 1e-3), -5., -.05)*(X[m]-C[j, 0]); dT[:, i] = (n-zt)*w[i]
            C2, r = C[::-1], len(C)-1-j; g = np.where(Z <= b, xf, np.interp(Z, C2[:r+1, 1], C2[:r+1, 0])); m = Z > C[j, 1]; g[m] = C[j, 0]+np.clip(D[j, 0]/min(D[j, 1], -1e-3), -5., -.05)*(Z[m]-C[j, 1]); dF[i] = (g-xf)*w[i]
        n = min(dT.shape[1], len(ys)); T.T = T.T+gaussian_filter1d(dT, 2., axis=1, mode='nearest'); F.T = F.T+gaussian_filter1d(dF, 2., axis=0, mode='nearest'); T.bake(); F.bake()
        self.soft = lambda y, z: 1-.97*(1-ease((np.abs(y)-y0)/(y1-y0)))*ease((z-46)/6); return self
    def add(self, n, fn): self.sheet[n].add(fn); return self
    def field(self, x, y, z, off={}):
        S = self.sheet; o = lambda n: off.get(n, 0.)
        t = (z-S['top'](x, y)-o('top'))*S['top'].scale(x, y); w = (y-S['side'](x, z)-o('side'))*S['side'].scale(x, z)
        f = (x-S['front'](y, z)-o('front'))*S['front'].scale(y, z); r = (S['rear'](y, z)+o('rear')-x)*S['rear'].scale(y, z)
        b = rint(t, w, self.rs(x)); b = rint(b, f, (self.rf(z)+0*x)*(self.soft(y, z) if self.soft else 1.)); b = rint(b, r, self.rr(z)+0*x); b = rint(b, self.floor(x)-z, 1.2+0*x)
        g = rint((z-S['gtop'](x, y)-o('gtop'))*S['gtop'].scale(x, y), (y-S['gside'](x, z)-o('gside'))*S['gside'].scale(x, z), self.gr(x)); g = np.maximum(np.maximum(g, self.gz-z), np.maximum(x-self.gx, r+self.grear))
        b = smin(b, g, self.kb(x))
        for e in self.extra: b = e(x, y, z, b)
        return b
    __call__ = field
    # ------------------------------------------------------------ fitting
    def index(self): return [(n, i, k) for n in NAMES for i, (_, b) in enumerate(self.lines[n]) for k in range(len(b))]
    def get(self): return np.array([self.lines[n][i][1][k][1] for n, i, k in self.index()])
    def put(self, v, which=None):
        for (n, i, k), q in zip(self.index(), v): b = self.lines[n][i][1]; b[k] = (b[k][0], float(q))
        for n in which or NAMES: self.sheet[n] = self.make(n)
    def basis(self, eps=.5):
        out = []; v = self.get()
        for j, (n, i, k) in enumerate(self.index()):
            # only rows near the station can change, so rebuild a window and difference it
            b = self.lines[n][i][1]; q = b[k]; full = self.sheet[n]; (u0, u1), v_ = self.span[n]; m = 6*self.sm[n][0]; a, z = max(u0, np.floor(b[max(k-2, 0)][0]-m)) if k > 1 else u0, min(u1, np.ceil(b[min(k+2, len(b)-1)][0]+m)) if k < len(b)-2 else u1
            w0 = Sheet((a, z), v_, self.mirrored(n), *self.sm[n], raw=True); b[k] = (q[0], q[1]+eps); w1 = Sheet((a, z), v_, self.mirrored(n), *self.sm[n], raw=True); b[k] = q
            T = np.zeros_like(full.T); i0 = int(a-u0); T[i0:i0+len(w0.T)] = (w1.T-w0.T)/eps; s = copy.copy(full); s.c = spline_filter(T, order=3, mode='nearest'); out.append((n, s))
        return out
def rays(cam, px):
    p = np.asarray(px, float); v = np.stack([(p[:, 0]-cam.size[0]/2)/cam.q[6], (p[:, 1]-cam.size[1]/2)/cam.q[6], np.ones(len(p))], 1)@cam.R; return np.broadcast_to(cam.C, v.shape).copy(), v/np.linalg.norm(v, axis=1)[:, None]
def match(camA, a, camB, b, n=30, gap=2.5, order=.25):
    """Triangulate a curve drawn in the same direction in two photos. The epipolar distance picks the partner,
    and a monotone path along both drawings settles loops where the epipolar line crosses twice."""
    a, b = spline(a, n), spline(b, 400); O, v = rays(camA, a); Ob, w = rays(camB, b); m = len(b); E = np.empty((n, m)); M = np.empty((n, m, 3))
    for i, (o, d) in enumerate(zip(O, v)):
        r = o-Ob; dw = w@d; c = np.maximum(1-dw*dw, 1e-9); s = ((w*r).sum(1)*dw-(r@d))/c; t = ((w*r).sum(1)-dw*(r@d))/c; P, Q = o+s[:, None]*d, Ob+t[:, None]*w; E[i] = np.linalg.norm(P-Q, axis=1); M[i] = (P+Q)/2
    C = np.minimum(E, 8)**2+(order*20*(np.arange(m)[None]/(m-1)-np.arange(n)[:, None]/(n-1)))**2; D = C.copy(); back = np.zeros((n, m), int)
    for i in range(1, n):
        q = np.minimum.accumulate(D[i-1]); k = np.maximum.accumulate(np.where(D[i-1] <= q, np.arange(m), 0)); D[i] += q; back[i] = k
    k = int(D[-1].argmin()); path = [k]
    for i in range(n-1, 0, -1): k = back[i, k]; path.append(k)
    out = []
    for i, k in enumerate(path[::-1]):
        lo, hi = max(0, k-14), min(m, k+15); z = lo+int(E[i, lo:hi].argmin()); c = lo+np.where(E[i, lo:hi] < E[i, z]+.3)[0]   # a stretch along the epipolar line pins nothing down
        if 0 < z < m-1 and E[i, z] < gap and np.linalg.norm(M[i, c]-M[i, z], axis=1).max() < 4: out.append(M[i, z])
    return np.array(out).reshape(-1, 3)
def cabin(cl, crown, belt, tumble, zb=97., ys=(0, 30, 48, 62, 74), zs=(88, 98, 108, 118, 128, 138), barrel=.0012):
    """Greenhouse stations from measured lines: cl (x, z) centre line of screens and roof, crown (x, k) with
    z = cl - k*y*y, belt (x, y) half width at height zb, tumble (x, s) with y = belt - s*(z-zb)."""
    f = lambda c, x: np.interp(x, *zip(*sorted(c))); X = [x for x, _ in belt]
    xs = [x for x, _ in cl]
    return ([([(0, y)], [(x, round(float(z-f(crown, x)*y*y), 2)) for x, z in cl]) for y in ys],
            [([(0, z)], [(x, round(float(y-f(tumble, x)*(z-zb)-barrel*(z-zb)**2), 2)) for x, y in belt]) for z in zs])
def fit(body, sil, pts, it=11, prior=8., bend=5., clampf=5., verbose=True, sil_w=1., names=None, fair=.12, grid=6., keep=0.):
    """sil: list of (cam, px polyline[, weight]); pts: (n,3) or list of (n,3[, weight])."""
    O, V, L, W = [], [], [], []
    for s in sil:
        cam, px = s[0], s[1]; q = spline(px, max(4, int(np.linalg.norm(np.diff(np.asarray(px, float), axis=0), axis=1).sum()/(cam.q[6]/np.linalg.norm(cam.C)*4)))); o, v = rays(cam, q); O.append(o); V.append(v); L += [s[3] if len(s) > 3 else '?']*len(q); W += [sil_w*(s[2] if len(s) > 2 else 1.)]*len(q)
    O, V = np.concatenate(O), np.concatenate(V); P3 = np.concatenate([np.atleast_2d(p[0] if isinstance(p, tuple) else p) for p in pts]) if len(pts) else np.zeros((0, 3)); PW = np.concatenate([np.full(len(np.atleast_2d(p[0] if isinstance(p, tuple) else p)), p[1] if isinstance(p, tuple) else 1.) for p in pts]) if len(pts) else np.zeros(0)
    P3 = P3*[1, 1, 1]; P3[:, 1] = np.abs(P3[:, 1]); ev = lambda P, **k: body.field(P[:, 0], np.abs(P[:, 1]), P[:, 2], **k)
    tc = -(O*V).sum(1)+60*V[:, 2]; idx = body.index(); v0 = body.get(); nb = {}
    A = []; J0 = {q: j for j, q in enumerate(idx)}
    for n, i, k in idx:   # neighbours along a line, and the nearest station of the next line
        if (n, i, k+1) in J0: b = body.lines[n][i][1]; A.append((J0[n, i, k], J0[n, i, k+1], max(.35, min(1., 14/max(4., b[k+1][0]-b[k][0])))))
        if (n, i+1, 0) in J0: u = body.lines[n][i][1][k][0]; b = body.lines[n][i+1][1]; m = int(np.argmin([abs(q[0]-u) for q in b])); A.append((J0[n, i, k], J0[n, i+1, m], .6 if abs(b[m][0]-u) < 12 else .15))
    A = np.array(A); D = np.zeros((len(A), len(idx))); D[np.arange(len(A)), A[:, 0].astype(int)] = A[:, 2]/bend; D[np.arange(len(A)), A[:, 1].astype(int)] = -A[:, 2]/bend
    G0 = {}   # hand-drawn sheets: with keep > 0 it is the correction, not the shape, that has to be fair
    use = np.ones(len(idx), bool) if names is None else np.array([q[0] in names for q in idx])
    PW0 = PW.copy(); sure = PW0 >= 1.5   # landmarks read in several photographs, unlike curves matched between two
    for step in range(it):
        if keep:   # outlines first; then triangulated points that still disagree with them are mismatched curves, not measurements
            if step < 4: PW = np.where(sure, PW0, PW0*.08)
            elif step == 4:
                e = ev(P3); ok = sure | (e < 3) & (e > -6); PW = PW0*ok
                if verbose and (~ok).any(): print('   dropped', (~ok).sum(), 'of', len(ok), *['%d,%d,%d(%+.0f)' % (*P3[i], e[i]) for i in np.flatnonzero(~ok)[::3]])
        t = tc[:, None]+np.arange(-300, 301, 4.) if step == 0 else tb[:, None]+np.arange(-40, 41, 4.)
        for h in (4., 1., .25):
            P = O[:, None]+t[..., None]*V[:, None]; F = ev(P.reshape(-1, 3)).reshape(t.shape); k = F.argmin(1); tb = t[np.arange(len(t)), k]; t = tb[:, None]+np.arange(-4, 5)*h/4
        G = np.concatenate([O+tb[:, None]*V, P3]); r = ev(G); w = np.r_[W, PW]; lim = np.r_[np.full(len(O), 6. if keep else 1.2), np.where(sure & (keep > 0), 4., 1.2)]; m = np.minimum(1, lim/np.maximum(np.abs(r), 1e-6)); far = np.abs(r) > (3 if step < 4 else 2)*clampf; far[:len(O)] &= not keep; w2 = w*m*np.where(far, .15 if step < 3 else .01, 1)
        if step in (0, 3, 6): B = body.basis(); C = [None]*len(B)
        dS = {n: (ev(G, off={n: .05})-r)/.05 for n in NAMES}; ab = {'top': (0, 1), 'side': (0, 2), 'front': (1, 2), 'rear': (1, 2), 'gtop': (0, 1), 'gside': (0, 2)}; Ga = np.abs(G*[0, 1, 0])+G*[1, 0, 1]
        J = np.stack([dS[n]*s(Ga[:, ab[n][0]], Ga[:, ab[n][1]]) for n, s in B], 1); J[:, ~use] = 0
        if fair:   # minimum-variation sheets: third differences of the active part of every sheet stay small
            Mf, gf = np.zeros((len(idx),)*2), np.zeros(len(idx))
            for n in NAMES:
                (u0, u1), (v0_, v1) = body.span[n]; u, v_ = np.arange(u0, u1+1, grid), np.arange(v0_-(12 if v0_ == 0 else 0), v1+1, grid); Ug, Vg = np.meshgrid(u, v_, indexing='ij'); j = [a for a, (m_, _) in enumerate(B) if m_ == n]; T0 = body.sheet[n](Ug, np.abs(Vg)); G0.setdefault(n, T0.copy()); Bn = np.stack([B[a][1](Ug, np.abs(Vg)) for a in j], -1)
                X = {'top': (Ug, Vg, T0), 'gtop': (Ug, Vg, T0), 'side': (Ug, T0, Vg), 'gside': (Ug, T0, Vg), 'front': (T0, Ug, Vg), 'rear': (T0, Ug, Vg)}[n]; act = np.where(np.abs(body.field(X[0], np.abs(X[1]), X[2])) < 1.2, 1., .12)
                for a, b_ in ((3, 0), (2, 1), (1, 2), (0, 3)):
                    d3 = lambda Z: np.diff(np.diff(Z, a, axis=0), b_, axis=1); h = d3(T0-keep*G0[n]); k = d3(Bn).reshape(-1, len(j)); aw = act[a//2:, b_//2:][:h.shape[0], :h.shape[1]].ravel(); h = h.ravel(); wf = (aw/fair)**2*np.minimum(1, 2*fair/np.maximum(np.abs(h), 1e-9))*(3. if a and b_ else 1.)*.5
                    Mf[np.ix_(j, j)] += (k.T*wf)@k; gf[j] += k.T@(wf*h)
        else: Mf = gf = 0.
        v = body.get(); q = v-v0; s_ = .7; M = Mf+(J.T*(w2/s_**2))@J+D.T@D+np.eye(len(v))/prior**2; g = gf+J.T@(w2*r/s_**2)+D.T@(D@q)+q/prior**2; d = -np.linalg.solve(M, g); d = np.clip(d, -4, 4)*use
        if verbose: print('  fit %d rms %.2f median %.2f p90 %.2f' % (step, np.sqrt(np.mean(np.clip(r, -8, 8)**2)), np.median(np.abs(r)), np.percentile(np.abs(r), 90)))
        body.put(v+d)
    r = ev(G)
    if verbose:
        ns = len(O)
        for l in dict.fromkeys(L): k = np.array([q == l for q in L]); e = r[:ns][k]; i = np.abs(e).argmax(); print('   %-14s n=%3d mean %+.2f max %+.2f at' % (l, k.sum(), e.mean(), e[i]), np.round(G[:ns][k][i], 0))
        e = r[ns:]; [print('   point', np.round(G[ns:][i], 0), '%+.2f' % e[i]) for i in np.argsort(-np.abs(e))[:10] if abs(e[i]) > 1.5]
    return body
def save(body, path): json.dump({n: body.lines[n] for n in NAMES}, open(path, 'w'), separators=(',', ':'))
def load(path): return json.load(open(path))
def pad(lines):
    out = []
    for n in NAMES: out.append("'%s': [\n" % n+',\n'.join('  (%s, [%s])' % ([(round(a, 1), round(b, 1)) for a, b in v], ', '.join('(%g, %.1f)' % (a, b) for a, b in w)) for v, w in lines[n])+']')
    return ',\n'.join(out)
def flipped(cam):
    """The same photo seen in a mirror: right-hand features on the left half and back."""
    import copy; c = copy.copy(cam); c.q = cam.q.copy(); c.q[1] = -c.q[1]; c.C = c.q[:3]; c.R = cam.R*[1, -1, 1]; return c
class Photos:
    """Reads coordinates given on grid crops: ph('side', [(u, v), ...]) -> original pixels."""
    def __init__(self, car, crops): self.P, self.cam = photo_cams(car); self.crop = crops; self.dist = getattr(__import__('picks_'+car), 'DIST', {})
    def __call__(self, photo, px, crop=None): x0, y0, k = self.crop[crop or photo]; q = np.asarray(px, float)*k+[x0, y0]; return calib.undistort(q, self.cam[photo].size, self.dist[photo]) if photo in self.dist else q
    def sil(self, photo, px, w=1., crop=None): return (self.cam[photo], self(photo, px, crop), w, photo)
    def pair(self, a, pa, b, pb, n=30, flip=False, w=1., gap=2.5, crop=(None, None)):
        """flip: the two photos show opposite sides of the car."""
        cb = flipped(self.cam[b]) if flip else self.cam[b]; Q = match(self.cam[a], self(a, pa, crop[0]), cb, self(b, pb, crop[1]), n, gap); print('   pair', a, b, len(Q), 'of', n, np.round(Q[[0, -1]], 0).tolist() if len(Q) else ''); return (Q, w)
    def tri(self, a, pa, b, pb, flip=False, w=1., crop=(None, None), gap=1.5):
        """Corners seen in both photos, given in the same order."""
        cb = flipped(self.cam[b]) if flip else self.cam[b]; O, v = rays(self.cam[a], self(a, pa, crop[0])); o, u = rays(cb, self(b, pb, crop[1])); r = O-o; c = (u*v).sum(1); d = np.maximum(1-c*c, 1e-9); s = ((u*r).sum(1)*c-(r*v).sum(1))/d; t = ((u*r).sum(1)-c*(r*v).sum(1))/d; A, B = O+s[:, None]*v, o+t[:, None]*u; g = np.linalg.norm(A-B, axis=1); print('   tri', a, b, [(*np.round(q).astype(int).tolist(), round(float(e), 1)) for q, e in zip((A+B)/2, g)]); return ((A+B)[g < gap]/2, w)
    def marks(self, names, w=3.): return (np.array([self.P[n] for n in [*names, *(k for k in ('roof', 'roofF', 'roofR', 'roofS', 'flF', 'flR') if k in self.P and k not in names)]]), w)   # with the published height and width
