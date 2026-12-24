"""tools/blender/gt3_body.py

Panel-island body construction for the GT3 grid cars (docs/vehicle-photoreal-plan.md).

Pure geometry: no bpy. The caller supplies ``body_point(x, u, v)`` (the smooth outer-skin function from
build_vehicle.build_grid_body) and the closed cross-section ``profile`` list of (u, v). The skin is cut
into rectangular panels in (x, s) parameter space, where ``s`` is the position around the cross-section
loop (0 = top centre, 0.25 = right shoulder, 0.5 = underside centre, 0.75 = left shoulder).

Every panel is its own island. Seam edges are pulled back by half the gap and get a flange that drops
into the body, plus a floor that closes the slit, so shut lines are real grooves. Free edges (wheel arch,
sill) get a rolled lip. Holes (lamp / grille pockets) get walls and a floor. All coordinates are the
real-world (x_fwd, y_up, z_right) convention used by build_vehicle.real_to_blender.
"""
import math

SLOT_BODY = 0
SLOT_ACCENT = 1
SLOT_DUCT = 2

GAP = 0.005  # shut-line width between neighbouring panels [m]
SEAM_DEPTH = 0.015  # flange depth of a shut line [m]
OVERSHOOT = 0.0015  # floor extends this far past the seam centre so the slit is closed [m]


def _sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def _add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def _mul(a, k):
    return (a[0] * k, a[1] * k, a[2] * k)


def _dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def _cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def _norm(a):
    length = math.sqrt(_dot(a, a)) or 1.0
    return (a[0] / length, a[1] / length, a[2] / length)


def _catmull(p0, p1, p2, p3, t):
    t2, t3 = t * t, t * t * t
    return tuple(
        0.5 * ((2 * b) + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t2 + (-a + 3 * b - 3 * c + d) * t3)
        for a, b, c, d in zip(p0, p1, p2, p3)
    )


class Skin:
    """Outer skin S(x, s) with finite-difference outward normals."""

    def __init__(self, body_point, profile, route=None):
        self.route = route
        self.bp = body_point
        self.profile = list(profile)
        self.n = len(self.profile)

    def uv(self, s):
        s %= 1.0
        f = s * self.n
        i = int(f) % self.n
        t = f - int(f)
        p, n = self.profile, self.n
        u, v = _catmull(p[(i - 1) % n], p[i], p[(i + 1) % n], p[(i + 2) % n], t)
        return max(-1.0, min(1.0, u)), max(0.0, min(1.0, v))

    def point(self, x, s):
        u, v = self.uv(s)
        return self.bp(self.route(x,u,v) if self.route else x, u, v)

    def raw_normal(self, x, s):
        e, es = 1e-3, 2e-4
        p = self.point(x, s)
        a = _sub(self.point(x + e, s), p)
        b = _sub(self.point(x, s + es), p)
        return _norm(_cross(a, b))

    def outward_sign(self, x, s):
        """+1 if raw_normal points away from the body axis at (x, s), else -1 (decided once per panel)."""
        p = self.point(x, s)
        axis = (p[0], self.bp(x, 0.0, 0.5)[1], 0.0)
        return 1.0 if _dot(self.raw_normal(x, s), _sub(p, axis)) >= 0 else -1.0

    def normal(self, x, s):
        return self.raw_normal(x, s)

    def s_at_index(self, k):
        return k / self.n


class Mesh:
    def __init__(self):
        self.verts = []
        self.faces = []  # (vertex indices, slot, smooth)
        self.lip_rise = None  # highest a free edge's return may climb above it [m]

    def add_vertex(self, p):
        self.verts.append(p)
        return len(self.verts) - 1

    def add_face(self, idx, slot, smooth=False):
        self.faces.append((tuple(idx), slot, smooth))


def _lines(breaks, length, cell):
    """Parameter values 0..1 including mandatory breakpoints, each span split to ~cell metres."""
    pts = sorted(set([0.0, 1.0] + [b for b in breaks if 0.0 < b < 1.0]))
    out = [pts[0]]
    for lo, hi in zip(pts, pts[1:]):
        n = max(1, int(math.ceil((hi - lo) * length / cell)))
        out.extend(lo + (hi - lo) * k / n for k in range(1, n + 1))
    return out


def build_panel(mesh, skin, *, x0, x1, s0, s1, edges, holes=(), cell=0.04, accent=None,
                closed=False, arch=(), seam_depth=SEAM_DEPTH, lip_depth=0.026, material=SLOT_BODY, cap_pockets=(), cap_steps=24,
                xref=None, rows=None, split=False, spans=None, cap_winding=0):
    """Add one panel island to ``mesh``.

    x0, x1: callables (or floats) giving the panel's rear and front x as a function of s.
    s0 < s1: loop-parameter range (may be negative / exceed 1; wraps).
    edges: dict with keys 'x0', 'x1', 's0', 's1' -> 'seam' | 'free' | 'open'.
    holes: iterable of dicts {a: (lo, hi), b: (lo, hi), depth: metres} in normalised panel coordinates.
    accent: optional callable(x, u, v, normal_up) -> bool choosing the accent slot for a face.
    closed: the s range is the full loop; the first/last columns are welded.
    xref: station that spaces the rows. Panels that meet along a shut line need the same one,
        or their edges are cut at different heights and the seam opens into slivers.
    rows: explicit loop parameters for the rows, for the same reason; replaces the even spacing.
    split: cut each quad along the diagonal that lies nearer the skin, where a crease runs
        across the rows at a shallow angle; left whole, the crease turns into saw teeth.
    spans: cell counts before the first and after the last arch station, to match a neighbour.
    cap_winding: +1 / -1 winds every end-cap face alike; 0 turns each face outwards on its own,
        which tears a tail whose corner folds under a lamp shelf.
    material: slot for the panel's outer faces (SLOT_DUCT makes an all-dark island such as the underbody).
    """
    fx0 = x0 if callable(x0) else (lambda s, c=x0: c)
    fx1 = x1 if callable(x1) else (lambda s, c=x1: c)

    half_gap = GAP / 2.0
    s_mid = (s0 + s1) / 2.0
    # Metres per unit s at the panel's mid height, used to convert the shut-line pull-back.
    xm = (fx0(s_mid) + fx1(s_mid)) / 2.0 if xref is None else xref
    ds_metre = math.sqrt(_dot(_sub(skin.point(xm, s_mid + 1e-4), skin.point(xm, s_mid)),
                              _sub(skin.point(xm, s_mid + 1e-4), skin.point(xm, s_mid)))) / 1e-4 or 1.0
    s_lo = s0 + (half_gap / ds_metre if edges.get("s0") == "seam" else 0.0)
    s_hi = s1 - (half_gap / ds_metre if edges.get("s1") == "seam" else 0.0)

    # Chord-length table along s so cells are evenly sized in metres.
    table_n = 96
    table_s = [s_lo + (s_hi - s_lo) * k / table_n for k in range(table_n + 1)]
    table_p = [skin.point(xm, s) for s in table_s]
    cum = [0.0]
    for p, q in zip(table_p, table_p[1:]):
        cum.append(cum[-1] + math.sqrt(_dot(_sub(q, p), _sub(q, p))))
    length_s = cum[-1]

    def s_of_frac(b):
        target = b * length_s
        lo, hi = 0, table_n
        while hi - lo > 1:
            mid = (lo + hi) // 2
            if cum[mid] <= target:
                lo = mid
            else:
                hi = mid
        span = (cum[hi] - cum[lo]) or 1.0
        return table_s[lo] + (table_s[hi] - table_s[lo]) * (target - cum[lo]) / span

    sign = skin.outward_sign(xm, s_mid)

    def x_range(s):
        lo = fx0(s) + (half_gap if edges.get("x0") == "seam" else 0.0)
        hi = fx1(s) - (half_gap if edges.get("x1") == "seam" else 0.0)
        return lo, hi

    lo_m, hi_m = x_range(s_mid)
    length_x = (hi_m - lo_m) or 1.0

    def s_to_frac(sv):
        lo_i, hi_i = 0, table_n
        while hi_i - lo_i > 1:
            mid_i = (lo_i + hi_i) // 2
            if table_s[mid_i] <= sv:
                lo_i = mid_i
            else:
                hi_i = mid_i
        span = (table_s[hi_i] - table_s[lo_i]) or 1.0
        c = cum[lo_i] + (cum[hi_i] - cum[lo_i]) * (sv - table_s[lo_i]) / span
        return c / (length_s or 1.0)

    converted = []
    for h in holes:
        if "x" in h:  # absolute metres / loop parameter -> normalised panel coordinates
            a_lo = min(1.0, max(0.0, (h["x"][0] - lo_m) / length_x))
            a_hi = min(1.0, max(0.0, (h["x"][1] - lo_m) / length_x))
            b_lo, b_hi = sorted((s_to_frac(h["s"][0]), s_to_frac(h["s"][1])))
            h = {"a": (a_lo, a_hi), "b": (b_lo, b_hi), "depth": h["depth"]}
        converted.append(h)
    holes = converted
    a_lines = _lines([h["a"][0] for h in holes] + [h["a"][1] for h in holes], length_x, cell)
    if arch:
        # Reparameterise just the quarter panel. The door edge changes
        # with height; sample the arch on stations fixed to the physical axle.
        stops = sorted(q for q in arch if lo_m < q < hi_m)
        assert stops and not holes and not closed
        left = max(1, math.ceil((stops[0]-lo_m)/cell))
        right = max(1, math.ceil((hi_m-stops[-1])/cell))
        if spans:
            left, right = spans
        a_lines = range(left+len(stops)+right)
    b_lines = _lines([h["b"][0] for h in holes] + [h["b"][1] for h in holes], length_s, cell)
    if rows:
        inner = sorted(q for q in rows if s_lo + 1e-6 < q < s_hi - 1e-6)
        b_lines = [0.0] + [s_to_frac(q) for q in inner] + [1.0]
    mesh.last_rows = [s_of_frac(b) for b in b_lines]
    na, nb = len(a_lines) - 1, len(b_lines) - 1
    ncol = nb if closed else nb + 1

    grid = {}
    norms = {}
    params = {}

    def vertex(i, j):
        jj = j % nb if closed else j
        key = (i, jj)
        if key not in grid:
            s = s_of_frac(b_lines[jj])
            lo, hi = x_range(s)
            if arch:
                if i < left:
                    x = lo + (stops[0]-lo)*i/left
                elif i < left+len(stops):
                    x = stops[i-left]
                else:
                    x = stops[-1]+(hi-stops[-1])*(i-left-len(stops)+1)/right
            else:
                x = lo + (hi - lo) * a_lines[i]
            params[key] = (x, s)
            norms[key] = _mul(skin.raw_normal(x, s), sign)
            grid[key] = mesh.add_vertex(skin.point(x, s))
        return grid[key]

    def in_hole(a, b):
        for h in holes:
            if h["a"][0] <= a <= h["a"][1] and h["b"][0] <= b <= h["b"][1]:
                return True
        return False

    # Outer faces ----------------------------------------------------------------------------------
    for i in range(na):
        for j in range(nb):
            am, bm = (a_lines[i] + a_lines[i + 1]) / 2, (b_lines[j] + b_lines[j + 1]) / 2
            if in_hole(am, bm):
                continue
            quad = [vertex(i, j), vertex(i + 1, j), vertex(i + 1, j + 1), vertex(i, j + 1)]
            pts = [mesh.verts[q] for q in quad]
            face_n = _cross(_sub(pts[1], pts[0]), _sub(pts[3], pts[0]))
            centre_param = params[(i, j % nb if closed else j)]
            outward = norms[(i, j % nb if closed else j)]
            if _dot(face_n, outward) < 0:
                quad.reverse()
                face_n = _mul(face_n, -1.0)
            slot = material
            if accent is not None and material == SLOT_BODY:
                x_c, s_c = centre_param
                u_c, v_c = skin.uv(s_c)
                if accent(x_c, u_c, v_c, _norm(face_n)[1] > 0.45):
                    slot = SLOT_ACCENT
            if split:
                (xa, sa), (xb, sb) = params[(i, j % nb if closed else j)], params[(i + 1, (j + 1) % nb if closed else j + 1)]
                if sb < sa:
                    sb += 1.
                true = skin.point((xa + xb) / 2, (sa + sb) / 2)
                miss = []
                for k in (0, 1):
                    p, q = mesh.verts[quad[k]], mesh.verts[quad[k + 2]]
                    d = [(a + b) / 2 - c for a, b, c in zip(p, q, true)]
                    miss.append(_dot(d, d))
                k = int(miss[1] < miss[0])
                mesh.add_face((quad[k], quad[k + 1], quad[k + 2]), slot, True)
                mesh.add_face((quad[k], quad[k + 2], quad[(k + 3) % 4]), slot, True)
                continue
            mesh.add_face(quad, slot, True)

    # Flanges along seam / free edges ------------------------------------------------------------------
    def flange(path, kind, outward_shift):
        """path: list of (i, j) boundary vertices in order. outward_shift(x, s) -> shifted (x, s) or None."""
        depth = seam_depth if kind == "seam" else lip_depth
        ring_b, ring_c = [], []
        for (i, j) in path:
            key = (i, j % nb if closed else j)
            vertex(i, j)
            x, s = params[key]
            n = norms[key]
            p = mesh.verts[grid[key]]
            q = _sub(p, _mul(n, depth))
            if kind == "free" and mesh.lip_rise is not None:
                q = (q[0], min(q[1], p[1] + mesh.lip_rise), q[2])
            ring_b.append(mesh.add_vertex(q))
            if kind == "seam":
                sx, ss = outward_shift(x, s)
                ring_c.append(mesh.add_vertex(_sub(skin.point(sx, ss), _mul(n, depth))))
        outer = [grid[(i, j % nb if closed else j)] for (i, j) in path]
        for k in range(len(path) - 1):
            mesh.add_face((outer[k], outer[k + 1], ring_b[k + 1], ring_b[k]), SLOT_DUCT)
            if kind == "seam":
                mesh.add_face((ring_b[k], ring_b[k + 1], ring_c[k + 1], ring_c[k]), SLOT_DUCT)

    ov = half_gap + OVERSHOOT
    ov_s = ov / ds_metre
    jr = range(nb + 1)
    ir = range(na + 1)
    if edges.get("x0") in ("seam", "free"):
        flange([(0, j) for j in jr], edges["x0"], lambda x, s: (x - ov, s))
    if edges.get("x1") in ("seam", "free"):
        flange([(na, j) for j in jr], edges["x1"], lambda x, s: (x + ov, s))
    if not closed:
        if edges.get("s0") in ("seam", "free"):
            flange([(i, 0) for i in ir], edges["s0"], lambda x, s: (x, s - ov_s))
        if edges.get("s1") in ("seam", "free"):
            flange([(i, nb) for i in ir], edges["s1"], lambda x, s: (x, s + ov_s))

    # Holes: walls and floor -----------------------------------------------------------------------
    for h in holes:
        a_idx = [i for i, a in enumerate(a_lines) if h["a"][0] - 1e-9 <= a <= h["a"][1] + 1e-9]
        b_idx = [j for j, b in enumerate(b_lines) if h["b"][0] - 1e-9 <= b <= h["b"][1] + 1e-9]
        depth = h["depth"]
        floor = {}
        for i in a_idx:
            for j in b_idx:
                vertex(i, j)
                key = (i, j % nb if closed else j)
                floor[(i, j)] = mesh.add_vertex(_sub(mesh.verts[grid[key]], _mul(norms[key], depth)))
        for ia, i in enumerate(a_idx[:-1]):
            for jb, j in enumerate(b_idx[:-1]):
                mesh.add_face((floor[(i, j)], floor[(a_idx[ia + 1], j)],
                               floor[(a_idx[ia + 1], b_idx[jb + 1])], floor[(i, b_idx[jb + 1])]), SLOT_DUCT)
        perimeter = ([(i, b_idx[0]) for i in a_idx] + [(a_idx[-1], j) for j in b_idx[1:]]
                     + [(i, b_idx[-1]) for i in reversed(a_idx[:-1])] + [(a_idx[0], j) for j in reversed(b_idx[1:-1])])
        for k, (i, j) in enumerate(perimeter):
            i2, j2 = perimeter[(k + 1) % len(perimeter)]
            outer_a = grid[(i, j % nb if closed else j)]
            outer_b = grid[(i2, j2 % nb if closed else j2)]
            mesh.add_face((outer_a, outer_b, floor[(i2, j2)], floor[(i, j)]), SLOT_DUCT)

    # End caps: concentric rings shrinking toward the face centre (bumper nose / tail face) -----------
    for end in ("x0", "x1"):
        if edges.get(end) != "cap" or not closed:
            continue
        i_edge = na if end == "x1" else 0
        direction = 1.0 if end == "x1" else -1.0
        steps = cap_steps
        rim0 = [(params[(i_edge, j)][0], skin.uv(params[(i_edge, j)][1])) for j in range(nb)]
        refine = 1 if cap_winding else 2
        nbf = nb * refine
        rim = []
        for j in range(nb):
            (xa, (ua, va)), (xb, (ub, vb)) = rim0[j], rim0[(j + 1) % nb]
            for r in range(refine):
                t = r / refine
                rim.append((xa + (xb - xa) * t, (ua + (ub - ua) * t, va + (vb - va) * t)))
        x_centre = sum(x for x, _ in rim) / nbf
        first = []
        for j in range(nbf):
            first.append(grid[(i_edge, j // refine)] if j % refine == 0
                         else mesh.add_vertex(skin.bp(rim[j][0], rim[j][1][0], rim[j][1][1])))
        rings = [first]
        for k in range(1, steps + 1):
            blend = 1.0 - k / steps
            if k < steps:
                rings.append([mesh.add_vertex(skin.bp(x, u * blend, 0.5 + (v - 0.5) * blend)) for x, (u, v) in rim])
            else:
                rings.append([mesh.add_vertex(skin.bp(x_centre, 0.0, 0.5))] * nbf)
        pockets = [pk for pk in cap_pockets if pk.get("end", "x1") == end]

        ring_uv = []
        for k in range(steps + 1):
            blend = 1.0 - k / steps
            ring_uv.append([(u * blend, 0.5 + (v - 0.5) * blend) for _, (u, v) in rim])

        def inside(poly, u, v):
            hit = False
            for (u1, v1), (u2, v2) in zip(poly, poly[1:] + poly[:1]):
                if (v1 > v) != (v2 > v) and u < u1 + (v - v1) * (u2 - u1) / (v2 - v1):
                    hit = not hit
            return hit

        pocket_cache = {}

        def in_pocket(k, j):
            j %= nbf
            if (k, j) in pocket_cache:
                return pocket_cache[(k, j)]
            found = None
            if 1 <= k <= steps:
                j2 = (j + 1) % nbf
                cu = (ring_uv[k - 1][j][0] + ring_uv[k - 1][j2][0] + ring_uv[k][j][0] + ring_uv[k][j2][0]) / 4
                cv = (ring_uv[k - 1][j][1] + ring_uv[k - 1][j2][1] + ring_uv[k][j][1] + ring_uv[k][j2][1]) / 4
                for pk in pockets:
                    if "blend_max" in pk:
                        if 1.0 - (k - 1) / steps <= pk["blend_max"] + 1e-9:
                            found = pk
                    elif inside(pk["poly"], cu, cv) or (pk.get("mirror") and inside(pk["poly"], -cu, cv)):
                        found = pk
                    if found:
                        break
            pocket_cache[(k, j)] = found
            return found

        shifted = {}

        def shift(k, j, depth):
            key = (k, j % nbf, depth)
            if key not in shifted:
                p = mesh.verts[rings[k][j % nbf]]
                shifted[key] = mesh.add_vertex((p[0] - direction * depth, p[1], p[2]))
            return shifted[key]

        def emit(quad, slot):
            quad = [q for n_, q in enumerate(quad) if n_ == 0 or q != quad[n_ - 1]]
            if len(quad) > 2 and quad[-1] == quad[0]:
                quad.pop()
            if len(quad) < 3:
                return
            pts = [mesh.verts[q] for q in quad]
            face_n = _cross(_sub(pts[1], pts[0]), _sub(pts[2], pts[0]))
            if (cap_winding < 0) if cap_winding else face_n[0] * direction < 0:
                quad.reverse()
            mesh.add_face(quad, slot, slot == SLOT_BODY)

        for k in range(1, steps + 1):
            for j in range(nbf):
                j2 = (j + 1) % nbf
                pk = in_pocket(k, j)
                if pk is None:
                    emit([rings[k - 1][j], rings[k - 1][j2], rings[k][j2], rings[k][j]], SLOT_BODY)
                    continue
                d = pk["depth"]
                emit([shift(k - 1, j, d), shift(k - 1, j2, d), shift(k, j2, d), shift(k, j, d)], SLOT_DUCT)
                for (nk, nj), (ea, eb) in (
                    ((k - 1, j), ((k - 1, j), (k - 1, j2))),
                    ((k + 1, j), ((k, j), (k, j2))),
                    ((k, (j - 1) % nbf), ((k - 1, j), (k, j))),
                    ((k, j2), ((k - 1, j2), (k, j2))),
                ):
                    if 0 <= nk <= steps and in_pocket(nk, nj) is None or nk < 1 or nk > steps:
                        a_k, a_j = ea
                        b_k, b_j = eb
                        emit([rings[a_k][a_j % nbf], rings[b_k][b_j % nbf], shift(b_k, b_j, d), shift(a_k, a_j, d)], SLOT_DUCT)
    return mesh
