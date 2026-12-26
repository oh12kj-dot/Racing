"""Body-mounted details, in model metres. No imported image data or decals."""
import math


# Longitudinal, lateral, half-length and half-width, clockwise from car axis.
# Positions are art anchors, not measurements of the homologated cars.
LATCHES = {
    "crest": (1.825, .500, .063, .056, .15),
    "flare": (2.126, .305, .044, .062,  .00),
    "ridge": (2.045, .463, .064, .033,  .15),
    "mesa":  (2.082, .433, .058, .026,  .17),
    "ion":   (2.184, .393, .019, .025, -.10),
}


def fasteners(mesh, family, uncut_body, vector):
    """Press two quarter-turn escutcheons into the bonnet, reusing body slots."""
    xc, lateral, a, b, angle = LATCHES[family]
    cosine, sine = math.cos(angle), math.sin(angle)
    down = vector((0, 0, -1))
    n = 24
    for side in (-1, 1):
        def loop(dx, dz, rise, exponent):
            ids = []
            for j in range(n):
                theta = j * math.tau/n
                u, v = math.cos(theta), math.sin(theta)
                u = dx * math.copysign(abs(u)**exponent, u)
                v = dz * math.copysign(abs(v)**exponent, v)
                x = xc + cosine*u - side*sine*v
                z = side*lateral + side*sine*u + cosine*v
                # gt3_crest, gt3_mesa and gt3_ion halve the bonnet's quads alike on both sides, after the left one
                q = uncut_body.ray_cast(vector((x, abs(z) if family in ("crest", "mesa", "ion") else -z, 1.65)), down)[0]
                if q is None:
                    raise ValueError((family, "unsupported bonnet catch", x, z))
                ids.append(mesh.add_vertex((x, q.z + rise, z)))
            return ids

        outer = loop(a, b, -.0030, .77)
        # Outside return, rolled shoulder, recessed dark seat, metal turn-tab.
        for r, s, h, power, slot in (
            (a*.988, b*.984, .0013, .77, 2),
            (a*.950, b*.927, .0027, .77, 3),
            (a*.887, b*.813, .0027, .77, 3),
            (a*.850, b*.774, .0015, .77, 2),
            (.014, .014, .0015, 1., 3),
            (.011, .011, .0032, 1., 2),
            (.009, .009, .0032, 1., 0),
            (.007, .0018, .0032, .55, 0),
            (.006, .0015, .0018, .55, 2),
        ):
            inner = loop(r, s, h, power)
            for j in range(n):
                k = (j+1) % n
                mesh.add_face((outer[k], outer[j], inner[j], inner[k]), slot)
            outer = inner
        mesh.add_face(outer[::-1], 2)


def dorsal(x0, roof, glass, body, vector, transform):
    """Low EVO2 spine behind the air intake. Remain in its material island."""
    vertices, faces = [], []
    down = vector((0, 0, -1))
    count = 39
    for i in range(count):
        t = i / (count-1)
        x = (x0-.246)*(1-t) - 1.595*t
        hits = [tree.ray_cast(vector((x, 0, 1.7)), down)[0] for tree in (glass, body)]
        floor = max(pt.z for pt in hits if pt is not None)
        top = max(floor+.007, roof+.019-.067*t-.029*t*t)
        height = floor+(top-floor)*min(1., (1.011-t)*5.6)
        for y, z in ((floor-.009,-.011), (floor-.009,.011),
                     (height-.002,.004), (height,.002),
                     (height,-.002), (height-.002,-.004)):
            vertices.append(transform(x, y, z))
        if i:
            k = (i-1)*6
            for j in range(6):
                q = (j+1) % 6
                faces.append((k+j,k+q,k+6+q,k+6+j))
    faces.extend((tuple(reversed(range(6))), tuple(range(len(vertices)-6,len(vertices)))))
    return vertices, faces
