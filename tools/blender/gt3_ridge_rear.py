"""Lower rear of the M4 GT3 EVO, built from measured edges.

The rest of the body is a loft. Below the paint split the real car has a tucked
boot panel, a bumper that steps out behind it, legs that run down to the diffuser,
an open bay between them and tall slots at the corners. None of that is a smooth
section, so this module replaces the loft there with surfaces through points
triangulated from the rear, side and rear three-quarter photographs
(docs/car-references/gt3/measurements/ridge/notes.md).

Survey centimetres throughout: X forward from the axle midpoint, Y outboard
(mirrored), Z up. ``Rear.put`` converts to the generator's metres.
"""
import math

import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

from gt3_ridge_tail import hermite as _hermite

SPLIT = 63.6     # paint above, bare carbon below
CUT_X = -176.5   # the loft is kept ahead of this station
CARBON, DUCT = 3, 2


def split_at(x):
    """Height of the paint split: level across the rear, falling towards the wheel."""
    return min(SPLIT, 59.0+.32*(-x-178.6))

# Edges of the bumper, from the centre outboard (X, Y, Z).
BROW = [(-247., 0, 53.5), (-247.2, 12, 53.5), (-247.3, 25, 53.3), (-247., 36, 53.1), (-246.4, 42, 53.7),
        (-244.8, 47.4, 55.6), (-243.4, 51.2, 58.2), (-242.4, 53.8, 61.1), (-241.8, 55.2, SPLIT)]
CREASE = [(-254.8, 0, 44.8), (-255., 12, 44.8), (-254.9, 25, 44.8), (-253.6, 37, 44.6), (-251.2, 49.5, 44.3),
          (-249., 56, 43.6), (-246.9, 60, 42.4), (-244.7, 63.8, 40.4), (-242.9, 66.8, 37.4), (-241.2, 68.8, 33.4),
          (-240., 69.6, 29.6), (-239.5, 69.9, 26.4)]
LIP = [(-256., 0, 39.5), (-256., 12, 39.5), (-255.5, 25, 39.5), (-254.2, 37, 39.5), (-251.8, 49.5, 39.5),
       (-250.2, 55.8, 39.5), (-248.7, 60.6, 38.6), (-247.2, 63.5, 36.6), (-245.3, 66.2, 33.4), (-242.6, 68., 30.1),
       (-240.6, 69.1, 27.6), (-239.6, 69.6, 26.2)]
SLOT_IN = [(-233., 78.5, SPLIT), (-232.2, 78.6, 61.6), (-230.2, 79.5, 55.2), (-228., 80.1, 46.7), (-226.1, 80.6, 38.3)]
SLOT_OUT = [(-229.2, 86.2, SPLIT), (-228.9, 86.4, 61.6), (-226.3, 87.4, 49.9), (-224., 88.3, 38.)]
SLOT_FLOOR = [(-226.1, 80.6, 38.3), (-229.8, 78., 38.9), (-235., 74., 39.8), (-239.3, 70.1, 40.6)]
SURFACE = [(-251.8, 18, 48.6), (-252., 0, 48.6), (-249.5, 38, 48.8), (-244.5, 56, 50.), (-240.8, 60, 60.), (-239.6, 65, 60.),
           (-240., 66, 50.), (-238.9, 69, 61.), (-238.6, 69.7, 55.3), (-238.2, 70, 48.9), (-239.2, 70.1, 40.7),
           (-239.4, 70, 34.), (-239.4, 70, 26.4), (-236.2, 74., 61.), (-234.4, 74.6, 55.), (-233.3, 75., 47.)]
FLOOR = [(-256., 0, 26.4), (-255.8, 12, 26.4), (-254.9, 25, 26.4), (-252.8, 37, 26.3), (-249.6, 49.5, 26.2),
         (-246., 59, 26.1), (-242.6, 66, 26.), (-239.6, 70., 25.8)]
# Rear edge of the wheel opening (X, Z) and the lower edge of the panel behind it.
ARCH = [(-184.3, 27.3), (-184.1, 35.6), (-183.6, 41.9), (-182.6, 49.3), (-180.7, 54.8), (-178.6, 59.)]
FLANK_LOW = [(-184.3, 27.3), (-189.5, 28.), (-195., 29.4), (-205., 32.4), (-215., 35.5), (-224., 38.)]
BAY_X = -204.    # bulkhead of the open bay


def polyline(points, n):
    """n+1 samples at even arc length, through every authored corner's neighbourhood."""
    p = np.array(points, float)
    d = np.concatenate([[0.], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))])
    knots = list(d)
    return [tuple(_hermite(knots, list(p[:, k]), t) for k in range(p.shape[1]))
            for t in np.linspace(0., d[-1], n+1)]


class ThinPlate:
    """X(Y, Z) through scattered measurements, mirrored so the centre stays smooth."""
    def __init__(self, points, smoothing=2e-3):
        p = np.array(points, float)
        p = np.concatenate([p, p[p[:, 1] > .5]*[1, -1, 1]])
        _, keep = np.unique(p[:, 1:].round(1), axis=0, return_index=True)
        p = p[keep]
        self.at = p[:, 1:]/50.
        n = len(p)
        a = np.zeros((n+3, n+3))
        a[:n, :n] = self.kernel(self.at)+smoothing*np.eye(n)
        a[:n, n:] = np.c_[np.ones(n), self.at]
        a[n:, :n] = a[:n, n:].T
        self.w = np.linalg.solve(a, np.r_[p[:, 0], 0., 0., 0.])

    def kernel(self, q):
        r2 = ((q[:, None]-self.at[None])**2).sum(axis=2)
        return .5*r2*np.log(np.maximum(r2, 1e-12))

    def __call__(self, y, z):
        q = np.array([[y, z]])/50.
        return float((self.kernel(q)@self.w[:-3]+self.w[-3]+q@self.w[-2:])[0])


def crisp(row, d=(.09, 0., 0.)):
    """Start a return a hair off the skin's edge, so the two are not shaded as one."""
    return [tuple(u+v for u, v in zip(q, d)) for q in row]


def inside(poly, p):
    hit = False
    for (a, b), (c, d) in zip(poly, poly[1:]+poly[:1]):
        if (b > p[1]) != (d > p[1]) and p[0] < a+(p[1]-b)*(c-a)/(d-b):
            hit = not hit
    return hit


def egg(big, r0, small, r1, n=36):
    """Outline around two circles of different size (the access covers)."""
    out = []
    for i in range(n):
        t = math.tau*i/n
        c, s = math.cos(t), math.sin(t)
        out.append(max(((q[0]+r*c, q[1]+r*s) for q, r in ((big, r0), (small, r1))),
                       key=lambda q: q[0]*c+q[1]*s))
    return out


def grow(outline, d):
    cx, cy = (sum(q[k] for q in outline)/len(outline) for k in (0, 1))
    out = []
    for y, z in outline:
        r = math.hypot(y-cx, z-cy)
        out.append((cx+(y-cx)*(r+d)/r, cy+(z-cy)*(r+d)/r))
    return out


def strip_loft(mesh):
    """Drop the loft aft of CUT_X and below the split, cutting faces on both planes."""
    faces, mesh.faces = mesh.faces, []
    joints = {}

    def split(poly, level):
        low, high = [], []
        for a, b in zip(poly, poly[1:]+poly[:1]):
            da, db = level(a), level(b)
            (high if da >= 0. else low).append(a)
            if (da >= 0.) != (db >= 0.):
                q = tuple(u+da/(da-db)*(v-u) for u, v in zip(a, b))
                low.append(q)
                high.append(q)
        return low, high

    def fore_of_cut(q):
        return q[0]-CUT_X*.01

    def above_level(q):
        return q[1]-SPLIT*.01

    def above_slope(q):
        return q[1]-(.590-.32*(q[0]+1.786))

    def emit(poly, slot, smooth):
        ids = []
        for q in poly:
            key = tuple(round(c*200000.) for c in q)
            if key not in joints:
                joints[key] = mesh.add_vertex(q)
            if not ids or ids[-1] != joints[key]:
                ids.append(joints[key])
        if len(ids) > 2 and ids[0] == ids[-1]:
            ids.pop()
        for k in range(1, len(ids)-1):
            if len({ids[0], ids[k], ids[k+1]}) == 3:
                mesh.add_face((ids[0], ids[k], ids[k+1]), slot, smooth)

    for ids, slot, smooth in faces:
        p = [mesh.verts[i] for i in ids]
        if min(q[0] for q in p) >= CUT_X*.01 or min(q[1] for q in p) >= SPLIT*.01:
            mesh.add_face(ids, slot, smooth)
            continue
        pieces = [p] if len(p) == 3 else [[p[0], p[k], p[k+1]] for k in range(1, len(p)-1)]
        for tri in pieces:
            aft, fore = split(tri, fore_of_cut)
            # Keep what is above either line; the lower of the two is the split.
            rest, level = split(aft, above_level) if len(aft) > 2 else ([], [])
            slope = split(rest, above_slope)[1] if len(rest) > 2 else []
            for part in (fore, level, slope):
                if len(part) > 2:
                    emit(part, slot, smooth)


class Rear:
    def __init__(self, mesh, shell):
        self.mesh, self.shell = mesh, shell
        self.ids = {}
        top = [(self.behind(y, SPLIT+.05), y, SPLIT) for y in np.linspace(55.2, 78.5, 9)]
        self.top = top
        self.bumper = ThinPlate(BROW[:-1]+CREASE+SLOT_IN[1:]+SURFACE+top)
        self.boot = ThinPlate([(self.behind(y, SPLIT+.05), y, SPLIT) for y in np.linspace(0, 55.2, 10)]
                              + [(-240.2+.004*(-abs(y)), y, 58.5) for y in (0, 15, 30, 45)]
                              + [(-239., y, 53.) for y in (0, 15, 30, 42)])

    def behind(self, y, z):
        hit = self.shell.ray_cast(Vector((-3.2, -y*.01, z*.01)), Vector((1, 0, 0)), 2.)[0]
        if hit is None:
            raise ValueError(("no loft behind", y, z))
        return hit.x*100.

    def beside(self, x, z):
        hit = self.shell.ray_cast(Vector((x*.01, -1.6, z*.01)), Vector((0, 1, 0)), 1.2)[0]
        if hit is None:
            raise ValueError(("no loft beside", x, z))
        return -hit.y*100.

    def put(self, p, side):
        q = (p[0]*.01, p[2]*.01, side*p[1]*.01)
        key = tuple(round(c*50000.) for c in q)
        if key not in self.ids:
            self.ids[key] = self.mesh.add_vertex(q)
        return self.ids[key]

    def face(self, points, aim, slot=CARBON, smooth=True):
        """One face on each side, turned towards aim (survey axes, right-hand side)."""
        for side in (-1, 1):
            q = [Vector((p[0], p[2], side*p[1])) for p in points]
            n = sum(((a-q[0]).cross(b-q[0]) for a, b in zip(q[1:-1], q[2:])), Vector())
            if n.length < 1e-6:
                continue
            ids = [self.put(p, side) for p in points]
            ids = [v for k, v in enumerate(ids) if v != ids[k-1]]
            if len(set(ids)) < 3:
                continue
            if n.dot(Vector((aim[0], aim[2], side*aim[1]))) < 0:
                ids.reverse()
            self.mesh.add_face(ids, slot, smooth)

    def grid(self, rows, aim, slot=CARBON, smooth=True, loop=False):
        """Quads between point rows; aim is a vector or a function of the face centre."""
        for a, b in zip(rows, rows[1:]):
            n = len(a)
            for k in range(n if loop else n-1):
                m = (k+1) % n
                q = [a[k], a[m], b[m], b[k]]
                c = tuple(sum(p[i] for p in q)/4. for i in range(3))
                self.face(q, aim(c) if callable(aim) else aim, slot, smooth)

    def patch(self, outline, height, aim, step, holes=(), slot=CARBON):
        """Triangulate a (Y, Z) region with holes and lift it to X = height(Y, Z)."""
        loops = [outline, *holes]
        points, edges = [], []
        for loop in loops:
            base = len(points)
            points += [Vector(q) for q in loop]
            edges += [(base+k, base+(k+1) % len(loop)) for k in range(len(loop))]
        fixed = np.array([tuple(q) for q in points])
        lo, hi = fixed.min(axis=0), fixed.max(axis=0)
        for j, z in enumerate(np.arange(lo[1], hi[1], step*.866)):
            for y in np.arange(lo[0]+(step*.5 if j % 2 else 0.), hi[0], step):
                if (inside(outline, (y, z)) and not any(inside(h, (y, z)) for h in holes)
                        and np.min(np.hypot(*(fixed-[y, z]).T)) > step*.55):
                    points.append(Vector((y, z)))
        out, _, faces, *_ = delaunay_2d_cdt(points, edges, [], 0, 1e-5)
        for f in faces:
            q = [out[i] for i in f]
            c = (sum(p.x for p in q)/len(q), sum(p.y for p in q)/len(q))
            if inside(outline, c) and not any(inside(h, c) for h in holes):
                self.face([(height(p.x, p.y), p.x, p.y) for p in q], aim, slot)

    # ------------------------------------------------------------------ parts
    def build_bumper(self):
        brow, crease = polyline(BROW[:-1]+[self.top[0]], 30), polyline(CREASE, 40)
        slot = polyline([self.top[-1], *SLOT_IN[1:]], 12)
        floor = polyline(SLOT_FLOOR, 6)
        leg = [(-239.4, 70., z) for z in (40.6, 37., 33.5, 30., 27.5)]
        self.pocket = egg((58.9, 55.9), 5., (65., 56.2), 3.1)
        edge = brow+self.top[1:-1]+slot+floor[1:-1]+leg+crease[::-1]
        known = {(round(q[1], 4), round(q[2], 4)): q[0] for q in edge}

        def height(y, z):
            return known.get((round(y, 4), round(z, 4)), self.bumper(y, z))
        self.patch([(q[1], q[2]) for q in edge], height, (-1, 0, .3), 1.9, [self.pocket])
        # Turn the skin into the slot.
        self.grid([crisp(slot, (.05, -.15, 0.)), [(x+.35, y+.35, z) for x, y, z in slot], [(x+1.5, y+.4, z) for x, y, z in slot]],
                  (-.3, 1, 0))
        # Rounded crease, then the lower band down to the edge of the bay.
        lip = polyline(LIP, 40)

        def band(f, back=0.):
            return [tuple(u+(v-u)*f+(back if k == 0 else 0.) for k, (u, v) in enumerate(zip(a, b)))
                    for a, b in zip(crease, lip)]
        self.grid([crease, band(.07, -.10), band(.16, -.08), band(.55), lip], (-1, 0, -.1))
        # The bay: rolled inner edge, walls forward to the bulkhead.
        inner = [(x+1.6, max(0., y-.25), z+.25) for x, y, z in lip]

        def into(c):
            return (0, -c[1], 30.-c[2]) if c[1] > 55 else (0, 0, -1)
        self.grid([crisp(lip), inner], into)
        self.grid([inner]+[[(x+(BAY_X-x)*f, y, z) for x, y, z in inner] for f in (.3, 1.)], into, DUCT, False)
        self.lip = inner
        # Boot panel, tucked in ahead of the bumper brow, with its shut line.
        rim = [(self.boot(max(0., y-g), z+g), max(0., y-g), z+g) for (_, y, z), g in
               ((q, .55 if q[2] < 61 else .55*(SPLIT-q[2])/(SPLIT-61)) for q in brow)]
        rim[-1] = self.top[0][:1]+(self.top[0][1]-.5, SPLIT)
        top = [(self.behind(y, SPLIT+.05), y, SPLIT) for y in np.linspace(rim[-1][1], 0., 20)]
        edge2 = rim+top[1:]
        known2 = {(round(q[1], 4), round(q[2], 4)): q[0] for q in edge2}
        self.patch([(q[1], q[2]) for q in edge2],
                   lambda y, z: known2.get((round(y, 4), round(z, 4)), self.boot(y, z)), (-1, 0, 0), 2.6)
        # Folded lower edge of the boot and the floor of the step behind it.
        fold = [(x+1.4, y, z-.15) for x, y, z in rim]
        self.grid([crisp(rim), fold], (-.2, 0, -1))
        roll = [(x+.7, y, z+.12) for x, y, z in brow]
        self.grid([crisp(brow), roll], (0, 0, 1))
        self.grid([roll, [(x+2.2, y, z-.2) for x, y, z in fold]], (-1, 0, 1), DUCT, False)
        self.grid([fold, [(x+2.2, y, z-.2) for x, y, z in fold]], (0, 0, -1), DUCT, False)

    def build_covers(self):
        """Access covers: two sunk in the bumper corners, two proud on the boot."""
        plane = -237.2
        rim = [(self.bumper(y, z), y, z) for y, z in self.pocket]
        c = tuple(sum(p[k] for p in self.pocket)/len(self.pocket) for k in (0, 1))

        def inward(q):
            return (-.3, c[0]-q[1], c[1]-q[2])
        lower = grow(self.pocket, -.45)
        seat = [(plane, y, z) for y, z in lower]
        rim = crisp(rim)
        self.grid([rim, [(x+.5, y+(q[0]-y)*.5, z+(q[1]-z)*.5) for (x, y, z), q in zip(rim, lower)], seat],
                  inward, loop=True)
        self.cover(egg((58.8, 56.3), 4.3, (64.9, 56.4), 2.7), plane, plane-1.1, seat)
        self.cover(egg((35.6, 63.6), 4.1, (42.5, 63.6), 2.75), -240.2, -242.6)

    def cover(self, outline, base, face, seat=None):
        def ring(d, x):
            return [(x, y, z) for y, z in grow(outline, d)]
        c = tuple(sum(p[k] for p in outline)/len(outline) for k in (0, 1))
        if seat:
            self.grid([seat, ring(0., base)], (-1, 0, 0), DUCT, False, loop=True)
        self.grid([ring(0., base), ring(-.05, face+.25), ring(-.25, face)],
                  lambda q: (-.4, q[1]-c[0], q[2]-c[1]), loop=True)
        self.grid([ring(-.25, face), ring(-.55, face), ring(-.65, face+.35), ring(-.95, face+.35),
                   ring(-1.05, face+.1)], (-1, 0, 0), loop=True)
        inner = ring(-1.05, face+.1)
        # Pull handle: a slot across the middle.
        self.grid([inner, ring(-1.9, face+.1)], (-1, 0, 0), loop=True)
        slot = ring(-1.9, face+.1)
        deep = ring(-2.05, face+.8)
        self.grid([slot, deep], (-1, 0, 0), DUCT, False, loop=True)
        self.face(deep, (-1, 0, 0), DUCT, False)

    def flank_at(self, s, t):
        """Quarter panel behind the wheel: s aft from the arch, t up from the lower edge."""
        def aft(z):
            zs = [q[2] for q in SLOT_OUT[::-1]]
            return [_hermite(zs, [q[k] for q in SLOT_OUT[::-1]], z) for k in (0, 1)]
        low = _hermite([-q[0] for q in FLANK_LOW], [q[1] for q in FLANK_LOW], 184.3+39.7*s)
        top = split_at(ARCH[-1][0]+(SLOT_OUT[0][0]-ARCH[-1][0])*s)
        z = low+(top-low)*t
        fore = _hermite([q[1] for q in ARCH], [q[0] for q in ARCH], z)
        gx, gy = aft(z)
        x = fore+(gx-fore)*s
        beam = _hermite([27., 37., 50., 59.], [101.6, 101.9, 101.7, 101.2], z)
        y = beam+(gy-beam)*s+2.*s*(1.-s)
        # The top edge lies on the paint that is still there.
        if t > .55:
            f = (t-.55)/.45
            y += f*f*(self.edge(x)-(101.2+(aft(top)[1]-101.2)*s+2.*s*(1.-s)))
        return x, y, z

    def build_flank(self):
        xs = np.linspace(SLOT_OUT[0][0]+.05, ARCH[-1][0], 34)
        ys = []
        for x in xs:
            try:
                ys.append(self.beside(x, split_at(x)+.05))
            except ValueError:
                ys.append(SLOT_OUT[0][1])
        self.edge = lambda x: float(np.interp(x, xs, ys))
        ss = [k/24. for k in range(25)]
        rows = [[self.flank_at(s, t) for s in ss] for t in np.linspace(0., 1., 15)]
        self.grid(rows, (-.4, 1, 0))
        # Rolled rear edge, then the outer wall of the slot.
        rear = [r[-1] for r in rows]
        self.outer = [(x+.2, y-1.1, z) for x, y, z in rear]
        self.grid([crisp(rear, (0., -.09, 0.)), [(x-.35, y-.45, z) for x, y, z in rear], self.outer], (-1, 0, 0))
        # Rolled wheel arch; above the slot's floor the liner runs in behind the tyre.
        arch = [r[0] for r in rows]
        lip = [(x+.35, y-.5, z) for x, y, z in arch]
        self.grid([crisp(arch, (0., -.09, 0.)), lip, [(x+.1, y-1.6, z) for x, y, z in arch]], (1, 0, 0))
        self.grid([[(x+.1, y-1.6, z) for x, y, z in arch if z > 37.],
                   [(x+.1, 61., z) for x, y, z in arch if z > 37.]], (1, 0, 0), DUCT, False)
        low = rows[0]
        self.grid([crisp(low, (0., -.09, 0.)), [(x, y-.5, z-.25) for x, y, z in low], [(x, y-1.4, z) for x, y, z in low]], (0, 0, -1))
        self.grid([[(x, y-1.4, z) for x, y, z in low], [(x, y-1.8, z+9.) for x, y, z in low]],
                  (0, -1, 0), DUCT, False)
        # Roof of the slot, under the painted corner.
        roof = [(self.behind(y, SPLIT+.05)-.05, y, SPLIT) for y in np.linspace(78.3, 86.1, 6)]
        self.grid([roof, [(x+5., y, z) for x, y, z in roof]], (0, 0, -1), DUCT, False)
        # Dark sheets behind the corner, so the paint's inside never shows through a joint.
        self.grid([[(max(self.bumper(y, z), -238.)+5., y, z) for y in (57., 64., 71., 75., 79.)] for z in (39.5, 47., 55., 63.)],
                  (-1, 0, 0), DUCT, False)
        self.grid([[(x, y, 39.3) for x in (-235., -190.)] for y in (70.6, 78.)], (0, 0, -1), DUCT, False)
        self.grid([[(-225.3, 78., 39.3), (-225.3, 80.7, 39.3)]]
                  + [[(x, 78., 39.3), (x, self.flank_at((x+184.)/-40., .4)[1]-1.6, 39.3)] for x in (-223.7, -206., -190.)],
                  (0, 0, -1), DUCT, False)
        self.build_catch()

    def build_catch(self):
        """Upright release plate on the quarter, across the split (X -188..-195, Z 51..63)."""
        def at(x, z, d):
            top = split_at(x)
            if z > top-.1:
                return x, self.beside(x, z)+d, z
            low = _hermite([-q[0] for q in FLANK_LOW], [q[1] for q in FLANK_LOW], -x)
            s = (x+182.)/(-224.+182.)
            for _ in range(8):
                p = self.flank_at(s, (z-low)/(top-low))
                s += (x-p[0])/-44.
            return x, p[1]+d, z

        def ring(d, inset):
            out = []
            for k in range(28):
                a = math.tau*k/28
                c, q = math.cos(a), math.sin(a)
                u = (3.3-inset)*math.copysign(abs(c)**.45, c)
                v = (6.4-inset)*math.copysign(abs(q)**.45, q)
                out.append(at(-191.6+u-.09*v, 57.1+v, d))
            return out
        out = (0, 1, 0)
        self.grid([ring(-.4, 0.), ring(.35, 0.), ring(.6, .3), ring(.6, .8)],
                  lambda c: (c[0]+191.6, 6., c[2]-57.1), loop=True)
        self.grid([ring(.6, .8), ring(.2, 1.)], out, DUCT, False, loop=True)
        self.grid([ring(.2, 1.), ring(.2, 2.2)], out, loop=True)
        self.face(ring(.2, 2.2), out)

    def build_plates(self):
        """Vertical side plate below each corner, tapering forward to the tyre."""
        shape = [(-239.4, 25.6), (-239.4, 40.5), (-227., 37.6), (-214.9, 34.1), (-202., 30.2), (-189.8, 26.3), (-189.7, 25.4)]
        for y, d in ((70.25, 1), (69.75, -1)):
            self.face([(x, y, z) for x, z in shape], (0, d, 0), CARBON, False)
        self.grid([[(x, 70.25, z) for x, z in shape], [(x, 69.75, z) for x, z in shape]],
                  lambda c: (c[0]+215., 0, c[2]-31.), CARBON, False, loop=True)
        # Dark curtain from the plate's top edge to the sheets above it: a low
        # camera otherwise looks in between them, right through the car.
        self.grid([[(x, 70.4, z-.3) for x, z in shape[1:6]], [(x, 70.4, 41.) for x, z in shape[1:6]]],
                  (0, 1, 0), DUCT, False)
        # The underside between the plate and the quarter panel.
        slot_low = [(self.flank_at(s, 0.)) for s in np.linspace(1., .1, 8)]
        a = [(x, y-1.4, z) for x, y, z in slot_low]
        top = [_hermite([189.8, 202., 214.9, 227., 239.4], [26.3, 30.2, 34.1, 37.6, 40.5], -q[0]) for q in a]
        b = [(x, 70.1, z) for (x, _, _), z in zip(a, top)]
        floor = polyline(SLOT_FLOOR, 6)
        self.grid([a, b], (0, 0, -1), DUCT, False)
        self.grid([floor, [(max(x, a[0][0])+.0, y, _hermite([70., 87.], [b[0][2], a[0][2]], y)) for x, y, z in floor]],
                  (0, 0, -1), CARBON, False)
        self.face([floor[0], a[0], (a[0][0], floor[0][1], a[0][2]+.1)], (0, 0, -1), CARBON, False)

    def build_bay(self):
        """What shows in the open bay: crash structure, tow brackets and floor stays."""
        def block(x0, x1, y0, y1, z0, z1, slot=CARBON):
            for axis, value, d in ((0, x0, -1), (0, x1, 1), (1, y0, -1), (1, y1, 1), (2, z0, -1), (2, z1, 1)):
                q = []
                others = [k for k in range(3) if k != axis]
                ends = {0: (x0, x1), 1: (y0, y1), 2: (z0, z1)}
                for i, j in ((0, 0), (1, 0), (1, 1), (0, 1)):
                    p = [0., 0., 0.]
                    p[axis] = value
                    p[others[0]], p[others[1]] = ends[others[0]][i], ends[others[1]][j]
                    q.append(tuple(p))
                aim = [0., 0., 0.]
                aim[axis] = d
                self.face(q, aim, slot, False)

        def rod(a, b, r, turn=math.tau, n=8):
            a, b = Vector(a), Vector(b)
            d = (b-a).normalized()
            u = d.cross(Vector((1, 0, 0))).normalized()
            v = d.cross(u)
            rows = [[tuple(p+r*(math.cos(k*turn/n)*u+math.sin(k*turn/n)*v)) for k in range(n if turn > 6. else n+1)]
                    for p in (a, b)]
            m = (a+b)/2
            self.grid(rows, lambda c: (c[0]-m.x, c[1]-m.y-(c[2]-m.z)*(b.y-a.y)/(b.z-a.z), 0), loop=turn > 6.)
        # Gearbox tail and the cross beam ahead of it, both on the bulkhead.
        block(-226., BAY_X+.5, 0., 13., 28.5, 38.)
        block(-233., BAY_X+.5, 13., 38., 33.5, 38.6)
        # Tow bracket with its tapered foot.
        shape = [(41.5, 39.), (51., 39.), (51., 35.), (47.5, 31.), (44., 31.), (41.5, 34.)]
        for x, d in ((-237., -1), (-234.5, 1)):
            self.face([(x, y, z) for y, z in shape], (d, 0, 0), CARBON, False)
        self.grid([[(x, y, z) for y, z in shape] for x in (-237., -234.5)],
                  lambda c: (0, c[1]-46.3, c[2]-35.), CARBON, False, loop=True)
        rod((-243., 52.1, 38.8), (-245., 59.5, 27.), .55)
        rod((-247., 0., 39.3), (-247., 0., 27.), .55, -math.pi, 5)


def build(mesh, shell):
    rear = Rear(mesh, shell)
    rear.build_bumper()
    rear.build_covers()
    rear.build_flank()
    rear.build_plates()
    rear.build_bay()
    return rear


def shut_line(mesh, shell):
    """Groove of the boot lid from the lamp down to the split."""
    rear = Rear.__new__(Rear)
    rear.mesh, rear.shell, rear.ids = mesh, shell, {}
    path = polyline([(55., SPLIT), (55.8, 65.8), (56.9, 70.2), (57.6, 72.6)], 8)
    edges = []
    for d in (-.22, .22):
        edges.append([(rear.behind(y+d, max(z, SPLIT+.05)), y+d, z) for y, z in path])
    floor = [[(x+1.1, y, z) for x, y, z in e] for e in edges]
    rear.grid([edges[0], floor[0], floor[1], edges[1]], (-1, 0, 0), DUCT, False)


GROOVE = [(55., SPLIT-.4), (55.8, 65.8), (56.9, 70.2), (57.6, 72.6)]


def upper_cuts(cut, mesh, body_x):
    """Openings above the split, on both sides: lamp slot, tow holes, boot shut line."""
    dark = 4
    slot = [(-10.2, 75.1), (10.2, 75.1), (10.2, 78.2), (-10.2, 78.2)]
    fine = []
    for (a, b), (c, d) in zip(slot, slot[1:]+slot[:1]):
        fine += [(a+(c-a)*k/8., b+(d-b)*k/8.) for k in range(8)]
    cut(mesh, [(y*.01, z*.01) for y, z in fine], 0, -1, body_x(0., .765), finish=(.95, .016, dark),
        roll=((.4, .15), (1., 1.)))
    for side in (-1, 1):
        ring = [(side*(62.5+3.2*math.cos(math.tau*k/32)), 67.9+3.2*math.sin(math.tau*k/32)) for k in range(32)]
        if side < 0:
            ring.reverse()
        cut(mesh, [(y*.01, z*.01) for y, z in ring], 0, -1, body_x(.625, .679), finish=(.93, .014, dark),
            roll=((.4, .15), (1., 1.)))
        for (a, b), (c, d) in zip(GROOVE, GROOVE[1:]):
            q = [(side*(a-.22), b), (side*(a+.22), b), (side*(c+.22), d), (side*(c-.22), d)]
            if side < 0:
                q.reverse()
            cut(mesh, [(y*.01, z*.01) for y, z in q], 0, -1, body_x(abs(a)*.01, max(b, SPLIT)*.01))


def upper_backs(mesh, shell):
    """Backs of the lamp slot and tow holes, the coupling in the right one, the groove."""
    rear = Rear.__new__(Rear)
    rear.mesh, rear.shell, rear.ids = mesh, shell, {}
    x = rear.behind(5., 76.5)+1.5
    rear.grid([[(x+.02*0, y, z) for y in (0., 5., 9.8)] for z in (75.2, 78.1)], (-1, 0, 0), DUCT, False)
    # Two rows of perforations give the lamp its texture.
    for z in (76.1, 77.2):
        for k in range(9):
            y = .55+k*1.05
            q = [(x-.12, y+.3*math.cos(math.tau*i/6), z+.3*math.sin(math.tau*i/6)) for i in range(6)]
            rear.face(q, (-1, 0, 0), CARBON, False)
    base = rear.behind(62.5, 67.9)
    n = 32

    def ring(r, x):
        return [(x, 62.5+r*math.cos(math.tau*k/n), 67.9+r*math.sin(math.tau*k/n)) for k in range(n)]

    def inward(c):
        return (0, 62.5-c[1], 67.9-c[2])
    mouth = [(rear.behind(y, z)+1.3, y, z) for _, y, z in ring(2.98, 0.)]
    rear.grid([mouth, ring(2.93, base+9.)], inward, DUCT, False, loop=True)
    rear.face(ring(2.93, base+9.), (-1, 0, 0), DUCT, False)
    # Air-jack coupling, right-hand side only.
    before = len(mesh.faces)
    front = -239.9
    rear.grid([ring(2.7, base+8.9), ring(2.7, front+.3), ring(2.5, front), ring(2.2, front+.3)],
              lambda c: (-.2, c[1]-62.5, c[2]-67.9), CARBON, True, loop=True)
    rear.grid([ring(2.2, front+.3), ring(2.15, base+6.)], inward, DUCT, False, loop=True)
    rear.face(ring(2.15, base+6.), (-1, 0, 0), DUCT, False)
    mesh.faces[before:] = [f for f in mesh.faces[before:] if mesh.verts[f[0][0]][2] > 0]
    shut_line(mesh, shell)


# --------------------------------------------------------------- separate parts
def _m(p, side=1):
    return (p[0]*.01, p[2]*.01, side*p[1]*.01)


def _turned(piece, aim):
    """Wind every face towards aim(face centre), both in survey axes (Y signed by side)."""
    verts, faces = piece
    out = []
    for f in faces:
        p = [Vector(verts[i]) for i in f]
        n = sum(((a-p[0]).cross(b-p[0]) for a, b in zip(p[1:-1], p[2:])), Vector())
        c = sum(p, Vector())/len(p)
        a = aim((c.x*100., c.z*100., c.y*100.))
        out.append(tuple(f) if n.dot(Vector((a[0], a[2], a[1]))) >= 0. else tuple(reversed(f)))
    return verts, out


def _outward(piece):
    verts, _ = piece
    m = sum((Vector(v) for v in verts), Vector())/len(verts)*100.
    return _turned(piece, lambda c: (c[0]-m.x, c[1]-m.z, c[2]-m.y))


def diffuser(axle_x, ride):
    """Closed slab: rising underside, sharp trailing edge, bay floor on top (metres)."""
    trail = polyline(FLOOR, 16)
    edge = [(x, -y, z) for x, y, z in trail[:0:-1]]+trail
    n = len(edge)
    rows = []
    for q in [k/12. for k in range(13)]:
        row = []
        for x, y, z in edge:
            xx = axle_x*100.+(x-axle_x*100.)*q
            h = min(1., q/.42)
            h = h*h*(3.-2.*h)
            wide = min(1., max(0., (-xx-172.)/16.))
            half = 63.8+(70.-63.8)*wide*wide*(3.-2.*wide)
            row.append((xx, y*half/70., ride*100.+(z-ride*100.)*h))
        rows.append(row)
    rows.append([(x-.15, y, z+.3) for x, y, z in edge])
    rows.append([(x+.1, y, z+.7) for x, y, z in edge])
    rows.append([(BAY_X, y, z+.7) for x, y, z in edge])
    verts = [_m(p) for r in rows for p in r]
    faces = [(j*n+k, j*n+k+1, (j+1)*n+k+1, (j+1)*n+k) for j in range(len(rows)-1) for k in range(n-1)]
    split = 13*(n-1)
    under = _turned((verts, faces[:split]), lambda c: (0, 0, -1))[1]
    top = _turned((verts, faces[split:]), lambda c: (-.2, 0, 1))[1]
    return verts, under+top


def fins(axle_x, ride):
    """Four tall strakes and the short plate outside each side plate."""
    out = []
    for y, x0, x1, low, w in ((29.5, -247., -176., 9.4, .3), (62.5, -242., -176., 9.2, .3), (69.6, -213.4, -188., 8.3, .25)):
        for side in (-1, 1):
            v = [_m((x, y+d, z), side) for x in (x0, x1) for z in (low, 26.) for d in (-w, w)]
            f = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
            out.append(_outward((v, f)))
    return out


def bay_roof(lip):
    """Dark lining just inside the bay's walls, so no light shows through its seams."""
    row = [(x, -y, z) for x, y, z in lip[:0:-1]]+list(lip)
    n = len(row)
    verts = []
    for x in (None, BAY_X-.1):
        for a, y, z in row:
            out = .4 if abs(y) > 55. else 0.
            verts.append(_m((a+1.5 if x is None else x, y+math.copysign(out, y), z+.5)))
    return _turned((verts, [(k, k+1, n+k+1, n+k) for k in range(n-1)]),
                   lambda c: (0, -c[1] if abs(c[1]) > 58. else 0, 28.-c[2]))


def bay_back(lip):
    """Bulkhead closing the open bay."""
    edge = [(BAY_X-.1, y, z) for _, y, z in lip]
    row = [(x, -y, z) for x, y, z in edge[:0:-1]]+edge
    n = len(row)
    verts = [_m(p) for p in row]+[_m((x, y, 26.2)) for x, y, z in row]
    return _turned((verts, [(k, k+1, n+k+1, n+k) for k in range(n-1)]), lambda c: (-1, 0, 0))


def corner_slot(outer):
    """Liner, core, mesh and turning vanes of the tall slot behind each rear wheel."""
    inner = polyline(SLOT_IN, len(outer)-1)[::-1]
    end = -200.
    parts = {"walls": [], "core": [], "fins": [], "louvers": []}
    for side in (-1, 1):
        a = [(x+.9, y+.28, z) for x, y, z in inner]
        b = [(x, min(y, 87.4), z) for x, y, z in outer]
        loop = a+b[::-1]
        n = len(loop)
        c = (sum(p[1] for p in loop)/n, sum(p[2] for p in loop)/n)
        far = [(end, c[0]+(y-c[0])*.86, c[1]+(z-c[1])*.96) for _, y, z in loop]
        v = [_m(p, side) for p in loop+far]

        def inward(q):
            return 0, side*c[0]-q[1], (c[1]-q[2])*.2
        parts["walls"].append(_turned((v, [(k, (k+1) % n, n+(k+1) % n, n+k) for k in range(n)]), inward))
        for z, d in ((38., 1), (37.9, -1)):
            under = [(-227.4, 79.6, z), (-224.2, 87.5, z-.3), (-198., 88., z-.3), (-198., 79., z)]
            parts["walls"].append(_turned(([_m(p, side) for p in under], [(0, 1, 2, 3)]), lambda q: (0, 0, d)))
        parts["core"].append(_turned(([_m((x-.3, y, z), side) for x, y, z in far],
                                      [(k, k+1, n-2-k, n-1-k) for k in range(n//2-1)]), lambda q: (-1, 0, 0)))
        for k in range(9):
            z = 40.5+k*2.5
            q = [_m(p, side) for p in ((end-1.2, 80.2, z), (end-1.2, 86.4, z), (end-1.2, 86.4, z+.35), (end-1.2, 80.2, z+.35))]
            parts["fins"].append(_turned((q, [(0, 1, 2, 3)]), lambda p: (-1, 0, 0)))
        for f in (.36, .7):
            v = []
            for x in (-219., -206.):
                for z in (37.5, 64.5):   # into the liner's floor and roof
                    y = 80.6+7.*f+(-219.-x)*-.18
                    v += [_m((x, y-.18, z), side), _m((x, y+.18, z), side)]
            parts["louvers"].append(_outward((v, [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)])))
    return parts
