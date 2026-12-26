"""Shared exterior parts for the fitted bodies: mirrors from their photographed outline, glazing, handles, flaps."""
from sculpt import *
import sculpt
from scipy.spatial import cKDTree
GLYPH.update({'H': [[(-.9, -1), (-.9, 1)], [(.9, -1), (.9, 1)], [(-.9, 0), (.9, 0)]], '4': [[(.45, -1), (.45, 1), (-.95, -.35), (.95, -.35)]], '.': [[(-.2, -.86), (.2, -.86)]], '7': [[(-.9, .95), (.9, .95), (-.3, -1)]], '5': [[(.85, .95), (-.8, .95), (-.85, .1), (.6, .1), (.93, -.2), (.93, -.65), (.6, -.95), (-.9, -.95)]],
 'D': [[(-.9, -1), (-.9, 1), (.55, 1), (.95, .6), (.95, -.6), (.55, -1), (-.9, -1)]], 'U': [[(-.93, 1), (-.93, -.6), (-.6, -.97), (.6, -.97), (.93, -.6), (.93, 1)]], 'X': [[(-.95, 1), (.95, -1)], [(-.95, -1), (.95, 1)]], 'W': [[(-1, 1), (-.5, -1), (0, .6), (.5, -1), (1, 1)]], '3': [[(-.9, .95), (.6, .95), (.93, .65), (.93, .3), (.6, .03), (-.3, .03)], [(.6, .03), (.93, -.27), (.93, -.65), (.6, -.95), (-.9, -.95)]]})
def sliced(V, N, T, g):
    """Cut triangles along g = 0 so that a two-tone line is straight, not a saw-tooth of whole triangles."""
    s = g(V); s = np.where(np.abs(s) < 1e-4, 1e-4, s); p = (s > 0)[T]; n = p.sum(1); keep = T[(n == 0) | (n == 3)]; M = T[(n == 1) | (n == 2)]; lone = p[(n == 1) | (n == 2)]; lone = np.where((lone.sum(1) == 1)[:, None], lone, ~lone); k = lone.argmax(1); r = np.arange(len(M)); a, b, c = M[r, k], M[r, (k+1) % 3], M[r, (k+2) % 3]
    t, u = (s[a]/(s[a]-s[b]))[:, None], (s[a]/(s[a]-s[c]))[:, None]; mix = lambda A, i, j, w: A[i]+(A[j]-A[i])*w; m = len(V); i, j = m+r, m+len(M)+r
    N = np.concatenate([N, mix(N, a, b, t), mix(N, a, c, u)]); return np.concatenate([V, mix(V, a, b, t), mix(V, a, c, u)]), N/np.maximum(np.linalg.norm(N, axis=1), 1e-9)[:, None], np.concatenate([keep, np.stack([a, i, j], 1), np.stack([i, b, c], 1), np.stack([i, c, j], 1)])
def shell(o, secs, finish, crease=.5, cap=True, line=None):
    """loft() whose finish may depend on the triangle centre."""
    t = Out(); loft(t, 'x', secs, cap, crease); V, N, T = t.part['x'][0]; V, N, T = sliced(V, N, T, line) if line else (V, N, T); c = V[T].mean(1); f = finish(c) if callable(finish) else np.full(len(T), finish)
    for k in np.unique(f): o.add(str(k), V, N, T[f == k])
def plane(cam, px, axis, val):
    """Photo pixels onto the plane axis=val."""
    p = np.asarray(px, float); v = np.stack([(p[:, 0]-cam.size[0]/2)/cam.q[6], (p[:, 1]-cam.size[1]/2)/cam.q[6], np.ones(len(p))], 1)@cam.R; return cam.C+v*((val-cam.C[axis])/v[:, axis])[:, None]
def mirror(c, loop, x, depth, foot, split=None, rake=.22, top='paint', low='black', arm=(3.6, 1.5), arm_at=.25, glass=.88, drop=.6):
    """loop: outline (y, z) of the housing seen from the front; foot: point on the door skin; split: height (z at inner end, z at outer end) of the two-tone line."""
    o = c.o; q = smooth_loop(np.asarray(loop, float), 44); a = q*np.roll(q, -1, 0)[:, ::-1]; q = q if (a[:, 0]-a[:, 1]).sum() > 0 else q[::-1]; y0, y1 = q[:, 0].min(), q[:, 0].max(); m = (q.max(0)+q.min(0))/2
    ring = lambda dx, s, sh=0.: np.stack([x+dx-rake*(m[0]+(q[:, 0]-m[0])*s-y0), m[0]+(q[:, 0]-m[0])*s, m[1]+(q[:, 1]-m[1])*s+sh], 1)
    prof = [(-2.6, .93), (-2.3, .975), (-1.5, 1.), (0, 1.), (.22*depth, .985), (.45*depth, .93), (.65*depth, .83), (.82*depth, .66), (.93*depth, .43), (.985*depth, .2), (depth, .03)]
    def fin(p):
        if split is None: return np.full(len(p), top)
        return np.where(tone(p) < 0, low, top)
    tone = None if split is None else lambda p: p[:, 2]-split[0]-(split[1]-split[0])*np.clip((p[:, 1]-y0)/(y1-y0), 0, 1)
    shell(o, [ring(d, s) for d, s in prof], fin, .3, line=tone); g = ring(-2.75, glass); r = [ring(-2.6, .93), ring(-2.85, .915), ring(-2.35, glass+.005)]; b = np.array([-1., 0, 0]); o.strip('black', r, [np.tile(b, (44, 1))]*3, True)
    G = np.concatenate([ring(-2.3, glass), ring(-2.3, .02)[:1]*0+np.r_[x-2.3-rake*(m[0]-y0), m[0], m[1]]]); n = np.tile([-.985, -.15, .06], (45, 1)); i = np.arange(44); o.add('steel', G, n/np.linalg.norm(n, axis=1)[:, None], np.stack([i, (i+1) % 44, np.full(44, 44)], 1))
    c.mirror = (-1, (0, 0, 0))
    if arm is None: return
    # the arm leaves the lower inboard corner and lands on the door
    f = np.asarray(foot, float); e = np.array([x+.12*depth-rake*arm_at*(y1-y0), y0+arm_at*(y1-y0), q[:, 1].min()+drop+.10*(q[:, 1].max()-q[:, 1].min())]); t = np.linspace(0, 1, 9); P = f+(e-f)*t[:, None]; P[:, 2] += .12*np.linalg.norm(e-f)*np.sin(np.pi*t)*-.35; h = np.linspace(0, 2*np.pi, 18, endpoint=False); S = []
    for k in range(9): w = arm[0]*(1.25-.45*ease(t[k])+.25*max(0, t[k]-.75)*4); v = arm[1]*(1.3-.3*t[k]); S.append(P[k]+np.stack([w*np.cos(h), 0*h, v*np.sin(h)], 1)@np.eye(3))
    shell(o, S, low if low != top else top, .3)
def window(c, name, view, finish='glass', rim='black', lip=.35, depth=.55, inset=-.3):
    c.pocket(name, view, depth, lip=lip, rim=rim, floor=None); c.skin(name, finish, inset)
def near_edge(c, names, side=25):
    """Distance to the outline of one or more regions, away from the middle of the car."""
    i, j, P = border(c.sk, [c.lab[n] for n in names])[:3]; A, B = P[j[:, 0]], P[j[:, 1]]; k = (A[:, 1] > side) & (B[:, 1] > side); t = np.linspace(0, 1, 8, endpoint=False)[:, None, None]
    tree = cKDTree((A[k]+(B[k]-A[k])*t).reshape(-1, 3)); return lambda Q: tree.query(Q)[0]
def glassframe(c, w=1.6, post=0., give='wind', finish='black'):
    """Black trim round the side glass, `w` cm wide. `post`: least painted width of the A-pillar, taken out of the windscreen or the door glass."""
    ok = lambda P: (P[:, 1] > 38) & (P[:, 2] > 72)
    if post: d = near_edge(c, ['door' if give == 'wind' else 'wind']); c.sk.region(lambda P: d(P)-post, lambda P: ok(P) | (P[:, 1] > 30) & (P[:, 2] > 72), 0, (c.lab[give],), 1, 2.)
    d = near_edge(c, ['door']); k = c.lab.setdefault('frame', len(c.lab)+1); c.sk.region(lambda P: d(P)-w, ok, k, (c.lab['door'],), 1, 2.); c.frame = finish
def pillar(c, over=1.1, finish='satin', trim=True):
    """Inner A-pillar trim between the windscreen and the door glass: straight, smooth edges that lap over both openings like the painted glass border."""
    out = []
    if 'frame' in c.lab: c.skin('frame', c.frame)
    if not trim: return
    for names in (('wind',), ('door', 'frame', 'pillarB', 'pillarC', 'quarter')):
        P = border(c.sk, [c.lab[n] for n in names if n in c.lab])[2]; out.append(P[P[:, 1] > 25])
    W, D = out; lo = max(np.sort(W[:, 2])[20], np.sort(D[:, 2])[20])+1.; hi = min(W[:, 2].max(), D[:, 2].max())-3.5; z = np.linspace(lo, hi, 24); E = []
    for P, key in ((W, 1), (D, 0)):
        q = np.array([P[np.abs(P[:, 2]-a) < 1.3][np.argmax(P[np.abs(P[:, 2]-a) < 1.3][:, key])] for a in z]); E.append(q)
    g = np.linalg.norm(E[0]-E[1], axis=1); k0 = int(np.argmax(g < 1.5*np.median(g[6:]))); print('   pillar trim from z %.0f to %.0f, %.1f..%.1f wide' % (z[k0], z[-1], g[k0:].min(), g[k0:].max()))   # below that the two openings part round the mirror foot
    E = [np.stack([np.polyval(np.polyfit(z[k0:-2], q[k0:-2, k], 2), np.linspace(z[k0], z[-1], 24)) for k in (0, 1)]+[np.linspace(z[k0], z[-1], 24)], 1) for q in E]
    E = [np.concatenate([e[:1]+(e[:1]-e[1:2])*3, e, e[-1:]+(e[-1:]-e[-2:-1])*3.]) for e in E]; w, d = E; n = c.sk.normal((w+d)/2); a = d-w; L = np.linalg.norm(a, axis=1)[:, None]; a /= np.maximum(L, .5); t = np.linspace(0, 1, len(w))[:, None]; t = np.clip((1-t)/.3, 0, 1); t = t*t*(3-2*t); lap = over*t-.28*L*(1-t); w, d = w-a*lap-n*1.1, d+a*lap-n*1.1;   # runs out into the roof lining instead of ending in a step
    m = (w+d)/2-n*1.3
    def under(P, by):  # sink any point that is nearer to the outer skin than `by`
        P = P.copy()
        for _ in range(6): P -= c.sk.normal(P)*np.maximum(c.sk.F(P)+by, 0)[:, None]
        return P
    S = [under(p, by) for p, by in ((w, 1.1), (w-n*.5, 1.6), ((w*3+d)/4-n*1.3, 2.4), (m-n*.3, 2.7), ((w+3*d)/4-n*1.3, 2.4), (d-n*.5, 1.6), (d, 1.1), ((w+d)/2, 1.2))]; loft(c.o, finish, [np.stack([p[t] for p in S]) for t in range(len(w))])
def handle(c, x0, x1, z, dz=0., out=2.5, h=1.6, finish='paint', n=14):
    """Grab handle standing off the door between x0 and x1."""
    x = np.linspace(x0, x1, n); a = np.linspace(0, 1, n); w = np.sin(np.pi*np.clip(a, .04, .96))**.35; zz = z+dz*(a-.5); t = np.linspace(0, 2*np.pi, 14, endpoint=False); b = c.sk.cast(np.stack([x, np.full(n, 130.), zz], 1), DIR['side'])
    shell(c.o, [np.stack([np.full(14, x[i]), b[i, 1]+.3+out*w[i]*np.maximum(np.cos(t), -.5), zz[i]+h*w[i]*np.sin(t)], 1) for i in range(n)], finish, .4)
def flap(c, at, r, view='side', one=True, w=.32, sq=1., n=64, side=1):
    """Fuel flap: a thin seam round a point of the skin, on one side only."""
    P, u, v, nn = frame(c.sk, at, view, side); t = np.linspace(0, 2*np.pi, n+1); s = lambda a: np.sign(a)*np.abs(a)**(1/sq); Q = lift(c.sk, P+r*s(np.cos(t))[:, None]*u+r*s(np.sin(t))[:, None]*v, nn, 8.); k = ~np.isnan(Q).any(1); Q = Q[k]; N = c.sk.normal(Q*[1, 1, 1]) if side > 0 else c.sk.normal(Q*[1, -1, 1])*[1, -1, 1]; c.o.ribbon('gap*' if one else 'gap', Q+N*.05, N, w)
def fin(c, x0, x1, h, w=3., finish='paint'):
    p = np.array([(x0, 0), (x0+(x1-x0)*.45, .62*h), (x0+(x1-x0)*.76, h), (x0+(x1-x0)*.88, .97*h), (x1, 0)]); base = np.array([c.sk.cast(np.array([[x, 0, 170.]]), DIR['top'])[0, 2] for x, _ in p]); W = np.array([.13, .85, 1., .8, .17])*w
    loft(c.o, finish+'*', [np.array([[x, a, b_-.4+z*k] for (x, z), b_, a in zip(p, base, W)]+[[x, -a, b_-.4+z*k] for (x, z), b_, a in list(zip(p, base, W))[::-1]])*[1, f, 1] for k, f in ((0, 1), (.6, .7), (1., .16))])
def close(c, floor, zlow=.5):
    """Dark underside, open shut lines, then paint."""
    sk = c.sk; s = lambda P: P[:, 2]-floor(P[:, 0])-zlow; sk.region(s, lambda P: s(P) < 6, 99, (0,), 1, 1.5); emit_label(sk, c.o, 99, 'black'); open_gaps(sk, c.o); emit_label(sk, c.o, 0, 'paint')
def even(p, n=16, y0=-9., k=3):
    """Edge that crosses the middle of the car as one smooth curve: x = a + b*y^2 + c*y^4 through traced points, given from the middle outwards -> (x, y)."""
    p = np.asarray(p, float); y = np.abs(p[:, 1]); s = y.max(); A = np.stack([y*0+1, (y/s)**2, (y/s)**4][:k if len(p) > 4 else 2], 1); k = np.linalg.lstsq(np.r_[A, [[0, 0, .15][:A.shape[1]]]], np.r_[p[:, 0]-p[-1, 0], 0], rcond=None)[0]; t = np.linspace(y0, s, n); return np.stack([p[-1, 0]+sum(k[i]*(t/s)**(2*i) for i in range(len(k))), t], 1)
def mids(p, y=-9): p = np.asarray(p, float); return np.r_[[(y, p[0][1])], p, [(y, p[-1][1])]]
def cut_below(p, z=-5, y=-9): p = np.asarray(p, float); return np.r_[[(y, p[0][1])], p, [(p[-1][0], z), (y, z)]]
def raised(body, view, poly, h, w, round_=2.):
    """Raise (h>0) or sink the panel inside a drawn outline, blending over w cm from its edge."""
    f = poly_sd(smooth_loop(poly, 120) if round_ else poly); s = -1. if view == 'rear' else 1.
    def fn(u, v): U, V = np.broadcast_arrays(u, v); return s*h*ease(-f(np.stack([U.ravel(), V.ravel()], 1))/w).reshape(U.shape)
    body.add(view, fn); body.__dict__.setdefault('steps', []).append((f, view, w))
def crease(body, view, line, h, up, down, ends=8., noise=0):
    """Step along a drawn line: h at the line, dying out over `up` on its left and `down` on its right."""
    p = np.asarray(line, float); f = curve([tuple(q) for q in p]); a, b = p[0, 0], p[-1, 0]
    def fn(u, v): d = v-f(u); return h*np.where(d > 0, np.exp(-(d/up)**2) if up > 0 else 0., np.exp(-(d/down)**2) if down > 0 else 0.)*ease((u-a)/ends)*ease((b-u)/ends)
    body.add(view, fn)
def seam(c, P, side=1, w=.32, closed=True, finish='gap', both=False):
    """Thin seam along points already on the skin (fuel flap, handle cap, sensor); side=-1 puts it on the car's left."""
    P = np.asarray(P, float); P = np.r_[P, P[:1]] if closed else P; Q = spline(P, max(24, int(np.linalg.norm(np.diff(P, axis=0), axis=1).sum()/.7))); n = c.sk.normal(Q); Q = Q+n*.05; m = np.array([1, side, 1]); c.o.ribbon(finish if both else finish+'*', Q*m, n*m, w)
def disc(c, at, view, r, side=1, finish='gloss', rim='steel', rise=.25, rw=.3):
    """Round badge blank seated on the skin with a raised rim."""
    P, u, v, n = frame(c.sk, at, view, side); t = np.linspace(0, 2*np.pi, 37); d = np.cos(t)[:, None]*u+np.sin(t)[:, None]*v; m = '*' if view != 'x' else ''
    c.o.strip(finish+m, [P+n*rise+d*r, P+n*rise+d*.01], [np.tile(n, (37, 1))]*2); c.o.strip(rim+m, [P-n*.3+d*(r+rw), P+n*(rise+.1)+d*(r+rw), P+n*(rise+.1)+d*r, P+n*(rise-.05)+d*(r-.05)], [d, d+n, n-d, -d]); return P, u, v, n
def pill(c, P, D, back=4., r=.32, finish='steel', wall='black', corner=1., n=40):
    """Chrome-edged tube element of a grille: P = its four traced corners (tl, tr, br, bl), hung along D."""
    a, b, d, e = np.asarray(P, float); h = np.linalg.norm(a-e); u = (b-a+d-e)/2; w = np.linalg.norm(u); u /= w; v = (a-e+b-d)/2; v /= np.linalg.norm(v); C = (a+b+d+e)/4; R = min(h, w)/2*corner; q = []
    for (sx, sz, a0) in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        for t in np.radians(np.linspace(a0, a0+90, 9)): q.append(C+u*(sx*(w/2-R)+R*np.cos(t))+v*(sz*(h/2-R)+R*np.sin(t)))
    q = np.array(q); q = np.r_[q, q[:1]]; c.o.tube(finish, q, r, 8, up=D); m = np.r_[q[-2:-1], q, q[1:2]]; t = m[2:]-m[:-2]; k = np.cross(t, D); k /= np.linalg.norm(k, axis=1)[:, None]; k *= np.sign(((q-C)*k).sum(1).mean()); c.o.strip(wall, [q, q+D*back], [-k, -k]); c.o.strip(wall, [q+k*r*.8, q+k*r*.8+D*back], [k, k]); return q
def bezel(c, C, r, holes=0, X=np.array([1., 0, 0]), finish='steel', inner=.72):
    """Bevelled exhaust trim, optionally with a ring of small holes."""
    pipe(c.o, C, r, finish=finish); t = np.linspace(0, 2*np.pi, 41); d = np.stack([0*t, np.cos(t), np.sin(t)], 1); C = np.asarray(C, float)
    if holes:
        c.o.strip(finish, [C+d*r*.93+X*.3, C+d*r*inner+X*1.6], [-X*.9-d*.5]*2)
        for a in np.linspace(0, 2*np.pi, holes, endpoint=False):
            e = np.array([0, np.cos(a), np.sin(a)]); g = np.array([0, -np.sin(a), np.cos(a)]); q = C+e*r*(.93+inner)/2+X*.88; s = np.linspace(0, 2*np.pi, 9); k = (e*(.21*r/2*1.)-X*-.0); c.o.strip('inlet', [q+np.outer(np.cos(s), g)*.34*r/6+np.outer(np.sin(s), e*.34*r/6-X*.0)-X*.06, np.tile(q-X*.06, (9, 1))], [np.tile(-X, (9, 1))]*2)
def box(c, P, D, depth, finish='black'):
    """Flat panel with sides from traced corners, standing `depth` behind along D."""
    P = np.asarray(P, float); q = np.r_[P, P[:1]]; m = P.mean(0); k = q-m; k /= np.linalg.norm(k, axis=1)[:, None]; n = np.tile(-np.asarray(D, float), (len(q), 1)); c.o.strip(finish, [q, np.tile(m, (len(q), 1))], [n, n]); c.o.strip(finish, [q, q+np.asarray(D)*depth], [k, k])
def sensor(c, P, r=1.05, side=0):
    """Parking-sensor ring at a skin point; both sides unless side is given."""
    n = c.sk.normal(P[None])[0]; a = np.cross(n, (0, 0, 1.)); a /= np.linalg.norm(a); b = np.cross(a, n); t = np.linspace(0, 2*np.pi, 21); c.o.ribbon('gap', P+n*.04+r*(np.cos(t)[:, None]*a+np.sin(t)[:, None]*b), n, .14)
def onskin(c, photo, px, mid):
    """Trace a drawing that may cross the centre line; `mid` is the photo x of the centre. Returns signed points and normals."""
    px = np.asarray(px, float); P = c.trace(photo, px); n = c.sk.normal(P); s = np.sign(px[:, 0]-mid)*(1. if c.cam[photo].C[0] < 0 else -1.); m = np.stack([1+0*s, np.where(s == 0, 1, s), 1+0*s], 1); return P*m, n*m
def script(c, photo, strokes, mid, r=.28, finish='gloss', edge=None, rise=.18, n=26, corners=False):
    """Hand-written lettering drawn on the photo, seated on the skin and not mirrored."""
    for s in strokes:
        t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(np.asarray(s, float), axis=0), axis=1))]; s = np.asarray(s, float); q = np.concatenate([np.linspace(s[i], s[i+1], 5)[:-1] for i in range(len(s)-1)]+[s[-1:]]) if corners else spline(s, n) if len(s) > 2 else s; P, N = onskin(c, photo, q, mid)
        k = np.r_[True, np.linalg.norm(np.diff(P, axis=0), axis=1) > .02]; P, N = P[k], N[k]; w = r*(.35+.65*np.sin(np.pi*np.clip(np.linspace(.04, .96, len(P)), 0, 1))**.5) if len(s) > 2 and not corners else np.full(len(P), r)
        if edge: c.o.tube(edge+'*', P+N*rise*.25, w+.13, 6, up=N, flat=.5)
        c.o.tube(finish+'*', P+N*rise, w, 6, up=N, flat=.7)
def decal(c, photo, px, mid, finish, rise=.15, both=False):
    """Flat raised patch with sides, from its traced corners."""
    P, N = onskin(c, photo, px, mid); n = N.mean(0); n /= np.linalg.norm(n); q = np.r_[P, P[:1]]+n*rise; m = q[:-1].mean(0); k = q-m; k /= np.linalg.norm(k, axis=1)[:, None]; f = finish if both else finish+'*'; w = np.tile(n, (len(q), 1)); c.o.strip(f, [q, np.tile(m, (len(q), 1))], [w, w]); c.o.strip(f, [q, q-n*(rise+.3)], [k, k])
def hit(B, PH, photo, px, crop=None, y0=False):
    """Photo pixels onto a volume before it is meshed; used to place recesses and creases."""
    O, v = body_rays(PH.cam[photo], PH(photo, px, crop)); R = np.linalg.norm(O[0]); t = R-330+np.arange(0, 660, 2.); P = O[:, None]+t[:, None]*v[:, None]; F = B.field(P[..., 0].ravel(), np.abs(P[..., 1]).ravel(), P[..., 2].ravel()).reshape(P.shape[:2]); out = []
    for i in range(len(O)):
        k = np.where(F[i] < 0)[0]; k = k[0] if len(k) else int(F[i].argmin()); a, b = t[max(k-1, 0)], t[k]
        for _ in range(18 if F[i][k] < 0 else 0): m = (a+b)/2; q = O[i]+m*v[i]; a, b = (a, m) if B.field(q[:1], np.abs(q[1:2]), q[2:])[0] < 0 else (m, b)
        out.append(O[i]+b*v[i])
    out = np.array(out); out[:, 1] = np.abs(out[:, 1]); return out
def body_rays(cam, px):
    import body; return body.rays(cam, px)
def recess(B, PH, photo, px, crop, view, h, w, centre=(), round_=0):
    """Sink (h<0) or raise the panel inside an outline drawn on a photo; indices in `centre` run past the middle of the car."""
    P = hit(B, PH, photo, px, crop); i, j, _ = VIEW[view]; q = P[:, [i, j]]; k = list(centre); q[k, 0 if view != 'top' else 1] = -9; print('   recess', view, np.round(q, 1).tolist()); raised(B, view, q, h, w, round_); return q
def mirror_at(c, photo, crop, loop, x, depth, foot, split=None, blade=None, side=1, **k):
    """mirror() from its outline on a front photo. crop=(x0, y0, photo px per crop px); foot=(x, z) on the door; split: two photo points of the
    two-tone line, inner end first; blade=(upper edge, lower edge) of a flat stalk that carries the housing instead of an arm."""
    cam = c.cam[photo]; at = lambda q, v: plane(cam, np.asarray(q, float)*crop[2]+crop[:2], 0, v); M = at(loop, x); M[:, 1] = np.abs(M[:, 1]); f = c.sk.cast(np.array([[foot[0], 130., foot[1]]]), DIR['side'])[0]
    print('   mirror', M[:, 1:].min(0).round(1), M[:, 1:].max(0).round(1), 'foot', f.round(1)); s = at(split, x)[:, 2] if split else None
    mirror(c, M[:, 1:], x, depth, f-[0, 1., 0], split=s, arm=None if blade else k.pop('arm', (3.6, 1.5)), **k)
    if blade:
        A, B = (spline(np.abs(at(q, x))*[1, 1, 1], 26) for q in blade); t = np.linspace(0, 2*np.pi, 18, endpoint=False); y = (A[:, 1]+B[:, 1])/2; r = k.get('rake', .22); S = []
        for i in range(26): m = (A[i]+B[i])/2; h = (A[i]-B[i])/2; w = depth*(.30+.12*i/25); S.append(m+[depth*.38-r*(m[1]-y.min()), 0, 0]+np.outer(np.sin(t), h)+np.outer(np.cos(t), [w, 0, 0]))
        e = S[-1] if S[-1][:, 1].min() < S[0][:, 1].min() else S[0]; b = e.mean(0); g = c.sk.cast(np.array([[b[0], 130., b[2]-1.]]), DIR['side'])[0]; more = [e+np.array([0, g[1]-1.5-b[1], -1.])*t for t in (.34, .67, 1.)]   # the stalk ends inside the door
        S = S+more if e is S[-1] else more[::-1]+S; print('   stalk', b.round(1), 'to skin', g.round(1)); shell(c.o, S, k.get('low', 'black'), .3)

def cowl(B, ys, back=1.):
    """Plan line where the windscreen meets the bonnet: photographs taken from a low camera only graze it."""
    x = np.arange(20., 120., .25); return np.array([(x[int(np.abs(B.sheet['gtop'](x, 0*x+max(y, 0))-B.sheet['top'](x, 0*x+max(y, 0))).argmin())]-back, y) for y in ys])
def dense(px, step=8.):
    """Photo outline with points every `step` pixels so that it follows the skin between its corners."""
    p = np.asarray(px, float); return np.concatenate([np.linspace(a, b, max(2, int(np.linalg.norm(b-a)/step)+1))[:-1] for a, b in zip(p[:-1], p[1:])]+[p[-1:]])
