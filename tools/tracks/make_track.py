"""Build a track definition from a closed polygon, tangent radii and a height profile.

Input vertices are [x, z, radius] in metres. start_m is the horizontal station
from the first corner's exit. Elevation knots are [lap_fraction, height_m] and
are measured from the start line. The output is a sim-track version 1 asset.
"""
import argparse
import bisect
from collections import defaultdict
import json
import math
from pathlib import Path


def subtract(a, b):
    return a[0] - b[0], a[1] - b[1]


def along(point, direction, distance):
    return point[0] + distance * direction[0], point[1] + distance * direction[1]


def unit(vector):
    length = math.hypot(*vector)
    if length == 0.0:
        raise ValueError("consecutive vertices must be distinct")
    return vector[0] / length, vector[1] / length


def fillet(previous, vertex, following, radius):
    incoming = unit(subtract(vertex, previous))
    outgoing = unit(subtract(following, vertex))
    angle = math.atan2(
        incoming[0] * outgoing[1] - incoming[1] * outgoing[0],
        incoming[0] * outgoing[0] + incoming[1] * outgoing[1],
    )
    if not 0.0 < abs(angle) < math.pi:
        raise ValueError("vertices must turn without reversing direction")
    setback = radius * math.tan(abs(angle) / 2.0)
    entry = along(vertex, incoming, -setback)
    exit_point = along(vertex, outgoing, setback)
    center = along(entry, (-incoming[1], incoming[0]), math.copysign(radius, angle))
    start_angle = math.atan2(entry[1] - center[1], entry[0] - center[0])
    return (entry, exit_point, center, start_angle, angle, radius), setback


def course_segments(vertices):
    points = [(x, z) for x, z, _ in vertices]
    corners = [
        fillet(points[i - 1], point, points[(i + 1) % len(points)], vertices[i][2])
        for i, point in enumerate(points)
    ]
    ends = []
    segments = []
    total = 0.0
    for i, (corner, _) in enumerate(corners):
        exit_point = corner[1]
        j = (i + 1) % len(points)
        (entry, _, center, start_angle, angle, radius), setback = corners[j]
        edge = subtract(points[j], points[i])
        straight = math.hypot(*edge) - corners[i][1] - setback
        if straight <= 0.0:
            raise ValueError(f"tangent cuts overlap on edge {i + 1}")
        segments.append((exit_point, unit(edge), None))
        total += straight
        ends.append(total)
        segments.append((center, (start_angle, math.copysign(1.0, angle)), radius))
        total += radius * abs(angle)
        ends.append(total)
    return segments, ends


def point_at(s, segments, ends):
    index = bisect.bisect_right(ends, s)
    u = s - (ends[index - 1] if index else 0.0)
    origin, heading, radius = segments[index]
    if radius is None:
        return along(origin, heading, u)
    angle = heading[0] + heading[1] * u / radius
    return along(origin, (math.cos(angle), math.sin(angle)), radius)


def heights(knots):
    fractions, levels = zip(*knots)
    if (fractions[0] != 0.0 or fractions[-1] != 1.0 or levels[0] != levels[-1]
            or any(a >= b for a, b in zip(fractions, fractions[1:]))):
        raise ValueError("elevation must increase in station from 0 to 1 and close at the same height")
    return fractions, levels


def elevation_at(fraction, fractions, levels):
    i = bisect.bisect_right(fractions, fraction)
    u = (fraction - fractions[i - 1]) / (fractions[i] - fractions[i - 1])
    return levels[i - 1] + (levels[i] - levels[i - 1]) * (1.0 - math.cos(math.pi * u)) / 2.0


def orientation(a, b, c):
    ab = subtract(b, a)
    ac = subtract(c, a)
    return ab[0] * ac[1] - ab[1] * ac[0]


def segments_intersect(a, b, c, d):
    for axis in range(2):
        if max(min(a[axis], b[axis]), min(c[axis], d[axis])) > min(
            max(a[axis], b[axis]), max(c[axis], d[axis])
        ):
            return False
    abc, abd = orientation(a, b, c), orientation(a, b, d)
    cda, cdb = orientation(c, d, a), orientation(c, d, b)
    return min(abc, abd) <= 0 <= max(abc, abd) and min(cda, cdb) <= 0 <= max(cda, cdb)


def require_simple_centerline(points, cell_width):
    # Test non-neighbouring edges, including the closing edge, in spatial buckets.
    buckets = defaultdict(list)
    for i, (a, b) in enumerate(zip(points, points[1:] + points[:1])):
        candidates = set()
        for x in range(math.floor(min(a[0], b[0]) / cell_width),
                       math.floor(max(a[0], b[0]) / cell_width) + 1):
            for z in range(math.floor(min(a[1], b[1]) / cell_width),
                           math.floor(max(a[1], b[1]) / cell_width) + 1):
                bucket = buckets[x, z]
                candidates.update(bucket)
                bucket.append(i)
        for j in candidates:
            if i - j == 1 or i - j == len(points) - 1:
                continue
            if segments_intersect(a, b, points[j], points[j + 1]):
                raise ValueError(f"centerline segments {j + 1} and {i + 1} intersect")


def generate(design):
    name = design["name"]
    vertices = design["vertices"]
    width = design["width_m"]
    start = design["start_m"]
    knots = design.get("elevation", [[0.0, 0.0], [1.0, 0.0]])
    if not isinstance(name, str) or not name.strip() or len(vertices) < 3 or len(knots) < 2:
        raise ValueError("name, at least three vertices and at least two elevation knots are required")
    coordinates = (value for row in [*vertices, *knots] for value in row)
    if not all(math.isfinite(x) for x in (width, start, *coordinates)):
        raise ValueError("all design coordinates and dimensions must be finite")
    min_radius = min(vertex[2] for vertex in vertices)
    if width <= 0.0 or min_radius <= width / 2.0:
        raise ValueError("width must be positive and each radius must exceed half the road width")
    segments, ends = course_segments(vertices)
    length = ends[-1]
    if not 0.0 <= start < ends[0]:
        raise ValueError("the start line must lie on the first straight")
    fractions, levels = heights(knots)
    # A single conservative density has no spacing jumps at tangent transitions or the lap seam.
    # Leave margin for the change from flat station to 3D chord.
    spacing = min(19.0, 0.22 * min_radius)
    count = math.ceil(length / spacing)
    if count > 50_000:
        raise ValueError("design requires more than 50,000 spline control points")
    centerline = []
    for i in range(count):
        u = i / count
        x, z = point_at((start + length * u) % length, segments, ends)
        y = elevation_at(u, fractions, levels)
        centerline.append({"x": x, "y": y, "z": z})
    require_simple_centerline([(p["x"], p["z"]) for p in centerline], spacing)
    chords = [
        math.dist(tuple(a.values()), tuple(b.values()))
        for a, b in zip(centerline, centerline[1:] + centerline[:1])
    ]
    if max(chords) > min(20.0, 0.25 * min_radius):
        raise ValueError("3D chord exceeds the control point spacing limit")
    if any(max(a, b) > 1.5 * min(a, b) for a, b in zip(chords, chords[1:] + chords[:1])):
        raise ValueError("adjacent 3D chord spacing changes too quickly")
    sections = [
        {"width_left": width / 2.0, "width_right": width / 2.0}
        for _ in centerline
    ]
    return {
        "schema_version": 1,
        "description": design.get("description", ""),
        "track": {
            "name": name,
            "centerline": centerline,
            "sections": sections,
            "closed": True,
            "sector_splits": [1.0 / 3.0, 2.0 / 3.0],
            "start_finish": 0.0,
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("design", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    try:
        design = json.loads(args.design.read_text(encoding="utf-8-sig"))
        asset = generate(design)
        with args.output.open("x", encoding="utf-8", newline="\n") as output:
            json.dump(asset, output, indent=2, allow_nan=False)
            output.write("\n")
    except (KeyError, TypeError, ValueError, OSError) as error:
        parser.exit(2, f"{error}\n")


if __name__ == "__main__":
    main()
