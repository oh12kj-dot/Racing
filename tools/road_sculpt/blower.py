"""The Charger's supercharger: Roots case with toothed-belt drive, two four-barrel carburettors and a polished three-bore scoop.

Shapes and proportions are read from photographs of a blown second-generation Charger and of the film car
(see docs/car-references/measurements/charger70). Finishes: 'steel' polished or chromed, 'silver' machined or cast aluminium.
Everything is one-off trim ('*'): it stands on both sides of the middle and is not mirrored. x forward, y right, z up, cm."""
import numpy as np
from sculpt import Out, spline
X = np.array([1., 0, 0]); TAU = 2*np.pi
def unit(v): return v/np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)
def pill(half, r, n=20, z=0., y=0.):
    """Two half circles of radius r with their centres `half` either side of y; anticlockwise seen from the front, normals beside."""
    a = np.linspace(-np.pi/2, np.pi/2, n); c = np.r_[np.stack([np.cos(a), np.sin(a)], 1), np.stack([-np.cos(a), -np.sin(a)], 1)]; o = np.r_[np.full(n, half), np.full(n, -half)]; return np.stack([c[:, 0]*r+o+y, c[:, 1]*r+z], 1), c
def box(w, h, r, y=0., z=0., n=5):
    """Rounded rectangle, half sizes w and h."""
    P, N = [], []
    for sy, sz, b in ((1, -1, -90), (1, 1, 0), (-1, 1, 90), (-1, -1, 180)):
        a = np.radians(np.linspace(b, b+90, n)); d = np.stack([np.cos(a), np.sin(a)], 1); P.append(d*r+[sy*(w-r)+y, sz*(h-r)+z]); N.append(d)
    return np.concatenate(P), np.concatenate(N)
def prism(o, f, shape, x0, x1, bevel=.25, ends=(True, True), axis=0):
    """Extrude an outline between x0 and x1 with bevelled rims, so every edge catches the light. axis=2 stands the prism up: outline in (y, x)."""
    q, n = shape; q = np.r_[q, q[:1]]; n = np.r_[n, n[:1]]; k = len(q); lay = (lambda x, p: np.c_[np.full(k, x), p]) if axis == 0 else (lambda x, p: np.c_[p[:, 1], p[:, 0], np.full(k, x)]); vec = lambda a, m: unit(np.c_[np.full(k, a), m] if axis == 0 else np.c_[m[:, 1], m[:, 0], np.full(k, a)])
    s = np.sign(x1-x0); b = bevel*s; mid = lay(0, np.tile(q[:-1].mean(0), (k, 1))); ax = X if axis == 0 else np.array([0, 0, 1.])
    o.strip(f, [lay(x0+b, q), lay(x1-b, q)], [vec(0, n)]*2)
    for on, x, c in ((ends[0], x0, -s), (ends[1], x1, s)):
        if not on: continue
        o.strip(f, [lay(x-c*bevel, q), lay(x-c*bevel*.3, q-n*bevel*.3), lay(x, q-n*bevel)], [vec(.15*c, n), vec(c, n), vec(c*6, n)]); o.strip(f, [lay(x, q-n*bevel), mid+ax*x], [np.tile(ax*c, (k, 1))]*2)
def lathe(o, f, c, prof, d=X, n=40, sharp=.5):
    """Turned part: (distance along d, radius) stations; corners tighter than `sharp` rad stay crisp edges."""
    c, d = np.asarray(c, float), unit(np.asarray(d, float)); u = unit(np.cross(d, (0, 0, 1.) if abs(d[2]) < .9 else (0, 1., 0))); v = np.cross(d, u); t = np.linspace(0, TAU, n+1); w = np.cos(t)[:, None]*u+np.sin(t)[:, None]*v; p = np.asarray(prof, float); g = np.diff(p, axis=0); g /= np.maximum(np.linalg.norm(g, axis=1), 1e-9)[:, None]; m = np.stack([-g[:, 1], g[:, 0]], 1)
    for k in range(len(g)):
        a = m[k]; e = [unit(m[j]+a) if 0 <= j < len(m) and m[j]@a > np.cos(sharp) else a for j in (k-1, k+1)]; o.strip(f, [c+d*p[j, 0]+w*p[j, 1] for j in (k, k+1)], [d*q[0]+w*q[1] for q in e])
def screw(o, p, d, r=.42, h=.5, f='steel'):
    """Socket-head screw on a washer."""
    p = np.asarray(p, float); lathe(o, f, p, [(0, r*1.45), (.10, r*1.45), (.10, r), (h-.08, r), (h, r-.09), (h, r*.55)], d, 12); lathe(o, 'black*', p, [(h, r*.55), (h-.22, r*.5), (h-.22, .01)], d, 6)
def hexa(o, f, p, d, r, h): lathe(o, f, p, [(0, r), (h*.86, r), (h, r*.86), (h, .01)], d, 6, .1)
def hose(o, f, pts, r, n=10, k=30): o.tube(f, spline(np.asarray(pts, float), k), r, n)
def fitting(o, p, d, r=.62, tones=('red*', 'steel*')): p, d = np.asarray(p, float), unit(np.asarray(d, float)); hexa(o, tones[0], p, d, r*1.25, 1.1); lathe(o, tones[1], p+d*1.1, [(0, r), (1.5, r), (1.7, r*.8)], d, 14)
def spring(o, a, b, r=.62, wire=.13, turns=15):
    a, b = np.asarray(a, float), np.asarray(b, float); d = unit(b-a); u = unit(np.cross(d, (0, 0, 1.))); v = np.cross(d, u); t = np.linspace(0, 1, turns*10+1); w = t*turns*TAU; hook = .12; q = a+(b-a)*(hook+(1-2*hook)*t)[:, None]+r*(np.cos(w)[:, None]*u+np.sin(w)[:, None]*v); o.tube('steel*', np.r_[[a], q, [b]], wire, 6)
def link(o, a, b, r=.24, f='black*'):
    """Threaded rod between two ball joints."""
    a, b = np.asarray(a, float), np.asarray(b, float); d = unit(b-a); o.tube(f, np.array([a, b]), r, 8)
    for p, s in ((a, 1), (b, -1)): lathe(o, 'steel*', p, [(-.55, .02), (-.45, .4), (0, .62), (.45, .4), (.9, .36), (1.7, .34), (1.7, .02)], d*s, 12, 1.)
def arm(o, a, b, w=.75, t=.28, f='black*', n=(0, 1., 0)):
    a, b, n = np.asarray(a, float), np.asarray(b, float), np.asarray(n, float); d = unit(b-a); s = np.cross(d, n); h = np.linspace(-np.pi/2, np.pi/2, 9); q = np.r_[b+w*.8*(np.cos(h)[:, None]*d+np.sin(h)[:, None]*s), a-w*(np.cos(h)[:, None]*d+np.sin(h)[:, None]*s)]; q = np.r_[q, q[:1]]; m = q.mean(0); e = unit(q-m-((q-m)@n)[:, None]*n)
    o.strip(f, [q-n*t, q+n*t], [e, e])
    for s in (-1, 1): o.strip(f, [q+n*t*s, np.tile(m+n*t*s, (len(q), 1))], [np.tile(n*s, (len(q), 1))]*2)
    for p in (a, b): screw(o, p+n*t, n, .3, .3); screw(o, p-n*t, -n, .3, .3)
def case(o, zc, y=5.2, r=10.2):
    """Two-lobe rotor case: polished barrel under raised bands, front and rear plates with their screws, turned bearing snout."""
    prism(o, 'steel*', pill(y, r, 26, zc), 118.6, 158.2, .1, (False, False))
    for x in (122.6, 131., 139.4, 147.8, 154.6):   # tapering bands round the barrel
        P, n = pill(y, 1., 26); one = lambda k, dx: np.c_[np.full(len(P)+1, x+dx), np.r_[P, P[:1]]+np.r_[n, n[:1]]*(r-1+k)+[0, zc]]; m = np.c_[np.zeros(len(n)+1), np.r_[n, n[:1]]]; up = m+X*0
        o.strip('steel*', [one(0, -1.5), one(.62, -1.), one(.8, -.7), one(.8, .7), one(.62, 1.), one(0, 1.5)], [unit(m-X*1.2), unit(m-X*.8), up, up, unit(m+X*.8), unit(m+X*1.2)])
    for x0, x1, k in ((116., 118.8, .9), (157.8, 160.6, .9)): prism(o, 'silver*', pill(y, r+k, 26, zc), x0, x1, .3)
    prism(o, 'steel*', pill(y, r+.1, 26, zc), 160.6, 162.2, .25); prism(o, 'silver*', pill(y-.6, r-1.6, 26, zc), 162.2, 164.4, .7)
    a = np.linspace(-np.pi/2, np.pi/2, 7)
    for x, d, rr in ((160.6, X, r+.45), (116., -X, r+.45)):
        for sy in (1, -1):
            for b in a[1:-1]: screw(o, (x-(.0 if d[0] > 0 else 0), sy*(y+rr*np.cos(b)), zc+rr*np.sin(b)), d, .3, .4)
        for yy in (-3.4, 0, 3.4): screw(o, (x, yy, zc+rr), d, .3, .4)
    # raised rib and boss on the front cover, as cast
    prism(o, 'silver*', box(4.6, .5, .45, 3.4, zc+2.6), 164.2, 165., .2); lathe(o, 'steel*', (164.2, 6.4, zc-1.5), [(0, 1.5), (.7, 1.5), (.9, 1.3), (.9, .01)], n=6, sharp=.1)
    # snout, on the driver's side as on the film car, and the pulley
    c = (163.6, -y, zc); lathe(o, 'steel*', c, [(0, 7.4), (1.5, 7.4), (1.8, 7.1), (1.8, 5.9), (3.2, 5.5), (3.4, 5.2), (6.2, 5.0), (6.2, 4.7), (6.6, 4.7), (6.6, 5.0), (9., 4.9), (9.3, 4.6), (9.3, 3.)], n=56)
    for b in np.arange(10)*TAU/10: screw(o, (165.4, -y+6.5*np.cos(b), zc+6.5*np.sin(b)), X, .32, .42)
    p = (173.4, -y, zc); R = 7.5; lathe(o, 'steel*', p, [(0, 3.), (0, R+.5), (.45, R+.5), (.45, R-.2)], n=72); lathe(o, 'steel*', p, [(8.4, R-.2), (8.4, R+.5), (8.85, R+.5), (8.95, R+.35), (8.95, R-.55), (8.5, R-.8), (4.2, R-1.5), (3.2, R-2.1), (2.8, 3.1), (4.4, 2.8), (4.7, 2.5), (4.7, 1.5)], n=72, sharp=.35); lathe(o, 'black*', p, [(4.7, 1.5), (3.6, 1.4), (3.6, .01)], n=6, sharp=.1)
    for b in np.arange(6)*TAU/6: screw(o, (176.7, -y+4.*np.cos(b), zc+4.*np.sin(b)), X, .32, .4)
    t = np.linspace(0, TAU, 52*4+1); h = R-.15+.34*(np.floor(t/TAU*104+.01) % 2); e = np.stack([0*t, np.cos(t), np.sin(t)], 1)   # moulded teeth of the wheel, seen at the rims
    for x in (173.95, 181.7): o.strip('silver*', [np.array([x, -y, zc])+e*h[:, None], np.array([x+.12, -y, zc])+e*h[:, None]], [e, e]); o.strip('silver*', [np.array([x+(.12 if x > 175 else 0), -y, zc])+e*h[:, None], np.array([x+(.12 if x > 175 else 0), -y, zc])+e*(R-.8)], [np.tile(X*(1 if x > 175 else -1), (len(t), 1))]*2)
    # belt: over the top wheel and down into the engine bay
    lo = np.array([0., 52.]); hi = np.array([-y, zc]); r1, r0 = 8.4, R+.42; v = lo-hi; L = np.linalg.norm(v); g = np.arctan2(v[1], v[0]); k = np.arccos((r0-r1)/L); A = np.linspace(g+k, g-k+TAU, 40); Q = np.r_[[lo+r1*np.array([np.cos(g+k), np.sin(g+k)])], hi+r0*np.stack([np.cos(A), np.sin(A)], 1), [lo+r1*np.array([np.cos(g-k), np.sin(g-k)])]]
    n = np.gradient(Q, axis=0); n = unit(np.stack([n[:, 1], -n[:, 0]], 1)); n *= np.sign(((Q-hi)*n).sum(1)[20]); q = lambda x, w: np.c_[np.full(len(Q), x), Q+n*w]; m = np.c_[np.zeros(len(n)), n]; o.strip('black*', [q(174.1, -.1), q(174.1, .3), q(174.3, .42), q(181.4, .42), q(181.6, .3), q(181.6, -.1)], [-X+0*m, unit(m-X), m, m, unit(m+X), X+0*m])
    for x in np.linspace(175.2, 180.5, 5): o.strip('black*', [q(x-.22, .42), q(x, .5), q(x+.22, .42)], [unit(m-X*.4), m, unit(m+X*.4)])
    lathe(o, 'steel*', (173.8, 7.4, zc-7.6), [(0, 3), (0, 4.6), (8.2, 4.6), (8.4, 4.4), (8.4, 3.7), (6.5, 3.2), (6.5, 1.2)], n=48); lathe(o, 'black*', (180.2, 7.4, zc-7.6), [(0, 1.4), (.4, 1.2), (.4, .01)], n=6, sharp=.1)
def carb(o, x, z):
    """Four-barrel carburettor: base, finned body, a float bowl and red metering block at either end, fuel fittings outboard."""
    prism(o, 'silver*', box(7.4, 8.4, .8, 0, x), z, z+.9, .15, axis=2); prism(o, 'black*', box(7., 8., .8, 0, x), z+.9, z+1.1, .02, axis=2); prism(o, 'silver*', box(6.4, 4.9, .7, 0, x), z+1.1, z+6.4, .3, axis=2)
    for sy in (1, -1):
        for d in np.linspace(-3.7, 3.7, 6): prism(o, 'silver*', box(.35, .32, .14, sy*6.55, x+d), z+1.6, z+5.6, .12, axis=2)
        lathe(o, 'silver*', (x-1.2, sy*6.3, z+2.3), [(0, 1.), (1.4, 1.), (1.6, .8), (1.6, .01)], (0, sy, 0), 18); screw(o, (x+2.2, sy*6.35, z+4.6), (0, sy, 0), .28, .35)
        o.tube('steel*', np.array([(x-5, sy*7.7, z+1.9), (x+5, sy*7.7, z+1.9)]), .24, 8)
    for s in (1, -1):
        prism(o, 'red*', box(6.7, 2.45, .4, 0, z+3.7), x+s*4.9, x+s*5.9, .15); prism(o, 'silver*', box(6.5, 2.55, 1.1, 0, z+3.75), x+s*5.9, x+s*8.9, .75)
        prism(o, 'silver*', box(3., .9, .35, 0, z+4.), x+s*8.8, x+s*9.25, .15); lathe(o, 'silver*', (x+s*7.4, 0, z+6.1), [(0, 1.1), (.9, 1.1), (1.05, .9), (1.05, .01)], (0, 0, 1), 6, .1)
        for sy in (1, -1):
            [screw(o, (x+s*8.85, sy*5.6, z+3.75+dz), X*s, .3, .4) for dz in (-1.6, 1.6)]; fitting(o, (x+s*7.4, sy*6.4, z+4.6), (0, sy, .12))
def fuel(o, z, xs):
    for sy in (1, -1):   # braided line past all four bowls to a regulator behind
        for x in xs: hose(o, 'silver*', [(x, sy*9., z+4.9), (x-.6, sy*10.4, z+4.5), (x-2., sy*10.9, z+3.4)], .52, 10, 10)
        hose(o, 'silver*', [(xs[-1]-1.2, sy*10.9, z+3.4), (145, sy*11.1, z+2.9), (130, sy*11.1, z+2.7), (119, sy*10.9, z+2.4), (114.6, sy*9.6, z-1.), (113.8, sy*8., z-7)], .55, 10, 44)
        for x in xs: fitting(o, (x-1.6, sy*10.95, z+3.2), (-1, 0, -.05), .58, ('steel*', 'red*'))
def linkage(o, z, zs, w):
    for sy in (1, -1):
        s = (159.6, sy*(w+1.3), zs); a = (163.2, sy*(w+1.3), zs-2.5); l = (155., sy*10.4, z+1.9); arm(o, s, a); link(o, (a[0], a[1]+sy*.7, a[2]), (156.6, sy*(11.8), z-.6)); arm(o, l, (156.6, sy*10.9, z-.8), .7, .25, 'steel*'); o.tube('steel*', np.array([(155., sy*7.2, z+1.9), l]), .32, 10)
        lathe(o, 'steel*', (159.6, sy*(w-.7), zs), [(0, 1.15), (.5, 1.15), (.65, .95), (1.7, .8), (1.7, .01)], (0, sy, 0), 20)
    spring(o, (156.4, 9.6, z-.4), (165.2, 9.2, z-1.4)); arm(o, (157.8, 3.6, z+2.6), (157.8, -2.4, z+1.9), .6, .16, 'steel*', (1., 0, 0)); link(o, (158.2, -2.4, z+1.9), (158.2, -7.4, z+1.5), .18, 'steel*')
def scoop(o, z0, zc, w=22., h=7.7):
    """Polished shell with a pill-shaped mouth; a cast face plate behind the lip holds three bores with their butterflies."""
    n = 26; K = np.array([(163.4, w, h, 0, 1.), (161, w-.05, h, 0, 1.), (152, w-.5, h, 0, 1.), (140, w-1.5, h-.1, -.1, .97), (128, w-3., h-.45, -.4, .93), (119, w-4.8, h-1.1, -.8, .88), (114.6, w-6.6, h-2.1, -1.1, .82), (112.6, w-8.6, h-3.6, -1.4, .76), (112., w-12., h-6., -1.6, .7)]); s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(K[:, :3], axis=0), axis=1))]
    from scipy.interpolate import PchipInterpolator; F = PchipInterpolator(s, K); S = []
    for v in F(np.linspace(0, s[-1], 46)):
        x, ww, hh, dz, sq = v; r = max(hh, .3)*sq; t, d = box(ww, hh, min(r, hh-1e-3), 0, zc+dz, 14); S.append(np.c_[np.full(len(t)+1, x), np.r_[t, t[:1]]])
    S = np.array(S); G = np.gradient(S, axis=0); T = np.gradient(S, axis=1); T[:, 0] = T[:, -1] = (S[:, 1]-S[:, -2])/2; N = unit(np.cross(T, G)); N *= np.sign((N*(S-S.mean(1, keepdims=True))).sum(-1).mean()); o.strip('steel*', list(S), list(N)); o.strip('steel*', [S[-1], np.tile(S[-1].mean(0), (S.shape[1], 1))], [np.tile(-X, (S.shape[1], 1))]*2)
    P, d = pill(w-h, h, n, zc); P = np.r_[P, P[:1]]; d = np.r_[d, d[:1]]; m = np.c_[np.zeros(len(d)), d]; at = lambda x, k: np.c_[np.full(len(P), x), P+d*k]
    a = np.linspace(-.5*np.pi, 1.3*np.pi, 15); o.strip('steel*', [at(163.6+.55*np.sin(b), -.25+.55*np.cos(b)) for b in a], [m*np.cos(b)+X*np.sin(b) for b in a])   # rolled lip
    o.strip('steel*', [at(163.5, -.7), at(161.9, -.95)], [-m, -m]); xf = 161.9
    for i, yc in enumerate((-13.9, 0., 13.9)):   # face plate: one cell round every bore
        R = 6.05; H = h-.95; k = np.arctan2(H, 6.95); t = np.unique(np.r_[np.linspace(0, TAU, 65), k, np.pi-k, np.pi+k, TAU-k, k/2, np.pi-k/2, np.pi+k/2, TAU-k/2]); e = np.stack([np.cos(t), np.sin(t)], 1); lo, hi = (-7e9 if i == 0 else yc-6.95, 7e9 if i == 2 else yc+6.95); q = []
        for u in e:
            k = np.arange(0, 30, .02); p = np.array([yc, 0.])+k[:, None]*u; ins = (np.hypot(np.maximum(np.abs(p[:, 0])-(w-h), 0), p[:, 1]) <= H) & (p[:, 0] >= lo) & (p[:, 0] <= hi); q.append(p[ins][-1])
        q = np.array(q); c = lambda x, r: np.c_[np.full(len(t), x), yc+e[:, 0]*r, zc+e[:, 1]*r]; nn = np.c_[np.zeros(len(t)), e]; o.strip('silver*', [np.c_[np.full(len(t), xf), q[:, 0], q[:, 1]+zc], c(xf, R+.35)], [np.tile(X, (len(t), 1))]*2); o.strip('steel*', [c(xf, R+.35), c(xf-.12, R+.12), c(xf-.4, R)], [np.tile(X, (len(t), 1)), unit(X-nn), -nn]); o.strip('silver*', [c(xf-.4, R), c(xf-9, R)], [-nn, -nn]); o.strip('inlet*', [c(xf-9, R), c(xf-9, .01)], [np.tile(X, (len(t), 1))]*2)
        th = np.radians(13); fx = lambda r, dx: np.stack([159.6+dx+r*np.sin(t)*np.sin(th), yc+r*np.cos(t), zc+r*np.sin(t)*np.cos(th)], 1); bn = np.array([np.cos(th), 0, -np.sin(th)]); o.strip('satin*', [fx(R-.06, .16), fx(.01, .16)], [np.tile(bn, (len(t), 1))]*2); o.strip('steel*', [fx(R-.06, -.1), fx(R-.06, .16)], [nn, nn])
        for dy in (-2.6, 2.6): screw(o, (159.95, yc+dy, zc), X, .3, .3)
    o.tube('steel*', np.array([(159.75, -w-.6, zc), (159.75, w+.6, zc)]), .42, 12)
    # neck down to the carburettors
    N0 = [box(9.4, 21.4, 2.5, 0, 137.6, 7), box(8.2, 20.2, 2.4, 0, 137.6, 7)]; r3 = lambda b, z: np.c_[np.r_[b[0], b[0][:1]][:, 1], np.r_[b[0], b[0][:1]][:, 0], np.full(len(b[0])+1, z)]; nz = np.c_[np.r_[N0[0][1], N0[0][1][:1]][:, 1], np.r_[N0[0][1], N0[0][1][:1]][:, 0], np.zeros(len(N0[0][1])+1)]
    o.strip('steel*', [r3(N0[0], zc-h+1.2), r3(N0[1], z0+.7), r3(N0[1], z0)], [nz]*3); o.strip('steel*', [r3(N0[1], z0), r3((N0[1][0]*0+[0, 137.6], 0), z0)], [np.tile([0, 0, -1.], (len(nz), 1))]*2)
    for x in (-1, 1): [screw(o, (137.6+x*dx, sy*8.3, z0+.9), (0, sy, 0), .28, .3) for dx in (5, 13) for sy in (1, -1)]
def build(main, deck=95.2):
    """deck: height of the bonnet beside the blower."""
    o = Out(); zc = deck-1.6; top = zc+10.2; z = top+1.7; case(o, zc); prism(o, 'silver*', box(9.6, 21., 1.2, 0, 138.4, 6), top-1.6, z, .25, axis=2)
    for x in (120.5, 129.5, 147.4, 156.4): [screw(o, (x, sy*8.7, z), (0, 0, 1.), .34, .45) for sy in (1, -1)]
    xs = (127.4, 148.2)
    for x in xs: carb(o, x, z)
    fuel(o, z, [x+s*7.4 for x in xs for s in (-1, 1)]); scoop(o, z+7.2, z+15.2); linkage(o, z, z+15.2, 22.)
    [main.add(f, V, N, T) for f, g in o.part.items() for V, N, T in g]; print('   blower', sum(len(T) for g in o.part.values() for _, _, T in g), 'triangles, top %.1f' % max(V[:, 2].max() for g in o.part.values() for V, _, _ in g))
