"""Cuts measured openings, recesses and shut lines into a finished body skin.

Outlines are photographed points on the skin. Each opening is projected along
its own mean normal, the triangles it crosses are split exactly on the outline
(any shape, concave included), and every new point is shared by both sides.
The removed piece of skin stays available: as a sunk floor, a lamp cover or the
seat of a grille. Model metres, +X forward, +Y up, +Z right.
"""
import math

from mathutils import Vector
from mathutils.kdtree import KDTree
from mathutils.geometry import delaunay_2d_cdt, tessellate_polygon

PAINT, ACCENT, DUCT, SATIN, SEAL = range(5)


def car(p):
    """Measured centimetres (forward, left, up) to model metres."""
    return Vector((.01*p[0], .01*p[2], -.01*p[1]))


def mirrored(points):
    return [Vector((p[0], p[1], -p[2])) for p in points]


def ease(t):
    t = max(0., min(1., t))
    return t*t*(3.-2.*t)


def newell(points):
    n = Vector()
    c = sum(points, Vector())/len(points)
    for a, b in zip(points, points[1:]+points[:1]):
        n += (a-c).cross(b-c)
    return n.normalized()


def spline(points, closed=True, step=.014, corner=48., fillet=.006):
    """Centripetal curve through the points; sharp corners get a small fillet."""
    points = [Vector(p) for p in points]
    n = len(points)

    def sharp(i):
        if not closed and i in (0, n-1):
            return True
        a, b, c = points[i-1], points[i], points[(i+1) % n]
        return math.degrees((b-a).angle(c-b, 0.)) > corner

    def between(p0, p1, p2, p3):
        t = [0.]
        for a, b in ((p0, p1), (p1, p2), (p2, p3)):
            t.append(t[-1]+max(1.e-5, (b-a).length)**.5)
        count = max(1, math.ceil((p2-p1).length/step))
        for k in range(count):
            q = t[1]+(t[2]-t[1])*k/count
            a1 = p0.lerp(p1, (q-t[0])/(t[1]-t[0]))
            a2 = p1.lerp(p2, (q-t[1])/(t[2]-t[1]))
            a3 = p2.lerp(p3, (q-t[2])/(t[3]-t[2]))
            b1 = a1.lerp(a2, (q-t[0])/(t[2]-t[0]))
            b2 = a2.lerp(a3, (q-t[1])/(t[3]-t[1]))
            yield b1.lerp(b2, (q-t[1])/(t[2]-t[1]))
    hard = [sharp(i) for i in range(n)]
    out = []
    for i in range(n if closed else n-1):
        p1, p2 = points[i], points[(i+1) % n]
        p0 = p1*2.-p2 if hard[i] else points[i-1]
        p3 = p2*2.-p1 if hard[(i+1) % n] else points[(i+2) % n]
        run = list(between(p0, p1, p2, p3))
        if hard[i] and fillet and (closed or i):
            # swap the corner itself for a short quadratic arc
            before = out[-1] if out else points[i-1]
            back = p1+(before-p1).normalized()*min(fillet, .45*(before-p1).length)
            on = p1+(p2-p1).normalized()*min(fillet, .45*(p2-p1).length)
            run[0:1] = [back.lerp(p1, t).lerp(p1.lerp(on, t), t) for t in (0., .33, .67, 1.)]
            run = run[:4]+[q for q in run[4:] if (q-p1).length > fillet*1.3]
        out.extend(run)
    if not closed:
        out.append(points[-1])
    return out


class Frame:
    """Orthonormal projection looking against the unit direction n."""

    def __init__(self, n):
        self.n = Vector(n).normalized()
        side = Vector((0, 1, 0)) if abs(self.n.y) < .8 else Vector((1, 0, 0))
        self.u = side.cross(self.n).normalized()
        self.v = self.n.cross(self.u)

    def __call__(self, p):
        return p.dot(self.u), p.dot(self.v)


def inside(poly, x, y):
    hit = False
    for (a, b), (c, d) in zip(poly, poly[1:]+poly[:1]):
        if (b > y) != (d > y) and x < a+(y-b)*(c-a)/(d-b):
            hit = not hit
    return hit


class Piece:
    """Skin removed by one cut and the chains of rim points around it."""

    def __init__(self, carver, frame, triangles, chains):
        self.carver, self.frame, self.triangles, self.chains = carver, frame, triangles, chains

    def points(self):
        return {i: self.carver.at(i) for t in self.triangles for i in t}

    def normals(self):
        out = {}
        for t in self.triangles:
            a, b, c = (self.carver.at(i) for i in t)
            n = (b-a).cross(c-a)
            for i in t:
                out[i] = out.get(i, Vector())+n
        # slivers left by the split carry no direction, so ask the uncut skin first
        for i, n in out.items():
            q, m = self.carver.skin(self.carver.at(i))
            out[i] = m if (q-self.carver.at(i)).length < .0015 else n.normalized()
        return out

    def moved(self, shift):
        """(points, triangles) of the piece with shift(point, normal) applied."""
        normals, ids, verts = self.normals(), {}, []
        for i, p in self.points().items():
            ids[i] = len(verts)
            verts.append(shift(p, normals[i]))
        return verts, [tuple(ids[i] for i in t) for t in self.triangles]


class Carver:
    def __init__(self, mesh, tree):
        """tree: BVH of the uncut skin in Blender axes, for normals along a path."""
        self.mesh, self.tree, self.made = mesh, tree, []
        self.keys, self.verts, self.count, self.samples = {}, [], 0, 0
        remap = [self.weld(q) for q in mesh.verts]
        mesh.verts[:] = self.verts
        self.verts = mesh.verts
        mesh.faces = [(tuple(remap[i] for i in ids), slot, smooth) for ids, slot, smooth in mesh.faces]
        mesh.faces = [f for f in mesh.faces if len(set(f[0])) == len(f[0])]

    def at(self, i):
        return Vector(self.verts[i])

    def weld(self, q):
        key = tuple(round(c*200000.) for c in q)
        if key not in self.keys:
            self.keys[key] = len(self.verts)
            self.verts.append(tuple(q))
        return self.keys[key]

    def skin(self, p):
        """Nearest point of the uncut skin and its normal."""
        q, n, _, _ = self.tree.find_nearest(Vector((p[0], -p[2], p[1])))
        return Vector((q.x, q.z, -q.y)), Vector((n.x, n.z, -n.y))

    def finish(self):
        self.mesh.faces = self.mesh.faces+self.made

    def cut(self, outline, view=None, slots=(PAINT, ACCENT, SATIN), facing=.12, reach=.09):
        """Split the skin on the outline and take the inner piece out."""
        if view is None:
            view = newell(outline)
            if view.dot(self.skin(sum(outline, Vector())/len(outline))[1]) < 0.:
                view = -view
        frame = Frame(view)
        poly = [frame(p) for p in outline]
        poly = [(x+3.1e-7*math.sin(7.*i), y+2.7e-7*math.cos(5.*i)) for i, (x, y) in enumerate(poly)]
        if sum(a*d-c*b for (a, b), (c, d) in zip(poly, poly[1:]+poly[:1])) < 0.:
            poly.reverse()
        level = [p.dot(frame.n) for p in outline]
        near, far = max(level)+reach, min(level)-reach
        x0, x1 = min(p[0] for p in poly), max(p[0] for p in poly)
        y0, y1 = min(p[1] for p in poly), max(p[1] for p in poly)
        segments = list(zip(poly, poly[1:]+poly[:1]))
        uv, splits, on = {}, {}, set()

        def flat(i):
            if i not in uv:
                uv[i] = frame(self.at(i))
            return uv[i]

        def split(i, j):
            """Crossings of one shared skin edge, always computed from the low end."""
            a, b = min(i, j), max(i, j)
            if (a, b) not in splits:
                (ax, ay), (bx, by) = flat(a), flat(b)
                found = []
                for k, ((px, py), (qx, qy)) in enumerate(segments):
                    if (max(px, qx) < min(ax, bx) or min(px, qx) > max(ax, bx)
                            or max(py, qy) < min(ay, by) or min(py, qy) > max(ay, by)):
                        continue
                    den = (bx-ax)*(qy-py)-(by-ay)*(qx-px)
                    if abs(den) < 1.e-16:
                        continue
                    t = ((px-ax)*(qy-py)-(py-ay)*(qx-px))/den
                    s = ((px-ax)*(by-ay)-(py-ay)*(bx-ax))/den
                    if 0. < t < 1. and 0. <= s < 1.:
                        found.append((t, k, s, self.weld(self.at(a).lerp(self.at(b), t))))
                splits[a, b] = sorted(found)
                on.update(f[3] for f in found)
            found = splits[a, b]
            return found if i == a else found[::-1]

        kept, taken = [], []
        for face in self.mesh.faces:
            ids, slot, smooth = face
            if slot not in slots:
                kept.append(face)
                continue
            q = [flat(i) for i in ids]
            if (max(p[0] for p in q) < x0 or min(p[0] for p in q) > x1
                    or max(p[1] for p in q) < y0 or min(p[1] for p in q) > y1):
                kept.append(face)
                continue
            p3 = [self.at(i) for i in ids]
            depth = [p.dot(frame.n) for p in p3]
            normal = newell(p3)
            if normal.dot(frame.n) < facing or min(depth) > near or max(depth) < far:
                kept.append(face)
                continue
            crossed = any(split(a, b) for a, b in zip(ids, ids[1:]+ids[:1]))
            holds = any(min(p[0] for p in q) <= x <= max(p[0] for p in q)
                        and min(p[1] for p in q) <= y <= max(p[1] for p in q) for x, y in poly)
            if not crossed and not holds:
                (taken if inside(poly, *(sum(p[k] for p in q)/len(q) for k in (0, 1))) else kept).append(face)
                continue
            tris = [ids] if len(ids) == 3 else [tuple(ids[k] for k in t) for t in tessellate_polygon([p3])]
            for tri in tris:
                if (self.at(tri[1])-self.at(tri[0])).cross(self.at(tri[2])-self.at(tri[0])).dot(normal) < 0.:
                    tri = tri[::-1]
                for part, within in self._divide(tri, flat, split, poly, segments, on):
                    (taken if within else kept).append((part, slot, smooth))
        self.mesh.faces = kept
        flatten = []
        for ids, _, _ in taken:
            if len(ids) == 3:
                flatten.append(tuple(ids))
            else:
                flatten.extend(tuple(ids[k] for k in t) if newell([self.at(ids[k]) for k in t]).dot(frame.n) > 0.
                               else tuple(ids[k] for k in reversed(t))
                               for t in tessellate_polygon([[self.at(i) for i in ids]]))
        if not flatten:
            raise ValueError(("opening misses the skin", [tuple(round(c, 3) for c in p) for p in outline[:3]]))
        edges = {(t[k], t[(k+1) % 3]) for t in flatten for k in range(3)}
        follow = {a: b for a, b in edges if (b, a) not in edges and a in on and b in on}
        chains = []
        starts = [a for a in follow if a not in set(follow.values())]
        while follow:
            first = starts.pop() if starts else next(iter(follow))
            chain = [first]
            while chain[-1] in follow:
                step = follow.pop(chain[-1])
                chain.append(step)
                if step == first:
                    break
            closed = chain[-1] == first
            chains.append((chain[:-1] if closed else chain, closed))
        chains.sort(key=lambda c: -len(c[0]))
        self.count += 1
        self.samples += sum(len(c[0]) for c in chains)
        return Piece(self, frame, flatten, chains)

    def _divide(self, tri, flat, split, poly, segments, on):
        a, b, c = (flat(i) for i in tri)
        area = (b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0])
        if area < 1.e-13:
            yield tri, inside(poly, *(sum(p[k] for p in (a, b, c))/3. for k in (0, 1)))
            return
        ids, ring, marks = [], [], {}

        def local(i):
            if i not in ids:
                ids.append(i)
            return ids.index(i)
        for i, j in zip(tri, tri[1:]+tri[:1]):
            ring.append(local(i))
            for _, k, s, v in split(i, j):
                ring.append(local(v))
                marks.setdefault(k, []).append((s, local(v)))
        p = [self.at(i) for i in tri]
        n = len(segments)
        for k, (x, y) in enumerate(poly):
            w1 = ((x-a[0])*(c[1]-a[1])-(y-a[1])*(c[0]-a[0]))/area
            w2 = ((b[0]-a[0])*(y-a[1])-(b[1]-a[1])*(x-a[0]))/area
            if w1 > 0. and w2 > 0. and w1+w2 < 1.:
                v = self.weld(p[0]*(1.-w1-w2)+p[1]*w1+p[2]*w2)
                on.add(v)
                marks.setdefault(k, []).append((0., local(v)))
                marks.setdefault((k-1) % n, []).append((1., local(v)))
        if len(ids) == 3 and not marks:
            yield tri, inside(poly, *(sum(q[k] for q in (a, b, c))/3. for k in (0, 1)))
            return
        constraints = {tuple(sorted(e)) for e in zip(ring, ring[1:]+ring[:1]) if e[0] != e[1]}

        def in_triangle(x, y):
            return all((r[0]-q[0])*(y-q[1])-(r[1]-q[1])*(x-q[0]) > -1.e-12 for q, r in ((a, b), (b, c), (c, a)))
        for k, row in marks.items():
            row.sort()
            (px, py), (qx, qy) = segments[k]
            for (s, i), (t, j) in zip(row, row[1:]):
                m = .5*(s+t)
                if i != j and in_triangle(px+(qx-px)*m, py+(qy-py)*m):
                    constraints.add(tuple(sorted((i, j))))
        pts = [flat(i) for i in ids]
        cx, cy = (sum(q[k] for q in (a, b, c))/3. for k in (0, 1))
        size = max(abs(q[0]-cx)+abs(q[1]-cy) for q in (a, b, c))
        out, _, faces, origin, _, _ = delaunay_2d_cdt(
            [Vector(((q[0]-cx)/size, (q[1]-cy)/size)) for q in pts], sorted(constraints), [], 0, 1.e-6)
        names = []
        for q, source in zip(out, origin):
            if source:
                names.append(ids[source[0]])
            else:
                x, y = q[0]*size+cx, q[1]*size+cy
                w1 = ((x-a[0])*(c[1]-a[1])-(y-a[1])*(c[0]-a[0]))/area
                w2 = ((b[0]-a[0])*(y-a[1])-(b[1]-a[1])*(x-a[0]))/area
                names.append(self.weld(p[0]*(1.-w1-w2)+p[1]*w1+p[2]*w2))
        for f in faces:
            part = tuple(names[i] for i in f)
            if len(set(part)) < 3:
                continue
            q = [flat(i) for i in part]
            turn = (q[1][0]-q[0][0])*(q[2][1]-q[0][1])-(q[1][1]-q[0][1])*(q[2][0]-q[0][0])
            if abs(turn) < 1.e-14:
                continue
            if turn < 0.:
                part = part[::-1]
            yield part, inside(poly, sum(r[0] for r in q)/3., sum(r[1] for r in q)/3.)

    def relax(self, piece, passes=12, corner=25.):
        """Even out an edge that jitters along the view because the skin is steep there."""
        limit = math.cos(math.radians(corner))
        before = {i: self.at(i) for chain, _ in piece.chains for i in chain}
        for chain, closed in piece.chains:
            n = len(chain)
            flat = [Vector(piece.frame(self.at(i))+(0,)) for i in chain]
            free = []
            for k in range(0 if closed else 1, n if closed else n-1):
                a, b = flat[k]-flat[k-1], flat[(k+1) % n]-flat[k]
                if a.length < 1.e-5 or b.length < 1.e-5 or a.normalized().dot(b.normalized()) > limit:
                    free.append(k)
            for _ in range(passes):
                now = [self.at(i) for i in chain]
                for k in free:
                    a, p, b = now[k-1], now[k], now[(k+1) % n]
                    u, v = (p-a).length, (b-p).length
                    if u+v > 1.e-6:
                        self.verts[chain[k]] = tuple(p.lerp(a.lerp(b, u/(u+v)), .6))
        # skin points next to the edge go with it, so thin triangles do not turn over
        order = list(before)
        near = KDTree(len(order))
        for k, i in enumerate(order):
            near.insert(before[i], k)
        near.balance()
        reach = .006
        for i, q in enumerate(self.verts):
            if i not in before:
                _, k, d = near.find(q)
                if d < reach:
                    j = order[k]
                    self.verts[i] = tuple(Vector(q)+(self.at(j)-before[j])*(1.-d/reach))

    def rim(self, piece, profile, slots, along=None):
        """Roll the cut edge inwards. profile: (inset, drop) in metres, or a function
        of the rim point giving it; slots: one per band. Returns the last ring of each chain."""
        normals = piece.normals()
        rings = []
        for chain, closed in piece.chains:
            pts = [self.at(i) for i in chain]
            n = len(pts)
            rows = [list(chain)]
            frames = []
            for k in range(n):
                a = pts[k-1] if closed or k else pts[0]
                b = pts[(k+1) % n] if closed or k < n-1 else pts[-1]
                up = normals[chain[k]]
                inward = up.cross(b-a)
                frames.append((up, inward.normalized() if inward.length_squared > 1.e-16 else Vector()))
            steps = [profile(p) if callable(profile) else profile for p in pts]
            for band in range(len(steps[0])):
                row = []
                for p, (up, inward), step in zip(pts, frames, steps):
                    inset, drop = step[band]
                    axis = along(p) if callable(along) else up.lerp(along or piece.frame.n, ease(drop/.02)).normalized()
                    self.verts.append(tuple(p+inward*inset-axis*drop))
                    row.append(len(self.verts)-1)
                rows.append(row)
            for j, slot in enumerate(slots):
                for k in range(n if closed else n-1):
                    m = (k+1) % n
                    self._quad((rows[j][k], rows[j][m], rows[j+1][m], rows[j+1][k]), slot)
            rings.append(([self.at(i) for i in rows[-1]], closed))
        return rings

    def _quad(self, ids, slot):
        p = [self.at(i) for i in ids]
        for t in ((0, 1, 2), (0, 2, 3)):
            if (p[t[1]]-p[t[0]]).cross(p[t[2]]-p[t[0]]).length_squared > 1.e-16:
                self.made.append((tuple(ids[i] for i in t), slot, True))

    def floor(self, piece, depth, slot, along=None):
        """Sink the removed skin by depth(point) and put it back."""
        aim = along if callable(along) else lambda p: along or piece.frame.n
        verts, faces = piece.moved(lambda p, n: p-aim(p)*depth(p))
        base = len(self.verts)
        self.verts.extend(tuple(p) for p in verts)
        pick = slot if callable(slot) else lambda p: slot
        for f in faces:
            middle = sum((verts[i] for i in f), Vector())/3.
            self.made.append((tuple(base+i for i in f), pick(middle), True))

    def recess(self, outline, depth, slot=SEAL, roll=.002, wall=SEAL, view=None, edge=None, along=None, even=False, **keys):
        """A blind pocket: rolled edge, wall and floor. depth: metres or function(point)."""
        piece = self.cut(outline, view, **keys)
        if even:
            self.relax(piece)
        deep = depth if callable(depth) else lambda p: depth

        def profile(p):
            d = max(0., deep(p))
            r = min(roll, d)
            return (.29*r, .08*r), (.71*r, .38*r), (r, r), (r, d+.0005)
        self.rim(piece, profile, (edge or PAINT, edge or PAINT, wall, wall), along)
        self.floor(piece, deep, slot, along)
        return piece

    def seam(self, path, width=.0042, depth=.005, closed=False, view=None):
        """A shut line: a narrow groove along a path of skin points."""
        frame = Frame(view or sum((self.skin(p)[1] for p in path), Vector()))
        flat = [Vector(frame(p)+(p.dot(frame.n),)) for p in path]
        sides = ([], [])
        n = len(flat)
        for k, p in enumerate(flat):
            a = flat[k-1] if closed or k else p
            b = flat[(k+1) % n] if closed or k < n-1 else p
            t = Vector((b.x-a.x, b.y-a.y, 0)).normalized()
            for side, sign in zip(sides, (1, -1)):
                side.append(p+Vector((-t.y, t.x, 0))*sign*.5*width)

        def back(q):
            return frame.u*q.x+frame.v*q.y+frame.n*q.z
        outline = [back(q) for q in sides[0]+sides[1][::-1]]
        piece = self.cut(outline, frame.n, facing=.05)
        self.rim(piece, ((.0003, depth+.0005),), (DUCT,))
        # same axis as the rim walls, or a slit opens where the skin turns away
        blend = ease((depth+.0005)/.02)
        verts, faces = piece.moved(lambda p, n: p-n.lerp(frame.n, blend).normalized()*depth)
        base = len(self.verts)
        self.verts.extend(tuple(p) for p in verts)
        self.made.extend((tuple(base+i for i in f), DUCT, True) for f in faces)
        return piece
