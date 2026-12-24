"""tools/blender/build_vehicle.py

Runs INSIDE Blender (bpy), invoked headlessly via blender-launcher.exe.
Do not run this with a normal Python interpreter — it will fail on
`import bpy`.

Reads a vehicle spec.json (schema: tools/blender/vehicle_spec_schema.md)
and parametrically generates a vehicle mesh, exports it as GLB, and
writes a JSON summary file (contract: docs/phase-0.5-tasks.md,
TASK-05-2, "サマリファイルの契約").

Coordinate convention (fixed by spec, UE5 depends on it):
    +X forward, +Y up, +Z right. Origin at the wheelbase midpoint,
    laterally centred, at ground level (y = 0).

Every vertex in this file is authored in that convention and only
converted to Blender's native Z-up space at the last possible moment
(see `real_to_blender`), so all the shape math below reads in the
project's own coordinate language, not Blender's.

Blender -> glTF axis mapping used by `real_to_blender` was verified
empirically (not assumed — see HANDOFF.md 再導出すると高くつく知見 policy)
by exporting marker empties at Blender (1,0,0)/(0,1,0)/(0,0,1) and
reading back the resulting glTF node translations:

    Blender (1,0,0) -> glTF (1, 0,  0)   => glTF.X =  Blender.X
    Blender (0,1,0) -> glTF (0, 0, -1)   => glTF.Z = -Blender.Y
    Blender (0,0,1) -> glTF (0, 1,  0)   => glTF.Y =  Blender.Z

Solving for the Blender coordinates that make glTF equal our desired
(x_fwd, y_up, z_right):
    Blender.X =  x_fwd
    Blender.Y = -z_right
    Blender.Z =  y_up

This transform's matrix has determinant +1 (a pure rotation, not a
mirror), so face winding authored in the real-world convention survives
unchanged into Blender/glTF space — no winding correction needed.
"""
import json
import math
import sys
import traceback
from copy import deepcopy
from dataclasses import dataclass
from pathlib import Path

import bpy
from mathutils import Vector
from mathutils.geometry import convex_hull_2d, tessellate_polygon
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gt3_body  # noqa: E402
import gt3_fidelity
import gt3_optics  # noqa: E402
import gt3_ridge_rear  # noqa: E402
from gt3_coachwork import DESIGNS, Coachwork  # noqa: E402
from gt3_measured import BODIES, MeasuredCoachwork  # noqa: E402
import gt3_crest  # noqa: E402
import gt3_flare  # noqa: E402
import gt3_ion  # noqa: E402
import gt3_mesa  # noqa: E402

# Real wheelbase (m) of the measured cars whose presentation spec is normalised to 2.75 m.
MEASURED_WHEELBASE = {"mesa": 2.719, "ion": 2.62}
MEASURED_PARTS = {"crest": gt3_crest, "flare": gt3_flare, "mesa": gt3_mesa, "ion": gt3_ion}

# ---------------------------------------------------------------------------
# Argument parsing (everything after "--"; Blender consumes the rest itself)
# ---------------------------------------------------------------------------


def parse_args():
    argv = sys.argv
    if "--" in argv:
        argv = argv[argv.index("--") + 1 :]
    else:
        argv = []
    args = {"spec": None, "out": None, "summary": None, "variant": None}
    i = 0
    while i < len(argv):
        tok = argv[i]
        if tok == "--spec":
            args["spec"] = argv[i + 1]
            i += 2
        elif tok == "--out":
            args["out"] = argv[i + 1]
            i += 2
        elif tok == "--summary":
            args["summary"] = argv[i + 1]
            i += 2
        elif tok == "--variant":
            args["variant"] = argv[i + 1]
            i += 2
        else:
            i += 1
    return args


# ---------------------------------------------------------------------------
# Coordinate helper (see module docstring for derivation)
# ---------------------------------------------------------------------------


def real_to_blender(x_fwd, y_up, z_right):
    return (x_fwd, -z_right, y_up)


# ---------------------------------------------------------------------------
# Spec loading & validation
# ---------------------------------------------------------------------------

REQUIRED_TOP_KEYS = ("schema_version", "name", "class", "dimensions", "mass", "tyre", "visual")
REQUIRED_DIMENSION_KEYS = (
    "length", "width", "height", "wheelbase",
    "track_front", "track_rear", "front_overhang", "rear_overhang",
    "ride_height_front", "ride_height_rear",
)
REQUIRED_TYRE_SIDE_KEYS = ("radius", "width", "rim_diameter_in")
REQUIRED_BODY_PROFILE_KEYS = (
    "nose_height", "roof_height", "roof_start_x", "roof_end_x",
    "cabin_width", "sill_height", "front_splitter_depth", "diffuser_height",
)


class SpecError(ValueError):
    pass


def _require_positive(d, key, path, errors):
    if key not in d:
        errors.append(f"missing key: {path}.{key}")
        return None
    val = d[key]
    if not isinstance(val, (int, float)) or isinstance(val, bool):
        errors.append(f"{path}.{key} must be a number, got {type(val).__name__}")
        return None
    if val <= 0:
        errors.append(f"{path}.{key} must be > 0, got {val}")
    return val


def validate_spec(spec):
    errors = []
    if not isinstance(spec, dict):
        return ["spec.json root must be a JSON object"]

    for key in REQUIRED_TOP_KEYS:
        if key not in spec:
            errors.append(f"missing top-level key: {key}")
    if errors:
        return errors  # can't safely descend further

    dims = spec["dimensions"]
    if not isinstance(dims, dict):
        errors.append("dimensions must be an object")
    else:
        for key in REQUIRED_DIMENSION_KEYS:
            _require_positive(dims, key, "dimensions", errors)

    tyre = spec["tyre"]
    if not isinstance(tyre, dict) or "front" not in tyre or "rear" not in tyre:
        errors.append("tyre must be an object with 'front' and 'rear'")
    else:
        for side in ("front", "rear"):
            side_d = tyre.get(side)
            if not isinstance(side_d, dict):
                errors.append(f"tyre.{side} must be an object")
                continue
            for key in REQUIRED_TYRE_SIDE_KEYS:
                _require_positive(side_d, key, f"tyre.{side}", errors)

    visual = spec["visual"]
    if not isinstance(visual, dict) or "body_profile" not in visual:
        errors.append("visual.body_profile is required")
    else:
        bp = visual["body_profile"]
        if not isinstance(bp, dict):
            errors.append("visual.body_profile must be an object")
        else:
            for key in REQUIRED_BODY_PROFILE_KEYS:
                if key not in bp:
                    errors.append(f"missing key: visual.body_profile.{key}")
                elif not isinstance(bp[key], (int, float)) or isinstance(bp[key], bool):
                    errors.append(f"visual.body_profile.{key} must be a number")

    return errors


def load_spec(path):
    with open(path, "r", encoding="utf-8") as f:
        raw = f.read()
    try:
        spec = json.loads(raw)
    except json.JSONDecodeError as e:
        raise SpecError(f"invalid JSON: {e}") from e
    errors = validate_spec(spec)
    if errors:
        raise SpecError("; ".join(errors))
    return spec


# ---------------------------------------------------------------------------
# Generic geometry helpers (all authored in the real-world x_fwd/y_up/z_right
# convention; converted to Blender space only when appended to `verts`)
# ---------------------------------------------------------------------------


def superellipse_profile(n, half_width, y_bottom, y_top, bulge=2.6):
    """Closed rounded cross-section in the (z_right, y_up) plane.

    A superellipse ("squircle") is used instead of a hand-placed polygon
    so the whole profile is a pure function of the two extents that come
    from the spec (half_width, y range) plus a fixed shape exponent that
    is an implementation style choice, not a spec value.
    """
    y_mid = (y_top + y_bottom) / 2.0
    y_half = (y_top - y_bottom) / 2.0
    pts = []
    for i in range(n):
        theta = 2.0 * math.pi * i / n
        c = math.cos(theta)
        s = math.sin(theta)
        ze = math.copysign(abs(c) ** (2.0 / bulge), c) * half_width
        ye = math.copysign(abs(s) ** (2.0 / bulge), s) * y_half
        pts.append((ze, y_mid + ye))
    return pts


def build_loft(x_stations, n_segments, bulge=2.6):
    """Loft a superellipse cross-section along X through a list of stations.

    Each station is a dict with keys x, half_width, y_bottom, y_top.
    Returns (verts_blender, faces) ready for mesh.from_pydata.
    """
    verts = []
    faces = []
    ring_starts = []
    for st in x_stations:
        ring_starts.append(len(verts))
        profile = superellipse_profile(n_segments, st["half_width"], st["y_bottom"], st["y_top"], bulge)
        for z, y in profile:
            verts.append(real_to_blender(st["x"], y, z))
    n_rings = len(x_stations)
    for r in range(n_rings - 1):
        b0 = ring_starts[r]
        b1 = ring_starts[r + 1]
        for k in range(n_segments):
            k2 = (k + 1) % n_segments
            faces.append((b0 + k, b0 + k2, b1 + k2, b1 + k))
    first = ring_starts[0]
    faces.append(tuple(first + i for i in range(n_segments)))
    last = ring_starts[-1]
    faces.append(tuple(last + i for i in range(n_segments - 1, -1, -1)))
    return verts, faces


def interpolate_stations(key_stations, subdiv):
    """Linearly interpolate numeric fields between consecutive key stations."""
    fields = ("x", "half_width", "y_bottom", "y_top")
    stations = []
    for i in range(len(key_stations) - 1):
        a = key_stations[i]
        b = key_stations[i + 1]
        for s in range(subdiv):
            t = s / float(subdiv)
            stations.append({f: a[f] + (b[f] - a[f]) * t for f in fields})
    stations.append(dict(key_stations[-1]))
    return stations


def field_at_x(key_stations, x, field):
    """Linearly interpolate a station field at an arbitrary x (clamped to range)."""
    xs = [st["x"] for st in key_stations]
    # key_stations run from tail (most negative x) to nose (most positive x)
    if x <= xs[0]:
        return key_stations[0][field]
    if x >= xs[-1]:
        return key_stations[-1][field]
    for i in range(len(xs) - 1):
        if xs[i] <= x <= xs[i + 1]:
            t = (x - xs[i]) / (xs[i + 1] - xs[i])
            a = key_stations[i][field]
            b = key_stations[i + 1][field]
            return a + (b - a) * t
    return key_stations[-1][field]


def build_revolve(rings_local, n_segments, center, caps=True):
    """Surface of revolution around the Z (lateral) axis through `center`.

    rings_local: ordered list of (radius, z_offset) pairs.
    center: (x_fwd, y_up, z_right) of the hub in real-world coordinates.
    caps: add flat n-gon caps at the first/last ring if their radius is
        non-zero. Set to False when the ring list already forms a closed
        loop on its own (e.g. an annular washer that returns to its
        starting radius/offset), otherwise a redundant, overlapping cap
        face would be created on top of the real geometry.
    """
    cx, cy, cz = center
    verts = []
    faces = []
    ring_starts = []
    for r, dz in rings_local:
        ring_starts.append(len(verts))
        for i in range(n_segments):
            theta = 2.0 * math.pi * i / n_segments
            x = cx + r * math.cos(theta)
            y = cy + r * math.sin(theta)
            z = cz + dz
            verts.append(real_to_blender(x, y, z))
    n_rings = len(rings_local)
    for ridx in range(n_rings - 1):
        b0 = ring_starts[ridx]
        b1 = ring_starts[ridx + 1]
        for k in range(n_segments):
            k2 = (k + 1) % n_segments
            faces.append((b0 + k, b0 + k2, b1 + k2, b1 + k))
    if caps:
        if rings_local[0][0] > 1e-6:
            first = ring_starts[0]
            faces.append(tuple(first + i for i in range(n_segments)))
        if rings_local[-1][0] > 1e-6:
            last = ring_starts[-1]
            faces.append(tuple(last + i for i in range(n_segments - 1, -1, -1)))
    return verts, faces


def build_box(center, size_x, size_y, size_z, angle_z=0.0):
    """Axis-aligned box (optionally pitched about the lateral/Z axis).

    center, sizes in the real-world x_fwd/y_up/z_right convention.
    angle_z: rotation about the lateral (Z) axis, i.e. pitch (radians) —
    used for the rear wing's angle of attack.
    """
    cx, cy, cz = center
    hx, hy, hz = size_x / 2.0, size_y / 2.0, size_z / 2.0
    local_corners = [
        (-hx, -hy, -hz), (hx, -hy, -hz), (hx, hy, -hz), (-hx, hy, -hz),
        (-hx, -hy, hz), (hx, -hy, hz), (hx, hy, hz), (-hx, hy, hz),
    ]
    cos_a = math.cos(angle_z)
    sin_a = math.sin(angle_z)
    verts = []
    for lx, ly, lz in local_corners:
        rx = lx * cos_a - ly * sin_a
        ry = lx * sin_a + ly * cos_a
        verts.append(real_to_blender(cx + rx, cy + ry, cz + lz))
    faces = [
        (0, 1, 2, 3),  # -z
        (4, 7, 6, 5),  # +z
        (0, 4, 5, 1),  # -y
        (3, 2, 6, 7),  # +y
        (0, 3, 7, 4),  # -x
        (1, 5, 6, 2),  # +x
    ]
    return verts, faces


def build_airfoil(center, chord, thickness_ratio, camber, span, aoa, samples=14):
    """Cambered wing section extruded along the lateral axis.

    Inverted camber (bowed downward) for a downforce wing; trailing edge raised
    by ``aoa`` radians. center/sizes use the real-world x_fwd/y_up/z_right frame.
    """
    cx, cy, cz = center
    upper = []
    lower = []
    for i in range(samples + 1):
        t = i / samples
        x = 0.5 * (1.0 - math.cos(math.pi * t))  # cosine spacing: dense at the edges
        half = 5.0 * thickness_ratio * (0.2969 * math.sqrt(x) - 0.1260 * x - 0.3516 * x ** 2
                                        + 0.2843 * x ** 3 - 0.1036 * x ** 4)
        mean = -camber * 4.0 * x * (1.0 - x)
        upper.append((x, mean + half))
        lower.append((x, mean - half))
    outline = upper + list(reversed(lower[1:-1]))
    cos_a, sin_a = math.cos(aoa), math.sin(aoa)

    def place(point, z):
        lx = (0.5 - point[0]) * chord  # leading edge forward
        ly = point[1] * chord
        rx = lx * cos_a + ly * sin_a   # trailing edge (negative lx) rotates up
        ry = -lx * sin_a + ly * cos_a
        return real_to_blender(cx + rx, cy + ry, cz + z)

    count = len(outline)
    verts = [place(point, -span / 2.0) for point in outline] + [place(point, span / 2.0) for point in outline]
    faces = [(i, (i + 1) % count, count + (i + 1) % count, count + i) for i in range(count)]
    faces.append(tuple(range(count - 1, -1, -1)))
    faces.append(tuple(count + i for i in range(count)))
    return verts, faces


def build_spoke(center, theta, r_in, r_out, widths, thicknesses, z_in, z_out, sweep, stations=5):
    """Tapered, swept wheel spoke running from r_in to r_out.

    center is the hub (x_fwd, y_up, z_right). The spoke starts at angle theta and sweeps by
    ``sweep`` radians toward r_out; width/thickness taper linearly from the hub to the rim and
    the section moves laterally from z_in (hub) to z_out (rim), giving a dished face.
    """
    cx, cy, cz = center
    verts = []
    for k in range(stations):
        t = k / (stations - 1)
        r = r_in + (r_out - r_in) * t
        ang = theta + sweep * t
        half_w = (widths[0] + (widths[1] - widths[0]) * t) / 2.0
        half_t = (thicknesses[0] + (thicknesses[1] - thicknesses[0]) * t) / 2.0
        zc = z_in + (z_out - z_in) * t
        ux, uy = math.cos(ang), math.sin(ang)
        vx, vy = -uy, ux
        for sw, sz in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            verts.append(real_to_blender(cx + r * ux + sw * half_w * vx,
                                         cy + r * uy + sw * half_w * vy,
                                         cz + zc + sz * half_t))
    faces = []
    for k in range(stations - 1):
        a, b = 4 * k, 4 * (k + 1)
        for i in range(4):
            j = (i + 1) % 4
            faces.append((a + i, a + j, b + j, b + i))
    faces.append((3, 2, 1, 0))
    last = 4 * (stations - 1)
    faces.append((last, last + 1, last + 2, last + 3))
    return verts, faces


def fork_spoke(center, theta, root, branch, tip, z_root, z_tip, width, flare):
    """One continuous forged web, instead of three overlapping boxes."""
    cx,cy,cz=center
    c,t=math.cos(theta),math.sin(theta)
    spread=tip*flare
    w=width*.5
    outline=[(root,-.020),(branch-.012,-.015),(branch+.024,-.018),
             (tip-.003,-spread-w),(tip,-spread+w),(branch+.030,-.008),
             (branch+.023,0.),(branch+.030,.008),(tip,spread-w),
             (tip-.003,spread+w),(branch+.024,.018),(branch-.012,.015),
             (root,.020)]
    # Each cross-section has a distinct shoulder rather than a hard slab edge.
    n=len(outline)
    verts=[]
    for shrink,wall in ((.94,-.009),(1.,-.006),(1.,.007),(.94,.010)):
        for r,d in outline:
            a=(r-root)/(tip-root)
            h=z_root+(z_tip-z_root)*a**1.14
            verts.append(real_to_blender(cx+r*c-d*shrink*t,cy+r*t+d*shrink*c,cz+h+wall))
    faces=[tuple(reversed(range(n)))]
    faces.extend((j*n+i,j*n+(i+1)%n,(j+1)*n+(i+1)%n,(j+1)*n+i)
                 for j in range(3) for i in range(n))
    faces.append(tuple(range(3*n,4*n)))
    return verts,faces


def exhaust_aperture(center, radii, extension=0.0, skew=0.0):
    """Convex contour in the tangent plane. Extension creates a true capsule."""
    a,b=center
    ra,rb=radii
    contour=[]
    for half in range(2):
        for i in range(21):
            phi=-math.pi*.5+half*math.pi+i*math.pi/20
            k=rb*math.sin(phi)
            contour.append((a+ra*math.cos(phi)+(1-2*half)*extension+skew*k,b+k))
    if not extension:
        contour=contour[:20]+contour[21:-1]
    return contour


def cut_shell_aperture(mesh, outline, axis, side, centre, fill_slot=None, finish=None, skin_only=False, roll=None):
    """Clip the actual bumper/fender skin, rather than placing black stickers.

    axis is the face normal (x on either fascia, z on the flank, y on the hood);
    clip in its two-dimensional tangent plane while retaining the source winding.
    skin_only: ignore the dark flanges folded under the paint when tracing the rim;
    their points would interleave with the paint's and stretch the roll across the hole.
    roll: (inset, drop) fractions of the rolled edge, for openings too small for the full one.
    """
    tangent=2 if axis==0 else 0
    second=2 if axis==1 else 1
    alo,blo=(min(pt[k] for pt in outline) for k in (0,1))
    ahi,bhi=(max(pt[k] for pt in outline) for k in (0,1))
    # Generate only triangles and reuse cut vertices by exact sub-mm position.
    # An entire source face is triangulated before clipping so the fragments
    # inherit the same plane, including concave or nonplanar source quads.
    old_faces,mesh.faces=mesh.faces,[]
    def key(q):
        return tuple(round(x*200000.) for x in q)
    joints={}
    for i,q in enumerate(mesh.verts):
        if (alo-.1<=q[tangent]<=ahi+.1 and blo-.1<=q[second]<=bhi+.1 and
            q[axis]*side>=centre*side-.18):
            joints.setdefault(key(q),i)
    def weld(q):
        k=key(q)
        if k not in joints:
            joints[k]=mesh.add_vertex(q)
        return joints[k]
    def fragment(surface, slot, smooth, facing):
        clean=[]
        for point in surface:
            if not clean or key(point)!=key(clean[-1]):
                clean.append(point)
        if len(clean)>1 and key(clean[0])==key(clean[-1]):
            clean.pop()
        if len(clean)<3:
            return
        for k in range(1,len(clean)-1):
            vv=[clean[0],clean[k],clean[k+1]]
            n=(Vector(vv[1])-Vector(vv[0])).cross(Vector(vv[2])-Vector(vv[0]))
            if n.length_squared<=1.e-16:
                continue
            ids=tuple(weld(v) for v in vv)
            if len(set(ids))<3:
                continue
            # Maintain the winding of the pre-cut body face, not a
            # separately inferred normal on a narrow fragment.
            if n.dot(facing)<0:
                ids=tuple(reversed(ids))
            mesh.add_face(ids,slot,smooth)

    boundary={}
    segments=[]
    for i,((a,b),(c,d)) in enumerate(zip(outline,outline[1:]+outline[:1])):
        dx,dy=c-a,d-b
        if dx*dx+dy*dy>1e-15:segments.append((i,a,b,dx,dy,dx*dx+dy*dy))

    def retain_edge(poly,slot):
        for q in poly:
            x,y=q[tangent],q[second]
            for k,a,b,dx,dy,ll in segments:
                dot=((x-a)*dx+(y-b)*dy)/ll
                if not -1e-6<=dot<=1.000001 or abs(dx*(y-b)-dy*(x-a))>1e-8:
                    continue
                t=(k+max(0.0,min(1.0,dot)))%len(outline)
                tang_key=round(t*1e6)
                old=boundary.get(tang_key)
                if old is None or q[axis]*side>old[1][axis]*side:
                    boundary[tang_key]=(t,q,slot)
                break

    for idx,slot,smooth in old_faces:
        p=[mesh.verts[i] for i in idx]
        if ((slot==gt3_body.SLOT_DUCT and axis!=1) or
            min(q[axis]*side for q in p)<centre*side-.13 or
            max(q[tangent] for q in p)<alo or min(q[tangent] for q in p)>ahi or
            max(q[second] for q in p)<blo or min(q[second] for q in p)>bhi):
            mesh.add_face(idx,slot,smooth)
            continue
        facing=(Vector(p[1])-Vector(p[0])).cross(Vector(p[2])-Vector(p[0]))
        for tri in tessellate_polygon([[Vector(q) for q in p]]):
            surface=[p[q] if isinstance(q,int) else tuple(q) for q in tri]
            for (a,b),(c,d) in zip(outline,outline[1:]+outline[:1]):
                def signed(q):
                    return (c-a)*(q[second]-b)-(d-b)*(q[tangent]-a)
                left,right=[],[]
                for q0,q1 in zip(surface,surface[1:]+surface[:1]):
                    d0,d1=signed(q0),signed(q1)
                    (left if d0>=-1e-10 else right).append(q0)
                    if (d0>=-1e-10)!=(d1>=-1e-10) and abs(d0-d1)>1e-12:
                        f=max(0.,min(1.,d0/(d0-d1)))
                        point=tuple(x+f*(y-x) for x,y in zip(q0,q1))
                        left.append(point)
                        right.append(point)
                if len(right)>=3:
                    fragment(right,slot,smooth,facing)
                surface=left
                if len(surface)<3:
                    break
            if len(surface)>=3:
                if fill_slot is not None:
                    fragment(surface,fill_slot,smooth,facing)
                if finish is not None and not (skin_only and slot==gt3_body.SLOT_DUCT):
                    retain_edge(surface,slot)

    if finish is not None:
        scale, depth, dark_slot=finish
        ordered=sorted(boundary.values())
        if len(ordered)<len(outline)//2:
            raise ValueError(f"Insufficient body intersection points for port: {axis,side,centre,len(ordered)}")
        # All upper vertices are the intersections of the actual painted
        # triangles with the clipping contour. No surface is placed on top
        # of that paint. Carry them into a multi-ring quarter roll, then
        # into the first gasket/return ring.
        mx=sum(q[0] for q in outline)/len(outline)
        my=sum(q[1] for q in outline)/len(outline)
        layers=[[weld(q) for _,q,_ in ordered]]
        for amount, vertical in roll or ((.09,.018),(.23,.055),(.41,.128),
                                         (.59,.236),(.77,.405),(.89,.666),(1.,1.)):
            ring=[]
            for _,q,_ in ordered:
                z=list(q)
                z[tangent]=mx+(q[tangent]-mx)*(1.0-(1.0-scale)*amount)
                z[second]=my+(q[second]-my)*(1.0-(1.0-scale)*amount)
                z[axis]-=side*depth*vertical
                ring.append(mesh.add_vertex(tuple(z)))
            layers.append(ring)
        for j in range(len(layers)-1):
            for i,(_,q,paint_slot) in enumerate(ordered):
                k=(i+1)%len(ordered)
                quad=(layers[j][i],layers[j][k],layers[j+1][k],layers[j+1][i])
                v=[Vector(mesh.verts[i0]) for i0 in quad]
                n=(v[1]-v[0]).cross(v[2]-v[0])
                aim=[0.0]*3
                aim[axis]=side*(1. if j<2 else .15)
                aim[tangent]=mx-q[tangent]
                aim[second]=my-q[second]
                if n.dot(Vector(aim))<0.:quad=tuple(reversed(quad))
                slot=(paint_slot if paint_slot in (0,1,3) else 0) if j<(1 if roll else 3) else dark_slot
                mesh.add_face(quad,slot,True)
        return len(ordered)
    return 0


def build_plate(outline, z, thickness):
    """Flat plate: an (x_fwd, y_up) outline extruded thickness along the lateral axis at z."""
    n = len(outline)
    verts = [real_to_blender(x, y, z - thickness / 2.0) for x, y in outline]
    verts += [real_to_blender(x, y, z + thickness / 2.0) for x, y in outline]
    faces = [tuple(range(n - 1, -1, -1)), tuple(n + i for i in range(n))]
    faces += [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    return verts, faces


def ridge_wing():
    """M4 GT3 EVO main plane in metres, lofted from the side and rear photographs."""
    n, half = 16, .909
    verts, faces = [], []
    stations = [half*(k/14.-1.) for k in range(29)]
    for z in stations:
        t = min(1.,max(0.,(abs(z)-.36)/.40))
        lead = 1.262-.036*t*t*(3.-2.*t)
        for i in range(2*n):
            c = .5*(1.-math.cos(math.pi*(i if i<=n else 2*n-i)/n))
            thick = 5.*.105*.46*(.2969*math.sqrt(c)-.126*c-.3516*c*c+.2843*c**3-.1036*c**4)
            mean = lead+(1.312-lead)*c-.030*4.*c*(1.-c)
            verts.append(real_to_blender(-2.170-.458*c, mean+(thick if i<=n else -thick), z))
    for k in range(28):
        for i in range(2*n):
            j = (i+1)%(2*n)
            faces.append((k*2*n+i,(k+1)*2*n+i,(k+1)*2*n+j,k*2*n+j))
    faces.extend((tuple(range(2*n)),tuple(reversed(range(56*n,58*n)))))
    return verts, faces


def recalc_outward_normals(mesh):
    import bmesh

    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()


_materials_cache = {}


def get_or_create_material(name, base_color=(0.6, 0.6, 0.6, 1.0)):
    if name in _materials_cache:
        return _materials_cache[name]
    mat = bpy.data.materials.new(name=name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    if bsdf is not None:
        bsdf.inputs["Base Color"].default_value = base_color
    _materials_cache[name] = mat
    return mat


def make_object(name, verts, faces, material_name, base_color=(0.6, 0.6, 0.6, 1.0)):
    mesh = bpy.data.meshes.new(name + "_mesh")
    mesh.from_pydata(verts, [], faces)
    mesh.validate(clean_customdata=False)
    mesh.update()
    recalc_outward_normals(mesh)
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    mat = get_or_create_material(material_name, base_color)
    obj.data.materials.append(mat)
    return obj


def merge_parts_data(parts):
    verts = []
    faces = []
    for pverts, pfaces in parts:
        base = len(verts)
        verts.extend(pverts)
        faces.extend(tuple(idx + base for idx in f) for f in pfaces)
    return verts, faces


def merge_parts(name, parts, material_name, base_color=(0.6, 0.6, 0.6, 1.0)):
    """Combine several (verts, faces) part-lists into a single object."""
    verts = []
    faces = []
    for pverts, pfaces in parts:
        base = len(verts)
        verts.extend(pverts)
        for f in pfaces:
            faces.append(tuple(idx + base for idx in f))
    return make_object(name, verts, faces, material_name, base_color)


# ---------------------------------------------------------------------------
# Resolution constants (implementation style, not spec values). Tuned so the
# whole-vehicle triangle count lands within the 60,000-150,000 budget from
# docs/phase-0.5-tasks.md Acceptance Criteria #5 / PROJECT.md §6.
# ---------------------------------------------------------------------------

BODY_SEGMENTS = 64
BODY_KEY_SUBDIV = 90
GLASS_SEGMENTS = 28
GLASS_KEY_SUBDIV = 40
TYRE_SEGMENTS = 48
TYRE_RINGS = 16
RIM_SEGMENTS = 40
RIM_BARREL_RINGS = 3
HUB_SEGMENTS = 28
SPOKE_LENGTH_SEGMENTS = 3
DISC_SEGMENTS = 40
DISC_VANE_LENGTH_SEGMENTS = 2


# ---------------------------------------------------------------------------
# Vehicle assembly
# ---------------------------------------------------------------------------


@dataclass(frozen=True)
class GridStyle:
    roof_front: float
    roof_rear: float
    cowl: float
    backlight: float
    hood_height: float
    tail_height: float
    tail_width: float
    nose_width: float
    nose_sweep: float
    shoulder_height: float
    wing_span: float
    wing_rise: float
    paint: tuple
    accent: tuple


GRID_VARIANTS = {
    # Long-hood coupe, cab-forward wedge, and short-nose fastback.
    "crest": GridStyle(0.02, -0.65, 0.57, -1.23, 1.12, 1.03, 0.442, 0.428, 0.18, 0.089,
                       1.64, 0.32, (0.018, 0.11, 0.48), (0.96, 0.57, 0.035)),
    "flare": GridStyle(0.46, -0.37, 1.05, -1.13, 0.88, 1.02, 0.456, 0.437, 0.20, 0.151,
                       1.83, 0.27, (0.56, 0.025, 0.045), (0.92, 0.88, 0.74)),
    "ridge": GridStyle(0.33, -0.42, 0.89, -1.51, 1.195, 0.99, 0.436, 0.431, 0.204, 0.130,
                       1.74, 0.37, (0.025, 0.37, 0.24), (0.78, 0.93, 0.20)),
}


GRID_VARIANTS.update({
    "mesa": GridStyle(.14, -.80, .53, -1.51, 1.02, 1.05, .477, .457, .068, .082,
                      1.84, .337, (.77,.14,.020), (.105,.108,.127)),
    "ion": GridStyle(.57, -.17, 1.091, -1.245, .89, .91, .465, .462, .235, .101,
                     1.90, .337, (.52,.65,.018), (.073,.079,.088)),
})
GRID_ARCHETYPE = {"mesa": "crest", "ion": "flare"}


def set_surface(material, roughness, metallic=0.0, coat=0.0):
    shader = material.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metallic
    shader.inputs["Coat Weight"].default_value = coat


def rounded_loop(poly, radius=.23):
    """Short quadratic fillets replacing the corner of a convex outline."""
    out=[]
    for i,b in enumerate(poly):
        a,c=poly[i-1],poly[(i+1)%len(poly)]
        p=tuple(v+(u-v)*radius for u,v in zip(a,b))
        q=tuple(v+(u-v)*radius for u,v in zip(c,b))
        for j in range(5):
            t=j*.25
            out.append(tuple((1-t)**2*x+2*t*(1-t)*y+t*t*z for x,y,z in zip(p,b,q)))
    return out


# Normalized bumper face coordinates (cross-car u, vertical v). Not scanned CAD.
FRONT_GRILLES = {
    "crest": [(-.528,.096),(.528,.096),(.604,.123),(.650,.199),(.662,.307),
              (.598,.602),(.494,.807),(.331,.885),(0.,.903),(-.331,.885),
              (-.494,.807),(-.598,.602),(-.662,.307),(-.650,.199),(-.604,.123)],
    "mesa": rounded_loop([(-.47,.468),(.47,.468),(.527,.510),(.575,.674),(.540,.750),
             (-.540,.750),(-.575,.674),(-.527,.510)],.28),
    "flare": rounded_loop([(-.509,.102),(.509,.102),(.525,.211),(.490,.463),(.393,.586),
                             (-.393,.586),(-.490,.463),(-.525,.211)],.22),
    "ion": rounded_loop([(-.528,.115),(.528,.115),(.561,.201),(.474,.576),(-.474,.576),(-.561,.201)],.15),
    "ridge": [(.018,.216),(.057,.087),(.124,.058),(.319,.063),(.405,.186),(.468,.388),(.468,.688),
              (.428,.853),(.35,.957),(.137,.966),(.046,.898),(.018,.79)],
}

# Mustang's bell-shaped undergrille widens at the splitter but rises to a
# single rounded brow. Keep a painted rib to each independent brake inlet.
MESA_LOWER_GRILLE = rounded_loop([(-.571,.070),(.571,.070),(.571,.195),(.469,.455),
                                  (-.469,.455),(-.571,.195)],.22)
FRONT_BRAKE_DUCTS = {
    "crest": [(.704,.253),(.873,.229),(.928,.324),(.894,.504),(.755,.560),(.668,.476)],
    "mesa": rounded_loop([(.586,.205),(.846,.168),(.938,.292),(.887,.475),(.652,.439)],.22),
    "flare": [(.546,.233),(.854,.201),(.943,.314),(.904,.430),(.620,.467)],
    "ion": [(.580,.149),(.873,.123),(.961,.307),(.902,.521),(.640,.573)],
    "ridge": [(.500,.096),(.777,.068),(.843,.141),(.802,.290),(.727,.380),(.582,.368)],
}
# Cross-car position (fraction of tail half-width), vertical position
# (fraction of the local fascia height). Traced as families of shapes from
# rear images, not a single generic bumper decal shared by five shells.
REAR_BODY = {
    # corner retreat, lower tuck, mid crown, upper haunch, diffuser edge
    "crest": (.207,.124,.038,.034,.175),
    "flare": (.237,.166,.056,.054,.192),
    "ridge": (.143,.116,.041,.037,.225),
    "mesa":  (.112,.153,.036,.032,.235),
    "ion":   (.179,.203,.044,.051,.214),
}
REAR_MOUTH = {
    "crest": rounded_loop([(-.84,.062),(.84,.062),(.764,.273),(.62,.333),(-.62,.333),(-.764,.273)],.18),
    "flare": rounded_loop([(-.887,.055),(.887,.055),(.784,.32),(.633,.412),(-.633,.412),(-.784,.32)],.17),
    "ridge": rounded_loop([(-.83,.063),(.83,.063),(.798,.400),(.665,.489),(-.665,.489),(-.798,.400)],.16),
    "mesa":  rounded_loop([(-.884,.064),(.884,.064),(.811,.368),(.66,.466),(-.66,.466),(-.811,.368)],.14),
    "ion":   rounded_loop([(-.887,.039),(.887,.039),(.73,.385),(.492,.602),(-.492,.602),(-.73,.385)],.10),
}
REAR_END_VENTS = {
    "crest": rounded_loop([(.77,.365),(.916,.277),(.947,.462),(.897,.686),(.795,.605)],.22),
    "ridge": rounded_loop([(.820,.375),(.947,.289),(.945,.558),(.871,.692),(.830,.635)],.20),
    "mesa":  rounded_loop([(.838,.385),(.94,.302),(.95,.522),(.886,.594),(.843,.559)],.19),
}


# Recolour the actual polished bumper triangles, not a hovering sheet.
REAR_TRIM = {
    "mesa": rounded_loop([(-.906,.744),(.906,.744),(.914,.957),(-.914,.957)],.15),
    "ion": rounded_loop([(-.80,.613),(.80,.613),(.895,.750),(.792,.842),(-.792,.842),(-.895,.750)],.14),
    "ridge": rounded_loop([(-.426,.550),(.426,.550),(.489,.652),(.411,.738),(-.411,.738),(-.489,.652)],.16),
    "flare": rounded_loop([(-.86,.867),(.86,.867),(.86,.938),(-.86,.938)],.17),
}
REAR_DARK_SLOT = 3


# Openings of the M4 GT3 EVO, read off the front and rear photographs
# (docs/car-references/gt3/measurements/ridge/lines.csv). Lateral and vertical
# millimetres in the plane of either fascia, converted to skin coordinates.
RIDGE_FRONT = {
    "grille": [(24,299),(30,191),(50,153),(78,140),(218,144),(261,166),(325,270),(345,346),
               (353,454),(346,497),(332,540),(310,583),(278,592),(126,594),(88,589),(51,559),(28,515),(23,407)],
    "brake": [(362,118),(528,118),(585,190),(585,200),(564,303),(392,301),(364,235)],
    "fog": [(918,250),(914,343),(910,390),(906,425),(890,441),(862,452),(690,445),(657,415),
            (632,382),(646,369),(817,350),(845,332),(864,299),(876,235)],
    "apron": [(-360,95),(360,95),(345,128),(-345,128)],
    "ribs": [(316,405),(530,545)],
}
# Bonnet outlet, forward / lateral metres on the skin.
RIDGE_BONNET = [(1.05,.385),(1.09,.290),(1.835,.180),(1.853,.200),(1.850,.370),(1.838,.490),
                (1.800,.570),(1.753,.640),(1.700,.668),(1.640,.672),(1.460,.668)]

# Bare carbon below the painted flank: sill and the quarter ahead of the rear
# wheel (forward / vertical metres, convex pieces).
RIDGE_CARBON = ([(-1.12,.02),(.80,.02),(.80,.190),(.24,.220),(-.54,.275),(-1.12,.290)],
                [(-1.12,.291),(-.560,.277),(-.818,.331),(-.916,.493),(-1.12,.512)])


# The lower rear built for the body, for the parts that line its openings.
RIDGE_LOWER_REAR = {}


def ridge_openings(coach):
    """Seat the photographed outlines on this body; other designs keep theirs."""
    def seat(end, points):
        return [coach.locate(end,*p) for p in points]
    FRONT_GRILLES["ridge"] = seat(coach.nose,rounded_loop(RIDGE_FRONT["grille"],.30)[::2])
    FRONT_BRAKE_DUCTS["ridge"] = seat(coach.nose,RIDGE_FRONT["brake"])
    SIDE_SCOOPS["ridge"] = [(-.806,.350),(-.830,.362),(-.868,.457),(-.929,.612),(-.920,.632),(-.856,.632)][::-1]



def coachwork(exterior, spec):
    """The skin of a GT3 car: fitted to its photographs where those exist."""
    kind = MeasuredCoachwork if spec["name"] in BODIES else Coachwork
    return kind(DESIGNS[exterior], spec)


def gt3_top_ducts(exterior, nose, cowl, width):
    """Physical outlines in the forward/lateral plane, independent of skin UVs."""
    features=[]
    def loop(x, z, length, halfwidth):
        return [(x-length*.50,z-halfwidth*.70),(x-length*.36,z-halfwidth),
                (x+length*.42,z-halfwidth*.84),(x+length*.50,z-halfwidth*.55),
                (x+length*.50,z+halfwidth*.55),(x+length*.42,z+halfwidth*.84),
                (x-length*.36,z+halfwidth),(x-length*.50,z+halfwidth*.70)]
    span=nose-cowl
    if exterior=="ridge" and SIDE_SCOOPS.get("ridge"):
        # One large raked outlet each side and the slats on the fender crown.
        for sign in (-1,1):
            outline=[(x,sign*z) for x,z in RIDGE_BONNET]
            features.append(("bonnet_extractors",outline if sign>0 else outline[::-1],.078))
            for k in range(13):
                x,z=1.206+.03875*k,.845-.00375*k
                xo,zo=1.167+.0405*k,.948-.00233*k
                slot=[(x-.007,sign*z),(x+.007,sign*z),(xo+.007,sign*zo),(xo-.007,sign*zo)]
                features.append(("fender_vents",slot if sign>0 else slot[::-1],.039))
        return features
    if exterior=="crest":
        # The AMG has two long fore/aft bands flanking a painted bonnet crown.
        for sign in (-1,1):
            features.append(("bonnet_extractors",loop(nose-span*.55,sign*width*.124,span*.42,width*.040),.067))
    elif exterior=="flare":
        features.append(("bonnet_extractors",loop(nose-span*.69,0.,span*.34,width*.187),.081))
    elif exterior=="ion":
        # Twin divergent channels beside a structural spine. The backs flare
        # outwards; the front wall angles in towards the long wedge nose.
        for side in (-1,1):
            outline=[(nose-span*t,side*width*u) for t,u in
                     ((.84,.039),(.82,.022),(.48,.046),(.41,.062),
                      (.425,.100),(.745,.184),(.81,.173))]
            if side < 0:
                outline.reverse()
            features.append(("bonnet_extractors",outline,.085))
    else:
        for sign in (-1,1):
            features.append(("bonnet_extractors",loop(nose-span*.62,sign*width*(.191 if exterior=="mesa" else .149),
                       span*(.36 if exterior=="mesa" else .285),width*(.065 if exterior=="mesa" else .062)),.078))
    for sign in (-1,1):
        count={"flare":4, "ridge":6}.get(exterior,3)
        for k in range(count):
            pitch=.050 if exterior in ("flare","ridge") else .060
            features.append(("fender_vents",loop(nose-.69-pitch*k,sign*width*(.345 if exterior=="flare" else .335),
                         .028 if exterior=="flare" else .033,width*(.057 if exterior=="flare" else .044)),.039))
    return features


def legacy_surface(spec, variant, exterior, style, front, rear, nose, tail, width,
                   roof, hood, rear_deck, front_belt, half_width, front_radius, rear_radius):
    crest = variant == "crest"
    # Outside shoulders stay above the circular arch. Keep the hood high
    # on the long-hood coupe and let it drop into the two shorter noses.
    front_shoulder = 2 * front_radius + style.shoulder_height
    rear_shoulder = max(rear_deck + 0.038, 2 * rear_radius + 0.103)
    # A touring coupe carries a tall radiator support under a near-level
    # bonnet. Do not reuse the low, swept wedge of the mid-engine car.
    nose_top = hood * {"crest": .79, "flare": .70, "ridge": .835}[variant]
    tail_top = rear_deck * {"crest":.852,"flare":.892,"ridge":.907,"mesa":.900,"ion":.867}[exterior]
    camber, tuck, push, haunch_rise, outlet_z = REAR_BODY[exterior]
    keys = [
        (tail, width * style.tail_width, outlet_z-.028, tail_top, tail_top + {"crest":.024,"flare":.034,"ridge":.019,"mesa":.013,"ion":.034}[exterior]),
        (tail+(rear-rear_radius-tail)*.41, width * (style.tail_width*.49+.492*.51), .133,
          tail_top*.37+rear_deck*.63,tail_top*.34+rear_shoulder*.66),
        (rear - rear_radius, width * 0.491, 0.13, rear_deck * 0.98, rear_shoulder - 0.015),
        (rear, half_width, 0.12, rear_deck, rear_shoulder),
        (rear + rear_radius, width * 0.479, 0.12, rear_deck * 0.98, rear_shoulder - 0.031),
        (rear * 0.39, width * 0.426, 0.12, rear_deck * 0.88, rear_deck * 0.88),
        (front * 0.42, width * 0.424, 0.11, max(hood, rear_deck * 0.80), rear_deck * 0.86),
        (front - front_radius, width * 0.474, 0.12, max(hood, rear_deck * 0.84), front_shoulder - 0.033),
        (front, half_width, 0.12, hood, front_shoulder),
        (front + front_radius, width * 0.480, 0.12, hood * 0.94, front_shoulder - 0.075),
        (nose, width * style.nose_width, 0.11, nose_top, nose_top + 0.022),
    ]
    stations = [dict(zip(("x", "half_width", "y_bottom", "y_top", "shoulder"), row)) for row in keys]

    fields=("half_width", "y_bottom", "y_top", "shoulder")
    sect_data=[(v["x"],tuple(v[k] for k in fields)) for v in stations]
    def sec_slope(left, mid, right):
        # Shape preserving PCHIP: no undercut of wheel clearance or flat
        # shoulders from overshoot across a changing wheel-arch slope.
        x0,a=left; x1,b=mid; x2,c=right
        h0,h1=x1-x0,x2-x1
        result=[]
        for i in range(4):
            m0,m1=(b[i]-a[i])/h0,(c[i]-b[i])/h1
            result.append((3*(h0+h1))/((2*h1+h0)/m0+(h1+2*h0)/m1) if m0*m1>0 else 0.)
        return result
    slopes=[tuple((sect_data[1][1][i]-sect_data[0][1][i])/(sect_data[1][0]-sect_data[0][0]) for i in range(4))]
    slopes.extend(sec_slope(*sect_data[i-1:i+2]) for i in range(1,len(sect_data)-1))
    slopes.append(tuple((sect_data[-1][1][i]-sect_data[-2][1][i])/(sect_data[-1][0]-sect_data[-2][0]) for i in range(4)))
    section_cache={}
    def section_at(x):
        x=max(tail,min(nose,x))
        k=round(x,8)
        if k in section_cache:return section_cache[k]
        j=next(j for j in range(len(sect_data)-1) if x<=sect_data[j+1][0])
        x0,y0=sect_data[j];x1,y1=sect_data[j+1]
        h=x1-x0;q=(x-x0)/h;q2=q*q;q3=q*q2
        out=tuple((2*q3-3*q2+1)*a+(q3-2*q2+q)*h*m+(-2*q3+3*q2)*b+(q3-q2)*h*n
                  for a,b,m,n in zip(y0,y1,slopes[j],slopes[j+1]))
        section_cache[k]=out
        return out

    # The production sim translates hubs from the CG to the wheelbase midpoint.
    # In physical metres, cut the actual two-axle swept volume before UE scaling.
    from gt3_wheelhouse import wheelhouses
    wells = wheelhouses(spec)

    def wheel_clearance_at(x, z, bottom, outer=False):
        return max(well.roof_at(x,z,bottom,outer) for well in wells)

    def sweep_x(x, u, height):
        # Fade the bumper sweep before the wheel opening, preserving its centre.
        if x > front + front_radius:
            ramp = (x - front - front_radius) / (nose - front - front_radius)
            lean = min(1.0, max(0.0, (height - 0.39) / 0.23))
            fascia_setback = 0.039  # Clearance behind the splitter.
            if exterior=="mesa":
                # Mustang: the splitter/undergrille and centre rail stay forward;
                # the hood edge, lower apron and outer lamp corners trail them.
                # Smooth profiles in two axes eliminate the cross-car flat plate.
                h=max(0.0,min(1.0,(height-.105)/.63))
                smooth=lambda q:q*q*(3.-2.*q)
                upper=smooth(max(0.,min(1.,(h-.48)/.52)))
                foot=smooth(max(0.,min(1.,(.30-h)/.30)))
                side=abs(u)
                return x-ramp*ramp*(.023+.112*upper+.035*foot+
                       .106*side**2+.039*side**4+.027*side*side*upper)
            return x - ramp ** 2 * (fascia_setback + style.nose_sweep * abs(u) ** 3 + 0.07 * lean)
        if x < rear - rear_radius:
            ramp = (rear - rear_radius - x) / (rear - rear_radius - tail)
            t=abs(u)
            # Thin return from deck across the bumper: the centre crown,
            # lower tuck and rolled-out corners have independent profiles.
            mid=math.exp(-((height-.48)/.155)**2)
            low=max(0.,min(1.,(.46-height)/.38))
            high=max(0.,min(1.,(height-.60)/.25))
            r=ramp*ramp*(3.-2.*ramp)
            return x+r*(.051+camber*t**(2.6 if exterior=="flare" else 3.3)
                        +tuck*low**1.8+high*.044-push*mid*(1-.56*t*t))
        return x

    def body_point(x, u, v, section=None):
        body_width, bottom, deck, shoulder = section or section_at(x)
        t=abs(u)
        blend = min(1.0, max(0.0, (t - 0.36) / 0.54))
        ease = blend*blend*(3.-2.*blend)
        top = deck + (shoulder - deck) * ease
        tail_zone=math.exp(-((x-rear)/(.59 if exterior=="flare" else .68))**2)
        shoulder_band=math.exp(-((t-{"crest":.76,"flare":.87,"ridge":.81,"mesa":.83,"ion":.85}[exterior])/.17)**2)
        # Front arches also use a continuous crown, not the old hard
        # intersection between horizontal bonnet and vertical fender.
        top += haunch_rise * tail_zone * shoulder_band
        top += (.023 if exterior in ("flare","ion") else .015)*math.exp(-((x-front)/.53)**2)*math.exp(-((t-.78)/.15)**2)
        mesa_brow=0.0
        if crest:
            # Add a crown down the middle and a crease above the wheel shoulders.
            crown = 0.019 * (1 - min(1.0, abs(u) / 0.56) ** 2)
            fender = 0.012 * math.exp(-((abs(u) - 0.81) / 0.13) ** 2)
            top += crown + fender
            if exterior=="mesa":
                # A gently descending inboard bonnet leading edge and raised
                # paint shoulders frame the slim Mustang lamp assemblies.
                q=max(0.0,min(1.0,(x-(nose-.63))/.63))
                q=q*q*(3.-2.*q)
                centre=max(0.,1.-(t/.86)**2)**2
                shoulder=math.exp(-((t-.78)/.19)**2)
                mesa_brow = q*(.024*shoulder-.057*centre)
        elif variant == "flare":
            hood_channel = math.exp(-((x - front * 1.03) / 0.46) ** 4)
            top -= 0.039 * hood_channel * math.exp(-(abs(u) / 0.51) ** 4)
            extractor_x = nose - (nose - front_belt) * .64
            draw = math.exp(-((x - extractor_x) / .275) ** 4) * math.exp(-(abs(u) / .40) ** 6)
            top -= .065 * draw
        else:
            haunch = math.exp(-((x - rear * 0.80) / 0.55) ** 4)
            top += 0.029 * haunch * math.exp(-((abs(u) - 0.72) / 0.18) ** 2)
        lateral=body_width*t
        q=min(1.,max(0.,(t-.79)/.125))
        q=q*q*(3.-2.*q)
        inner=max(w.hidden_roof_at(x,z,bottom) for w in wells for z in (lateral*.975,lateral,lateral*1.016))
        painted=max(well.skirt_at(x,bottom) for well in wells)
        # Independent painted silhouette and deeper swept inner return.
        # A smooth union leaves tolerance without drawing the swept shape
        # as a cut line on the visible lip.
        narrow=max(wheel_clearance_at(x,z,bottom,True) for z in (lateral*.975,lateral,lateral*1.016))
        skirt=max(painted,narrow)
        lower=inner+(skirt-inner)*q
        top = max(top,lower+.019)
        brow_blend=max(0.0,min(1.0,(v-.78)/.22))
        height = lower + (top - lower) * v + mesa_brow*brow_blend*brow_blend*(3.-2.*brow_blend)
        # The outer section has a soft mid-height bow with a narrower
        # lower sill, while the peak above the wheel still clears the tyre.
        hip=math.exp(-((x-rear)/.79)**2)
        z=body_width*u*(1.+hip*min(1.,t**2)*(.012*math.sin(math.pi*v)-.025*(1-v)**2))
        # Nose and tail curvature sweep their lower edges back towards the wheel.
        # Also test the final position to keep the return clear, not only the loft.
        swept = sweep_x(x,u,height)
        exact = wheel_clearance_at(swept,abs(z),bottom,t>.86)
        hidden = max(well.hidden_roof_at(swept,abs(z),bottom) for well in wells)
        required=max(exact,hidden+(exact-hidden)*q)
        height=max(height,required+.003 if required>bottom+1.e-5 else required)
        return (swept, height, z)

    upper = [
        (0.00, 1.00), (0.13, 1.00), (0.20, 1.00), (0.29, 1.00),
        (0.38, 1.00), (0.50, 1.00), (0.60, 1.00), (0.69, 0.999),
        (0.76, 0.990), (0.82, 0.974), (0.88, 0.942), (0.935, 0.884),
        (0.972, 0.811), (0.992, 0.687), (1.00, 0.530), (0.990, 0.31),
        (0.971, 0.14), (0.947, 0.00),
    ]
    return upper, body_point, section_at, wheel_clearance_at


def build_grid_body(spec, variant):
    """Build the fictional bodywork on the same chassis and wheel centres."""
    style = GRID_VARIANTS[variant]
    exterior = variant
    variant = GRID_ARCHETYPE.get(variant,variant)
    crest = variant == "crest"
    dims = spec["dimensions"]
    bp = spec["visual"]["body_profile"]
    front = dims["wheelbase"] / 2
    rear = -front
    nose = front + dims["front_overhang"]
    tail = rear - dims["rear_overhang"]
    width = dims["width"]
    roof = bp["roof_height"]
    hood = bp["nose_height"] * style.hood_height
    rear_deck = roof * 0.65 * style.tail_height
    roof_front = style.roof_front * front
    roof_rear = style.roof_rear * front
    front_belt = style.cowl * front
    rear_belt = style.backlight * front
    half_width = width / 2
    front_radius = spec["tyre"]["front"]["radius"]
    rear_radius = spec["tyre"]["rear"]["radius"]

    design = DESIGNS.get(exterior) if spec.get("name") == "GT " + exterior.capitalize() else None
    coach = coachwork(exterior, spec) if design else None
    measured = isinstance(coach, MeasuredCoachwork)
    if coach:
        roof, roof_front, roof_rear, front_belt, rear_belt, rear_deck = (
            v*.001 for v in design.cabin[:6])
        upper, body_point = coach.upper, coach.point
        if exterior == "ridge":
            ridge_openings(coach)
        section_at, wheel_clearance_at = coach.curves, coach.clearance
    else:
        upper, body_point, section_at, wheel_clearance_at = legacy_surface(
            spec, variant, exterior, style, front, rear, nose, tail, width, roof, hood,
            rear_deck, front_belt, half_width, front_radius, rear_radius)
    profile = upper + [(0.86, 0), (0.76, 0), (0.62, 0), (0.39, 0), (0.16, 0), (0, 0)]
    profile += [(-u, v) for u, v in reversed(profile[1:-1])]

    def striped(u):
        if variant == "crest":
            return abs(u) < 0.18
        if variant == "flare":
            return 0.20 < abs(u) < 0.32
        return -0.045 < u < 0.29

    # Panel-island body (docs/vehicle-photoreal-plan.md): every panel is its own island with real shut
    # lines, wheel-arch lips and pockets; the whole set is one `body` object so UE keeps the livery slots.
    x_front_line = front + front_radius + 0.10
    x_rear_line = rear - rear_radius - 0.10
    route = gt3_fidelity.break_line(exterior,x_front_line,x_rear_line) if coach and not measured else None
    skin = gt3_body.Skin(body_point, profile, route)
    count = skin.n
    s_hood, s_sill = 5 / count, 16 / count
    quarter = [list(gt3_fidelity.quarter_samples(w,.033)) for w in coach.wells] if coach else [(),()]
    if measured:
        # extra columns where the skin turns hard into the front arch
        quarter[0] = sorted(quarter[0]+list(coach.body.stations))
    door_rear_top, door_front_top = {"crest": (-0.86, 0.65), "flare": (-0.78, 0.79), "ridge": (-0.86, 0.68)}[variant]

    def door_front_edge(s):
        if coach: return coach.door(s, True)
        return door_front_top - 0.055 * min(1.0, max(0.0, (s - s_hood) / (s_sill - s_hood)))

    def door_rear_edge(s):
        if coach: return coach.door(s, False)
        return door_rear_top + 0.075 * min(1.0, max(0.0, (s - s_hood) / (s_sill - s_hood)))

    def accent_face(x, u, v, top_facing):
        # Keep a slot for the legacy runtime's number-paint binding, but do
        # not change shader/material between visible paint triangles.
        return v<.002 and abs(u)<.21

    mesh = gt3_body.Mesh()
    if measured and coach.body.snug:
        mesh.lip_rise = .002  # the skin lies too close to the wheel arch to hide a rising return

    def add_panel(**kw):
        if coach: kw.setdefault("cell", {"crest":.034, "ridge":.042, "mesa":.041}.get(exterior,.037))
        gt3_body.build_panel(mesh, skin, accent=accent_face, **kw)

    # Fitted skins have no joint at the axle-side stations: the panels on
    # either side share every row there and meet without a gap.
    joint = "open" if measured else "seam"
    middle = [s_hood*i/9. for i in range(1,9)]
    under = [s_sill+(1.-2.*s_sill)*i/26. for i in range(1,26)]
    bonnet = {"rows": [-q for q in reversed(middle)]+[0.]+middle} if measured else {}
    spans = ()
    if measured:
        # Bonnet and engine lid share their edge points with the wings; their
        # real shut lines are cut afterwards, where the photographs show them.
        cowl, deck = coach.door(s_hood, True), sorted(q for q in quarter[1] if q < -1.28)
        spans = ((max(1, math.ceil((min(quarter[0])-.70)/.037)), max(1, math.ceil((x_front_line-max(quarter[0]))/.037))),
                 (max(1, math.ceil((min(quarter[1])-x_rear_line)/.037)), max(1, math.ceil((-.50-max(quarter[1]))/.037))))
        whole = {"x0": "open", "x1": "open", "s0": "open", "s1": "open"}
        add_panel(x0=.50, x1=cowl, s0=-s_hood, s1=s_hood, edges=whole, **bonnet)
        add_panel(x0=cowl, x1=x_front_line, s0=-s_hood, s1=s_hood, edges=whole, arch=quarter[0], spans=spans[0], **bonnet)
        add_panel(x0=x_rear_line, x1=deck[-1], s0=-s_hood, s1=s_hood, edges=whole, arch=deck[:-1],
                  spans=(spans[1][0], 1), **bonnet)
    else:
        add_panel(x0=min(front_belt, 1.10), x1=x_front_line, s0=-s_hood, s1=s_hood,
                  edges={"x0": "open", "x1": "seam", "s0": "seam", "s1": "seam"})
        # The wide M4 bonnet strip leaves the flanks under the tapering rear
        # screen open, so its deck strip has to reach forward beneath the glass.
        add_panel(x0=x_rear_line, x1=-1.15 if coach and exterior=="ridge" else rear_belt, s0=-s_hood, s1=s_hood,
                  edges={"x0": "seam", "x1": "open", "s0": "seam", "s1": "seam"})
    # Both lamp apertures follow the exact projector boundary below.
    def add_nose(**kw):
        add_panel(x0=x_front_line, x1=nose, s0=0.0, s1=1.0, closed=True,
                  edges={"x0": joint, "x1": "cap"}, cap_pockets=[], **kw)
    if not measured:
        add_nose()
    def add_tail(cell=.028, **kw):
        add_panel(x0=tail, x1=x_rear_line, s0=0.0, s1=1.0, closed=True, cell=cell, cap_steps=30,
                  edges={"x0": "cap", "x1": joint}, **kw)
    matched = coach is not None and exterior == "ridge"
    if not matched and not measured:
        add_tail()
    # Match the quarter stations across each folded edge. Interpolating
    # the floor independently admits light at both arch tangencies.
    floor = []
    if coach:
        left, right = max(quarter[1]), min(quarter[0])
        floor = quarter[1] + [left+(right-left)*i/32 for i in range(1,32)] + quarter[0]
    add_panel(x0=x_rear_line, x1=x_front_line, s0=s_sill, s1=1.0 - s_sill, material=gt3_body.SLOT_DUCT,
              edges={}, arch=floor)
    def s_at_height(y_target, x=-0.61):
        for k in range(401):
            sv = s_hood + (s_sill - s_hood) * k / 400
            if body_point(x, *skin.uv(sv))[1] <= y_target:
                return sv
        return s_sill

    exhaust_x=front-(1.24*front if variant=="crest" else .54)
    low_pipe=coach is not None and exterior=="ridge"
    if low_pipe:
        exhaust_x=.777
    exhaust_s=((s_at_height(.160,exhaust_x),)*2 if low_pipe else
               (s_at_height(.338, exhaust_x),s_at_height(.201, exhaust_x)))
    side_ports={}
    if variant != "flare":
        for direction in ((-1,1) if variant=="crest" else (1,)):
            sa,sb=exhaust_s if direction>0 else (1-exhaust_s[1],1-exhaust_s[0])
            side_ports[direction]=(exhaust_x,sa,sb)
    for sign in (1, -1):
        mirrored = lambda fn, sign=sign: (fn if sign > 0 else (lambda s: fn(1.0 - s)))
        lo, hi = (s_hood, s_sill) if sign > 0 else (1.0 - s_sill, 1.0 - s_hood)
        side_edges = ({"s0": "seam", "s1": "free"} if sign > 0 else {"s0": "free", "s1": "seam"})
        rows = {"xref": .10} if matched or measured else {}
        if measured:
            rows["rows"] = [q if sign > 0 else 1.-q for q in coach.flank_rows(s_hood, s_sill)]
        wing_edges = {k: "open" if measured and v == "seam" else v for k, v in side_edges.items()}
        add_panel(x0=mirrored(door_front_edge), arch=quarter[0],
                  x1=x_front_line, s0=lo, s1=hi,
                  edges={"x0": joint, "x1": joint, **wing_edges}, **rows, **({"spans": spans[0]} if measured else {}))
        add_panel(x0=mirrored(door_rear_edge), x1=mirrored(door_front_edge), s0=lo, s1=hi,
                  edges={"x0": joint, "x1": joint, **side_edges}, **rows)
        if matched:
            # The body folds hard behind this shut line. Halve the door's rows
            # here and reuse them on the tail, so both edges share every point.
            door_rows = mesh.last_rows
            rows["rows"] = door_rows+[.5*(a+b) for a,b in zip(door_rows,door_rows[1:])]
            # The quarter twists into the corner slot between the lamp and the
            # bumper split: a row every centimetre keeps its reflections clean.
            top, foot = s_at_height(.825,-2.12), s_at_height(.615,-2.12)
            dense = [top+(foot-top)*i/22. for i in range(23)]
            if sign < 0:
                dense = [1.-s for s in dense]
            low_s, high_s = min(dense)-.0015, max(dense)+.0015
            rows["rows"] = sorted([s for s in rows["rows"] if not low_s < s < high_s]+dense)
        add_panel(x0=x_rear_line, x1=mirrored(door_rear_edge), s0=lo, s1=hi, arch=quarter[1],
                  edges={"x0": joint, "x1": joint, **wing_edges}, **rows, **({"spans": spans[1]} if measured else {}))
        if (matched or measured) and sign > 0:
            flank = mesh.last_rows
    if measured:
        ring = middle+flank+under+[1.-q for q in flank+middle]
        add_nose(cell=.030, rows=ring, cap_winding=1)
        add_tail(cell=.030, rows=ring, cap_winding=-1)
    if matched:
        add_tail(cell=.024, split=True, rows=middle+flank+under+[1.-q for q in flank+middle])

    def face_area(idx):
        total = Vector((0.0, 0.0, 0.0))
        pts = [Vector(mesh.verts[i]) for i in idx]
        for k in range(1, len(pts) - 1):
            total += (pts[k] - pts[0]).cross(pts[k + 1] - pts[0])
        return total.length / 2.0

    # Preserve a ray target for shaping the roll where it meets uncut paint;
    # this follows the actual triangulated panel, not just its ideal curve.
    def valid_faces():
        return [f for f in mesh.faces if len(set(f[0]))==len(f[0]) and face_area(f[0])>1e-9]
    shell_before_ports=BVHTree.FromPolygons(
        [Vector(real_to_blender(*v)) for v in mesh.verts],
        [f[0] for f in valid_faces()])
    # Interpolate the uncut skin's normals on exterior paint. Clipping can
    # subdivide one triangle into narrow fans and put T-junctions on other
    # triangles; averaging the new fans makes the cut visible outside its rim.
    exterior_normals={}
    skin_points=[Vector(real_to_blender(*q)) for q in mesh.verts]
    skin_faces=[f[0] for f in valid_faces()]
    # Do not blend the narrow, vertical seam walls into adjacent paint.
    # The unfiltered skin_faces above must retain the original BVH order.
    for face, slot, smooth in valid_faces():
        if not smooth or slot == gt3_body.SLOT_DUCT:
            continue
        v=[skin_points[i] for i in face]
        normal=sum(((a-v[0]).cross(b-v[0]) for a,b in zip(v[1:-1],v[2:])),Vector())
        if normal.length_squared<=1.e-15:
            continue
        for point in v:
            key=tuple(round(c*2500.) for c in point)
            exterior_normals[key]=exterior_normals.get(key,Vector())+normal
    # Smooth the unequal sampling density across the radial cap joint.
    edge_field = None
    if coach:
        from mathutils.kdtree import KDTree
        edge_field = KDTree(len(skin_points))
        for i, q in enumerate(skin_points):
            if abs(q.x) > 1.81:
                edge_field.insert(q,i)
        edge_field.balance()

    def previous_skin_normal(point, reach=.0004):
        if abs(point.x) <= 1.81:
            exact = exterior_normals.get(tuple(round(c*2500.) for c in point))
            if exact and exact.length_squared > 1e-14:
                return exact.normalized()
        if edge_field is not None and abs(point.x)>1.88:
            total = Vector()
            for q, _, d in edge_field.find_range(point,.047):
                n = exterior_normals.get(tuple(round(c*2500.) for c in q))
                if n and n.length_squared>1e-14:
                    total += n.normalized()*(1.-(d/.047)**2)**2
            if total.length_squared>1.e-10:
                return total.normalized()
        hit,normal,index,distance=shell_before_ports.find_nearest(point,reach)
        if hit is None:
            return None
        v=[skin_points[i] for i in skin_faces[index]]
        accum,total=Vector(),0.
        for q in v:
            n=exterior_normals.get(tuple(round(c*2500.) for c in q),normal)
            w=1.0/max(1e-7,(q-hit).length_squared)
            if n.dot(normal)>n.length*.40:
                accum+=w*n.normalized()
                total+=w
        return accum.normalized() if total else normal

    edge_counts=[]
    def cut_fascia_duct(station,side,direction,outline,fill_slot=None,finish=None):
        # Clip the real shell in its face plane to the same thin rolled edge
        # the duct uses. Do not quantize it to the older cap's radial grid.
        vv=[body_point(station,side*u,v) for u,v in outline]
        xy=[(q[2],q[1]) for q in vv]
        # A convex opening in design space can become concave on a
        # crowned fender. Restore a convex *projected* outline before
        # half-space clipping, or a narrow band of paint seals the core.
        if coach and direction==1 and exterior in ("flare","mesa","ion","ridge"):
            xy=[xy[i] for i in convex_hull_2d([Vector(q) for q in xy])]
        if sum(a*d-c*b for (a,b),(c,d) in zip(xy,xy[1:]+xy[:1]))<0:
            xy.reverse()
        centre=min(q[0]*direction for q in vv)*direction
        count=cut_shell_aperture(mesh,xy,0,direction,centre,fill_slot=fill_slot,finish=finish)
        if count:edge_counts.append(count)
    fit = outlets = None
    top_ducts = ()
    if measured:
        # Openings traced in the photographs replace the stamped families below.
        fit = MEASURED_PARTS[exterior].carve(mesh, shell_before_ports, coach.body)
        edge_counts = [fit.carver.samples//max(1, fit.carver.count)]*fit.carver.count
    else:
        if matched:
            # Below the paint split the rear is built from measured edges.
            gt3_ridge_rear.strip_loft(mesh)
        elif coach and exterior != "crest":
            # The carbon return hooks up under the apron and ends INSIDE
            # the opening. No sliver of painted sill through the diffuser.
            bottom = [(-.887,-.22),(.887,-.22),(.858,.112),(-.858,.112)]
            cut_fascia_duct(tail,1,-1,bottom,fill_slot=REAR_DARK_SLOT)
        # Hit the actual stamped surface with the carbon apron return; the
        # brake throats remain separate from the intake behind this common frame.
        apron = {
            "mesa": [(-.949,.035),(.949,.035),(.935,.275),(.822,.462),
                     (.687,.470),(-.687,.470),(-.822,.462),(-.935,.275)],
            "ion": [(-.976,.021),(.976,.021),(.964,.362),(.873,.519),
                    (.409,.621),(-.409,.621),(-.873,.519),(-.964,.362)],
            "ridge": [(-.887,.016),(.887,.016),(.773,.266),(.666,.345),
                      (-.666,.345),(-.773,.266)],
        }
        if coach and exterior == "ridge":
            apron["ridge"] = [coach.locate(nose,*p) for p in RIDGE_FRONT["apron"]]
        if coach and exterior in apron:
            cut_fascia_duct(nose,1,1,apron[exterior],fill_slot=REAR_DARK_SLOT)
        if coach and exterior == "crest":
            cut_fascia_duct(tail,1,-1,[(-.974,-.096),(.974,-.096),(.917,.177),
                                      (.694,.308),(-.694,.308),(-.917,.177)],fill_slot=REAR_DARK_SLOT)
        if exterior in REAR_TRIM and not matched:
            cut_fascia_duct(tail,1,-1,REAR_TRIM[exterior],fill_slot=REAR_DARK_SLOT)
        for side in (-1,1):
            cut_fascia_duct(nose,side,1,FRONT_BRAKE_DUCTS[exterior],finish=(.91,.021,4))
            if exterior in REAR_END_VENTS and not matched:
                cut_fascia_duct(tail,side,-1,REAR_END_VENTS[exterior],finish=(.91,.021,4))
        if matched:
            def tail_station(z,y):
                return shell_before_ports.ray_cast(Vector((-3.2,-z,y)),Vector((1,0,0)),2.)[0].x
            gt3_ridge_rear.upper_cuts(cut_shell_aperture,mesh,tail_station)
        else:
            cut_fascia_duct(tail,1,-1,REAR_MOUTH[exterior],finish=(.915,.031,4))
        for side in ((-1,1) if exterior=="ridge" else (1,)):
            cut_fascia_duct(nose,side,1,FRONT_GRILLES[exterior],finish=(.91,.021,4))
        gt3_optics.cut_headlamps(mesh,exterior,nose,cut_shell_aperture)
        if exterior=="mesa":
            cut_fascia_duct(nose,1,1,MESA_LOWER_GRILLE,finish=(.91,.021,4))
        top_ducts=gt3_top_ducts(exterior,nose,front_belt,width)
        for kind,outline,depth in top_ducts:
            x,z=(sum(pt[i] for pt in outline)/len(outline) for i in (0,1))
            ref=body_point(x,0.0,1.0)[1]
            skin_only={"skin_only":True} if coach and exterior=="ridge" else {}
            if skin_only and kind=="fender_vents":
                skin_only["roll"]=((.41,.128),(1.,1.))
            edge_counts.append(cut_shell_aperture(mesh,outline,1,1,ref,finish=(.91,.020,4),**skin_only))
        # Side scoops use the same rolled termination as the fascia, rather
        # than the rectangular side closing panel's independent edge.
        for direction in (-1,1):
            mouth = SIDE_SCOOPS.get(exterior,SIDE_MOUTH)
            x=sum(pt[0] for pt in mouth)/len(mouth)
            reference=body_point(x,direction,.33)[2]
            edge_counts.append(cut_shell_aperture(mesh,mouth,2,direction,reference,finish=(.88,.024,4)))
        if coach and exterior=="ridge":
            for direction in (-1,1):
                for outline in RIDGE_CARBON:
                    cut_shell_aperture(mesh,outline,2,direction,direction*.93,fill_slot=REAR_DARK_SLOT)
            RIDGE_LOWER_REAR["build"]=gt3_ridge_rear.build(mesh,shell_before_ports)
            gt3_ridge_rear.upper_backs(mesh,shell_before_ports)
        outlets=[]
        if exterior=="ion":
            pass  # the actual shared aperture contains both pipes
        elif variant=="flare":
            x,y,_=body_point(tail,0,.479)
            xy=exhaust_aperture((0.,y),(.075,.056),.059)
            # The lower half opens into the dark diffuser, rather than being
            # encircled by a second independent bright rack.
            outlets.append((0,-1,x,(0.,y),xy))
        else:
            for direction,(x,sa,sb) in side_ports.items():
                _,y,z=body_point(x,*skin.uv((sa+sb)/2))
                center=(x,y-.004)
                if variant=="crest":
                    xy=exhaust_aperture(center,(.076,.039),0.,-.10)
                else:
                    # The M4 duct grows upward aft of the front wheel and
                    # narrows around the single low outlet. No box-shaped bezel.
                    pts=exhaust_aperture(center,(.112,.060) if low_pipe else (.087,.052),0.,-.06)
                    pts.extend([(x-.091,y+.091),(x-.124,y+.187),(x-.128,y+.235),
                                (x-.106,y+.264),(x-.052,y+.269),(x+.009,y+.252),
                                (x+.038,y+.216),(x+.052,y+.148)])
                    xy=[pts[i] for i in convex_hull_2d([Vector(q) for q in pts])]
                    if sum(a*d-c*b for (a,b),(c,d) in zip(xy,xy[1:]+xy[:1]))<0:
                        xy.reverse()
                outlets.append((2,direction,z,center,xy))
        for axis,direction,plane,center,xy in outlets:
            edge_counts.append(cut_shell_aperture(mesh,xy,axis,direction,plane,finish=(.955,.026,4)))
    if any(c<8 for c in edge_counts):raise ValueError((exterior,edge_counts))
    if coach:
        import gt3_surface
        gt3_surface.fasteners(mesh, exterior, shell_before_ports, Vector)
    mesh.faces=valid_faces()
    verts = [real_to_blender(*v) for v in mesh.verts]
    faces = [list(f[0]) for f in mesh.faces]
    body_mesh = bpy.data.meshes.new("body_mesh")
    body_mesh.from_pydata(verts, [], faces)
    body_mesh.update()
    body = bpy.data.objects.new("body", body_mesh)
    bpy.context.collection.objects.link(body)
    body.data.materials.append(get_or_create_material("M_Body", (*style.paint, 1.0)))
    accent = get_or_create_material("M_GridAccent", (*style.accent, 1.0))
    body.data.materials.append(accent)
    body.data.materials.append(get_or_create_material("M_GridDuct", (0.033, 0.039, 0.045, 1.0)))
    set_surface(body.data.materials[0], 0.29, metallic=0.30, coat=0.45)
    set_surface(accent, 0.31, coat=0.40)
    set_surface(body.data.materials[2], 0.5)
    body.data.materials.append(get_or_create_material("M_RearSatinInsert",(.024,.028,.033,1)))
    set_surface(body.data.materials[REAR_DARK_SLOT],.64,metallic=.09)
    trim=get_or_create_material("M_GT3ApertureSeal",(.024,.029,.035,1))
    set_surface(trim,.67,metallic=.09)
    body.data.materials.append(trim)
    body["stitched_aperture_count"]=len(edge_counts)
    body["stitched_aperture_boundary_samples"]=sum(edge_counts)
    for poly, (_, slot, smooth) in zip(body.data.polygons, mesh.faces):
        poly.material_index = slot
        poly.use_smooth = smooth
    normal_sum={}
    for poly in body.data.polygons:
        if not poly.use_smooth or poly.material_index==gt3_body.SLOT_DUCT: continue
        for i in poly.vertices:
            co=body.data.vertices[i].co
            key=tuple(round(v*2500.) for v in co)
            normal_sum[key]=normal_sum.get(key,Vector())+poly.normal*min(max(poly.area,.000004),.012)
    custom=[]
    original_at={}

    def tail_normal(point, facing, like=.96):
        # The tail lip is a crisp fold that one coarse row cannot turn through:
        # average only the skin facing the same way as this triangle.
        total=Vector()
        for q,_,d in edge_field.find_range(point,.047):
            n=exterior_normals.get(tuple(round(c*2500.) for c in q))
            if n and n.length_squared>1e-14 and n.dot(facing)>like*n.length:
                total+=n.normalized()*(1.-(d/.047)**2)**2
        return total.normalized() if total.length_squared>1.e-10 else facing.copy()

    for poly in body.data.polygons:
        for i in poly.vertices:
            co=body.data.vertices[i].co
            n=normal_sum.get(tuple(round(v*2500.) for v in co))
            if poly.material_index in ((0,1,3) if exterior in ("mesa","ion") else (0,1)) and poly.use_smooth:
                if i not in original_at:
                    original_at[i]=previous_skin_normal(co)
                prev=original_at[i]
                if exterior=="mesa" and -2.18<co.x<-1.79 and abs(co.y)<.225 and shell_before_ports.find_nearest(co,.0015)[0] is None:
                    prev=None  # the fairing on the deck stands clear of the skin below it
                if prev is not None and prev.dot(poly.normal)>.54:
                    n=prev
                if exterior=="ridge" and edge_field is not None:
                    if co.x<-2.30 and co.z>.86:
                        n=tail_normal(co,poly.normal)
                    elif -2.34<co.x<-1.90 and .60<co.z<.80 and abs(co.y)>.76 and prev is not None:
                        # The crease under the lamp runs across the rows at a shallow angle.
                        n=tail_normal(co,poly.normal,.80)
                    elif prev is None:
                        # A rim point a hair off the source skin otherwise takes the
                        # average with its rolled edge, and leaves a patch on the paint.
                        near=previous_skin_normal(co,.004)
                        if near is not None and near.dot(poly.normal)>.90:
                            n=near
            if exterior in ("mesa","ion") and n is not None and abs(co.y)<.003 and poly.use_smooth:
                n=Vector((n.x,0.,n.z))  # the car is symmetric: no sideways tilt on its centre line
            if exterior=="mesa" and n is not None and .60<co.x<1.25 and abs(co.y)<.20 and co.z>.80 and n.normalized().dot(poly.normal)<.99:
                n=poly.normal.copy()  # flat end of the bonnet; slivers along the cowl cut tilt the average
            # Keep intentionally sharp folds if an adjacent panel faces
            # far enough away. No shading transfer into the duct interior.
            custom.append(n.normalized() if n is not None and poly.use_smooth
                          and poly.material_index!=gt3_body.SLOT_DUCT and n.dot(poly.normal)>.45*n.length
                          else poly.normal.copy())
    body.data.normals_split_custom_set(custom)

    import gt3_greenhouse
    if measured:
        verts, faces, slots, collars, cabin_stations = coach.cabin(real_to_blender, striped, width)
    else:
        verts, faces, slots, collars, cabin_stations = gt3_greenhouse.build(
            exterior, width, roof, rear_belt, roof_rear, roof_front, front_belt,
            section_at, body_point, real_to_blender, striped)
    cabin = make_object("glass", verts, faces, "M_Glass", (0.014, 0.025, 0.038, 1.0))
    glass = cabin.data.materials[0]
    set_surface(glass, 0.21, metallic=0.21, coat=0.0)
    shader = glass.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Metallic"].default_value = 0.0
    glass_alpha = {"crest": 0.74, "flare": 0.70, "ridge": 0.73}[variant]   # real GT3 glass is dark-tinted
    shader.inputs["Alpha"].default_value = glass_alpha
    glass.diffuse_color = (0.014, 0.025, 0.038, glass_alpha)
    cabin.data.materials.append(body.data.materials[0])
    cabin.data.materials.append(accent)
    cabin.data.materials.append(get_or_create_material("M_Carbon", (0.016, 0.019, 0.024, 1.0)))
    assert len(slots) == len(cabin.data.polygons)
    for poly, slot in zip(cabin.data.polygons, slots):
        poly.material_index = slot
        poly.use_smooth = True

    # Only the low cowl return can reach the inside front tyre at full lock.
    # Shape this hidden flange around the well, leaving the windscreen and
    # broad upper roof unchanged.
    def clearance_on_hidden_flange(obj, blend_limit):
        for vert in obj.data.vertices:
            p=vert.co
            if p.z<blend_limit:
                bound=wheel_clearance_at(p.x,abs(p.y),.115)
                if bound>.20 and p.z<bound+.008:
                    p.z=bound+.008
        obj.data.update()
    clearance_on_hidden_flange(cabin,.76)

    body.data.calc_loop_triangles()
    body_skin = BVHTree.FromPolygons(
        [vert.co for vert in body.data.vertices],
        [tri.vertices for tri in body.data.loop_triangles],
        all_triangles=True,
    )
    if measured:
        fit.cabin = BVHTree.FromPolygons([Vector(v) for v in verts], [tuple(f) for f in faces])
    details = measured_details(fit, exterior) if measured else build_grid_details(spec, variant, style, nose, tail, front_belt, body_point, body_skin, shell_before_ports, skin, side_ports, outlets, exterior, top_ducts)
    # The M4 screen foot moved 285 mm back; carry the hoop and seat with the
    # steering wheel so the driver keeps the same reach.
    hoop_header = -1.077 if coach and exterior == "ridge" else roof_rear
    details.extend(build_grid_interior(roof_front, hoop_header, front_belt, rear_belt,
                                       rear_deck, roof, width, body_point, variant, cabin_stations))
    collar=merge_parts("cabin_sill_join",collars,"M_CabinSillRubber",(.027,.030,.035,1.0))
    clearance_on_hidden_flange(collar,.74)
    details.append(collar)
    set_surface(get_or_create_material("M_CabinSillRubber",(.027,.030,.035,1.0)),.76)
    if exterior=="ion" and not measured:
        # Low, open hexagonal snorkel over the trailing roof crown, not a solid cap.
        X0=roof_rear+.11
        # Wrap the inlet down onto the rear header rather than leaving a
        # raised scoop with daylight underneath. Preserve an open forward lip.
        rows=((X0,roof+.048,.133,.069),(X0-.035,roof+.044,.131,.071),
              (X0-.22,roof-.010,.103,.081),(X0-.37,roof-.065,.066,.075))
        def section(x,y,w,h,scale=1):
            return [real_to_blender(x,y+v*h*scale,z*w*scale)
                    for z,v in ((-.66,-.74),(.66,-.74),(1,0),(.58,.83),(-.58,.83),(-1,0))]
        geo=[v for row in rows for v in section(*row)]
        geo+=section(X0+.003,roof+.048,.133,.069,.80)+section(X0-.083,roof+.035,.111,.060,.76)
        faces=[]
        for j,k in ((0,1),(1,2),(2,3),(0,4),(4,5)):
            faces.extend((j*6+i,j*6+(i+1)%6,k*6+(i+1)%6,k*6+i) for i in range(6))
        faces.append(tuple(30+i for i in range(6)))
        # Carbon fin rises directly out of the trailing scoop; the base
        # follows the actual backlight and rear deck, not a design plane.
        glazing=BVHTree.FromPolygons([v.co for v in cabin.data.vertices],
                                     [p.vertices[:] for p in cabin.data.polygons])
        fin=gt3_surface.dorsal(X0,roof,glazing,shell_before_ports,Vector,real_to_blender)
        details.append(merge_parts("roof_snorkel",[(geo,faces),fin],"M_Carbon",(.022,.025,.029,1)))
    wing = spec["visual"].get("rear_wing")
    if wing is not None:
        wing.update(span=style.wing_span, height_above_body=style.wing_rise)
    return [body, cabin, *details]


# Conservative interior clearance guide only. The exterior follows explicit rails.
CABIN_EXPONENT = 2.6

SIDE_INTAKE_X = (-0.70, -0.52)   # side intake: a real opening cut into the rear of the door panel
SIDE_INTAKE_Y = (0.27, 0.40)
SIDE_MOUTH = rounded_loop([(-.70,.283),(-.530,.266),(-.520,.368),(-.556,.394),(-.674,.404),(-.703,.374)],.24)


# Raised haunch scoop behind a 992 door; deep triangular mid-engine
# inlet on the EVO2. Both are real cut-outs with a return and blades.
SIDE_SCOOPS = {
    "flare": rounded_loop([(-.661,.407),(-.572,.392),(-.417,.624),
                           (-.438,.661),(-.620,.644),(-.664,.603)],.19),
    "ion": rounded_loop([(-.456,.253),(-.273,.273),(-.161,.368),
                         (-.418,.649),(-.473,.571)],.18),
}


def surface_panel(outline, project, *, rings=4, edge_steps=6):
    """Project a convex trim outline and its interior onto a body surface."""
    center = tuple(sum(point[axis] for point in outline) / len(outline) for axis in range(2))
    verts = [real_to_blender(*project(*center))]
    faces = []
    # Preserve the same edge samples where a panel meets a bezel. Narrow
    # internal radiator vanes need fewer rings than an outer curved lens.
    for ring in range(1, rings + 1):
        for index, start in enumerate(outline):
            end = outline[(index + 1) % len(outline)]
            for step in range(edge_steps):
                edge = tuple(a + (b - a) * step / edge_steps for a, b in zip(start, end))
                point = tuple(a + (b - a) * ring / rings for a, b in zip(center, edge))
                verts.append(real_to_blender(*project(*point)))
    count = len(outline) * edge_steps
    for index in range(count):
        following = (index + 1) % count
        faces.append((0, index + 1, following + 1))
        for ring in range(rings - 1):
            base = 1 + ring * count
            faces.append((base + index, base + index + count, base + following + count, base + following))
    return verts, faces


def fascia_bezel(outline, inner, project, outer_depth, inner_depth):
    """Connect a flush pocket lining to its raised lip with a sloped wall."""
    verts = []
    for boundary, depth in ((outline, outer_depth), (inner, inner_depth)):
        for index, start in enumerate(boundary):
            end = boundary[(index + 1) % len(boundary)]
            for step in range(6):
                fraction = step / 6
                u, v = (a + (b - a) * fraction for a, b in zip(start, end))
                verts.append(real_to_blender(*project(u, v, depth)))
    count = len(verts) // 2
    faces = [(i, (i + 1) % count, (i + 1) % count + count, i + count) for i in range(count)]
    return verts, faces


def build_grid_interior(roof_front, roof_rear, cowl, rear_sill, belt, roof, width,
                        body_point, variant, cabin_stations):
    """Build the main hoop, forward stays, diagonal brace and driver's seat."""
    def fit(point, margin=0.04):
        """Pull a point inside the glazed greenhouse (the loft cross-section) so tubes never poke out."""
        x, y, z = point
        hw = field_at_x(cabin_stations, x, "half_width")
        y_bot = field_at_x(cabin_stations, x, "y_bottom")
        y_top_here = field_at_x(cabin_stations, x, "y_top")
        y = min(y, y_top_here - margin)
        t = abs((y - (y_top_here + y_bot) / 2.0) / ((y_top_here - y_bot) / 2.0))
        lateral = hw * max(0.0, 1.0 - min(t, 1.0) ** CABIN_EXPONENT) ** (1 / CABIN_EXPONENT) - margin
        return x, y, math.copysign(min(abs(z), max(lateral, 0.0)), z)

    cabin_floor = belt - 0.10
    top = roof - 0.10
    rail = width * 0.224
    hoop_x = roof_rear * 0.72
    hoop = [(hoop_x, cabin_floor, -rail), (hoop_x, top - 0.09, -rail),
            (hoop_x, top, -rail * 0.81), (hoop_x, top, rail * 0.81),
            (hoop_x, top - 0.09, rail), (hoop_x, cabin_floor, rail)]
    beams = list(zip(hoop, hoop[1:]))
    beams.append((hoop[1], (hoop_x, cabin_floor + 0.039, rail)))
    stay_x = cowl - 0.22
    stay_height = belt + 0.025
    if variant != "crest":
        # Tuck the stays beneath the low, outboard portion of the windscreen.
        stay_x = cowl - 0.30
        half_width = field_at_x(cabin_stations, stay_x, "half_width")
        cabin_bottom = field_at_x(cabin_stations, stay_x, "y_bottom")
        cabin_top = field_at_x(cabin_stations, stay_x, "y_top")
        top_fraction = (1 + (1 - (rail * 0.91 / half_width) ** CABIN_EXPONENT) ** (1 / CABIN_EXPONENT)) / 2
        canopy = cabin_bottom + (cabin_top - cabin_bottom) * top_fraction
        stay_height = min(stay_height, canopy - 0.048)
    for side in (-1, 1):
        shoulder = (hoop_x, top, side * rail * 0.81)
        header = (roof_front - 0.04, top, side * rail * 0.82)
        beams.extend(((shoulder, header),
                      (header, (stay_x, stay_height, side * rail * 0.91)),
                      (shoulder, (roof_rear - 0.26, belt + 0.045, side * rail))))

    tubes = []
    for start, end in beams:
        a,b=(Vector(real_to_blender(*p)) for p in (start,end))
        axis=(b-a).normalized()
        normal=axis.orthogonal().normalized()
        binormal=axis.cross(normal)
        steps,rings=12,17
        verts=[]
        for j in range(rings):
            raw=a.lerp(b,j/(rings-1))
            center=Vector(real_to_blender(*fit((raw.x,raw.z,-raw.y),.050)))
            for i in range(steps):
                theta=math.tau*i/steps
                p=center+.018*(math.cos(theta)*normal+math.sin(theta)*binormal)
                # Use the actual envelope at each wall vertex, including
                # the longitudinal offset from its cross-section centre.
                verts.append(real_to_blender(*fit((p.x,p.z,-p.y),.023)))
        faces=[(j*steps+i,j*steps+(i+1)%steps,(j+1)*steps+(i+1)%steps,(j+1)*steps+i)
               for j in range(rings-1) for i in range(steps)]
        faces.extend((tuple(reversed(range(steps))),tuple(range((rings-1)*steps,rings*steps))))
        tubes.append((verts,faces))

    driver = -width * 0.139
    cage_color = {"crest": (0.11, 0.12, 0.135), "flare": (0.30, 0.28, 0.23), "ridge": (0.21, 0.26, 0.24)}
    cage = merge_parts("roll_cage", tubes, "M_Cage", (*cage_color[variant], 1.0))
    for poly in cage.data.polygons:
        poly.use_smooth = len(poly.vertices) == 4
    seat_height = roof - belt - 0.11
    seat_shift = 0.42  # seat sits ahead of the hoop, about 0.6 m from the steering wheel
    seat = merge_parts("cockpit_seat", [
        build_box((hoop_x + 0.09 + seat_shift, belt + seat_height * 0.25, driver), 0.10, seat_height * 0.78, 0.32, -0.20),
        build_box((hoop_x + 0.10 + seat_shift, belt + seat_height * 0.72, driver), 0.12, seat_height * 0.42, 0.23, -0.20),
        build_box((hoop_x + 0.24 + seat_shift, belt - 0.085, driver), 0.42, 0.085, 0.35),
        build_box((hoop_x + 0.085 + seat_shift, belt + seat_height * 0.86, driver), 0.08, 0.14, 0.21, -0.20),   # headrest
        *[build_box((hoop_x + 0.14 + seat_shift, belt + seat_height * 0.46, driver + sd * 0.155), 0.10, seat_height * 0.50, 0.06, -0.20)
          for sd in (-1, 1)],                                                                                      # back bolsters
        *[build_box((hoop_x + 0.30 + seat_shift, belt - 0.045, driver + sd * 0.155), 0.38, 0.055, 0.055)
          for sd in (-1, 1)],                                                                                      # cushion bolsters
    ], "M_Seat", (0.085, 0.09, 0.105, 1.0))
    # The opaque dashboard and parcel shelf mask painted bodywork seen through the glass.
    shelf = [(rear_sill + 0.13, -0.49), (cowl - 0.13, -0.49),
             (cowl - 0.13, 0.49), (rear_sill + 0.13, 0.49)]

    def liner(x, u):
        px, y, z = body_point(x, u, 1.0)
        return px, y + 0.011, z

    vertices, faces = surface_panel(shelf, liner)
    trim = make_object("cockpit_liner", vertices, faces, "M_CockpitLiner", (0.019, 0.022, 0.027, 1.0))
    set_surface(trim.data.materials[0], 0.85)
    set_surface(cage.data.materials[0], 0.51, metallic=0.36)
    set_surface(seat.data.materials[0], 0.73)

    # Cockpit furniture so the cabin is not empty when seen through the glass.
    def tube(a, b, radius, steps=10):
        a, b = Vector(real_to_blender(*a)), Vector(real_to_blender(*b))
        axis = (b - a).normalized()
        n = axis.orthogonal().normalized()
        bn = axis.cross(n)
        verts = [tuple(pt + radius * (math.cos(ang) * n + math.sin(ang) * bn))
                 for pt in (a, b) for ang in (math.tau * i / steps for i in range(steps))]
        faces = [(i, (i + 1) % steps, (i + 1) % steps + steps, i + steps) for i in range(steps)]
        faces.extend((tuple(reversed(range(steps))), tuple(range(steps, 2 * steps))))
        return verts, faces

    dash_parts = [
        build_box((cowl - 0.30, belt - 0.10, 0.0), 0.32, 0.10, width * 0.42),            # dashboard
        build_box((cowl - 0.55, belt - 0.045, 0.0), 0.60, 0.09, 0.17),                    # centre tunnel / console
        build_box((rear_sill + 0.55, belt - 0.04, 0.0), 0.55, 0.10, 0.17),
    ]
    for side in (-1, 1):                                                                  # door cards
        dash_parts.append(build_box(((cowl + hoop_x) / 2 - 0.05, belt - 0.115, side * width * 0.292),
                                    cowl - hoop_x - 0.55, 0.15, 0.022))
    dash = merge_parts("cockpit_dash", dash_parts, "M_CockpitDash", (0.10, 0.11, 0.125, 1.0))
    set_surface(dash.data.materials[0], 0.62)

    t = 0.45
    centre = (cowl - 0.62, belt + 0.06, driver)
    e2 = (math.sin(t), math.cos(t), 0.0)
    ring = [fit((centre[0] + 0.115 * math.cos(a) * e2[0], centre[1] + 0.115 * math.cos(a) * e2[1],
                 centre[2] + 0.115 * math.sin(a)), 0.07) for a in (math.tau * i / 20 for i in range(20))]
    wheel_parts = [tube(ring[i], ring[(i + 1) % 20], 0.014, 8) for i in range(20)]
    wheel_parts.append(tube(centre, (cowl - 0.40, belt - 0.01, driver), 0.022))
    wheel_parts.append(tube(ring[5], ring[15], 0.012, 8))
    steering = merge_parts("steering_wheel", wheel_parts, "M_Carbon", (0.016, 0.019, 0.024, 1.0))

    display = merge_parts("dash_display", [
        build_box(fit((cowl - 0.52, belt + 0.04, driver), 0.07), 0.025, 0.07, 0.20, -0.5),
    ], "M_GridHeadlight", (0.30, 0.78, 0.95, 1.0))

    strap = [build_box((hoop_x + 0.15 + seat_shift, belt + seat_height * 0.55, driver + side * 0.10), 0.014, seat_height * 0.80, 0.045, -0.22)
             for side in (-1, 1)]
    strap.append(build_box((hoop_x + 0.30 + seat_shift, belt - 0.02, driver), 0.045, 0.012, 0.34))
    harness = merge_parts("seat_harness", strap, "M_Harness", (0.50, 0.02, 0.03, 1.0))
    set_surface(harness.data.materials[0], 0.55)
    return [cage, seat, trim, dash, steering, display, harness]


def build_grid_details(spec, variant, style, nose, tail, cowl, body_point, body_skin, shell_before_ports, skin, side_ports, outlets, exterior, top_ducts):
    width = spec["dimensions"]["width"]
    wheelbase = spec["dimensions"]["wheelbase"]
    parts = {}

    def add(name, material, color, geometry):
        key = (name, material, color)
        parts.setdefault(key, []).append(geometry)

    def pocket(name, end, side, outline, inset, rim, floor, material="M_GridDuct", color=None):
        direction = 1 if end == nose else -1

        def project(u, v, depth):
            x, y, z = body_point(end, side * u, v)
            return x + direction * depth, y, z

        center_u, center_v = (sum(p[axis] for p in outline) / len(outline) for axis in range(2))
        inner = [(center_u + (u - center_u) * inset, center_v + (v - center_v) * inset) for u, v in outline]
        add(f"{name}_bezels", "M_Carbon", carbon, fascia_bezel(outline, inner, project, rim, floor))
        add(name, material, color or duct, surface_panel(inner, lambda u, v: project(u, v, floor)))

    carbon = (0.016, 0.019, 0.024, 1.0)
    duct = (0.033, 0.039, 0.045, 1.0)
    lens = (0.018, 0.022, 0.031, 1.0)
    light = (0.74, 0.88, 1.0, 1.0)
    red = (0.61, 0.015, 0.029, 1.0)

    # Shared optical batches; construction lives in gt3_optics.
    reflector = (0.30, 0.32, 0.36, 1.0)
    cover_clear = (0.33, 0.43, 0.54, 0.09)
    cover_red = (0.18, 0.009, 0.014, 0.20)

    def centroid(poly):
        return tuple(sum(p[a] for p in poly) / len(poly) for a in range(2))

    def shrink(poly, k, c=None):
        c = c or centroid(poly)
        return [(c[0] + (u - c[0]) * k, c[1] + (v - c[1]) * k) for u, v in poly]

    def radial_q(poly, c, p):
        """How far p is from the centroid towards the outline along the same ray (0 centre, 1 rim)."""
        dx, dy = p[0] - c[0], p[1] - c[1]
        if math.hypot(dx, dy) < 1e-9:
            return 0.0
        best = None
        for i in range(len(poly)):
            a, b = poly[i], poly[(i + 1) % len(poly)]
            ex, ey = b[0] - a[0], b[1] - a[1]
            den = dx * ey - dy * ex
            if abs(den) < 1e-12:
                continue
            t = ((a[0] - c[0]) * ey - (a[1] - c[1]) * ex) / den
            w = ((a[0] - c[0]) * dy - (a[1] - c[1]) * dx) / den
            if t > 0 and -1e-9 <= w <= 1 + 1e-9:
                best = t if best is None else min(best, t)
        return 0.0 if best is None else min(1.0, 1.0 / best)

    def prism(poly, project, d0, d1):
        """Solid slab between depth d0 and d1: side walls plus a top cap."""
        return [fascia_bezel(poly, poly, project, d1, d0), surface_panel(poly, lambda u, v: project(u, v, d1))]

    def disc(project, c, radius, n=18):
        p0 = Vector(project(c[0], c[1], 0.0))
        mu = (Vector(project(c[0] + 0.01, c[1], 0.0)) - p0).length / 0.01
        mv = (Vector(project(c[0], c[1] + 0.01, 0.0)) - p0).length / 0.01
        return [(c[0] + radius / mu * math.cos(math.tau * i / n), c[1] + radius / mv * math.sin(math.tau * i / n))
                for i in range(n)]

    def dome(poly, project, base, height):
        c = centroid(poly)
        return surface_panel(poly, lambda u, v: project(u, v, base + height * (1 - radial_q(poly, c, (u, v)) ** 2)))

    def clip_poly(poly, axis, value, keep_above):
        out = []
        for i, a in enumerate(poly):
            b = poly[(i + 1) % len(poly)]
            in_a = (a[axis] >= value) == keep_above
            in_b = (b[axis] >= value) == keep_above
            if in_a:
                out.append(a)
            if in_a != in_b:
                t = (value - a[axis]) / (b[axis] - a[axis])
                out.append((a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t))
        return out

    def front_project(side):
        def project(u, v, d):
            x, y, z = body_point(nose, side * u, v)
            return x + d, y, z
        return project

    rear_projection_cache={}
    def rear_project(side):
        def project(u, v, d):
            x,y,z=body_point(tail,side*u,v)
            # The smooth analytic profile predicts the nominal part,
            # then seat it on the actually triangulated closure.
            key=(round(y,6),round(z,6))
            if key not in rear_projection_cache:
                pt,_,_,_=shell_before_ports.ray_cast(Vector((tail-.62,-z,y)),Vector((1,0,0)),.98)
                rear_projection_cache[key]=pt.x if pt is not None and abs(pt.x-x)<.088 else x
            return rear_projection_cache[key]-d,y,z
        return project

    def add_duct(prefix,outline,project,depth,mesh_fins=0):
        # Fender louvers sit directly over the steered tyre. Preserve the
        # genuine opening, but hold its backing and blades close to the lip.
        wheel_vent = prefix=="fender_vents"
        if wheel_vent:
            depth=min(depth,.026)
        # Clip blades to their seats rather than the smaller cooler core.
        # The few mm beyond the wall are hidden inside the rolled edge.
        socket=shrink(outline,.962)
        throat=shrink(outline,.82)
        # Upper lip is sealed into the painted body. Start this liner
        # behind that roll with a slight hidden overlap, not at the paint plane.
        add(prefix+"_walls","M_GT3DuctReturn",(.018,.021,.025,1),
            fascia_bezel(shrink(outline,.936),throat,project,
                         -.005 if prefix in ("main_grille","front_brake_duct") else -.014,-depth))
        if prefix == "bonnet_extractors":
            # Back-fold the liner through the return below the rolled
            # reveal. The duct must seat even away from a transverse seam.
            add(prefix+"_walls","M_GT3DuctReturn",(.018,.021,.025,1),
                fascia_bezel(shrink(outline,.936),shrink(outline,.886),project,-.014,-.012))
        core_color=(.145,.170,.188,1) if mesh_fins else (.029,.034,.038,1)
        # Keep full precision on exposed mouths. Hidden backs of the
        # small slots only need two radial bands to represent the curved core.
        rings, steps = (2, 3) if wheel_vent or prefix=="rear_wheel_duct" else (4, 6)
        if exterior=="ridge" and len(throat)>20: steps=1
        add(prefix+"_core","M_GT3CoolerCore",core_color,
            surface_panel(throat,lambda u,v:project(u,v,-depth),rings=rings,edge_steps=steps))
        if mesh_fins:
            low,high=(f(v for u,v in throat) for f in (min,max))
            for k in range(mesh_fins):
                v=low+(high-low)*(k+.55)/mesh_fins
                half=(high-low)*.15/mesh_fins
                fin=clip_poly(clip_poly(shrink(outline,.84),1,v-half,True),1,v+half,False)
                if len(fin)>=3:
                    add(prefix+"_fins","M_GT3CoolerFins",(.195,.218,.232,1),
                        surface_panel(fin,lambda u,v:project(u,v,-depth+.0025),rings=2,edge_steps=4))
        # Form real angled louvers and leave gaps between blades. They stay
        # inside the return, so they cannot turn into plates on the paint.
        if prefix in ("bonnet_extractors","fender_vents","rear_wheel_duct","front_brake_duct","mesa_lower_grille") or exterior=="ion":
            axis=0 if prefix in ("bonnet_extractors","fender_vents") else 1
            bonnet = prefix == "bonnet_extractors"
            if bonnet:
                count = {"crest": 7, "flare": 4, "ridge": 2, "mesa": 6, "ion": 4}[exterior]
            else:
                count = 1 if wheel_vent else 3 if prefix in ("front_brake_duct","rear_wheel_duct") else 6
            lo,hi=(op(p[axis] for p in throat) for op in (min,max))
            for k in range(count):
                pos=lo+(hi-lo)*(k+.55)/count
                span=(hi-lo)*(.31 if wheel_vent else .37 if bonnet else .22)/count
                blade=clip_poly(clip_poly(socket,axis,pos-span,True),axis,pos+span,False)
                if len(blade)<3: continue
                # On the bonnet, expose the upstream edges just under the
                # skin and leave free slots between successive blades.
                blade_base=-.010 if wheel_vent else -.021 if bonnet else -.029-depth*.28
                blade_tilt=.005 if wheel_vent else .014 if bonnet else .021
                if bonnet and exterior=="ridge":
                    # Two deep deflectors over the core, not a slatted grille.
                    blade_base,blade_tilt=-.050,.020
                lift=lambda a,b,off=0.:project(a,b,blade_base+blade_tilt*(((a,b)[axis]-pos)/span)+off)
                add(prefix+"_louvers","M_GT3Louver",(.049,.055,.061,1),surface_panel(blade,lift,rings=2))
                add(prefix+"_louvers","M_GT3Louver",(.049,.055,.061,1),
                    fascia_bezel(blade,blade,lambda a,b,d:lift(a,b,d),0.,-.003))


    lower_rear = RIDGE_LOWER_REAR if exterior=="ridge" and spec["name"]=="GT Ridge" else {}
    hood_cache={}
    def hood_project(x,z,depth):
        # Invert the same continuous body surface used to author the skin.
        # A raw BVH probe can hit panel seams and jump to underbody faces.
        k=(round(x,6),round(z,6))
        if k not in hood_cache and exterior=="ridge":
            # The slats reach over the fender crown, below the v=1 line.
            xs=x
            for _ in range(8):
                lo,hi=0.,13./skin.n
                for _ in range(26):
                    mid=.5*(lo+hi)
                    lo,hi=(mid,hi) if body_point(xs,*skin.uv(mid))[2]<abs(z) else (lo,mid)
                xp,y,_=body_point(xs,*skin.uv(lo))
                xs+=x-xp
            hood_cache[k]=y
        if k not in hood_cache:
            xs=x
            for _ in range(6):
                pw=body_point(xs,1.,1.)[2]
                u=max(-.999,min(.999,z/pw))
                xp,y,_=body_point(xs,u,1.)
                xs+=x-xp
            hood_cache[k]=y
        return x,hood_cache[k]+depth,z
    for prefix,polygon,depth in top_ducts:
        add_duct(prefix,polygon,hood_project,depth)
    if exterior=="mesa":
        add_duct("mesa_lower_grille",MESA_LOWER_GRILLE,front_project(1),.112,8)
    for side in (-1,1):
        brake_loop = FRONT_BRAKE_DUCTS[exterior]
        project_brake = front_project(side)
        if exterior in ("flare", "ion"):
            # On dipped bonnets, shrinking in parametric space puts the
            # cooler and louver tips through the chin. Build directly in
            # the YZ aperture plane shared with the seal, then sample depth.
            coords = [(z,y) for x,y,z in
                      (body_point(nose,u,v) for u,v in brake_loop)]
            brake_loop = [coords[i] for i in convex_hull_2d([Vector(q) for q in coords])]
            def project_brake(z, y, d):
                pt = shell_before_ports.ray_cast(Vector((nose+.32,-side*z,y)),
                                                 Vector((-1,0,0)),1.)[0]
                if pt is None:
                    raise ValueError((exterior,"unsupported brake liner",z,y))
                return pt.x+d, y, side*z
        add_duct("front_brake_duct",brake_loop,project_brake,.115,9)
        if exterior in REAR_END_VENTS and "build" not in lower_rear:
            vent, vent_project = REAR_END_VENTS[exterior], rear_project(side)
            add_duct("rear_wheel_duct",vent,vent_project,.125,3)

    head_floor = ("headlamp_reflectors", "M_GridReflector", reflector)
    head_bar = ("headlamp_elements", "M_GridHeadlight", light)
    head_barrel = ("headlamp_housings", "M_GridLens", lens)
    head_cover = ("headlamp_covers", "M_LampCoverClear", cover_clear)
    rear_floor = ("rear_lamp_housings", "M_GridRedLens", (0.047, 0.006, 0.009, 1.0))
    rear_bar = ("rear_lamps", "M_GridTaillight", red)
    rear_cover = ("rear_lamp_covers", "M_LampCoverRed", cover_red)

    outline = FRONT_GRILLES[exterior]
    for grille_side in ((-1, 1) if exterior=="ridge" else (1,)):
        proj = front_project(grille_side)
        # At the lip, each end of a blade disappears into its mounting
        # channel; the main portion bows forward between the two seats.
        inner = shrink(outline, .953)
        def vane(u,v,d):
            r = radial_q(outline, centroid(outline), (u,v))
            t = min(1., max(0., (r-.72)/.224))
            return proj(u,v,d-.045*t*t*(3-2*t))
        add_duct("main_grille",outline,proj,.156,14 if exterior=="ridge" and len(outline)>30 else 20)
        if exterior=="mesa":
            # A contiguous, folded honeycomb screen. Adjacent flat-sided
            # cells share their front edge, with the final columns let
            # into the frame. The two driving lamps sit ahead of this net.
            w, h = .032, .024
            for i in range(-11,12):
                x = i * 1.5 * w
                for j in range(-3,4):
                    v = .61 + (2*j + i%2)*h
                    if v < .476 or v > .744: continue
                    if abs(x) > .506+(v-.61)*.32: continue
                    outer = [(x-w,v),(x-w*.5,v-h),(x+w*.5,v-h),
                             (x+w,v),(x+w*.5,v+h),(x-w*.5,v+h)]
                    verts = [real_to_blender(*proj(u,z,d))
                             for poly,d in ((outer,-.053),(shrink(outer,.795),-.064))
                             for u,z in poly]
                    faces = [(k,(k+1)%6,(k+1)%6+6,k+6) for k in range(6)]
                    add("grille_vanes","M_GridVane",(.065,.069,.074,1),(verts,faces))
            # Mustang inboard projectors sit with the grille, not above it.
            for direction in (-1,1):
                ux=direction*.415; vy=.610
                ellipse=[(ux+.060*math.cos(k*math.tau/28),vy+.075*math.sin(k*math.tau/28)) for k in range(28)]
                inset=[(ux+.044*math.cos(k*math.tau/28),vy+.053*math.sin(k*math.tau/28)) for k in range(28)]
                add("headlamp_housings","M_GridLens",lens,fascia_bezel(ellipse,inset,proj,-.018,-.061))
                add("headlamp_reflectors","M_GridReflector",reflector,surface_panel(inset,lambda u,v:proj(u,v,-.052)))
                lit=[(ux+.025*math.cos(k*math.tau/20),vy+.032*math.sin(k*math.tau/20)) for k in range(20)]
                for piece in prism(lit,proj,-.056,-.047):
                    add("headlamp_elements","M_GridHeadlight",light,piece)
        elif variant == "crest":
            # Badge carrier and original mountain medallion.
            ring = disc(proj,(0.,.485),.105,36)
            hub = shrink(ring,.913)
            alloy = ("grille_vanes","M_GridVane",(.085,.092,.098,1.0))
            bright = ("headlamp_reflectors","M_GridReflector",reflector)
            add(*alloy,fascia_bezel(ring,ring,proj,.002,.030))
            add(*bright,fascia_bezel(ring,hub,proj,.030,.031))
            add(*alloy,fascia_bezel(ring,hub,proj,.018,.027))
            add(*alloy,surface_panel(hub,lambda u,v:proj(u,v,.027),rings=2,edge_steps=2))
            for lo,peak,hi in ((-.076,-.023,.033),(-.008,.031,.075)):
                mark=[(lo,.438),(peak,.559 if peak<0 else .511),(hi,.438)]
                for piece in prism(mark,proj,.025,.032):
                    add(*bright,piece)
            for k in range(-7, 8):
                u = k * .078
                poly = clip_poly(clip_poly(inner, 0, u-.008, True), 0, u+.008, False)
                if len(poly) >= 3:
                    for piece in prism(poly,vane,-.008,.019):
                        add("grille_vanes", "M_GridVane", (0.085, 0.092, 0.098, 1.0), piece)
        else:
            ribs = {"flare": (.246,.421), "ridge": (.473,), "ion": (.316,)}
            bands = [(v,v+(.044 if variant == "ridge" else .016)) for v in ribs.get(exterior,(.305,.56,.765))]
            if exterior in DESIGNS and variant == "ridge" and "ridge" in SIDE_SCOOPS:
                # Deep carbon crossbar behind each kidney and the slim upper shelf.
                skin_at=Coachwork(DESIGNS["ridge"],spec)
                bands=[tuple(skin_at.locate(nose,180.,h)[1] for h in pair) for pair in RIDGE_FRONT["ribs"]]
            for v,top in bands:
                poly = clip_poly(clip_poly(inner, 1, v, True), 1, top, False)
                if len(poly) >= 3:
                    for piece in prism(poly,vane,-.012,.014):
                        add("grille_vanes", "M_GridVane", (0.085, 0.092, 0.098, 1.0), piece)

    if "build" in lower_rear:
        built=lower_rear["build"]
        colours={"walls":("M_GT3DuctReturn",(.018,.021,.025,1)),"core":("M_GT3CoolerCore",(.029,.034,.038,1)),
                 "fins":("M_GT3CoolerFins",(.195,.218,.232,1)),"louvers":("M_GT3Louver",(.049,.055,.061,1))}
        for key,pieces in gt3_ridge_rear.corner_slot(built.outer).items():
            for verts,faces in pieces:
                add("rear_wheel_duct_"+key,*colours[key],([real_to_blender(*q) for q in verts],faces))
        channel=("M_RearChannel",(.021,.028,.034,1))
        rear_ax=-spec["dimensions"]["wheelbase"]*.5
        ride=spec["dimensions"]["ride_height_rear"]
        def metres(piece):
            return [real_to_blender(*q) for q in piece[0]],piece[1]
        add("rear_valence",*channel,metres(gt3_ridge_rear.bay_roof(built.lip)))
        add("rear_valence_back",*channel,metres(gt3_ridge_rear.bay_back(built.lip)))
        add("rear_diffuser",*channel,metres(gt3_ridge_rear.diffuser(rear_ax,ride)))
        for piece in gt3_ridge_rear.fins(rear_ax,ride):
            add("rear_diffuser_fins","M_RearCarbonSill",(.039,.046,.052,1),metres(piece))
    else:
        # A shared lip/return meshes with the body cut, then a 3D channel
        # opens below its upper rim.
        lip=REAR_MOUTH[exterior]
        throat=shrink(lip,.915)
        tunnel=shrink(lip,.816)
        project=rear_project(1)
        add("rear_valence","M_RearChannel",(.021,.028,.034,1),
            fascia_bezel(shrink(lip,.933),tunnel,project,-.022,-.212))
        add("rear_valence_back","M_RearChannel",(.021,.028,.034,1),
            surface_panel(tunnel,lambda u,v:project(u,v,-.212)))
        # Curved diffuser floor with segmented fin channels. Where exact
        # heights are not known this retains the existing wheel/track envelope.
        dw=spec["dimensions"]["width"]
        half=dw*{"crest":.412,"flare":.40,"ridge":.425,"mesa":.445,"ion":.441}[exterior]
        rear_ax=-spec["dimensions"]["wheelbase"]*.5
        ride=spec["dimensions"]["ride_height_rear"]
        exit_section=gt3_fidelity.exit_shape(exterior,body_point,tail,half)
        diff_verts=[]
        rows=13; cols=39
        def diffuser_at(q,t):
            # Delay full width until aft of the rear tyre. Peak sweep at the
            # exit follows the actual return of the bumper above each channel.
            h=q*q*(3.-2.*q)
            port=min(1.,max(0.,(q-.38)/.41))
            cut_width=.638+(half-.638)*port*port*(3.-2.*port)
            (x,y,z),_=exit_section(t)
            return (rear_ax+(x-rear_ax)*q,
                    ride+(y-ride)*h, min(half*(.82+.18*q),cut_width)*t)
        for j in range(rows):
            for k in range(cols):
                diff_verts.append(real_to_blender(*diffuser_at(j/(rows-1),2*k/(cols-1)-1)))
        add("rear_diffuser","M_RearChannel",(.021,.028,.034,1),(diff_verts,
             [(j*cols+k,j*cols+k+1,(j+1)*cols+k+1,(j+1)*cols+k)
              for j in range(rows-1) for k in range(cols-1)]))
        # Continue through the soft radius to the bumper: an integral
        # folded lip, not a horizontal shelf stuck on top of a second plate.
        channel, polygons = [], []
        for k in range(cols):
            t=k/(cols-1)*2.-1.
            (x,y,z),p=exit_section(t)
            for q in ((x+.007,y-.015,z),(x-.002,y-.009,z),(x,y,z),
                      (x+.008,y+.004,z),(.56*x+.44*p[0],.55*y+.45*p[1],.52*z+.48*p[2]),
                      (p[0]+.022,p[1]+.025,p[2])):
                channel.append(real_to_blender(*q))
            if k:
                for j in range(5):
                    a=(k-1)*6+j
                    polygons.append((a,a+1,a+7,a+6))
        add("rear_diffuser","M_RearChannel",(.021,.028,.034,1),(channel,polygons))

        positions={"crest":(-.85,-.56,-.28,0,.28,.56,.85),
                   "flare":(-.86,-.48,-.14,.14,.48,.86),
                   "ridge":(-.91,-.6,-.295,0,.295,.6,.91),
                   "mesa":(-.90,-.53,-.17,.17,.53,.90),
                   "ion":(-.91,-.64,-.34,0,.34,.64,.91)}[exterior]
        for t in positions:
            fins=[]
            for k in range(12):
                q=.18+.82*k/11
                x,y,z=diffuser_at(q,t)
                blade=gt3_fidelity.EXIT[exterior][0]-.062
                span=(.016+blade*q*q)*(1.-.08*abs(t)**3)
                fin_z=.009 if abs(t)<.8 else .012
                fins.extend(real_to_blender(x,y+dy,z+dz) for dy,dz in
                            ((.003,-fin_z),(.003,fin_z),(-span,fin_z),(-span,-fin_z)))
            polys=[(j*4+k,j*4+(k+1)%4,(j+1)*4+(k+1)%4,(j+1)*4+k)
                   for j in range(11) for k in range(4)]
            polys.extend(((0,3,2,1),(44,45,46,47)))
            add("rear_diffuser_fins","M_RearCarbonSill",(.039,.046,.052,1),(fins,polys))
    set_surface(get_or_create_material("M_RearCarbonSill",(.039,.046,.052,1)),.52,metallic=.20)
    set_surface(get_or_create_material("M_RearChannel",(.021,.028,.034,1)),.64,metallic=.12)
    set_surface(get_or_create_material("M_RearSatinInsert",(.037,.043,.052,1)),.55,metallic=.18)

    def pipe(center, axis, ellipse_r, length):
        # Open metal lip, inner soot-dark metal wall, and a shadow floor well
        # behind the opening. No coplanar disk in the mouth.
        dx,dy,dz=axis
        cx,cy,cz=center
        def project(scale,depth,a):
            k=ellipse_r[0]*scale*math.cos(a)
            h=ellipse_r[1]*scale*math.sin(a)
            return real_to_blender(cx-dz*k+dx*depth,cy+h,cz+dx*k+dz*depth)
        def rings(rows, cap=False):
            n=64
            verts=[project(r,d,math.tau*i/n) for r,d in rows for i in range(n)]
            faces=[(j*n+i,j*n+(i+1)%n,(j+1)*n+(i+1)%n,(j+1)*n+i)
                   for j in range(len(rows)-1) for i in range(n)]
            if cap: faces.append(tuple(range(len(verts)-n,len(verts))))
            return verts,faces
        add("exhaust_surrounds","M_GridExhaust",(.23,.195,.159,1),
            rings(((1.005,-.048),(1.005,-.010),(1.000,-.001),(.979,.001),(.948,-.001),
                   (.931,-.004),(.931,-.015))))
        add("exhaust_outlets","M_ExhaustSoot",(.004,.004,.004,1),
            rings(((.931,-.015),(.924,-.031),(.902,-length*.74),(.84,-length)),True))

    if exterior=="ion":
        for side in (-1,1):
            x,y,z=body_point(tail,side*.38,.452)
            pipe((x+.085,y,z),(-1,0,0),(.050,.041),.145)
    elif variant=="flare":
        p=body_point(tail,0,.479)
        for sign in (-1,1):
            pipe((p[0]-.024,p[1],sign*.059),(-1,0,0),(.054,.042),.108)
    else:
        for sign,(x,sa,sb) in side_ports.items():
            mid=body_point(x,*skin.uv((sa+sb)/2))
            p=(x,mid[1]-.004,mid[2]+(.004 if variant=="crest" else .012)*sign)
            size=(.054,.031) if variant=="crest" else (.071,.041)
            if exterior=="ridge" and "ridge" in SIDE_SCOOPS:
                p,size=(p[0],p[1],.978*sign),(.100,.0575)
            pipe(p,(0,0,sign),size,.104)

    def rolled_port(axis, direction, plane, center, shape):
        # The narrow roll is nearly flush. The remaining width is genuinely
        # sunk into the shell, not a raised rectangular face or floating frame.
        def coord(u,v,k):
            return (k,v,u) if axis==0 else (u,v,k)
        def sample(u,v):
            pos=Vector(real_to_blender(*coord(u,v,plane+direction*.36)))
            aim=Vector(real_to_blender(*coord(0.,0.,-direction)))
            hit,_,_,dist=shell_before_ports.ray_cast(pos,aim,.48)
            return plane+direction*(.36-dist) if hit is not None else plane

        verts,faces=[],[]
        for scale,depth in ((.974,-.024),(.966,-.034),(.958,-.048),(.950,-.068),
                            (.944,-.089),(.938,-.116),(.932,-.143)):
            for a,b in shape:
                u=center[0]+(a-center[0])*scale
                v=center[1]+(b-center[1])*scale
                k=sample(u,v)+direction*depth
                verts.append(real_to_blender(*coord(u,v,k)))
        n=len(shape)
        for r in range(6):
            for i in range(n):
                a,b=r*n+i,r*n+(i+1)%n
                c,d=b+n,a+n
                faces.extend(((a,b,c),(a,c,d)))
        faces.extend((6*n,6*n+i,6*n+i+1) for i in range(1,n-1))
        return verts,faces

    for args in outlets:
        add("exhaust_recess_trim","M_ExhaustRecess",(.006,.007,.008,1),rolled_port(*args))

    for side in (-1, 1):
        gt3_optics.front(exterior,side,nose,shell_before_ports,add,
            (("headlamp_housings_bezels","M_Carbon",carbon),head_floor,head_barrel,head_bar,head_cover))
        gt3_optics.rear(exterior,side,tail,body_skin,add,
            (("rear_lamp_housings_bezels","M_Carbon",carbon),rear_floor,rear_bar,rear_cover))
        if exterior=="crest":
            # Endurance lamps inside the cooling ducts with flow around them.
            project=front_project(side)
            for q in ((.764,.422),(.843,.385)):
                outer=disc(project,q,.033,18)
                inner=shrink(outer,.79)
                add(*head_floor,fascia_bezel(outer,inner,project,-.021,-.035))
                add(*head_barrel,fascia_bezel(outer,outer,project,-.021,-.117))
                add(*head_bar,dome(inner,project,-.035,.012))
        elif exterior=="ridge":
            lower=[(.67,.470),(.9,.45),(.958,.51),(.958,.68),(.864,.7),(.697,.63)]
            spots=[(u,.557) for u in (.775,.837,.899)]
            measured="ridge" in SIDE_SCOOPS
            if measured:
                skin_at=Coachwork(DESIGNS["ridge"],spec)
                lower=[skin_at.locate(nose,*q) for q in RIDGE_FRONT["fog"]]
                spots=[skin_at.locate(nose,*q) for q in ((855,398),(782,402),(709,408))]
            pocket("front_lamp_recesses",nose,side,lower,.92,*((.009,.007) if measured else (.016,.006)),"M_GridLens",lens)
            # Auxiliary endurance cluster: three small lens barrels, not a
            # repetition of the main daytime bars below the headlamp.
            project=front_project(side)
            for spot in spots:
                outer=disc(project,spot,.021,14)
                inner=shrink(outer,.67)
                add(*head_floor,fascia_bezel(outer,inner,project,.020,.013))
                add(*head_bar,dome(inner,project,.013,.007))

        # Side vent's rolled exterior is now part of the painted door.
        # Match its liner and inset vanes to the same rounded outline.
        def side_vent_project(x,y,depth):
            hit=shell_before_ports.ray_cast(Vector((x,-side*1.5,y)),Vector((0,side,0)),.75)[0]
            z=abs(hit.y) if hit is not None else width*.462
            return x,y,side*(z+depth)
        mouth=SIDE_SCOOPS.get(exterior,SIDE_MOUTH)
        inner_vent=shrink(mouth,.76)
        add("side_duct_walls","M_GT3DuctReturn",(.018,.021,.025,1),
            fascia_bezel(shrink(mouth,.91),inner_vent,side_vent_project,-.014,-.064))
        add("side_duct_core","M_GT3CoolerCore",(.052,.061,.068,1),
            surface_panel(inner_vent,lambda x,y:side_vent_project(x,y,-.064),rings=3,edge_steps=4))
        xmin,xmax=min(q[0] for q in inner_vent),max(q[0] for q in inner_vent)
        for x in ([xmin+(xmax-xmin)*i/6 for i in range(1,6)]
                  if exterior in SIDE_SCOOPS else (-.666,-.64,-.613,-.587,-.56)):
            blade=clip_poly(clip_poly(shrink(mouth,.864),0,x-.0025,True),0,x+.0025,False)
            if len(blade)>=3:
                add("side_duct_louvers","M_GT3Louver",(.049,.055,.061,1),
                    surface_panel(blade,lambda u,v:side_vent_project(u,v,-.045+(u-x)*1.7),rings=2))
        # A blade starts inside the bumper surface and tapers outward.
        winglets = ((.177,.115),(.243,.071)) if variant=="crest" else ((.158,.097),)
        if exterior=="crest":
            winglets = ((.161,.055),(.217,.043))
        elif exterior in DESIGNS:
            winglets = {"mesa": ((.143,.034),(.215,.030)),
                        "ion": ((.151,.043),),"ridge": ((.153,.006),),
                        "flare": ((.138,.036),)}[exterior]
        for height, span in winglets:
            stations=((-.48,.010),(-.407,.72),(-.314,1.),(-.205,.50),(-.15,.012))
            vv=[]
            for dx, frac in stations:
                x,_,z=body_point(nose+dx,side,.24)
                for thick in (0.,-.011):
                    vv.extend((real_to_blender(x,height+thick,z-side*.028),
                               real_to_blender(x+.058*frac,height+.046*frac+thick,z+side*span*frac)))
            ff=[]
            for i in range(len(stations)-1):
                a=i*4; b=a+4
                ff.extend([(a,b,b+1,a+1),(a+2,a+3,b+3,b+2),
                           (a,a+2,b+2,b),(a+1,b+1,b+3,a+3)])
            ff.extend([(0,1,3,2),(16,18,19,17)])
            if side<0: ff=[tuple(reversed(f)) for f in ff]
            add("front_canards","M_Carbon",carbon,(vv,ff))
        # Photos: compact raised AMG pod, 992 rounded pod and the much
        # smaller concave M4 EVO aero housing. Fit both to the door/quarter
        # window with a single tapered stem (not two detached rectangular bars).
        mx=cowl-{"crest":.21,"flare":.27,"ridge":.25,"mesa":.20,"ion":.19}[exterior]
        my=body_point(mx,side*.70,1)[1]+{"crest":.101,"flare":.102,"ridge":.078,"mesa":.073,"ion":.110}[exterior]
        mz=width*{"crest":.441,"flare":.443,"ridge":.437,"mesa":.440,"ion":.463}[exterior]
        bw,bh,bl={"crest":(.080,.040,.145),"flare":(.091,.043,.152),"ridge":(.067,.035,.113),
                  "mesa":(.091,.040,.150),"ion":(.071,.032,.160)}[exterior]
        if exterior=="ridge" and "ridge" in SIDE_SCOOPS:
            mx, my, mz = .345, .923, .935
            bw, bh, bl = .070, .070, .200
        n=28
        def hull(rows,cap_start=False,cap_end=False):
            vertices=[v for ring in rows for v in ring]
            faces=[(j*n+i,j*n+(i+1)%n,(j+1)*n+(i+1)%n,(j+1)*n+i)
                   for j in range(len(rows)-1) for i in range(n)]
            if cap_start:faces.append(tuple(reversed(range(n))))
            if cap_end:faces.append(tuple(range(len(vertices)-n,len(vertices))))
            return vertices,faces
        # Squared M4 pod as photographed from ahead: lateral, height in metres.
        pod=rounded_loop([(.866,.994),(.880,.856),(.972,.854),(.989,.880),(1.006,.966),(.990,.990)],.30)
        edge=[math.dist(a,b) for a,b in zip(pod,pod[1:]+pod[:1])]
        def pod_at(t):
            t*=sum(edge)
            for a,b,size in zip(pod,pod[1:]+pod[:1],edge):
                if t<=size: break
                t-=size
            f=min(1.,t/max(size,1e-9))
            return a[0]+(b[0]-a[0])*f,a[1]+(b[1]-a[1])*f
        def shell_ring(x,scale,shift=0.):
            if exterior=="ridge" and "ridge" in SIDE_SCOOPS:
                ring=[pod_at(i/n) for i in range(n)]
                # The pod narrows towards the car at its leading end.
                f=min(1.,max(0.,x/bl+.10)/.60)
                inward=.030*f*f*(3.-2.*f)
                return [real_to_blender(mx+x,my+shift+(b-my)*scale,side*(mz-inward+(a-mz)*scale)) for a,b in ring]
            result=[]
            for i in range(n):
                a=math.tau*i/n
                # The EVO's outer tip sweeps up, the Porsche softens to
                # an egg shape and the AMG retains a flatter top shoulder.
                width_t=math.cos(a)
                up=math.sin(a)
                lift=(.26 if variant=="ridge" else .09)*width_t
                shape=(1.-.07*up if variant=="flare" else 1.+.025*up)
                result.append(real_to_blender(mx+x+scale*.014*width_t,
                                              my+shift+bh*scale*(up+lift),
                                              side*(mz+bw*scale*width_t*shape)))
            return result
        pod_rows=((.52,.16,-.004),(.37,.59,-.002),(.16,.89,0),(0.,1.,0),(-.37,.99,0),
                  (-.48,.92,0),(-.52,.83,0),(-.47,.77,0))
        if exterior=="ridge" and "ridge" in SIDE_SCOOPS:
            pod_rows=((.55,.30,-.040),(.46,.66,-.020),(.28,.90,-.004),(0.,1.,0),(-.40,.99,0),
                      (-.48,.94,0),(-.50,.88,0),(-.45,.84,0))
        shell=hull([shell_ring(x*bl,s,dy) for x,s,dy in pod_rows],cap_start=True)
        add("mirror_caps","M_Body",(*style.paint,1.0),shell)
        # The deeper M4 pod holds its glass against the turned-in rim.
        glass=shell_ring(-.475*bl,.787) if not (exterior=="ridge" and "ridge" in SIDE_SCOOPS) else shell_ring(-.465*bl,.862)
        add("mirror_glass","M_GridMirror",(.19,.23,.26,1.0),(glass,[tuple(range(n) if side>0 else reversed(range(n)))]))
        rows=[]
        for k,(t,dx,dy,rx,ry) in enumerate(((0.,.034,-.057,.042,.024),(.14,.032,-.047,.039,.022),
                  (.40,.024,-.036,.030,.015),(.65,.019,-.033,.022,.013),(.83,.008,-.028,.020,.016),
                  (.94,-.004,-.018,.023,.020),(1.,-.015,-.003,.017,.017))):
            base=mz-.012
            mount=body_point(mx+.037,side*.759,1.)
            lateral=abs(mount[2])+(base-abs(mount[2]))*t
            # The first section is embedded across the painted door top.
            # The last is inside the pod, not just below its lower skin.
            base_y=mount[1]-.009
            yy=base_y+(my-base_y)*t+(dy+.057*(1-t))*.46
            rows.append([real_to_blender(mx+dx+rx*math.cos(math.tau*i/n),yy+ry*math.sin(math.tau*i/n),
                                         side*lateral) for i in range(n)])
        if exterior=="ridge" and "ridge" in SIDE_SCOOPS:
            # One flat blade carries the pod straight out from the door top.
            rows=[[real_to_blender(.385+rx*math.cos(math.tau*i/n),.879+ry*math.sin(math.tau*i/n),side*lateral)
                   for i in range(n)] for lateral,rx,ry in
                  ((.735,.078,.020),(.79,.068,.022),(.85,.058,.022),(.905,.050,.020))]
            # Its dark foot stands on the door top at the base of the pillar.
            add("mirror_stems","M_Carbon",carbon,build_box((.385,.848,side*.744),.105,.080,.014))
        add("mirror_stems","M_Carbon",carbon,hull(rows,cap_start=True,cap_end=True))
        add("rocker_blades", "M_Carbon", carbon,
            build_box((0, 0.127, side * width * 0.438), wheelbase * 0.66, 0.036, width * 0.072))

        # Even the pre-opening flank differs from the analytic loft near
        # door returns. Probe the triangulated sheet and form a turned lip
        # into it. Thickness is in metres along the car lateral axis.
        def side_panel(x,v,lift):
            return side_vent_project(x,body_point(x,side,v)[1],lift)

        if variant=="crest":
            handle=([(-.75,.789),(-.59,.789),(-.58,.823),(-.75,.823)] if exterior=="crest"
                    else [(-.75,.49),(-.59,.49),(-.58,.515),(-.75,.515)])
            if exterior=="mesa":
                handle=[(-.683,.73),(-.503,.73),(-.489,.760),(-.671,.763)]
        else:
            seam=-.78 if variant=="flare" else -.86
            handle=[(seam+.40,.733),(seam+.53,.733),(seam+.54,.758),(seam+.40,.758)]
        rim=rounded_loop(handle,.32)
        face=shrink(rim,.923)
        pad=("door_handles","M_Carbon",carbon)
        add(*pad,fascia_bezel(rim,rim,side_panel,-.004,.002))
        add(*pad,fascia_bezel(rim,face,side_panel,.002,.005))
        add(*pad,surface_panel(face,lambda x,v:side_panel(x,v,.005),rings=2))
        # Side stripe is a narrow recessed-looking rolled trim, not a
        # single 1.25 m hovering plane. Follow the door in short segments.
        rail=("door_shutlines","M_GridDuct",duct)
        xs=[-.70+1.25*i/22 for i in range(23)]
        verts=[real_to_blender(*side_panel(x,v,d)) for x in xs
               for v,d in ((.150,-.004),(.151,.001),(.159,.001),(.160,-.004))]
        faces=[(a,a+4,a+5,a+1) for i in range(len(xs)-1) for a in range(4*i,4*i+3)]
        add(*rail,(verts,faces))

    return assemble_details(parts, exterior)


def assemble_details(parts, exterior):
    """Join the collected pieces per part and set the shared detail materials."""
    carbon = (0.016, 0.019, 0.024, 1.0)
    lens = (0.018, 0.022, 0.031, 1.0)
    light = (0.74, 0.88, 1.0, 1.0)
    red = (0.61, 0.015, 0.029, 1.0)
    reflector = (0.30, 0.32, 0.36, 1.0)
    cover_clear = (0.33, 0.43, 0.54, 0.09)
    cover_red = (0.18, 0.009, 0.014, 0.20)
    objects = []
    for (name, material, color), geometry in parts.items():
        obj = merge_parts(name, geometry, material, color)
        if name in ("exhaust_surrounds", "exhaust_outlets", "exhaust_recess_trim", "rear_valence"):
            for poly in obj.data.polygons:
                poly.use_smooth = name!="exhaust_outlets" or len(poly.vertices)<8
        if name in ("headlamp_covers","rear_lamp_covers"):
            for poly in obj.data.polygons:
                poly.use_smooth = True
        if name == "fender_vents_louvers":
            # Bent blades: round along their length, crisp at the edges.
            for poly in obj.data.polygons:
                poly.use_smooth = True
            obj.data.set_sharp_from_angle(angle=math.radians(40.))
        if name == "mirror_caps":
            for poly in obj.data.polygons:
                poly.use_smooth = len(poly.vertices) == 4
        objects.append(obj)
    set_surface(get_or_create_material("M_Carbon", carbon), 0.43)
    set_surface(get_or_create_material("M_GT3DuctReturn",(.018,.021,.025,1)),.62)
    set_surface(get_or_create_material("M_GT3CoolerCore",(.145,.170,.188,1)),.78,metallic=.16)
    set_surface(get_or_create_material("M_GT3CoolerFins",(.195,.218,.232,1)),.62,metallic=.21)
    set_surface(get_or_create_material("M_GT3Louver",(.049,.055,.061,1)),.58,metallic=.19)
    if exterior in ("ridge", "crest", "mesa", "ion"):
        # Black mesh and bare carbon fill the grilles and the lower ducts.
        for name, shade in (("M_GT3CoolerFins",.026),("M_GT3CoolerCore",.016),("M_GridVane",.030 if exterior == "ridge" else .20)):
            get_or_create_material(name,(shade,)*3+(1.,)).node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (shade,shade*1.05,shade*1.15,1.)
    set_surface(get_or_create_material("M_GridLens", lens), 0.20, metallic=0.27, coat=0.50)
    set_surface(get_or_create_material("M_GridHeadlight", light), 0.24, coat=0.35)
    set_surface(get_or_create_material("M_GridTaillight", red), 0.27, coat=0.40)
    set_surface(get_or_create_material("M_GridMirror"), 0.17, metallic=0.80)
    set_surface(get_or_create_material("M_GridExhaust"), 0.44, metallic=0.72)
    set_surface(get_or_create_material("M_ExhaustRecess"), 0.94, metallic=0.0)
    set_surface(get_or_create_material("M_ExhaustSoot"), 0.97, metallic=0.0)
    set_surface(get_or_create_material("M_GridRearSatin"), 0.88, metallic=0.0)
    for name in ("M_GridRearSatin","M_ExhaustRecess","M_ExhaustSoot"):
        get_or_create_material(name).node_tree.nodes["Principled BSDF"].inputs["Specular IOR Level"].default_value=.07
    set_surface(get_or_create_material("M_GridRedLens"), 0.20, metallic=0.12, coat=0.58)
    set_surface(get_or_create_material("M_GridReflector", reflector), 0.16, metallic=0.85)
    for cover_name, cover_color_rgba in (("M_LampCoverClear", cover_clear), ("M_LampCoverRed", cover_red)):
        cover_mat = get_or_create_material(cover_name, cover_color_rgba)
        set_surface(cover_mat, 0.05, coat=0.0)
        cover_mat.node_tree.nodes.get("Principled BSDF").inputs["Alpha"].default_value = cover_color_rgba[3]
        cover_mat.diffuse_color = cover_color_rgba
    return objects


def measured_details(fit, exterior):
    """Fittings of a photo-measured car, authored in model metres."""
    parts = {}

    def add(name, material, color, geometry):
        verts, faces = geometry
        parts.setdefault((name, material, color), []).append(([real_to_blender(*v) for v in verts], faces))
    MEASURED_PARTS[exterior].fittings(fit, add)
    for name, shade, rough, metal in (("M_RearCarbonSill",(.039,.046,.052,1),.52,.20),("M_RearChannel",(.021,.028,.034,1),.64,.12),
                                      ("M_RearSatinInsert",(.037,.043,.052,1),.55,.18)):
        set_surface(get_or_create_material(name,shade),rough,metallic=metal)
    return assemble_details(parts, exterior)


def measured_wing(fitted, body_mesh):
    body_mesh.calc_loop_triangles()
    tree = BVHTree.FromPolygons([v.co for v in body_mesh.vertices],
                                [p.vertices for p in body_mesh.loop_triangles], all_triangles=True)

    def ray(p, d):
        q, n, _, _ = tree.ray_cast(Vector((p[0], -p[2], p[1])), Vector((d[0], -d[2], d[1])))
        return Vector((q.x, q.z, -q.y)), Vector((n.x, n.z, -n.y))
    pieces = fitted.wing_parts()
    pieces["rear_wing_stays"] = fitted.swan_necks(ray)
    return [merge_parts(name, [([real_to_blender(*v) for v in verts], faces) for verts, faces in rows],
                        "M_Carbon", (0.02, 0.02, 0.02, 1.0)) for name, rows in pieces.items()]


def build_vehicle(spec, warnings, variant=None):
    if variant is not None:
        spec = deepcopy(spec)
        if variant in DESIGNS and spec.get("name") == "GT " + variant.capitalize():
            DESIGNS[variant].prepare_visual_spec(spec)
    dims = spec["dimensions"]
    visual = spec["visual"]
    bp = visual["body_profile"]
    tyre = spec["tyre"]
    livery = visual.get("livery", {})
    base_color = tuple(livery.get("base_color", [0.6, 0.6, 0.6])) + (1.0,)

    wheelbase = dims["wheelbase"]
    width = dims["width"]
    sill = bp["sill_height"]
    roof_h = bp["roof_height"]
    nose_h = bp["nose_height"]

    front_axle_x = wheelbase / 2.0
    rear_axle_x = -wheelbase / 2.0
    nose_x = front_axle_x + dims["front_overhang"]
    tail_x = rear_axle_x - dims["rear_overhang"]

    deck_h = sill + 0.35 * (roof_h - sill)

    # Key stations for the body loft, tail to nose.
    key_stations = [
        {"x": tail_x, "half_width": width * 0.30, "y_bottom": sill * 0.35, "y_top": nose_h * 0.80},
        {"x": rear_axle_x, "half_width": width / 2.0, "y_bottom": dims["ride_height_rear"], "y_top": deck_h},
        {"x": bp["roof_end_x"], "half_width": bp["cabin_width"] / 2.0, "y_bottom": sill, "y_top": roof_h},
        {"x": bp["roof_start_x"], "half_width": bp["cabin_width"] / 2.0, "y_bottom": sill, "y_top": roof_h},
        {"x": front_axle_x, "half_width": width / 2.0, "y_bottom": dims["ride_height_front"], "y_top": deck_h},
        {"x": nose_x, "half_width": width * 0.28, "y_bottom": dims["ride_height_front"] * 0.4, "y_top": nose_h},
    ]
    for i in range(len(key_stations) - 1):
        if key_stations[i]["x"] >= key_stations[i + 1]["x"]:
            raise SpecError(
                "visual.body_profile.roof_start_x/roof_end_x are inconsistent "
                "with dimensions.wheelbase/front_overhang/rear_overhang "
                "(body loft stations are not monotonically increasing in x)"
            )

    exterior = variant
    if variant is not None:
        objects = build_grid_body(spec, variant)
        variant = GRID_ARCHETYPE.get(variant,variant)
    else:
        objects = []
        body_stations = interpolate_stations(key_stations, BODY_KEY_SUBDIV)
        body_verts, body_faces = build_loft(body_stations, BODY_SEGMENTS)
        objects.append(make_object("body", body_verts, body_faces, "M_Body", base_color))

        # Glass: the cabin greenhouse band only, slightly inset from the body.
        glass_key = [
            {"x": bp["roof_end_x"], "half_width": bp["cabin_width"] * 0.48, "y_bottom": sill * 1.05, "y_top": roof_h * 0.985},
            {"x": bp["roof_start_x"], "half_width": bp["cabin_width"] * 0.48, "y_bottom": sill * 1.05, "y_top": roof_h * 0.985},
        ]
        glass_stations = interpolate_stations(glass_key, GLASS_KEY_SUBDIV)
        glass_verts, glass_faces = build_loft(glass_stations, GLASS_SEGMENTS)
        objects.append(make_object("glass", glass_verts, glass_faces, "M_Glass", (0.05, 0.08, 0.10, 0.35)))

    # Cockpit floor: simple flat panel, onboard-camera reference plane.
    floor_y = sill * 0.30
    floor_half_w = bp["cabin_width"] * 0.45
    fv = [
        real_to_blender(bp["roof_end_x"], floor_y, -floor_half_w),
        real_to_blender(bp["roof_start_x"], floor_y, -floor_half_w),
        real_to_blender(bp["roof_start_x"], floor_y, floor_half_w),
        real_to_blender(bp["roof_end_x"], floor_y, floor_half_w),
    ]
    objects.append(make_object("cockpit_floor", fv, [(0, 1, 2, 3)], "M_Carbon", (0.02, 0.02, 0.02, 1.0)))

    # Front splitter: thin blade occupying the last `front_splitter_depth`
    # of the nose, so it never extends beyond dimensions.length.
    splitter_depth = bp["front_splitter_depth"]
    sv, sf = build_box(
        center=(nose_x - splitter_depth / 2.0, dims["ride_height_front"] * 0.5, 0.0),
        size_x=splitter_depth,
        size_y=0.014,
        size_z=width,
    )
    if variant is not None:
        style = GRID_VARIANTS[exterior]
        lip_width = width * (style.nose_width + 0.018)
        outline = []
        for index in range(33):
            u = index/16. - 1.
            outline.append((nose_x - style.nose_sweep * abs(u) ** 3, lip_width * u))
        outline += [(nose_x - splitter_depth - style.nose_sweep, lip_width),
                    (nose_x - splitter_depth - style.nose_sweep, -lip_width)]
        lip_skin = None
        if exterior in DESIGNS and spec["name"]=="GT "+exterior.capitalize():
            # Trace the actual forward quarter, not the old donor's
            # sweep. Carry the outside corner behind the arch return.
            lip_skin = coachwork(exterior,spec)
            lip_width, depth, bow = {
                "crest": (.993,.557,.066), "flare": (.982,.555,.050), "ridge": (1.004,.498,.055),
                "mesa": (1.005,.561,.058), "ion": (.998,.573,.062),
            }[exterior]
            outline=[]
            for i in range(49):
                t=i/24.-1.
                px,_,_=lip_skin.point(nose_x,t,.0)
                x=min(nose_x,px+bow-.018*abs(t)**6)
                outline.append((x,lip_width*t))
            if exterior=="ridge":
                # Straight leading edge between the kidneys' outer edges,
                # then swept back round the corners (length 5.02 m overall).
                lip_width, depth = 1.022, .552
                outline=[]
                for i in range(49):
                    z=lip_width*(i/24.-1.)
                    outline.append((2.365-.285*max(0.,(abs(z)-.58)/.442)**1.7,z))
            outline.extend([(nose_x-depth,lip_width),(nose_x-depth,-lip_width)])
        center_y = .066 if lip_skin and exterior=="ridge" else dims["ride_height_front"] * 0.5
        sv = [real_to_blender(x, center_y + dy, z) for dy in (-0.010, 0.010) for x, z in outline]
        count = len(outline)
        sf = [tuple(range(count)), tuple(range(count, 2 * count))]
        for i in range(count):
            next_i = (i + 1) % count
            sf.append((i, next_i, next_i + count, i + count))
        # Canards: two small raked winglets per side at the bumper corners.
        canards = [(sv, sf)]
        # Upturned front lip along the curved leading edge.
        front_pts = outline[:-2]
        lv, lf = [], []
        for x, z in front_pts:
            lv += [real_to_blender(x, center_y - 0.010, z), real_to_blender(x, center_y + 0.034, z),
                   real_to_blender(x - 0.014, center_y + 0.034, z), real_to_blender(x - 0.014, center_y - 0.010, z)]
        for i in range(len(front_pts) - 1):
            a, b = i * 4, (i + 1) * 4
            lf += [(a, a + 1, b + 1, b), (a + 1, a + 2, b + 2, b + 1), (a + 2, a + 3, b + 3, b + 2)]
        canards.append((lv, lf))
        # Continuous swept air dam seals the 6 cm gap between the old flat
        # blade and the bottom of the nose. Roll into the leading edge and
        # bury the top in the bumper. Keep clear of the brake ducts.
        dam_v, dam_f = [], []
        for index,(x,z) in enumerate(front_pts):
            if lip_skin:
                u=index/24.-1.
                px,h,pz=lip_skin.point(nose_x,u,.0)
                # The dam ends inside the blade, or a keel's depth under the
                # raised M4 blade where the flat floor takes over.
                keel=.047 if exterior=="ridge" else center_y
                dam_v.extend(real_to_blender(px+dx,y,pz) for dx,y in
                             ((-.059,keel),(.004,keel),(.010,.057),
                              (.005,.075),(-.006,h+.018),(-.051,h+.018)))
                continue
            z *= .925
            setback = .105 if exterior == "mesa" else .076
            if exterior == "mesa":
                setback += .103 * (z/lip_width)**2
            dam_v.extend(real_to_blender(x-setback+dx, y, z) for dx,y in
                         ((-.032,.042),(.016,.042),(.013,.061),(.004,.078),
                          (0.,.121),(-.032,.121)))
        for row in range(len(front_pts)-1):
            for i in range(6):
                j, k = row*6+i, row*6+(i+1)%6
                dam_f.append((j,k,k+6,j+6))
        end = (len(front_pts)-1)*6
        dam_f.extend((tuple(range(6)),tuple(range(end,end+6))))
        canards.append((dam_v,dam_f))
        if lip_skin:
            # Close beneath both corners, between the faired dam
            # and the aft end of the blade. The shaped winglets are
            # already in front_canards: do not duplicate them as boxes.
            # The M4 blade runs back level with the tyre; its upright fence
            # has to stop earlier to clear the wheel at full lock.
            fence=.470 if exterior=="ridge" else depth
            for side in (-1,1):
                v,f=[],[]
                for j in range(17):
                    u=j/16.
                    x,h,z=lip_skin.point(nose_x-fence*u,side*.985,.0)
                    for dy,dz in ((center_y,-.056),(center_y,.013),(h+.014,.003),(h+.014,-.056)):
                        v.append(real_to_blender(x,dy,z+side*dz))
                    if j:
                        a=(j-1)*4
                        f.extend((a+i,a+(i+1)%4,a+(i+1)%4+4,a+i+4) for i in range(4))
                f.extend([(0,3,2,1),(64,65,66,67)])
                canards.append((v,f))
        for side in (() if lip_skin else (-1, 1)):
            for k, (dx, dy) in enumerate(((0.20, 0.085), (0.31, 0.135))):
                canards.append(build_box((nose_x - dx - style.nose_sweep * 0.5, center_y + dy, side * (lip_width - 0.050)),
                                         0.13, 0.007, 0.105, angle_z=-0.22))
        sv, sf = merge_parts_data(canards)
    fitted = MEASURED_PARTS.get(exterior) if variant is not None and spec["name"] in BODIES else None
    if fitted is None:
        objects.append(make_object("front_splitter", sv, sf, "M_Carbon", (0.02, 0.02, 0.02, 1.0)))

    if variant is None:
        # Rear diffuser: raked panel from the rear axle to the tail, rising to
        # visual.body_profile.diffuser_height, with a few ribs (fins).
        diffuser_h = bp["diffuser_height"]
        ramp_len = tail_x - rear_axle_x  # negative-going; abs is the span
        diff_thickness = 0.012
        diffuser_half_width = width * 0.5 if variant is None else width * (GRID_VARIANTS[exterior].tail_width - 0.016)
        top = [
            real_to_blender(rear_axle_x, dims["ride_height_rear"], -diffuser_half_width),
            real_to_blender(tail_x, diffuser_h, -diffuser_half_width),
            real_to_blender(tail_x, diffuser_h, diffuser_half_width),
            real_to_blender(rear_axle_x, dims["ride_height_rear"], diffuser_half_width),
        ]
        bottom = [
            real_to_blender(rear_axle_x, dims["ride_height_rear"] - diff_thickness, -diffuser_half_width),
            real_to_blender(tail_x, diffuser_h - diff_thickness, -diffuser_half_width),
            real_to_blender(tail_x, diffuser_h - diff_thickness, diffuser_half_width),
            real_to_blender(rear_axle_x, dims["ride_height_rear"] - diff_thickness, diffuser_half_width),
        ]
        dv = top + bottom
        df = [
            (0, 1, 2, 3),
            (4, 7, 6, 5),
            (0, 4, 5, 1),
            (1, 5, 6, 2),
            (2, 6, 7, 3),
            (3, 7, 4, 0),
        ]
        diffuser_parts = [(dv, df)]
        n_fins = 5
        for i in range(n_fins):
            fz = -diffuser_half_width + 2 * diffuser_half_width * (i + 0.5) / n_fins
            fin_v, fin_f = build_box(
                center=(rear_axle_x + ramp_len * 0.5, (dims["ride_height_rear"] + diffuser_h) * 0.5, fz),
                size_x=abs(ramp_len) * 0.96,
                size_y=diffuser_h * 0.5,
                size_z=width * 0.02,
            )
            diffuser_parts.append((fin_v, fin_f))
        objects.append(merge_parts("rear_diffuser", diffuser_parts, "M_Carbon", (0.02, 0.02, 0.02, 1.0)))

    # Rear wing + end plates.
    rw = visual.get("rear_wing", {})
    if fitted:
        objects.extend(measured_wing(fitted, next(o.data for o in objects if o.name=="body")))
    elif rw.get("enabled", False):
        span = rw["span"]
        chord = rw["chord"]
        thickness = chord * 0.08
        body_h_here = field_at_x(key_stations, rw["offset_x"], "y_top")
        wing_cy = body_h_here + rw["height_above_body"] + thickness / 2.0
        if variant is not None and exterior in DESIGNS and spec.get("name")=="GT "+exterior.capitalize():
            # The old rise was relative to a prototype deck and buried
            # the supports. The new supports ray-fit the actual deck below.
            wing_cy=DESIGNS[exterior].wing
        carbon = (0.02, 0.02, 0.02, 1.0)
        wx=rw["offset_x"]
        if variant is None:
            # Main plane and a steeper upper flap, both cambered sections with a Gurney lip,
            # merged into the one "rear_wing" part so the existing scene actors still match.
            wing_parts = [build_airfoil((rw["offset_x"], wing_cy, 0.0), chord, 0.07, 0.05, span, rw["angle"]),
                          build_airfoil((rw["offset_x"] - chord * 0.30, wing_cy + chord * 0.20, 0.0),
                                        chord * 0.55, 0.06, 0.06, span * 0.98, rw["angle"] + 0.30),
                          build_box((rw["offset_x"] - chord * 0.5, wing_cy + chord * 0.04, 0.0),
                                    0.006, chord * 0.07, span)]
            objects.append(merge_parts("rear_wing", wing_parts, "M_Carbon", carbon))
            # Swan-neck uprights: a post from the deck, then a bracket reaching up to the plane.
            deck = body_h_here - 0.02
            post_top = wing_cy - thickness / 2.0
            stays = []
            for side in (-1, 1):
                z = side * span * 0.22
                stays.append(build_box((rw["offset_x"] + chord * 0.12, (post_top + deck) / 2.0, z),
                                       chord * 0.08, post_top - deck, 0.026))
                stays.append(build_box((rw["offset_x"] - chord * 0.02, post_top + chord * 0.06, z),
                                       chord * 0.46, chord * 0.05, 0.022, angle_z=-0.35))
            stays.append(build_box((rw["offset_x"] + chord * 0.10, (post_top + deck) / 2.0, 0.0),
                                   chord * 0.10, post_top - deck, 0.034))      # centre pylon
            for side in (-1, 1):                                                # endplate strakes
                for k in range(3):
                    stays.append(build_box((rw["offset_x"] - chord * (0.05 + 0.17 * k), wing_cy + chord * (0.10 + 0.10 * k),
                                            side * (span / 2.0 + 0.011)), chord * 0.14, chord * 0.035, 0.008))
        else:
            # Customer GT3s: a continuous mainplane, a small trailing Gurney
            # lip, and two real mounting plates. Porsche and BMW suspend
            # their wing from above; the formerly generic centre pylon
            # was not supported by the reference photos.
            main=build_airfoil((wx,wing_cy,0.),chord,.078,.042,span,rw["angle"],samples=24)
            trailing_x=wx-math.cos(rw["angle"])*chord*.5
            trailing_y=wing_cy+math.sin(rw["angle"])*chord*.5
            lip=.004 if variant=="flare" else .007
            measured=exterior=="ridge" and spec["name"]=="GT Ridge"
            if measured:
                # Three-dimensional plane: the leading edge rises between
                # the stays, the trailing edge stays level.
                main=ridge_wing()
                trailing_x,trailing_y,lip,span=-2.628,1.312,.008,1.812
            objects.append(merge_parts("rear_wing",[main,build_box(
                (trailing_x+.0015,trailing_y+lip*.45,0.),.004,lip,span*.997)],"M_Carbon",carbon))
            body_mesh=next(o.data for o in objects if o.name=="body")
            body_mesh.calc_loop_triangles()
            tree=BVHTree.FromPolygons([v.co for v in body_mesh.vertices],
                                      [p.vertices for p in body_mesh.loop_triangles],all_triangles=True)
            wing_mesh=BVHTree.FromPolygons(main[0],main[1],all_triangles=False)
            stays=[]
            for sign in (-1,1):
                z=sign*span*({"crest":.226,"flare":.224,"ridge":.265,"mesa":.237,"ion":.186}[exterior])
                x=wx+chord*{"crest":.24,"flare":.76,"ridge":.69,"mesa":.72,"ion":.735}[exterior]
                deck_pt,_,_,_=tree.ray_cast(Vector((x,-z,2.5)),Vector((0.,0.,-1.)))
                deck_y=deck_pt.z if deck_pt is not None else body_h_here
                land=wx+chord*(.12 if variant=="crest" else .11)
                from_above=exterior!="crest"
                inc=wing_mesh.ray_cast(Vector((land,-z,2.5 if from_above else .4)),
                                       Vector((0.,0.,-1. if from_above else 1.)))[0]
                contact=inc.z if inc is not None else wing_cy
                heel = {"crest":0., "flare":.095,"ridge":.078,"mesa":.187,"ion":.135}[exterior]
                if measured:
                    z=sign*.585; x=-2.022; heel=.200
                    foot=[tree.ray_cast(Vector((px,-z,2.5)),Vector((0.,0.,-1.)))[0].z for px in (-1.992,-2.255)]
                    stays.append(gt3_fidelity.wing_plinth(tree,Vector,exterior,x,z,heel))
                    seat=[wing_mesh.ray_cast(Vector((px,-z,2.5)),Vector((0.,0.,-1.)))[0].z-.004 for px in (-2.325,-2.412)]
                    stays.append(build_plate([(-1.992,foot[0]-.005),(-2.123,1.351),(-2.136,1.371),(-2.160,1.385),
                        (-2.208,1.392),(-2.330,1.392),(-2.373,1.380),(-2.418,1.345),(-2.412,seat[1]),(-2.325,seat[0]),
                        (-2.318,1.338),(-2.271,1.342),(-2.224,1.318),(-2.200,1.266),(-2.189,1.046),
                        (-2.212,.950),(-2.255,foot[1]-.005)],z,.018))
                    continue
                stays.append(gt3_fidelity.wing_plinth(tree,Vector,exterior,x,z,heel))
                if from_above:
                    # Sweep forward of the leading edge and then twist the
                    # high shoulder back over it, dropping onto its top face.
                    brow=wing_cy+{"flare":.064,"ridge":.052,"mesa":.085,"ion":.061}[exterior]
                    # Triangulate down to a rear fastening shoe on
                    # the lower deck rather than a rectangular pillar.
                    anchor=tree.ray_cast(Vector((x-heel,-z,2.5)),Vector((0.,0.,-1.)))[0]
                    heel_y=anchor.z if anchor is not None else deck_y
                    poly=[(x-heel,heel_y-.005),(x+.033,deck_y-.003),(x+.032,brow-.035),
                          (x+.021,brow-.010),(x+.004,brow),(land+.004,brow-.006),
                          (land-.025,brow-.024),(land-.028,contact-.004),
                          (land+.013,contact-.004),(land+.022,brow-.033),
                          (x-.020,brow-.032),(x-.025,brow-.043),
                          (x-heel+.069,heel_y+.037)]
                else:
                    # The AMG reference shows the slim stands supporting the
                    # plane from below, not a third stand at its centre.
                    poly=[(x-.032,deck_y-.003),(x+.031,deck_y-.003),
                          (land+.025,contact+.004),(land-.028,contact+.004)]
                stays.append(build_plate(poly,z,.019 if variant=="flare" else .020))
        objects.append(merge_parts("rear_wing_stays", stays, "M_Carbon", carbon))

        # Swept, tapered endplates: low and long at the leading edge, tall at the trailing edge.
        wx = rw["offset_x"]
        plate_outline = [(wx + chord * 0.52, wing_cy - chord * 0.22), (wx - chord * 0.62, wing_cy - chord * 0.30),
                         (wx - chord * 0.66, wing_cy + chord * 0.60), (wx - chord * 0.28, wing_cy + chord * 0.62),
                         (wx + chord * 0.30, wing_cy + chord * 0.22)]
        if variant=="crest" and spec.get("name")=="GT Crest":
            plate_outline = [(wx+dx,wing_cy+dy) for dx,dy in (
                (.143,-.052),(-.173,-.075),(-.181,.072),(-.173,.091),
                (-.143,.097),(.117,.056),(.143,.023))]
        elif exterior in DESIGNS:
            # The Porsche plate runs nearly level at the top, the M4 has
            # a small clipped tip, the Mustang sweeps down towards the
            # nose, and the wedge has a flared trapezoid aft sidewall.
            offsets = {
                "flare": ((.137,-.069),(-.173,-.079),(-.164,.096),(.098,.097),(.144,.048)),
                "ridge": ((.133,-.062),(-.166,-.080),(-.176,.055),(-.132,.094),(.075,.064),(.142,.014)),
                "mesa": ((.143,-.055),(-.167,-.090),(-.167,.080),(-.112,.097),(.091,.062),(.143,.01)),
                "ion": ((.138,-.079),(-.181,-.104),(-.194,.093),(-.112,.113),(.114,.054)),
            }[exterior]
            plate_outline=[(wx+dx,wing_cy+dy) for dx,dy in offsets]
        for side, z in (("l", -span / 2.0), ("r", span / 2.0)):
            pv, pf = build_plate(plate_outline, z, 0.010)
            if exterior=="ridge" and spec["name"]=="GT Ridge":
                # Kinked top edge, long tail and a lower edge leaning inboard.
                pv, pf = build_plate([(-2.214,1.315),(-2.225,1.323),(-2.468,1.323),(-2.514,1.295),
                    (-2.626,1.326),(-2.637,1.320),(-2.635,1.194),(-2.447,1.079),(-2.422,1.073),
                    (-2.306,1.073),(-2.212,1.138)],0.,.008)
                sign=-1. if side=="l" else 1.
                pv=[(px,py-sign*(.917-.036*(1.323-ph)/.25),ph) for px,py,ph in pv]
            objects.append(make_object(f"rear_wing_endplate_{side}", pv, pf, "M_Carbon", (0.02, 0.02, 0.02, 1.0)))
    else:
        warnings.append("rear_wing.enabled is false; wing and end plates were not generated")

    # Wheels, tyres, brake discs, calipers — one set per corner.
    wheel_visual = visual.get("wheel", {})
    spoke_count = int(wheel_visual.get("spoke_count", 8))
    spoke_width = wheel_visual.get("spoke_width", 0.03)
    brakes = spec.get("brakes", {})
    disc_visual = visual.get("brake_disc", {})
    vane_count = int(disc_visual.get("vane_count", 24))

    if variant is not None:
        # Lower the contrast of fast-spinning spokes and remove the sharp
        # highlight from the rubber sidewall in the trackside camera.
        rim_material = get_or_create_material("M_WheelRim", (0.42, 0.42, 0.46, 1.0))
        set_surface(rim_material, 0.68, metallic=1.0)
        tyre_material = get_or_create_material("M_Tyre", (0.02, 0.02, 0.02, 1.0))
        set_surface(tyre_material, 0.90)
        tyre_material.node_tree.nodes["Principled BSDF"].inputs["Specular IOR Level"].default_value = 0.0

    # +Z is right (fixed convention — see module docstring), so the "right"
    # corners (fr/rr) get positive z and the "left" corners (fl/rl) negative.
    corners = [
        ("fl", front_axle_x, -dims["track_front"] / 2.0, tyre["front"], "front"),
        ("fr", front_axle_x, dims["track_front"] / 2.0, tyre["front"], "front"),
        ("rl", rear_axle_x, -dims["track_rear"] / 2.0, tyre["rear"], "rear"),
        ("rr", rear_axle_x, dims["track_rear"] / 2.0, tyre["rear"], "rear"),
    ]
    # The M4's black wheel has five open Y spokes, ten evenly spaced tips.
    m4 = spec["name"] == "GT Ridge"
    for corner, x, z, tyre_side, axle in corners:
        radius = tyre_side["radius"]
        tyre_width = tyre_side["width"]
        rim_radius = tyre_side["rim_diameter_in"] * 0.0254 / 2.0
        center = (x, radius, z)

        # Tyre: revolve with a gentle tread bulge (sidewalls tuck slightly
        # inward at the edges relative to the tread crown).
        rings = []
        for i in range(TYRE_RINGS):
            t = i / (TYRE_RINGS - 1)
            dz = -tyre_width / 2.0 + tyre_width * t
            edge_factor = (2.0 * t - 1.0) ** 2  # 0 at center, 1 at edges
            r = radius * (1.0 - 0.06 * edge_factor)
            rings.append((r, dz))
        if variant is not None:
            out = 1.0 if z>=0 else -1.0
            # Smooth slick tread and rounded, molded shoulders. Preserve axle
            # centers, outer rolling radius, and maximum width from the spec.
            crown, shoulder = {"crest":(.47,.79),"flare":(.50,.75),"ridge":(.42,.80)}[variant]
            rear=axle=="rear"
            b=rim_radius*.975
            W=tyre_width*.5
            profile=[(b,.79),(rim_radius+.007,.864),(rim_radius+.022,.931),
                     (radius*.865,.989),(radius*.917,1.),(radius*.955,.96),
                     (radius*.980,shoulder),(radius*.996,crown),(radius,0.)]
            rings=[(r,-W*w) for r,w in profile]+[(r,W*w) for r,w in reversed(profile[:-1])]
            rings.append(rings[0])
            tv,tf=build_revolve(rings,80,center,caps=False)
            # Sidewall mold ridges. Subtle, unbranded molded details: the tire
            # supplier and race sidewall decals are not universal to a chassis.
            ridges=[]
            for r,w in ((rim_radius+.021,.931),(rim_radius+.030,.952)):
                for side in (-1,1):
                    depth=side*W*w
                    ridges.append(build_revolve([(r-.0008,depth),(r,depth+side*.0011),
                                                (r+.0008,depth),(r-.0008,depth)],80,center,caps=False))
            tv,tf=merge_parts_data([(tv,tf),*ridges])
        else:
            tv, tf = build_revolve(rings, TYRE_SEGMENTS, center, caps=True)
        tyre_obj = make_object(f"tyre_{corner}", tv, tf, "M_Tyre", (0.02, 0.02, 0.02, 1.0))
        if variant is not None:
            for poly in tyre_obj.data.polygons:
                poly.use_smooth = True
        objects.append(tyre_obj)

        if variant is not None:
            half=tyre_width*.425
            lip=[(rim_radius*.973,-half),(rim_radius+.003,-half),(rim_radius+.0025,half*.88),
                 (rim_radius+.006,half*.94),(rim_radius+.006,half),(rim_radius-.006,half),
                 (rim_radius-.014,half-.008),(rim_radius-.018,half-.022),(rim_radius-.018,-half+.012),
                 (rim_radius*.973,-half)]
            rim=build_revolve([(r,out*k) for r,k in lip],72,center,caps=False)
            dish={"crest":.065,"flare":.048,"ridge":.074}[variant]+(.012 if rear else 0)
            z_hub=out*(half-dish)
            z_rim=out*(half-.023)
            hub_r=.066 if m4 else {"crest":.077,"flare":.080,"ridge":.085}[variant]
            hub=build_revolve([(hub_r,z_hub-out*.016),(hub_r,z_hub+out*.004),
                               (.056,z_hub+out*.016),(.046,z_hub+out*.018)],32,center)
            nut=build_revolve([(.045,z_hub+out*.017),(.045,z_hub+out*.035),(.039,z_hub+out*.042)],6,center)
            collar=build_revolve([(.046,z_hub+out*.025),(.053,z_hub+out*.022),(.053,z_hub+out*.017),
                                  (.046,z_hub+out*.017),(.046,z_hub+out*.025)],32,center,caps=False)
            spokes=[]
            n=5 if m4 else {"crest":10,"flare":5,"ridge":6}[variant]
            for i in range(n):
                a=math.tau*i/n+math.pi/2
                if variant=="crest":
                    spokes.append(build_spoke(center,a,hub_r*.91,rim_radius*.944,(.022,.018),(.021,.019),z_hub,z_rim,out*.060))
                elif m4:
                    spokes.append(fork_spoke(center,a,hub_r*.91,.092,rim_radius*.900,z_hub,z_rim,.013,.325))
                else:
                    spokes.append(fork_spoke(center,a,hub_r*.91,
                                              .111 if variant=="flare" else .126,
                                              rim_radius*.946,z_hub,z_rim,
                                              .016 if variant=="flare" else .019,
                                              .133 if variant=="flare" else .126))
            dot=(x+.183,radius,z+out*(half-.016))
            valve=build_revolve([(.006,0),(.0055,out*.012),(.007,out*.021)],12,dot)
            shade={"crest":(.14,.155,.174,1),"flare":(.092,.104,.120,1),"ridge":(.235,.247,.264,1)}[variant]
            if m4: shade=(.022,.023,.026,1)
            rim_mat=get_or_create_material("M_WheelRim",shade)
            rim_mat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value=shade
            set_surface(rim_mat,.48,metallic=.74)
            obj=merge_parts(f"wheel_{corner}",[rim,hub,*spokes,nut,collar,valve],"M_WheelRim",shade)
            lock=get_or_create_material("M_WheelLock",(.48,.44,.34,1) if variant=="crest" else (.46,.49,.51,1))
            set_surface(lock,.37,metallic=.85)
            obj.data.materials.append(lock)
            for face in list(obj.data.polygons)[-sum(len(pt[1]) for pt in (nut,collar,valve)):]:
                face.material_index=1
            objects.append(obj)
        else:
            # Wheel: rim barrel + hub + spokes, all sharing the same revolve axis.
            rim_width = tyre_width * 0.88
            barrel_rings = []
            for i in range(RIM_BARREL_RINGS):
                t = i / (RIM_BARREL_RINGS - 1)
                dz = -rim_width / 2.0 + rim_width * t
                barrel_rings.append((rim_radius, dz))
            rim_v, rim_f = build_revolve(barrel_rings, RIM_SEGMENTS, center, caps=variant is None)

            hub_radius = rim_radius * 0.28
            hub_rings = [(hub_radius, -rim_width * 0.22), (hub_radius, rim_width * 0.22)]
            hub_v, hub_f = build_revolve(hub_rings, HUB_SEGMENTS, center)

            wheel_parts = [(rim_v, rim_f), (hub_v, hub_f)]
            for i in range(spoke_count):
                theta = 2.0 * math.pi * i / spoke_count
                r_mid = (hub_radius + rim_radius) / 2.0
                sx = x + r_mid * math.cos(theta)
                sy = radius + r_mid * math.sin(theta)
                spoke_len = rim_radius - hub_radius
                spoke_v, spoke_f = build_box(
                    center=(sx, sy, z),
                    size_x=spoke_len,
                    size_y=spoke_width,
                    size_z=rim_width * 0.7,
                    angle_z=theta,
                )
                # build_box pitches about Z using (size_x, size_y) as the
                # in-plane axes already aligned with the spoke's radial
                # direction via angle_z, so no further rotation is needed.
                wheel_parts.append((spoke_v, spoke_f))
            objects.append(merge_parts(f"wheel_{corner}", wheel_parts, "M_WheelRim", (0.75, 0.75, 0.78, 1.0)))

        # Brake disc: a vented washer (outer/inner cylindrical walls + two
        # annular caps) plus radial cooling vanes (visual.brake_disc.vane_count).
        disc_radius = brakes.get(f"disc_radius_{axle}", rim_radius * 0.72)
        disc_inner = disc_radius * 0.45
        disc_thickness = 0.022
        washer_rings = [
            (disc_radius, -disc_thickness / 2.0),
            (disc_radius, disc_thickness / 2.0),
            (disc_inner, disc_thickness / 2.0),
            (disc_inner, -disc_thickness / 2.0),
            (disc_radius, -disc_thickness / 2.0),
        ]
        disc_v, disc_f = build_revolve(washer_rings, DISC_SEGMENTS, center, caps=False)
        disc_parts = [(disc_v, disc_f)]
        for i in range(vane_count):
            theta = 2.0 * math.pi * i / vane_count
            r_mid = (disc_inner + disc_radius) / 2.0
            vx = x + r_mid * math.cos(theta)
            vy = radius + r_mid * math.sin(theta)
            vane_v, vane_f = build_box(
                center=(vx, vy, z),
                size_x=(disc_radius - disc_inner) * 0.9,
                size_y=disc_thickness * 0.4,
                size_z=disc_thickness * (0.72 if variant is not None else 6.0),
                angle_z=theta,
            )
            disc_parts.append((vane_v, vane_f))
        if variant is not None:
            out=1. if z>=0 else -1.
            # Keep vents BETWEEN the friction faces. The previous 132 mm
            # stand-ins passed through the disc and resembled extra spokes.
            face_washer=[(disc_radius-.001,out*.010),(disc_radius-.003,out*.012),
                         (disc_inner+.006,out*.012),(disc_inner+.002,out*.009)]
            face_mesh=build_revolve(face_washer,64,center,caps=False)
            hat=build_revolve([(disc_inner+.006,out*.005),(disc_inner-.004,out*.014),
                               (.061,out*.040),(.055,out*.042)],48,center,caps=False)
            vents=disc_parts[1:]
            disc=merge_parts(f"brake_disc_{corner}",[disc_parts[0],*vents,face_mesh,hat],
                             "M_BrakeDisc",(.17,.164,.158,1))
            discmat=get_or_create_material("M_BrakeDisc",(.17,.164,.158,1))
            set_surface(discmat,.51,metallic=.69)
            hatmat=get_or_create_material("M_BrakeHat",(.042,.046,.051,1))
            set_surface(hatmat,.67,metallic=.62)
            disc.data.materials.append(hatmat)
            for face in list(disc.data.polygons)[-len(hat[1]):]:
                face.material_index=1
            objects.append(disc)
        else:
            objects.append(merge_parts(f"brake_disc_{corner}", disc_parts, "M_BrakeDisc", (0.35, 0.30, 0.28, 1.0)))

        # Caliper: simple bracket straddling the disc's upper edge.
        if variant is not None:
            # Arc-shaped multi-piston caliper hugging the disc rim (three blocks around 12 o'clock).
            blocks = []
            for delta in (-0.30, 0.0, 0.30):
                ang = math.pi / 2.0 + delta
                rr = disc_radius * 0.80
                blocks.append(build_box((x + rr * math.cos(ang), radius + rr * math.sin(ang), z),
                                        disc_radius * 0.30, disc_radius * 0.27, 0.075, angle_z=ang))
            cal_v, cal_f = merge_parts_data(blocks)
        else:
            cal_v, cal_f = build_box(
                center=(x, radius + disc_radius * 0.55, z + (0.02 if z >= 0 else -0.02)),
                size_x=disc_radius * 0.55,
                size_y=disc_radius * 0.42,
                size_z=0.06,
            )
        objects.append(make_object(f"brake_caliper_{corner}", cal_v, cal_f, "M_Caliper",
                                   (0.035, 0.037, 0.044, 1.0) if m4 else (0.75, 0.05, 0.05, 1.0)))

    return objects


def compute_summary_stats(objects):
    total_verts = 0
    total_tris = 0
    for obj in objects:
        mesh = obj.data
        total_verts += len(mesh.vertices)
        mesh.calc_loop_triangles()
        total_tris += len(mesh.loop_triangles)
    return total_verts, total_tris


def compute_part_stats(objects):
    """Per-part triangle count and material slot names (sorted by part name for stable output)."""
    stats = {}
    for obj in sorted(objects, key=lambda o: o.name):
        mesh = obj.data
        mesh.calc_loop_triangles()
        used = sorted({mesh.materials[p.material_index].name
                       for p in mesh.polygons if p.material_index < len(mesh.materials)})
        stats[obj.name] = {"triangles": len(mesh.loop_triangles), "materials": used}
    return stats


def compute_geometry_hash(objects):
    """Hash of all vertex positions (rounded to 1e-5 m) and face connectivity, for determinism checks."""
    import hashlib

    digest = hashlib.sha256()
    for obj in sorted(objects, key=lambda o: o.name):
        digest.update(obj.name.encode())
        for v in obj.data.vertices:
            digest.update(("%d,%d,%d;" % (round(v.co.x * 1e5), round(v.co.y * 1e5), round(v.co.z * 1e5))).encode())
        for poly in obj.data.polygons:
            digest.update((",".join(str(i) for i in poly.vertices) + ";").encode())
    return digest.hexdigest()[:16]


def compute_dimensions_m(objects, spec):
    min_b = [float("inf")] * 3
    max_b = [float("-inf")] * 3
    for obj in objects:
        for v in obj.data.vertices:
            co = v.co
            for i, c in enumerate((co.x, co.y, co.z)):
                min_b[i] = min(min_b[i], c)
                max_b[i] = max(max_b[i], c)
    # Blender space here is (x_fwd, -z_right, y_up); extents are invariant
    # to the sign flip, so we can read them straight off.
    length = max_b[0] - min_b[0]
    width = max_b[1] - min_b[1]
    height = max_b[2] - min_b[2]
    return {
        "length": length,
        "width": width,
        "height": height,
        "wheelbase": spec["dimensions"]["wheelbase"],
    }


def main():
    args = parse_args()
    warnings = []
    errors = []
    summary = {
        "ok": False,
        "spec": args["spec"],
        "output": args["out"],
        "blender_version": bpy.app.version_string,
        "mesh": {"objects": 0, "vertices": 0, "triangles": 0},
        "dimensions_m": {},
        "warnings": warnings,
        "errors": errors,
    }

    try:
        if not args["spec"] or not args["out"] or not args["summary"]:
            raise SpecError("missing required argument(s): --spec, --out, --summary")

        spec = load_spec(args["spec"])
        summary["spec"] = args["spec"]
        summary["output"] = args["out"]

        bpy.ops.wm.read_factory_settings(use_empty=True)

        variant = args["variant"]
        if variant is not None and variant not in GRID_VARIANTS:
            raise SpecError(f"unknown grid variant: {variant}")
        stretch = spec["dimensions"]["wheelbase"]/MEASURED_WHEELBASE.get(variant, spec["dimensions"]["wheelbase"])
        for key in ("wheelbase", "front_overhang", "rear_overhang", "length"):
            spec["dimensions"][key] /= stretch
        objects = build_vehicle(spec, warnings, variant)
        if abs(stretch-1.) > 1.e-6:
            # Built at its real size, then stretched along X; round wheels only move with their axle.
            hub = .5*spec["dimensions"]["wheelbase"]
            for obj in [o for o in bpy.context.scene.objects if o.type == "MESH"]:
                wheel = obj.name.endswith(("_fl", "_fr", "_rl", "_rr"))
                shift = math.copysign(hub*(stretch-1.), sum(v.co.x for v in obj.data.vertices)) if wheel else 0.
                for v in obj.data.vertices:
                    v.co.x = v.co.x+shift if wheel else v.co.x*stretch
                obj.data.update()
            for key in ("wheelbase", "front_overhang", "rear_overhang", "length"):
                spec["dimensions"][key] *= stretch

        for obj in bpy.context.scene.objects:
            obj.select_set(True)
        bpy.context.view_layer.update()

        out_path = Path(args["out"])
        out_path.parent.mkdir(parents=True, exist_ok=True)
        bpy.ops.export_scene.gltf(
            filepath=str(out_path),
            export_format="GLB",
            use_selection=False,
        )

        total_verts, total_tris = compute_summary_stats(objects)
        summary["mesh"] = {
            "objects": len(objects),
            "vertices": total_verts,
            "triangles": total_tris,
        }
        summary["dimensions_m"] = compute_dimensions_m(objects, spec)
        summary["parts"] = compute_part_stats(objects)
        summary["geometry_hash"] = compute_geometry_hash(objects)
        summary["ok"] = True

    except SpecError as e:
        errors.append(str(e))
        summary["ok"] = False
    except Exception:
        errors.append(traceback.format_exc())
        summary["ok"] = False

    finally:
        summary_path = Path(args["summary"]) if args["summary"] else None
        if summary_path is not None:
            summary_path.parent.mkdir(parents=True, exist_ok=True)
            with open(summary_path, "w", encoding="utf-8") as f:
                json.dump(summary, f, indent=2)

    sys.exit(0 if summary["ok"] else 1)


if __name__ == "__main__":
    main()
