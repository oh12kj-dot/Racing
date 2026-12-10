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
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gt3_body  # noqa: E402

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


def build_plate(outline, z, thickness):
    """Flat plate: an (x_fwd, y_up) outline extruded thickness along the lateral axis at z."""
    n = len(outline)
    verts = [real_to_blender(x, y, z - thickness / 2.0) for x, y in outline]
    verts += [real_to_blender(x, y, z + thickness / 2.0) for x, y in outline]
    faces = [tuple(range(n - 1, -1, -1)), tuple(n + i for i in range(n))]
    faces += [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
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
    "ridge": GridStyle(0.33, -0.42, 0.89, -1.51, 0.98, 0.96, 0.409, 0.403, 0.29, 0.130,
                       1.74, 0.37, (0.025, 0.37, 0.24), (0.78, 0.93, 0.20)),
}


def set_surface(material, roughness, metallic=0.0, coat=0.0):
    shader = material.node_tree.nodes.get("Principled BSDF")
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metallic
    shader.inputs["Coat Weight"].default_value = coat


def build_grid_body(spec, variant):
    """Build the fictional bodywork on the same chassis and wheel centres."""
    style = GRID_VARIANTS[variant]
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

    # Outside shoulders stay above the circular arch. Keep the hood high
    # on the long-hood coupe and let it drop into the two shorter noses.
    front_shoulder = 2 * front_radius + style.shoulder_height
    rear_shoulder = max(rear_deck + 0.038, 2 * rear_radius + 0.103)
    nose_top = hood * (0.79 if variant == "crest" else 0.70)
    tail_top = rear_deck * (0.90 if variant == "flare" else 0.82)
    keys = [
        (tail, width * style.tail_width, 0.17, tail_top, tail_top + 0.04),
        (rear - rear_radius, width * 0.487, 0.13, rear_deck * 0.98, rear_shoulder - 0.015),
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

    def section_at(x):
        return tuple(field_at_x(stations, x, field) for field in ("half_width", "y_bottom", "y_top", "shoulder"))

    def opening_at(x, bottom):
        for axle, radius in ((front, front_radius), (rear, rear_radius)):
            clearance = radius + 0.031
            distance = abs(x - axle)
            if distance < clearance:
                return radius + math.sqrt(clearance ** 2 - distance ** 2)
            if distance < clearance + 0.048:
                blend = (distance - clearance) / 0.048
                return radius + (bottom - radius) * blend
        return bottom

    def sweep_x(x, u, height):
        # Fade the bumper sweep before the wheel opening, preserving its centre.
        if x > front + front_radius:
            ramp = (x - front - front_radius) / (nose - front - front_radius)
            lean = min(1.0, max(0.0, (height - 0.39) / 0.23))
            fascia_setback = 0.039  # Clearance behind the splitter.
            return x - ramp ** 2 * (fascia_setback + style.nose_sweep * abs(u) ** 3 + 0.07 * lean)
        if x < rear - rear_radius:
            ramp = (rear - rear_radius - x) / (rear - rear_radius - tail)
            return x + ramp ** 2 * (0.034 + 0.15 * abs(u) ** 3)
        return x

    def body_point(x, u, v, section=None, opening=None):
        body_width, bottom, deck, shoulder = section or section_at(x)
        if opening is None:
            opening = opening_at(x, bottom)
        blend = min(1.0, max(0.0, (abs(u) - 0.42) / 0.43))
        top = deck + (shoulder - deck) * blend ** 1.3
        if crest:
            # Add a crown down the middle and a crease above the wheel shoulders.
            crown = 0.019 * (1 - min(1.0, abs(u) / 0.56) ** 2)
            fender = 0.012 * math.exp(-((abs(u) - 0.81) / 0.13) ** 2)
            top += crown + fender
        elif variant == "flare":
            hood_channel = math.exp(-((x - front * 1.03) / 0.46) ** 4)
            top -= 0.039 * hood_channel * math.exp(-(abs(u) / 0.51) ** 4)
        else:
            haunch = math.exp(-((x - rear * 0.80) / 0.55) ** 4)
            top += 0.029 * haunch * math.exp(-((abs(u) - 0.72) / 0.18) ** 2)
        arch_blend = min(1.0, max(0.0, (abs(u) - 0.62) / 0.15))
        lower = bottom + (opening - bottom) * arch_blend
        height = lower + (top - lower) * v
        return (sweep_x(x, u, height), height, body_width * u)

    upper = [
        (0.00, 1.00), (0.13, 1.00), (0.20, 1.00), (0.29, 1.00),
        (0.38, 1.00), (0.50, 1.00), (0.60, 1.00), (0.69, 0.999),
        (0.76, 0.993), (0.82, 0.976), (0.88, 0.945), (0.935, 0.902),
        (0.972, 0.831), (0.994, 0.70), (1.00, 0.53), (1.00, 0.31),
        (0.996, 0.14), (0.982, 0.00),
    ]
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
    skin = gt3_body.Skin(body_point, profile)
    count = skin.n
    s_hood, s_sill = 5 / count, 16 / count
    x_front_line = front + front_radius + 0.10
    x_rear_line = rear - rear_radius - 0.10
    door_rear_top, door_front_top = {"crest": (-0.86, 0.65), "flare": (-0.78, 0.79), "ridge": (-0.86, 0.68)}[variant]

    def door_front_edge(s):
        return door_front_top - 0.055 * min(1.0, max(0.0, (s - s_hood) / (s_sill - s_hood)))

    def door_rear_edge(s):
        return door_rear_top + 0.075 * min(1.0, max(0.0, (s - s_hood) / (s_sill - s_hood)))

    def accent_face(x, u, v, top_facing):
        return top_facing and striped(u)

    mesh = gt3_body.Mesh()

    def add_panel(**kw):
        gt3_body.build_panel(mesh, skin, accent=accent_face, **kw)

    add_panel(x0=min(front_belt, 1.10), x1=x_front_line, s0=-s_hood, s1=s_hood,
              edges={"x0": "open", "x1": "seam", "s0": "seam", "s1": "seam"})
    add_panel(x0=x_rear_line, x1=rear_belt, s0=-s_hood, s1=s_hood,
              edges={"x0": "seam", "x1": "open", "s0": "seam", "s1": "seam"})
    # Real front grille: the central part of the nose face is pushed 12 cm into the body.
    tail_lens = {"crest": [(0.40, 0.77), (0.86, 0.79), (0.94, 0.87), (0.93, 0.96), (0.40, 0.91)],
                 "flare": [(0.08, 0.78), (0.85, 0.76), (0.93, 0.87), (0.88, 0.96), (0.08, 0.94)],
                 "ridge": [(0.44, 0.72), (0.86, 0.77), (0.92, 0.87), (0.87, 0.96), (0.50, 0.91)]}[variant]
    front_pockets = [{"end": "x1", "blend_max": 0.42, "depth": 0.12}]
    if variant == "crest":
        front_pockets.append({"end": "x1", "mirror": True, "depth": 0.03,
                              "poly": [(0.48, 0.77), (0.54, 0.97), (0.88, 0.96), (0.94, 0.84), (0.89, 0.72), (0.57, 0.69)]})
    tail_pockets = []   # tail lamps are proud units mounted on the surface (no rough hole in the bodywork)
    # flare/ridge carry their headlamps on the top shoulder of the bumper band: cut real pockets there.
    lamp_boxes = {"flare": ((-0.50, -0.01), (0.44, 0.97)), "ridge": ((-0.53, -0.01), (0.52, 0.95))}
    lamp_holes = []
    if variant in lamp_boxes:
        (dx0, dx1), (u0, u1) = lamp_boxes[variant]

        def s_at_u(u_target):
            lo_s, hi_s = 0.0, 0.25
            for _ in range(40):
                mid_s = (lo_s + hi_s) / 2
                if skin.uv(mid_s)[0] < u_target:
                    lo_s = mid_s
                else:
                    hi_s = mid_s
            return (lo_s + hi_s) / 2

        s_a, s_b = s_at_u(u0), s_at_u(u1)
        for sgn in (1, -1):
            s_lo, s_hi = (s_a, s_b) if sgn > 0 else (1.0 - s_b, 1.0 - s_a)
            lamp_holes.append({"x": (nose + dx0, nose + dx1), "s": (s_lo, s_hi), "depth": 0.035})
    add_panel(x0=x_front_line, x1=nose, s0=0.0, s1=1.0, closed=True, holes=lamp_holes,
              edges={"x0": "seam", "x1": "cap"}, cap_pockets=front_pockets)
    add_panel(x0=tail, x1=x_rear_line, s0=0.0, s1=1.0, closed=True,
              edges={"x0": "cap", "x1": "seam"}, cap_pockets=tail_pockets)
    add_panel(x0=x_rear_line, x1=x_front_line, s0=s_sill, s1=1.0 - s_sill, material=gt3_body.SLOT_DUCT,
              edges={})
    def s_at_height(y_target, x=-0.61):
        for k in range(401):
            sv = s_hood + (s_sill - s_hood) * k / 400
            if body_point(x, *skin.uv(sv))[1] <= y_target:
                return sv
        return s_sill

    side_intake_s = (s_at_height(SIDE_INTAKE_Y[1]), s_at_height(SIDE_INTAKE_Y[0]))
    for sign in (1, -1):
        mirrored = lambda fn, sign=sign: (fn if sign > 0 else (lambda s: fn(1.0 - s)))
        lo, hi = (s_hood, s_sill) if sign > 0 else (1.0 - s_sill, 1.0 - s_hood)
        side_edges = ({"s0": "seam", "s1": "free"} if sign > 0 else {"s0": "free", "s1": "seam"})
        s_top, s_bot = side_intake_s
        intake_s = (s_top, s_bot) if sign > 0 else (1.0 - s_bot, 1.0 - s_top)
        add_panel(x0=mirrored(door_front_edge),
                  x1=x_front_line, s0=lo, s1=hi, edges={"x0": "seam", "x1": "seam", **side_edges})
        add_panel(x0=mirrored(door_rear_edge), x1=mirrored(door_front_edge), s0=lo, s1=hi,
                  holes=[{"x": SIDE_INTAKE_X, "s": intake_s, "depth": 0.05}],
                  edges={"x0": "seam", "x1": "seam", **side_edges})
        add_panel(x0=x_rear_line, x1=mirrored(door_rear_edge), s0=lo, s1=hi,
                  edges={"x0": "seam", "x1": "seam", **side_edges})

    def face_area(idx):
        total = Vector((0.0, 0.0, 0.0))
        pts = [Vector(mesh.verts[i]) for i in idx]
        for k in range(1, len(pts) - 1):
            total += (pts[k] - pts[0]).cross(pts[k + 1] - pts[0])
        return total.length / 2.0

    mesh.faces = [f for f in mesh.faces if len(set(f[0])) == len(f[0]) and face_area(f[0]) > 1e-9]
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
    for poly, (_, slot, smooth) in zip(body.data.polygons, mesh.faces):
        poly.material_index = slot
        poly.use_smooth = smooth

    # Define each glass opening in the coordinates of the greenhouse so the
    # windscreen reaches the cowl and the A/C pillars meet the side windows.
    cabin_keys = [
        (rear_belt, width * 0.325, section_at(rear_belt)[2] - 0.08, section_at(rear_belt)[2] + 0.018),
        (rear_belt + 0.10, width * 0.346, section_at(rear_belt + 0.10)[2] - 0.10, rear_deck * 1.12),
        (roof_rear, width * (0.321 if crest else 0.319), rear_deck * 0.86, roof * 0.986),
        (roof_front, width * (0.324 if variant == "ridge" else 0.312), rear_deck * 0.84, roof),
        (front_belt - 0.12, width * 0.359, section_at(front_belt - 0.12)[2] - 0.08,
         section_at(front_belt - 0.12)[2] + 0.115),
        (front_belt, width * 0.341, section_at(front_belt)[2] - 0.09, section_at(front_belt)[2] + 0.014),
    ]
    cabin_stations = [dict(zip(("x", "half_width", "y_bottom", "y_top"), (row[0], row[1] * CABIN_WIDTH_SCALE, row[2], row[3])))
                      for row in cabin_keys]
    verts, faces = build_loft(interpolate_stations(cabin_stations, 39), 80, CABIN_EXPONENT)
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
    for poly in cabin.data.polygons:
        poly.use_smooth = len(poly.vertices) == 4
        x, lateral, height = poly.center
        bottom = field_at_x(cabin_stations, x, "y_bottom")
        top = field_at_x(cabin_stations, x, "y_top")
        v = (height - bottom) / (top - bottom)
        u = abs(lateral) / field_at_x(cabin_stations, x, "half_width")

        front_rake = (x - roof_front) / (front_belt - roof_front)
        rear_rake = (roof_rear - x) / (roof_rear - rear_belt)
        windscreen = 0.055 < front_rake < 0.89 and u < 0.777 + 0.075 * front_rake and v > 0.61
        backlight = 0.10 < rear_rake < 0.85 and u < 0.76 and v > 0.69
        pillar = abs(x - (0.69 * roof_rear + 0.31 * roof_front) + 0.20 * (v - 0.6)) < 0.025
        if crest:
            # Keep the corners of the windscreen clear of the separate side glazing.
            side_window = u > 0.80 and 0.30 < v < 0.84 and max(front_rake, rear_rake) < 0.04 and not pillar
        elif variant == "flare":
            span = (x - roof_rear) / (roof_front - roof_rear)
            side_window = u > 0.81 and 0.36 - 0.10 * span < v < 0.84 and -0.04 < span < 1.12
        else:
            side_window = (u > 0.82 and 0.32 < v < 0.84 - 0.21 * max(0.0, rear_rake)
                           and front_rake < 0.18 and rear_rake < 0.46 and not pillar)
        if windscreen and front_rake < 0.17 and poly.use_smooth:
            poly.material_index = 2  # sun-strip banner in the livery accent colour
            continue
        if poly.use_smooth and (windscreen or backlight or side_window):
            continue
        roof_stripe = roof_rear < x < roof_front and v > 0.93 and striped(lateral / half_width)
        poly.material_index = 2 if roof_stripe else 1

    # Black window surrounds: body-coloured faces that touch a glass face become carbon-black frames,
    # so the pillars and sills read as separate trim around the glazing.
    cabin.data.materials.append(get_or_create_material("M_Carbon", (0.016, 0.019, 0.024, 1.0)))
    frame_slot = len(cabin.data.materials) - 1
    glass_verts = set()
    for poly in cabin.data.polygons:
        if poly.material_index == 0:
            glass_verts.update(poly.vertices)
    for poly in cabin.data.polygons:
        if poly.material_index == 1 and glass_verts.intersection(poly.vertices):
            height = poly.center[2]
            top = field_at_x(cabin_stations, poly.center[0], "y_top")
            if height < top - 0.03:  # not the roof crown
                poly.material_index = frame_slot

    # Raise the pillars and sills: frame vertices that do not touch glass move 1.4 cm outward, so the
    # glazing sits visibly recessed behind a sloped moulded frame instead of being painted flush.
    frame_verts = set()
    for poly in cabin.data.polygons:
        if poly.material_index == frame_slot:
            frame_verts.update(poly.vertices)
    offsets = {index: cabin.data.vertices[index].normal.copy() * 0.014 for index in sorted(frame_verts - glass_verts)}
    for index, offset in offsets.items():   # all normals are read before any vertex moves
        cabin.data.vertices[index].co += offset
    cabin.data.update()

    body.data.calc_loop_triangles()
    body_skin = BVHTree.FromPolygons(
        [vert.co for vert in body.data.vertices],
        [tri.vertices for tri in body.data.loop_triangles],
        all_triangles=True,
    )
    details = build_grid_details(spec, variant, style, nose, tail, front_belt, body_point, upper, body_skin)
    details.extend(build_grid_interior(roof_front, roof_rear, front_belt, rear_belt,
                                       rear_deck, roof, width, body_point, variant, cabin_stations))
    wing = spec["visual"].get("rear_wing")
    if wing is not None:
        wing.update(span=style.wing_span, height_above_body=style.wing_rise)
    return [body, cabin, *details]


# Greenhouse cross-section: a squarer superellipse (flatter roof, more vertical glass) and a narrower
# glazed width than the old bubble, closer to real GT3 coupes (see the 2026-12-10 photo comparison).
CABIN_EXPONENT = 2.6
CABIN_WIDTH_SCALE = 0.90

SIDE_INTAKE_X = (-0.70, -0.52)   # side intake: a real opening cut into the rear of the door panel
SIDE_INTAKE_Y = (0.27, 0.40)


def surface_panel(outline, project):
    """Project a convex trim outline and its interior onto a body surface."""
    center = tuple(sum(point[axis] for point in outline) / len(outline) for axis in range(2))
    verts = [real_to_blender(*project(*center))]
    faces = []
    # Add intermediate rings so details follow curvature across the panel.
    rings = 6
    edge_steps = 6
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
        a, b = map(lambda point: Vector(real_to_blender(*fit(point))), (start, end))
        axis = (b - a).normalized()
        normal = axis.orthogonal().normalized()
        binormal = axis.cross(normal)
        steps = 10
        verts = [tuple(point + 0.018 * (math.cos(angle) * normal + math.sin(angle) * binormal))
                 for point in (a, b)
                 for angle in (math.tau * i / steps for i in range(steps))]
        faces = [(i, (i + 1) % steps, (i + 1) % steps + steps, i + steps) for i in range(steps)]
        faces.extend((tuple(reversed(range(steps))), tuple(range(steps, 2 * steps))))
        tubes.append((verts, faces))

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


def build_grid_details(spec, variant, style, nose, tail, cowl, body_point, upper, body_skin):
    width = spec["dimensions"]["width"]
    wheelbase = spec["dimensions"]["wheelbase"]
    parts = {}

    def add(name, material, color, geometry):
        key = (name, material, color)
        parts.setdefault(key, []).append(geometry)

    def top_fraction(u):
        for (left, low), (right, high) in zip(upper, upper[1:]):
            if left <= abs(u) <= right and right > left:
                return low + (high - low) * (abs(u) - left) / (right - left)
        raise ValueError(f"top panel outside body section at {u}")

    def top_project(x, u, lift):
        px, y, z = body_point(x, u, top_fraction(u))
        # Follow the mesh actually exported, including its triangulation at the shoulder.
        hit, _, _, _ = body_skin.ray_cast(Vector((px, -z, y + 1.0)), Vector((0, 0, -1)))
        if hit is not None:
            y = hit.z
        return px, y + lift, z

    def fascia(point, side, lift, outline):
        def project(u, v):
            x, y, z = body_point(point, side * u, v)
            # Front trim uses the clearance behind the splitter to retain its layer offsets.
            return max(tail - 0.003, x + lift), y, z

        return surface_panel(outline, project)

    def pocket(name, end, side, outline, inset, rim, floor, material="M_GridDuct", color=None):
        direction = 1 if end == nose else -1

        def project(u, v, depth):
            x, y, z = body_point(end, side * u, v)
            return x + direction * depth, y, z

        center_u, center_v = (sum(p[axis] for p in outline) / len(outline) for axis in range(2))
        inner = [(center_u + (u - center_u) * inset, center_v + (v - center_v) * inset) for u, v in outline]
        add(f"{name}_bezels", "M_Carbon", carbon, fascia_bezel(outline, inner, project, rim, floor))
        add(name, material, color or duct, surface_panel(inner, lambda u, v: project(u, v, floor)))

    def trim_ring(name, end, side, outline):
        """Thin carbon frame around a lamp opening (keeps the frozen *_bezels part names)."""
        direction = 1 if end == nose else -1

        def project(u, v, depth):
            x, y, z = body_point(end, side * u, v)
            return x + direction * depth, y, z

        cu, cv = (sum(p[a] for p in outline) / len(outline) for a in range(2))
        outer = [(cu + (u - cu) * 1.08, cv + (v - cv) * 1.10) for u, v in outline]
        add(f"{name}_bezels", "M_Carbon", carbon, fascia_bezel(outer, outline, project, 0.006, 0.002))

    def decal(side, lift, outline):
        return surface_panel(outline, lambda dx, u: top_project(nose + dx, side * u, lift))

    lamp_shapes = {
        "crest": (
            [(-0.37, 0.65), (-0.31, 0.58), (-0.09, 0.55), (-0.021, 0.66),
             (-0.016, 0.84), (-0.11, 0.92), (-0.28, 0.79)],
            [(-0.29, 0.66), (-0.21, 0.61), (-0.075, 0.61), (-0.039, 0.69),
             (-0.042, 0.82), (-0.095, 0.86), (-0.24, 0.75)],
            [(0.58, 0.87), (0.68, 0.93), (0.88, 0.90), (0.93, 0.80), (0.88, 0.75), (0.59, 0.77)],
        ),
        "flare": (
            [(-0.48, 0.91), (-0.09, 0.47), (-0.015, 0.53), (-0.02, 0.85), (-0.29, 0.95)],
            [(-0.38, 0.89), (-0.086, 0.53), (-0.046, 0.57), (-0.045, 0.79), (-0.27, 0.91)],
            [(0.51, 0.91), (0.62, 0.95), (0.90, 0.89), (0.90, 0.77), (0.56, 0.79)],
        ),
        "ridge": (
            [(-0.51, 0.77), (-0.43, 0.65), (-0.20, 0.55), (-0.055, 0.61),
             (-0.029, 0.79), (-0.13, 0.92), (-0.38, 0.93)],
            [(-0.45, 0.78), (-0.38, 0.69), (-0.18, 0.61), (-0.095, 0.65),
             (-0.073, 0.77), (-0.16, 0.87), (-0.36, 0.88)],
            [(0.64, 0.88), (0.72, 0.90), (0.89, 0.85), (0.85, 0.75), (0.64, 0.76)],
        ),
    }
    housing, optic, running_light = lamp_shapes[variant]
    carbon = (0.016, 0.019, 0.024, 1.0)
    duct = (0.033, 0.039, 0.045, 1.0)
    lens = (0.13, 0.18, 0.23, 1.0)
    light = (0.74, 0.88, 1.0, 1.0)
    red = (0.61, 0.015, 0.029, 1.0)

    # ---- Lamp assemblies: housing cup, reflector, light units and a clear cover, built as solids ----------
    reflector = (0.30, 0.32, 0.36, 1.0)
    cover_clear = (0.34, 0.38, 0.44, 0.16)
    cover_red = (0.55, 0.012, 0.018, 0.42)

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

    def cells(poly, count, gap=0.012, axis=0):
        lo, hi = min(p[axis] for p in poly), max(p[axis] for p in poly)
        width_cell = (hi - lo) / count
        result = []
        for k in range(count):
            piece = clip_poly(clip_poly(poly, axis, lo + k * width_cell + gap / 2, True),
                              axis, lo + (k + 1) * width_cell - gap / 2, False)
            if len(piece) >= 3:
                result.append(piece)
        return result

    def lamp_assembly(prefix, outline, project, depth, floor, bars, bar, discs=(), barrel=None, cover=None):
        c = centroid(outline)
        inner = shrink(outline, 0.90, c)
        add(f"{prefix}_bezels", "M_Carbon", carbon, fascia_bezel(outline, inner, project, 0.003, -depth))
        add(*floor, surface_panel(inner, lambda u, v: project(u, v, -depth)))
        for poly in bars:
            for geometry in prism(poly, project, -depth + 0.002, -depth + 0.014):
                add(*bar, geometry)
        for dc, dr in discs:
            ring = disc(project, dc, dr)
            for geometry in prism(ring, project, -depth + 0.002, -0.004):
                add(*barrel, geometry)
            add(*bar, dome(shrink(ring, 0.80, dc), project, -0.004, 0.010))
        if cover:
            part, material, color = cover
            add(part, material, color, surface_panel(
                outline, lambda u, v: project(u, v, 0.002 + 0.007 * (1 - radial_q(outline, c, (u, v)) ** 2))))

    def raised_lamp(prefix, outline, project, floor, bars, bar, cover):
        """A lamp unit mounted ON the bodywork: sloped moulded frame, recessed floor, LED cells, domed lens."""
        c = centroid(outline)
        outer = shrink(outline, 1.10, c)
        inner = shrink(outline, 0.95, c)
        rim_top, floor_d = 0.016, 0.003
        add(f"{prefix}_bezels", "M_Carbon", carbon, fascia_bezel(outer, outline, project, -0.004, rim_top))
        add(f"{prefix}_bezels", "M_Carbon", carbon, fascia_bezel(outline, inner, project, rim_top, floor_d + 0.002))
        add(*floor, surface_panel(inner, lambda u, v: project(u, v, floor_d)))
        for poly in bars:
            for geometry in prism(poly, project, floor_d, floor_d + 0.010):
                add(*bar, geometry)
        part, material, color = cover
        add(part, material, color, surface_panel(
            inner, lambda u, v: project(u, v, 0.013 + 0.006 * (1 - radial_q(inner, c, (u, v)) ** 2))))

    def front_project(side):
        def project(u, v, d):
            x, y, z = body_point(nose, side * u, v)
            return x + d, y, z
        return project

    def rear_project(side):
        def project(u, v, d):
            x, y, z = body_point(tail, side * u, v)
            return x - d, y, z
        return project

    def shoulder_project(side):
        # The body has a real 3.5 cm pocket here, so the ray hits the pocket floor: measure depth from the
        # nominal (un-cut) surface by adding that pocket depth back (the ray hits the floor, so lift = d + depth).
        return lambda dx, u, d: top_project(nose + dx, side * u, d + 0.035)

    head_floor = ("headlamp_reflectors", "M_GridReflector", reflector)
    head_bar = ("headlamp_elements", "M_GridHeadlight", light)
    head_barrel = ("headlamp_housings", "M_GridLens", lens)
    head_cover = ("headlamp_covers", "M_LampCoverClear", cover_clear)
    rear_floor = ("rear_lamp_housings", "M_GridRedLens", (0.16, 0.012, 0.021, 1.0))
    rear_bar = ("rear_lamps", "M_GridTaillight", red)
    rear_cover = ("rear_lamp_covers", "M_LampCoverRed", cover_red)

    def optic_discs(poly, radius):
        """Two projector positions along the long axis of an optic outline."""
        best = max(((a, b) for a in poly for b in poly),
                   key=lambda ab: (ab[0][0] - ab[1][0]) ** 2 + (ab[0][1] - ab[1][1]) ** 2)
        a, b = best
        c = centroid(poly)
        points = [(a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f) for f in (0.30, 0.68)]
        return [((p[0] * 0.75 + c[0] * 0.25), (p[1] * 0.75 + c[1] * 0.25)) for p in points], radius

    center_grilles = {
        "crest": [(-0.38, 0.32), (0.38, 0.32), (0.43, 0.47), (0.38, 0.72),
                  (0.27, 0.77), (-0.27, 0.77), (-0.38, 0.72), (-0.43, 0.47)],
        "flare": [(-0.42, 0.29), (0.42, 0.29), (0.35, 0.61), (-0.35, 0.61)],
        "ridge": [(-0.49, 0.28), (0.49, 0.28), (0.50, 0.40), (0.43, 0.55), (-0.43, 0.55), (-0.50, 0.40)],
    }
    corner_grilles = {
        "crest": [(0.51, 0.30), (0.85, 0.28), (0.92, 0.40), (0.80, 0.54), (0.54, 0.55)],
        "flare": [(0.46, 0.28), (0.87, 0.23), (0.95, 0.36), (0.90, 0.68), (0.67, 0.65)],
        "ridge": [(0.60, 0.22), (0.92, 0.26), (0.95, 0.38), (0.85, 0.69), (0.64, 0.56)],
    }
    if variant == "crest":
        for u in (-0.27, -0.18, -0.09, 0.0, 0.09, 0.18, 0.27):
            add("grille_vanes", "M_GridVane", (0.085, 0.092, 0.098, 1.0), fascia(
                nose, 1, 0.015, [(u - 0.009, 0.37), (u + 0.009, 0.37),
                                 (u + 0.009, 0.71), (u - 0.009, 0.71)],
            ))
    else:
        grille_slats = (0.37, 0.46, 0.53) if variant == "flare" else (0.34, 0.42, 0.48)
        for v in grille_slats:
            add("grille_vanes", "M_GridVane", (0.085, 0.092, 0.098, 1.0), fascia(
                nose, 1, 0.016, [(-0.30, v), (0.30, v), (0.30, v + 0.019), (-0.30, v + 0.019)],
            ))

    lower_valence = [(-0.87, 0.08), (0.87, 0.08), (0.78, 0.34), (0.53, 0.44),
                     (-0.53, 0.44), (-0.78, 0.34)]
    pocket("rear_valence", tail, 1, lower_valence, 0.91, 0.052, 0.013)

    for side in (-1, 1):
        exhaust_u = 0.38 if variant == "ridge" else 0.55
        exhaust = [(exhaust_u - 0.085, 0.27), (exhaust_u + 0.085, 0.27),
                   (exhaust_u + 0.088, 0.361), (exhaust_u - 0.087, 0.361)]
        outlet = [(exhaust_u - 0.067, 0.29), (exhaust_u + 0.067, 0.29),
                  (exhaust_u + 0.068, 0.342), (exhaust_u - 0.067, 0.342)]
        rear_light = [(0.45 if variant == "crest" else 0.04, 0.80), (0.87, 0.82),
                      (0.92, 0.89), (0.90, 0.94), (0.44 if variant == "crest" else 0.04, 0.88)]
        if variant == "crest":
            exhaust_color = (0.18, 0.20, 0.22, 1.0)
            add("exhaust_surrounds", "M_GridExhaust", exhaust_color, fascia(tail, side, -0.031, exhaust))
            add("exhaust_outlets", "M_Carbon", carbon, fascia(tail, side, -0.033, outlet))
            lamp = [(0.48, 0.77), (0.54, 0.97), (0.88, 0.96), (0.94, 0.84),
                    (0.89, 0.72), (0.57, 0.69)]
            drl = [(0.55, 0.762), (0.87, 0.773), (0.897, 0.801), (0.894, 0.826),
                   (0.849, 0.795), (0.551, 0.785)]
            lamp_assembly("headlamp_housings", lamp, front_project(side), 0.024, head_floor, [drl], head_bar,
                          discs=[((0.63, 0.861), 0.036), ((0.77, 0.861), 0.036)], barrel=head_barrel, cover=head_cover)
            trim_ring("headlamp_housings", nose, side, lamp)
            pocket("intakes", nose, side, corner_grilles[variant], 0.88, 0.046, 0.009)
            for v in (0.36, 0.43, 0.50):
                vane = [(0.57, v), (0.79, v), (0.795, v + 0.015), (0.569, v + 0.015)]
                add("grille_vanes", "M_GridVane", (0.085, 0.092, 0.098, 1.0), fascia(nose, side, 0.015, vane))
            rear_lens = [(0.40, 0.77), (0.86, 0.79), (0.94, 0.87), (0.93, 0.96), (0.40, 0.91)]
            raised_lamp("rear_lamp_housings", rear_lens, rear_project(side), rear_floor,
                        cells(rear_light, 9), rear_bar, rear_cover)
        else:
            def exhaust_project(u, v, depth):
                x, y, z = body_point(tail, side * u, v)
                return x - depth, y, z

            add("exhaust_surrounds", "M_GridExhaust", (0.18, 0.20, 0.22, 1.0),
                fascia_bezel(exhaust, outlet, exhaust_project, 0.034, 0.019))
            add("exhaust_outlets", "M_Carbon", carbon, fascia(tail, side, -0.019, outlet))
            hc = tuple(sum(p[a] for p in housing) / len(housing) for a in range(2))
            bezel = [(hc[0] + (u - hc[0]) * 1.12, hc[1] + (v - hc[1]) * 1.12) for u, v in housing]
            add("mirror_stems", "M_Carbon", carbon, decal(side, 0.012, bezel))
            disc_centres, disc_radius = optic_discs(optic, 0.034)
            lamp_assembly("headlamp_housings", housing, shoulder_project(side), 0.028, head_floor, [], head_bar,
                          discs=[(dc, disc_radius) for dc in disc_centres], barrel=head_barrel, cover=head_cover)
            lamp_lip = [(u + (u - 0.72) * 0.13, v + (v - 0.83) * 0.25) for u, v in running_light]
            pocket("front_lamp_recesses", nose, side, lamp_lip, 0.90, 0.029, 0.009, "M_GridLens", lens)
            add("headlamp_elements", "M_GridHeadlight", light, fascia(nose, side, 0.017, running_light))
            pocket("intakes", nose, side, corner_grilles[variant], 0.88, 0.046, 0.009)
            for v in (0.34, 0.42):
                vane = [(0.66, v), (0.83, v), (0.83, v + 0.017), (0.66, v + 0.017)]
                add("grille_vanes", "M_GridVane", (0.085, 0.092, 0.098, 1.0), fascia(nose, side, 0.016, vane))

            if variant == "flare":
                rear_lens = [(0.08, 0.78), (0.85, 0.76), (0.93, 0.87), (0.88, 0.96), (0.08, 0.94)]
                rear_emitters = [[(0.13, 0.835), (0.83, 0.805), (0.88, 0.87), (0.13, 0.875)]]
            else:
                rear_lens = [(0.44, 0.72), (0.86, 0.77), (0.92, 0.87), (0.87, 0.96), (0.50, 0.91)]
                rear_emitters = [
                    [(0.51, 0.76), (0.60, 0.77), (0.64, 0.89), (0.55, 0.88)],
                    [(0.65, 0.78), (0.73, 0.79), (0.77, 0.91), (0.69, 0.90)],
                    [(0.77, 0.80), (0.84, 0.81), (0.88, 0.91), (0.81, 0.91)],
                ]
            bars = [piece for emitter in rear_emitters
                    for piece in (cells(emitter, 10) if variant == "flare" else [emitter])]
            raised_lamp("rear_lamp_housings", rear_lens, rear_project(side), rear_floor, bars, rear_bar, rear_cover)
        # Hood extractor vent: a dark recess with louvre slats, one on each side of the centre line.
        hood_length = nose - cowl
        vent_far, vent_near = -0.70 * hood_length, -0.50 * hood_length
        vent_inner, vent_outer = 0.20, 0.42
        recess = [(vent_far, vent_inner), (vent_near, vent_inner), (vent_near, vent_outer), (vent_far, vent_outer)]
        add("intakes", "M_GridDuct", duct, decal(side, 0.006, recess))
        for k in range(5):
            slat_x = vent_far + (vent_near - vent_far) * (k + 0.5) / 5
            slat = [(slat_x - 0.007, vent_inner), (slat_x + 0.007, vent_inner),
                    (slat_x + 0.007, vent_outer), (slat_x - 0.007, vent_outer)]
            add("grille_vanes", "M_GridVane", (0.085, 0.092, 0.098, 1.0), decal(side, 0.012, slat))
        # Side blade intake behind the door: a dark box that stands proud of the flank, with fins.
        blade_x = -0.61
        blade_y = 0.335
        blade_z = side * width * 0.462
        # The opening itself is cut into the quarter panel (see SIDE_INTAKE_*); fit a dark duct and fins inside.
        floor_hit, _, _, _ = body_skin.ray_cast(Vector((blade_x, -side * 1.5, blade_y)), Vector((0, side, 0)))
        floor_z = side * (-floor_hit.y) if floor_hit is not None else blade_z
        floor_z = abs(floor_z) * side
        slot_x = (SIDE_INTAKE_X[0] + SIDE_INTAKE_X[1]) / 2
        add("intakes", "M_GridDuct", duct,
            build_box((slot_x, blade_y, floor_z - side * 0.004), SIDE_INTAKE_X[1] - SIDE_INTAKE_X[0], 0.13, 0.012))
        for k in range(4):
            add("grille_vanes", "M_GridVane", (0.085, 0.092, 0.098, 1.0),
                build_box((SIDE_INTAKE_X[0] + 0.03 + 0.04 * k, blade_y, floor_z + side * 0.012), 0.010, 0.105, 0.034))
        # Front canards (dive planes) on the splitter corners.
        add("front_canards", "M_Carbon", carbon,
            build_box((nose - 0.30, 0.135, side * width * 0.405), 0.20, 0.012, 0.15, 0.0))
        add("front_canards", "M_Carbon", carbon,
            build_box((nose - 0.30, 0.15, side * width * 0.478), 0.20, 0.07, 0.008, 0.0))
        mirror_x = cowl - (0.21 if variant == "crest" else 0.29)
        mirror_y = body_point(mirror_x, side * 0.70, 1)[1] + 0.13
        add("mirror_stems", "M_Carbon", carbon,
            build_box((mirror_x, mirror_y - 0.035, side * width * 0.387), 0.065, 0.042, width * 0.12))
        add("mirror_stems", "M_Carbon", carbon,
            build_box((mirror_x + 0.02, mirror_y - 0.075, side * width * 0.352), 0.055, 0.085, 0.032))
        mirror_stations = [
            dict(x=mirror_x + dx, half_width=span, y_bottom=mirror_y - height, y_top=mirror_y + height)
            for dx, span, height in ((-0.12, 0.038, 0.023), (-0.092, 0.077, 0.042),
                                     (0.008, 0.082, 0.041), (0.053, 0.028, 0.022))
        ]
        verts, faces = build_loft(mirror_stations, 16, 2.4)
        add("mirror_caps", "M_Body", (*style.paint, 1.0),
            ([(x, y - side * width * 0.443, z) for x, y, z in verts], faces))
        add("mirror_glass", "M_GridMirror", (0.25, 0.29, 0.32, 1.0),
            build_box((mirror_x - 0.121, mirror_y, side * width * 0.443), 0.005, 0.034, 0.069))
        add("rocker_blades", "M_Carbon", carbon,
            build_box((0, 0.127, side * width * 0.438), wheelbase * 0.66, 0.036, width * 0.072))

        def side_panel(x, v, lift):
            px, py, pz = body_point(x, side, v)
            return px, py, pz + side * lift

        if variant == "crest":
            handle = [(-0.75, 0.49), (-0.59, 0.49), (-0.58, 0.515), (-0.75, 0.515)]
            add("door_handles", "M_Carbon", carbon, surface_panel(handle, lambda x, v: side_panel(x, v, 0.007)))

        # Dark sill line under the door; keeps the frozen `door_shutlines` part (the shut lines themselves are real grooves).
        sill_line = [(-0.70, 0.150), (0.55, 0.150), (0.55, 0.162), (-0.70, 0.162)]
        add("door_shutlines", "M_GridDuct", duct, surface_panel(sill_line, lambda x, v: side_panel(x, v, 0.004)))
        if variant == "flare":
            scoop = [(-0.87, 0.61), (-0.86, 0.78), (-0.51, 0.69), (-0.22, 0.42), (-0.74, 0.47)]
            inset = [(-0.83, 0.61), (-0.82, 0.74), (-0.52, 0.65), (-0.31, 0.46), (-0.73, 0.51)]
            add("side_scoop_bezels", "M_Carbon", carbon, fascia_bezel(scoop, inset, side_panel, 0.023, 0.008))
            add("side_scoops", "M_GridDuct", duct, surface_panel(inset, lambda x, v: side_panel(x, v, 0.008)))
        if variant != "crest":
            rear_seam = -0.78 if variant == "flare" else -0.86
            handle = [(rear_seam + 0.40, 0.38), (rear_seam + 0.53, 0.38),
                      (rear_seam + 0.54, 0.405), (rear_seam + 0.40, 0.405)]
            add("door_handles", "M_Carbon", carbon, surface_panel(handle, lambda x, v: side_panel(x, v, 0.009)))
        for offset in (0.0, 0.072, 0.144):
            vent = [(-0.72 - offset, 0.63), (-0.74 - offset, 0.80),
                    (-0.70 - offset, 0.82), (-0.67 - offset, 0.66)]
            if variant != "flare":
                add("fender_vents", "M_GridDuct", duct, decal(side, 0.009 if variant == "crest" else 0.007, vent))

    objects = []
    for (name, material, color), geometry in parts.items():
        obj = merge_parts(name, geometry, material, color)
        if name == "mirror_caps":
            for poly in obj.data.polygons:
                poly.use_smooth = len(poly.vertices) == 4
        objects.append(obj)
    set_surface(get_or_create_material("M_Carbon", carbon), 0.43)
    set_surface(get_or_create_material("M_GridLens", lens), 0.20, metallic=0.27, coat=0.50)
    set_surface(get_or_create_material("M_GridHeadlight", light), 0.24, coat=0.35)
    set_surface(get_or_create_material("M_GridTaillight", red), 0.27, coat=0.40)
    set_surface(get_or_create_material("M_GridMirror"), 0.17, metallic=0.80)
    set_surface(get_or_create_material("M_GridExhaust"), 0.33, metallic=0.82)
    set_surface(get_or_create_material("M_GridRedLens"), 0.20, metallic=0.12, coat=0.58)
    set_surface(get_or_create_material("M_GridReflector", reflector), 0.16, metallic=0.85)
    for cover_name, cover_color_rgba in (("M_LampCoverClear", cover_clear), ("M_LampCoverRed", cover_red)):
        cover_mat = get_or_create_material(cover_name, cover_color_rgba)
        set_surface(cover_mat, 0.05, coat=0.0)
        cover_mat.node_tree.nodes.get("Principled BSDF").inputs["Alpha"].default_value = cover_color_rgba[3]
        cover_mat.diffuse_color = cover_color_rgba
    return objects


def build_vehicle(spec, warnings, variant=None):
    if variant is not None:
        spec = deepcopy(spec)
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

    if variant is not None:
        objects = build_grid_body(spec, variant)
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
        style = GRID_VARIANTS[variant]
        lip_width = width * (style.nose_width + 0.018)
        outline = []
        for u in (-1.0, -0.80, -0.60, -0.40, -0.20, 0, 0.20, 0.40, 0.60, 0.80, 1.0):
            outline.append((nose_x - style.nose_sweep * abs(u) ** 3, lip_width * u))
        outline += [(nose_x - splitter_depth - style.nose_sweep, lip_width),
                    (nose_x - splitter_depth - style.nose_sweep, -lip_width)]
        center_y = dims["ride_height_front"] * 0.5
        sv = [real_to_blender(x, center_y + dy, z) for dy in (-0.010, 0.010) for x, z in outline]
        count = len(outline)
        sf = [tuple(range(count)), tuple(range(count, 2 * count))]
        for i in range(count):
            next_i = (i + 1) % count
            sf.append((i, next_i, next_i + count, i + count))
        # Canards: two small raked winglets per side at the bumper corners.
        canards = [(sv, sf)]
        # Upturned front lip: a raised blade along the curved leading edge (real GT3 splitters are rigid
        # carbon plates with a turned-up edge), plus short struts down from the bumper.
        front_pts = outline[:11]
        lv, lf = [], []
        for x, z in front_pts:
            lv += [real_to_blender(x, center_y - 0.010, z), real_to_blender(x, center_y + 0.034, z),
                   real_to_blender(x - 0.014, center_y + 0.034, z), real_to_blender(x - 0.014, center_y - 0.010, z)]
        for i in range(len(front_pts) - 1):
            a, b = i * 4, (i + 1) * 4
            lf += [(a, a + 1, b + 1, b), (a + 1, a + 2, b + 2, b + 1), (a + 2, a + 3, b + 3, b + 2)]
        canards.append((lv, lf))
        for u in (-0.55, -0.20, 0.20, 0.55):
            canards.append(build_box((nose_x - 0.075 - style.nose_sweep * abs(u) ** 3, center_y + 0.045, lip_width * u),
                                     0.012, 0.085, 0.018))
        for side in (-1, 1):
            for k, (dx, dy) in enumerate(((0.20, 0.085), (0.31, 0.135))):
                canards.append(build_box((nose_x - dx - style.nose_sweep * 0.5, center_y + dy, side * (lip_width - 0.050)),
                                         0.13, 0.007, 0.105, angle_z=-0.22))
        sv, sf = merge_parts_data(canards)
    objects.append(make_object("front_splitter", sv, sf, "M_Carbon", (0.02, 0.02, 0.02, 1.0)))

    # Rear diffuser: raked panel from the rear axle to the tail, rising to
    # visual.body_profile.diffuser_height, with a few ribs (fins).
    diffuser_h = bp["diffuser_height"]
    ramp_len = tail_x - rear_axle_x  # negative-going; abs is the span
    diff_thickness = 0.012
    diffuser_half_width = width * 0.5 if variant is None else width * (GRID_VARIANTS[variant].tail_width - 0.016)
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
    if rw.get("enabled", False):
        span = rw["span"]
        chord = rw["chord"]
        thickness = chord * 0.08
        body_h_here = field_at_x(key_stations, rw["offset_x"], "y_top")
        wing_cy = body_h_here + rw["height_above_body"] + thickness / 2.0
        carbon = (0.02, 0.02, 0.02, 1.0)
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
        objects.append(merge_parts("rear_wing_stays", stays, "M_Carbon", carbon))

        # Swept, tapered endplates: low and long at the leading edge, tall at the trailing edge.
        wx = rw["offset_x"]
        plate_outline = [(wx + chord * 0.52, wing_cy - chord * 0.22), (wx - chord * 0.62, wing_cy - chord * 0.30),
                         (wx - chord * 0.66, wing_cy + chord * 0.60), (wx - chord * 0.28, wing_cy + chord * 0.62),
                         (wx + chord * 0.30, wing_cy + chord * 0.22)]
        for side, z in (("l", -span / 2.0), ("r", span / 2.0)):
            pv, pf = build_plate(plate_outline, z, 0.010)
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
            bead = rim_radius * 0.96
            rings.extend(((bead, tyre_width * 0.40), (bead, -tyre_width * 0.40), rings[0]))
        tv, tf = build_revolve(rings, TYRE_SEGMENTS, center, caps=variant is None)
        tyre_obj = make_object(f"tyre_{corner}", tv, tf, "M_Tyre", (0.02, 0.02, 0.02, 1.0))
        if variant is not None:
            for poly in tyre_obj.data.polygons:
                poly.use_smooth = True
        objects.append(tyre_obj)

        if variant is not None:
            # Race-car wheel (reference: GT3 18-inch centre-lock): flat-faced barrel with an outer
            # lip, a recessed hub carrying a hexagonal centre nut, and slender swept spokes whose
            # face is concave (hub inboard of the rim lip).
            out = 1.0 if z >= 0 else -1.0
            rim_width = tyre_width * 0.88
            half = rim_width / 2.0
            lip = [(rim_radius * 0.985, -out * half), (rim_radius, -out * half * 0.88),
                   (rim_radius, out * half * 0.90), (rim_radius + 0.004, out * half),
                   (rim_radius * 0.90, out * half)]
            rim_v, rim_f = build_revolve(lip, RIM_SEGMENTS, center, caps=False)
            dish = wheel_visual.get("dish_depth", 0.06)
            z_hub = out * (half - dish)
            z_rim = out * (half - 0.018)
            hub_radius = 0.088
            hub_v, hub_f = build_revolve([(hub_radius, z_hub - out * 0.020), (hub_radius, z_hub + out * 0.008),
                                          (hub_radius * 0.62, z_hub + out * 0.016)],
                                         HUB_SEGMENTS, center)
            nut_v, nut_f = build_revolve([(0.046, z_hub + out * 0.012), (0.046, z_hub + out * 0.046)],
                                         6, center)
            wheel_parts = [(rim_v, rim_f), (hub_v, hub_f), (nut_v, nut_f)]
            for i in range(spoke_count):
                theta = 2.0 * math.pi * i / spoke_count
                wheel_parts.append(build_spoke(center, theta, hub_radius * 0.8, rim_radius * 0.965,
                                               (0.030, 0.056), (0.020, 0.030),
                                               z_hub, z_rim, 0.20))
            objects.append(merge_parts(f"wheel_{corner}", wheel_parts, "M_WheelRim", (0.75, 0.75, 0.78, 1.0)))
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
                size_z=disc_thickness * 6.0,
                angle_z=theta,
            )
            disc_parts.append((vane_v, vane_f))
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
        objects.append(make_object(f"brake_caliper_{corner}", cal_v, cal_f, "M_Caliper", (0.75, 0.05, 0.05, 1.0)))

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
        objects = build_vehicle(spec, warnings, variant)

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
