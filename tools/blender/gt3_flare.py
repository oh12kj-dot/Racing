"""Porsche 911 GT3 R (992, model year 2026): openings, shut lines and fittings.

Coordinates are photographed points in centimetres (forward of mid-wheelbase,
left of centre, above the road), solved in docs/car-references/gt3/measurements/
flare. The left side is measured and mirrored unless noted.
"""
import math

from mathutils import Vector
from mathutils.geometry import tessellate_polygon

from gt3_carve import DUCT, PAINT, SATIN, SEAL, Carver, car, ease, mirrored, newell, spline

LAMP = ((153.4, 76.3, 76.), (153.2, 81.4, 74.8), (155.9, 84., 73.2), (160.4, 85.7, 70.9), (163.8, 86.9, 67.7), (168.5, 87.6, 63.8),
        (172., 87.3, 61.2), (175.8, 86.6, 58.7), (179.8, 85., 56.4), (182.9, 83.3, 54.7), (185.9, 81.1, 53.3),
        (189.5, 77.4, 52.2), (191.1, 73., 51.9), (190.8, 69.5, 52.7), (188.3, 63.5, 56.5), (184.7, 61.9, 59.8), (182.6, 60.9, 61.9),
        (176.24, 61.3, 65.6), (168.84, 63.2, 70.2), (161.3, 69., 74.8), (157.1, 72.7, 75.9))
# half outlines run from the centre line outwards
MOUTH = ((230., 0, 30.3), (229.74, 14.75, 30.32), (228.11, 29.76, 30.37), (224.0, 48.01, 30.11), (222.6, 53.3, 29.),
         (221.1, 55.5, 27.), (220.2, 57.4, 24.7), (220., 59., 21.5), (219.6, 60.3, 18.8), (217.2, 61.5, 15.),
         (216.9, 62.2, 11.6), (216., 63.4, 4.))
SURROUND = ((229.2, 0, 33.4), (229.66, 14.74, 33.58), (228.98, 23.71, 33.71), (225.0, 44.28, 33.56),
            (223.9, 47.62, 35.94), (220.29, 57.22, 36.66), (217.37, 63.52, 36.64), (214.71, 68.63, 36.26),
            (212.6, 73.14, 34.63), (210.98, 76.76, 30.71), (208.67, 79.29, 24.68), (204.5, 82.8, 13.4))
HOOK = ((228.67, 19.02, 38.75), (227.2, 29.71, 38.67), (224.51, 41.83, 38.71), (224.5, 42.44, 38.4),
        (224.84, 42.43, 37.55), (228.15, 26.81, 37.5), (228.58, 26.1, 35.64), (228.87, 24.3, 34.79),
        (229.05, 22.62, 35.76), (228.89, 21.89, 37.33), (229.1, 19.5, 37.38), (229.02, 18.72, 37.85))
BONNET = ((220.67, 0, 49.74), (220.48, 11.83, 49.83), (219.58, 26.89, 49.99), (219.06, 34.74, 50.17),
          (217.66, 37.52, 50.33), (215.41, 38.83, 50.72), (195.48, 44.4, 58.32), (166.69, 52.27, 70.17),
          (138.94, 59.2, 78.65), (103.9, 65.73, 81.89), (77.1, 69.37, 81.13))
BUMPER = ((216.5, 41.0, 50.21), (207.13, 59.97, 50.21), (195.02, 74.37, 50.41), (184.59, 90.17, 50.79),
          (177.8, 97.47, 50.9), (166.8, 99.62, 50.87), (160.53, 102.63, 51.32))
SCOOP = ((179.01, 0, 68.37), (178.26, 18.76, 68.37), (177.54, 25.08, 68.42), (176.2, 28.28, 68.79),
         (172.32, 31.58, 69.99), (164.88, 35.06, 72.07), (155.46, 38.68, 74.47), (141.56, 43.24, 78.11),
         (124.04, 48.81, 80.97), (104.24, 54.73, 82.55), (92., 58., 83.), (80., 60.5, 84.), (72., 59., 85.), (70., 50., 86.),
         (70., 0, 88.))
NACA = ((175.37, -46.14, 67.42), (177.87, -32.88, 67.83), (180.51, -31.91, 66.78), (196.32, -29.17, 59.7),
        (198.92, -29.4, 58.39), (199.43, -30.92, 58.0), (198.64, -35.27, 58.0), (195.12, -38.49, 59.42))
INTAKE = ((-60.13, 83.45, 73.1), (-68.01, 85.2, 73.79), (-74.67, 86.81, 74.37), (-78.73, 88.57, 74.17),
          (-81.07, 91.25, 72.34), (-79.91, 93.65, 68.19), (-78.06, 95.08, 63.35), (-75.7, 95.34, 58.62),
          (-72.6, 94.75, 54.0), (-68.03, 93.33, 48.71), (-63.37, 91.2, 45.08), (-58.14, 88.6, 42.31),
          (-53.63, 86.65, 41.05), (-50.04, 85.58, 40.26), (-49.4, 85.38, 40.92), (-52.02, 85.73, 45.87),
          (-55.87, 86.29, 53.51), (-58.36, 86.15, 61.29), (-59.58, 85.19, 67.62))
HANDLE = ((-23.11, 86.9, 65.23), (-26.56, 86.59, 66.31), (-35.3, 85.68, 67.72), (-42.7, 84.69, 68.17),
          (-49.41, 84.06, 67.14), (-50.22, 84.34, 65.54), (-48.4, 84.79, 62.82), (-45.35, 85.23, 61.7),
          (-36.25, 86.33, 60.95), (-26.71, 86.99, 61.47), (-22.69, 87.12, 62.56))
SLOTS = {
    "front": ((165.85, 97.34, 56.18), (163.48, 98.97, 56.18), (164.54, 102.56, 45.59), (167.34, 101.36, 45.35)),
    "sill": ((-75.88, 98.85, 39.21), (-79.12, 100.37, 38.98), (-78.4, 100.52, 27.41), (-75.19, 99.24, 27.34)),
    "rear": ((-153.7, 92.34, 75.57), (-155.71, 91.16, 75.71), (-156.92, 91.17, 74.94), (-161.07, 97.09, 66.79),
             (-157.72, 97.73, 66.74)),
}
SILL = ((-49., 86.4, 32.4), (-60.84, 91.73, 32.59), (-74.28, 98.55, 33.04), (-85.95, 102.93, 33.25))
# outlet behind the front wheel, seen from the side: the fender's trailing edge from the top down (forward, height),
# then the gap under the fender's lower end
VENT_EDGE = ((87.6, 69.9), (88.2, 68.4), (87.4, 65.7), (85.2, 61.8), (82.8, 57.2), (80.6, 51.3), (78.6, 45.4), (77.2, 40.3),
             (76.4, 36.4), (77.3, 32.), (79.6, 28.2))
VENT = ((72.4, 71.2), (80., 70.95), (85.8, 70.7))+VENT_EDGE+((93., 28.), (93., 9.), (80.2, 9.), (80., 26.6), (73.2, 26.6), (73.2, 36.),
                                                            (73.7, 45.), (73.8, 53.), (73.3, 62.))
# rear edge of its dark part, where the bodywork next to the door starts (forward, height)
VENT_DARK = ((84.3, 71.), (83.6, 70.3), (81., 66.), (79.1, 62.5), (78.2, 58.1), (77.4, 52.2), (76.7, 47.1), (76., 41.5), (75.6, 36.4))
LOUVER_BED = ((136.8, 64.8, 78.4), (139.4, 88.2, 75.6), (110.4, 90.2, 76.6), (108.6, 66.4, 81.6))
DECK = ((-155.38, 96.42, 70.64), (-159.21, 94.11, 70.92), (-166., 90., 71.4))
LID = ((-155.61, 41.77, 93.43), (-166.87, 46.19, 90.86), (-175.87, 45.97, 87.84), (-180.49, 46.71, 86.18),
       (-180.29, 49.54, 85.87), (-181.09, 55.57, 84.17), (-180.22, 61.7, 82.48), (-180.01, 66.24, 80.78),
       (-180.44, 69.81, 78.36), (-181.5, 72.1, 75.6), (-181.9, 72.7, 73.6), (-182., 72.9, 72.2))
OVAL = ((-184.09, 59.41, 82.1), (-184.05, 57.16, 82.92), (-186.35, 55.42, 83.04), (-193.19, 56.31, 82.1),
        (-197.09, 57.46, 81.09), (-197.49, 58.64, 80.26), (-193.79, 59.6, 79.96), (-188.84, 60.08, 80.72))
TAIL_DUCT = ((-223.45, 0, 82.6), (-222.64, 21.53, 82.41), (-220.39, 33.27, 82.03), (-219.7, 34.93, 81.61),
             (-218.23, 36.98, 80.22), (-216.73, 38.42, 78.1), (-216.44, 39.27, 76.43), (-219.65, 20.61, 76.69),
             (-220.32, 0, 76.9))
TAIL_LAMP = ((-220.13, 0, 74.36), (-217.63, 32.47, 74.36), (-205.76, 54.09, 73.8), (-183.43, 71.3, 72.81),
             (-177.78, 75.76, 72.33), (-170.66, 83.16, 71.76), (-167.52, 90.5, 71.28), (-166.12, 90.1, 69.39),
             (-169.24, 87.2, 66.37), (-185.7, 83.73, 65.29), (-195.47, 79.57, 64.99), (-205.2, 72.49, 65.2),
             (-213.44, 62.18, 65.46), (-219.71, 51.55, 65.92), (-221.22, 47.67, 66.53), (-218.68, 45.75, 68.15),
             (-214.09, 44.82, 70.19), (-216.9, 32.27, 70.38), (-219.01, 0, 70.8))
APRON = ((-234., 0, 52.), (-233.63, 37.12, 51.9), (-221.73, 69.09, 51.14), (-211.58, 80.07, 50.35),
         (-208.87, 81.91, 49.47), (-206.36, 83.21, 47.82), (-203.33, 84.42, 44.62), (-200.22, 86.25, 38.39),
         (-196.36, 87.96, 32.03), (-190.7, 88.6, 25.4), (-187.5, 89.2, 19.), (-186., 89.2, 5.))


def whole(half, **keys):
    """Closed outline across the centre line from its left half (first and last point on it)."""
    left = [car(p) for p in half]
    if abs(half[-1][1]) > 1.e-6:
        raise ValueError("half outline must return to the centre line")
    return spline(left+mirrored(left[1:-1])[::-1], **keys)


def across(half):
    """Open path over the centre line."""
    left = [car(p) for p in half]
    return spline(mirrored(left[1:])[::-1]+left, closed=False)


def sides(points, **keys):
    left = spline([car(p) for p in points], **keys)
    return (1, left), (-1, mirrored(left)[::-1])


class Fittings:
    """Geometry handed from the cuts to the detail parts, in model metres."""

    def __init__(self):
        self.parts = {}

    def add(self, name, verts, faces):
        self.parts.setdefault(name, []).append(([tuple(v) for v in verts], [tuple(f) for f in faces]))


def strip(rows, closed=False):
    """Quads between successive equal-length rows of points."""
    n = len(rows[0])
    verts = [p for row in rows for p in row]
    faces = [(j*n+k, j*n+(k+1) % n, (j+1)*n+(k+1) % n, (j+1)*n+k)
             for j in range(len(rows)-1) for k in range(n if closed else n-1)]
    return verts, faces


def light_line(tree):
    """The rear light line on the skin: its height, forward position and outward direction."""
    step, count, reach = .015, 52, .0165

    def height(z):
        return .7265-.0165*ease((abs(z)-.30)/.44)

    def line(dy):
        raw = [tree.ray_cast(Vector((-2.9, -k*step, height(k*step)+dy)), Vector((1, 0, 0)), 1.4)[0].x for k in range(count)]
        for _ in range(2):
            raw = [sum(raw[min(count-1, abs(k+d))]-(k+d-min(count-1, k+d))*(raw[-2]-raw[-1]) for d in range(-1, 2))/3.
                   for k in range(count)]
        return raw
    low, high = line(-reach), line(reach)

    def along(z, dy):
        # straight from edge to edge, so lens, light and bezel keep their order
        f = min(abs(z)/step, count-1.001)
        i, t = int(f), .5+.5*dy/reach
        return sum((low[j]+(high[j]-low[j])*t)*w for j, w in ((i, 1.-f+i), (i+1, f-i)))

    def outward(z):
        return Vector((-1., 0, (along(z+.045, 0.)-along(z-.045, 0.))/.09)).normalized()
    return height, along, outward


def skin_y(tree, x, z):
    """Lateral position of the uncut skin (cm) at a point of the side view."""
    hit = tree.ray_cast(Vector((.01*x, 1.4, .01*z)), Vector((0, -1, 0)), .7)[0]
    return 100.*hit.y if hit else 97.


def vent_outline(tree, side):
    line = spline([Vector((.01*x, .01*z, -side*.01*skin_y(tree, x, z))) for x, z in VENT], fillet=.004)
    return line if side > 0 else line[::-1]


def vent_edge(z):
    return .01*lookup(sorted((b, a) for a, b in VENT_EDGE), 100.*z)


def fender_tail(c, tree):
    """The front fender's rear end stands off the door and stops above the floor; the outlet opens behind it."""
    def flare(x, z):
        return .074*ease((.71-z)/.26)*(1.-1.5*max(0., x-.77))*ease((1.20-x)/.15)
    for i, (x, y, z) in enumerate(c.verts):
        w = abs(z)
        if not (.735 < x < 1.20 and .10 < y < .71 and w > .74):
            continue
        near, ahead = ease((w-.74)/.10), 0.
        if y > .272:
            edge = vent_edge(y)
            shift = flare(x, y)*ease((x-.74)/max(.002, edge-.750))
            # its lip stands closer to the tyre towards the ground
            ahead = .020*near*ease((.62-y)/.20)*ease((x-edge)/.07)*ease((1.10-x)/.12)
        else:
            # the panel under it runs on from the door towards the wheel
            shift = -.078*ease((x-.735)/.065)
        c.verts[i] = (x+ahead, y, math.copysign(w+shift*near, z))

    def put(rows, slot, side):
        verts, faces = strip(rows)
        base = len(c.verts)
        c.verts.extend(tuple(p) for p in verts)
        c.mesh.faces.extend((tuple(base+k for k in (f if side > 0 else f[::-1])), slot, True) for f in faces)

    # the turned-in edge of the arch is dark from here down
    def folded(ids):
        ring = [c.at(i) for i in ids]
        p, n = sum(ring, Vector())/len(ring), newell(ring).normalized()
        if .80 < p.x < .95 and abs(p.z) > .70 and min(q.y for q in ring) < .274:
            return True
        return .74 < p.x < .95 and p.y < .45 and abs(p.z) > .70 and n.z*math.copysign(1., p.z) < .35 and n.x > -.4
    c.mesh.faces = [(ids, SEAL if slot == PAINT and folded(ids) else slot, smooth) for ids, slot, smooth in c.mesh.faces]
    for side in (1, -1):
        def at(x, y, z, side=side):
            return Vector((.01*x, .01*z, -side*.01*y))
        # bodywork between the door and the dark opening, rolled in at its front edge
        rows = []
        for k in range(16):
            z = 71.05-34.9*k/15.
            dark = lookup(sorted((b, a) for a, b in VENT_DARK), z)
            rear = lookup(sorted((b, a) for a, b in VENT[-5:]+VENT[:1]), z)
            foot = skin_y(tree, rear, z)
            line = [(rear-.1, foot-.35), (rear+.2, foot-.5)]
            line += [(rear+.2+(dark-rear-.9)*t, foot-.5-.6*t*t) for t in (.2, .4, .6, .8, 1.)]
            line += [(dark-.25, foot-1.4), (dark, foot-2.1), (dark, foot-6.)]
            rows.append([at(x, y, z) for x, y in line])
        put([r[:9] for r in rows], PAINT, side)
        put([r[8:] for r in rows], SEAL, side)
        # dark floor of the gap, so the road does not show past the sill
        put([[at(x, y, 15.2) for x in (72.6, 77., 81., 85.5)] for y in (72., 80., 88.8)], SEAL, side)
        put([[at(x, 73., z) for x in (72.6, 77., 82.)] for z in (28.5, 21., 14.8)], SEAL, side)
        # backs the front bumper, which is a single skin seen from inside the arch
        put([[at(174., y, z) for y in (58., 80., 95.)] for z in (47., 32., 15.)], SEAL, side)
        # below the opening the fender turns in to the door
        rows = []
        for k in range(11):
            z = 36.4-8.6*k/10.
            x0, x1 = 100.*vent_edge(.01*z), 73.2
            y0 = skin_y(tree, x0+.3, z)+100.*flare(.01*x0, .01*z)-.1
            y1 = skin_y(tree, x1, z)-.3
            rows.append([at(x0+.25+(x1-x0-.25)*t, y0+(y1-y0)*(.35*t+.65*ease(t)), z) for t in [i/12. for i in range(13)]])
        put([r[::-1] for r in rows], PAINT, side)
        shelf = [rows[0][::-1], [p+Vector((.004, -.010, side*.05)) for p in rows[0][::-1]]]
        put(shelf[::-1], SEAL, side)


def carve(mesh, tree, body):
    """Cut every opening of the photographed car; returns the pieces kept for the fittings."""
    c = Carver(mesh, tree)
    fit = Fittings()
    fit.carver = c
    fit.light_line = light_line(tree)
    ahead, astern, up, down = Vector((1, 0, 0)), Vector((-1, 0, 0)), Vector((0, 1, 0)), Vector((0, -1, 0))
    lip = ((.0012, .0003), (.0035, .0016), (.006, .006), (.0066, .012))

    # Air intake across the nose; everything behind its rim is dark.
    fit.mouth = c.cut(spline([car(p) for p in MOUTH]+mirrored([car(p) for p in MOUTH[1:]])[::-1]), ahead, reach=.25)
    fit.mouth_rim = c.rim(fit.mouth, ((.002, .0006), (.006, .004), (.0085, .010), (.0095, .022)),
                          (PAINT, PAINT, PAINT, SEAL))
    c.recess(spline([car(p) for p in HOOK], fillet=.002), .030, view=ahead)

    fit.lamps = []
    for side, line in sides(LAMP):
        piece = c.cut(line)
        rim = c.rim(piece, ((.0008, .0002), (.0022, .0012), (.0034, .0040), (.0042, .012)), (PAINT, SEAL, SEAL, SEAL))
        fit.lamps.append((side, piece, rim[0][0]))

    # Radiator exit: a lip across the bonnet, floor rising to the screen foot.
    front, back = 1.79, .78

    def scoop(p):
        return .130*ease((p.x-back)/(front-back))**.8
    fit.scoop = c.cut(whole(SCOOP, fillet=.012), up)
    c.rim(fit.scoop, lambda p: tuple((min(i, .5*scoop(p)), min(d, scoop(p))) for i, d in
                                     ((.0015, .0004), (.004, .002), (.0055, .0065)))+((.0060, scoop(p)+.0005),),
          (PAINT, PAINT, SEAL, SEAL))
    c.floor(fit.scoop, scoop, SATIN)
    fit.scoop_depth = scoop
    def ramp(p):
        return .004+.056*ease((1.992-p.x)/.17)
    outline = spline([car(p) for p in NACA])
    c.recess(outline, ramp, view=up, wall=SEAL)
    # painted ramp over the dark floor, ending in a straight edge at the opening
    rows = []
    for k in range(13):
        x = 1.762+(1.989-1.762)*k/12.
        side = sorted(a.z+(b.z-a.z)*(x-a.x)/(b.x-a.x) for a, b in zip(outline, outline[1:]+outline[:1]) if (a.x > x) != (b.x > x))
        row = []
        for i in range(9):
            z = side[0]+.0015+(side[-1]-side[0]-.003)*i/8.
            q, n, _, _ = tree.ray_cast(Vector((x, -z, 1.4)), Vector((0, 0, -1)), 1.4)
            q, n = Vector((q.x, q.z, -q.y)), Vector((n.x, n.z, -n.y))
            row.append(q-n*(ramp(q)-.0025))
        rows.append(row)
    verts, faces = strip(rows)
    base = len(c.verts)
    c.verts.extend(tuple(p) for p in verts)
    c.made.extend((tuple(base+i for i in (f if (verts[f[1]]-verts[f[0]]).cross(verts[f[2]]-verts[f[0]]).y > 0 else f[::-1])), PAINT, True)
                  for f in faces)

    fit.intakes, fit.vents, fit.beds, fit.handles = [], [], [], []
    for side, line in sides(INTAKE, fillet=.012):
        piece = c.cut(line, Vector((0, 0, side)) * -1.)
        rim = c.rim(piece, ((.003, .0008), (.009, .0050), (.012, .013), (.0125, .028)), (PAINT, PAINT, SEAL, SEAL))
        fit.intakes.append((side, piece, rim[0][0]))
    for side in (1, -1):
        c.recess(vent_outline(tree, side), lambda p: .030+.055*ease((p.y-.275)/.02), view=Vector((0, 0, -side)), roll=.003)
        fit.vents.append(side)
    for side, line in sides(LOUVER_BED, fillet=.012):
        piece = c.cut(line, up)
        rim = c.rim(piece, ((.001, .0003), (.002, .002), (.0022, .012)), (PAINT, SEAL, SEAL))
        fit.beds.append((side, piece, rim[0][0]))
    for points in SLOTS.values():
        for side, line in sides(points, fillet=.002):
            c.recess(line, .024, roll=.0015)
    for side, line in sides(OVAL):
        c.recess(line, .004, roll=.0015)

    # Tail: outlet under the lip, lamp band, and the open lower rear.
    fit.outlet = c.cut(whole(TAIL_DUCT, fillet=.004), astern)
    c.rim(fit.outlet, ((.0012, .0003), (.0035, .002), (.0045, .008), (.005, .1005)), (PAINT, PAINT, SEAL, SEAL))
    c.floor(fit.outlet, lambda p: .100, SEAL)

    def lamp_depth(p):
        # the floor runs parallel to the light line, not to the skin it was cut from
        _, along, outward = fit.light_line
        z, dy = p.z, max(-.0165, min(.0165, p.y-fit.light_line[0](p.z)))
        proud = (p-Vector((along(z, dy), p.y, z))).dot(outward(z))
        follow = 1.-ease((abs(z)-.735)/.05)
        # behind the lamp the floor may come level with the skin; its edges stay below it
        least = .004-.007*(1.-ease((abs(p.y-fit.light_line[0](z))-.013)/.007))
        return max(least, min(.045, .0158+follow*(proud-LAMP_PROUD)))
    fit.tail_lamp = c.recess(whole(TAIL_LAMP, fillet=.003), lamp_depth, view=astern, facing=.03, reach=.12, even=True,
                             along=lambda p: fit.light_line[2](p.z))
    left = [car(p) for p in APRON]
    fit.apron = c.cut(spline(left+mirrored(left[1:])[::-1], fillet=.004), astern, facing=.02, reach=.25)
    c.rim(fit.apron, ((.001, .0004), (.002, .002), (.002, .014)), (PAINT, PAINT, SEAL), along=astern)
    box = [Vector((x, .15, z)) for x, z in ((-2.6, -.87), (-1.76, -.87), (-1.76, .87), (-2.6, .87))]
    fit.belly = c.cut(box, down, slots=(0, 1, 2, 3, 4), facing=.5, reach=.12)

    # Shut lines last, so they run into the openings.
    c.seam(across(BONNET))
    c.seam(across(SURROUND), width=.003, depth=.003)
    for rows in (body.door_front, body.door_rear):
        for side in (1, -1):
            line = []
            for height, x in rows:
                q = tree.ray_cast(Vector((.001*x, side*1.4, .001*height)), Vector((0, -side, 0)), 1.)[0]
                line.append(Vector((q.x, q.z, -q.y)))
            c.seam(spline(line, closed=False), depth=.007)
    for path in (BUMPER, SILL, DECK, LID):
        for side, line in sides(path, closed=False):
            c.seam(line)
    c.finish()

    def tucked(ids):
        ring = [c.at(i) for i in ids]
        p, n = sum(ring, Vector())/len(ring), newell(ring).normalized()
        return n.y > -.6 and n.z*p.z < .5*abs(p.z) and p.y < .60 and abs(p.z) < .925 and (-1.80 < p.x < -.70 or .72 < p.x < 1.74)
    c.mesh.faces = [(ids, SEAL if slot == PAINT and tucked(ids) else slot, smooth) for ids, slot, smooth in c.mesh.faces]
    fender_tail(c, tree)
    rear_panel(c)
    return fit


# ---- fittings -------------------------------------------------------------------------------------
# the light bar stands this much further out than the smoothed skin line
LAMP_PROUD = .009
# outer edge of the front blades along their length: share of length, lateral
BLADE = ((0., 88.), (.07, 93.8), (.14, 96.1), (.21, 98.), (.29, 99.7), (.36, 100.8), (.43, 101.7), (.5, 102.5),
         (.57, 103.), (.64, 103.4), (.71, 103.6), (1., 103.8))
# splitter crest: lateral, forward, height
SPLITTER = ((0, 235., 13.6), (20, 233.8, 13.), (40, 230.7, 11.8), (60, 222.8, 11.1), (75, 216.6, 11.),
            (84, 211., 11.), (90, 206., 10.7), (95.5, 201., 10.3), (98.5, 195.5, 10.))
# lower rear panel: lateral, forward position at z 52 / 39.2 / 38 / 26.5
PANEL = ((0, 229.5, 231.3, 231.5, 231.5), (17, 229.2, 231.2, 231.5, 231.5), (35, 227.8, 229.4, 229.6, 229.6),
         (50, 221.8, 225.6, 226., 226.2), (60, 215.6, 217.6, 220.4, 221.4), (67, 211.8, 211.6, 215.4, 216.6),
         (78, 203., 203., 206.6, 205.6), (84, 197.5, 197.5, 201.4, 198.6),
         (86.6, 195.5, 195.5, 199.3, 196.), (88.2, 186., 186., 188., 186.))
PANEL_EDGE = ((0, 53.), (66.4, 52.6), (66.9, 49.7), (68.9, 39.3), (88.1, 39.), (88.1, 25.2), (53.9, 27.9), (50.6, 36.8),
              (47.5, 38.4), (17.4, 38.2), (12.2, 42.6), (0, 43.4))
ENDPLATE = ((-200.6, 121.8), (-202.5, 124.5), (-206.8, 125.6), (-240.8, 126.8), (-243.2, 125.4), (-243.4, 122.8),
            (-241.0, 111.7), (-238.3, 108.3), (-230.6, 105.4), (-219.6, 103.2), (-208.7, 102.0), (-205.5, 102.6),
            (-203.3, 104.8), (-201.6, 110.8))
WING = ((-243.6, 124.2), (-233.5, 121.), (-222.8, 118.9), (-211.5, 117.6), (-204., 117.1), (-201.2, 116.), (-200.4, 114.5),
        (-201.6, 113.), (-205.5, 111.9), (-212.5, 111.7), (-222.9, 112.9), (-232., 116.6), (-243.4, 123.3))
STAY = ((-175.4, 86.4), (-186.5, 121.3), (-189.8, 125.1), (-193.7, 127.3), (-198.2, 128.2), (-219.8, 128.5),
        (-223.9, 127.0), (-224.4, 123.), (-224.2, 118.6), (-212., 117.2), (-211.9, 120.6), (-209.1, 122.4), (-204.5, 123.3),
        (-198.3, 121.6), (-195.8, 117.3), (-190.9, 82.6))
STAY_WINDOW = ((-179.3, 89.2), (-187.4, 116.1), (-188.8, 117.9), (-191.0, 117.8), (-191.6, 116.2), (-187.5, 86.8),
               (-185.9, 85.6), (-183.1, 86.4), (-180.2, 87.7))
FIN_Y = (.336,)
# plan of the outer guide: forward, lateral (m); its foot and head heights
GUIDE = ((-1.80, .742), (-1.92, .722), (-2.03, .680), (-2.16, .607), (-2.284, .556))


def lookup(rows, q, column=1):
    if q <= rows[0][0]:
        return rows[0][column]
    for a, b in zip(rows, rows[1:]):
        if q <= b[0]:
            return a[column]+(b[column]-a[column])*(q-a[0])/(b[0]-a[0])
    return rows[-1][column]


def smooth_row(rows, q, column):
    """Lookup through a table with rounded knees."""
    return sum(lookup(rows, abs(q+d), column)*w for d, w in ((-3., .25), (0., .5), (3., .25)))


def plate(outline, low, high, to3, hole=None):
    """Flat slab from an outline, optional window; to3(a, b, level) places it."""
    loops = [list(outline)]+([list(hole)] if hole else [])
    flat = [Vector((a, b, 0.)) for loop in loops for a, b in loop]
    tris = tessellate_polygon([[Vector((a, b, 0.)) for a, b in loop] for loop in loops])
    n = len(flat)
    verts = [to3(p.x, p.y, level) for level in (low, high) for p in flat]
    faces = [tuple(t) for t in tris]+[tuple(i+n for i in reversed(t)) for t in tris]
    base = 0
    for loop in loops:
        m = len(loop)
        faces += [(base+k, base+(k+1) % m, base+(k+1) % m+n, base+k+n) for k in range(m)]
        base += m
    return verts, faces


def tube(path, radius, count=16, caps=True):
    """Round bar through points."""
    rows = []
    for k, p in enumerate(path):
        t = (path[min(k+1, len(path)-1)]-path[max(k-1, 0)]).normalized()
        a = t.cross(Vector((0, 1, 0)) if abs(t.y) < .9 else Vector((1, 0, 0))).normalized()
        b = t.cross(a)
        r = radius[k] if isinstance(radius, (list, tuple)) else radius
        rows.append([p+(a*math.cos(math.tau*i/count)+b*math.sin(math.tau*i/count))*r for i in range(count)])
    verts, faces = strip(rows, closed=True)
    if caps:
        faces += [tuple(range(count)), tuple(range(len(verts)-count, len(verts)))]
    return verts, faces


def panel_x(y_left, z):
    """Forward position of the lower rear panel (cm in, m out, negative)."""
    a = abs(y_left)
    top, ledge, step, foot = (smooth_row(PANEL, a, k) for k in (1, 2, 3, 4))
    if z > 39.2:
        x = ledge+(top-ledge)*(z-39.2)/12.8
    elif z > 38.:
        x = step+(ledge-step)*(z-38.)/1.2
    else:
        x = foot+(step-foot)*(z-26.5)/11.5
    return -.01*x


class Sheet:
    """Minimal face store for the carver."""

    def __init__(self, verts, faces):
        self.verts, self.faces = [tuple(v) for v in verts], [(tuple(f), PAINT, True) for f in faces]


def rear_panel(c):
    """The separate painted panel under the tail, added to the body in the paint slot."""
    ys = [-91.+182.*i/50. for i in range(51)]
    zs = [24., 25.5, 27.5, 30., 32.5, 35., 36.6, 37.6, 38., 38.4, 38.8, 39.2, 39.6, 40.6, 42.5, 45., 47.5, 50., 52., 54.]
    rows = [[Vector((panel_x(y, z), .01*z, -.01*y)) for y in ys] for z in zs]
    verts, faces = strip(rows)
    faces = [f if (rows[0][1]-rows[0][0]).cross(rows[1][0]-rows[0][0]).x < 0. else f[::-1] for f in faces]
    sheet = Sheet(verts, faces)
    knife = Carver(sheet, c.tree)
    half = [Vector((panel_x(y, z), .01*z, -.01*y)) for y, z in PANEL_EDGE]
    outline = spline(half+mirrored(half[1:-1])[::-1], step=.02, corner=25., fillet=.012)
    piece = knife.cut(outline, Vector((-1, 0, 0)), facing=-.2, reach=.3)
    base = {}
    for i, p in piece.points().items():
        c.verts.append(tuple(p))
        base[i] = len(c.verts)-1
    c.mesh.faces.extend((tuple(base[i] for i in t), PAINT, True) for t in piece.triangles)
    for chain, closed in piece.chains:
        ring = [base[i] for i in chain]
        rows = [ring]
        for depth in (.004, .030):
            row = []
            for i in chain:
                p = knife.at(i)
                c.verts.append((p.x+depth, p.y, p.z))
                row.append(len(c.verts)-1)
            rows.append(row)
        n = len(ring)
        for a, b, slot in ((rows[0], rows[1], PAINT), (rows[1], rows[2], SEAL)):
            for k in range(n if closed else n-1):
                m = (k+1) % n
                c.mesh.faces.append(((a[m], a[k], b[k], b[m]), slot, True))


def fittings(fit, add):
    """Lamps, ducts, aero and mirrors. add(name, material, colour, (verts, faces)) in model metres."""
    c = fit.carver
    store = add

    def add(name, material, colour, geometry):
        store(name, material, colour, geometry if name in ("headlamp_covers", "rear_lamp_covers", "mirror_glass") else solid(geometry))
    ahead, astern, up, down = Vector((1, 0, 0)), Vector((-1, 0, 0)), Vector((0, 1, 0)), Vector((0, -1, 0))
    carbon = (.016, .019, .024, 1.)

    def ray(p, d, reach=3.):
        o, a = Vector((p[0], -p[2], p[1])), Vector((d[0], -d[2], d[1]))
        q, n, _, _ = c.tree.ray_cast(o, a, reach)
        if q is None:
            raise ValueError(("no skin", tuple(round(v, 3) for v in p)))
        return Vector((q.x, q.z, -q.y)), Vector((n.x, n.z, -n.y))

    def put(name, geometry, material="M_Carbon", colour=carbon):
        add(name, material, colour, geometry)
    walls = ("M_GT3DuctReturn", (.018, .021, .025, 1.))
    core = ("M_GT3CoolerCore", (.029, .034, .038, 1.))
    fins = ("M_GT3CoolerFins", (.195, .218, .232, 1.))
    blades = ("M_GT3Louver", (.049, .055, .061, 1.))

    headlamps(fit, add)
    tail_lamp(fit, add, ray)

    # -- nose: cooler behind the mouth, dividers to the brake ducts
    ring = max((r for r, _ in fit.mouth_rim), key=len)
    mid = Vector((0, .20, 0))
    back = 2.055
    first = [p+Vector((-.004, (p.y-mid.y)*.03, p.z*.012)) for p in ring]
    last = [Vector((back, mid.y+(p.y-mid.y)*.97, p.z*.97)) for p in ring]
    put("main_grille_walls", strip([first, [a.lerp(b, .5) for a, b in zip(first, last)], last]), *walls)
    loop = [(p.z, p.y) for p in last]+[(last[-1].z, .085), (last[0].z, .085)]

    def span(y):
        hits = []
        for (a, b), (d, e) in zip(loop, loop[1:]+loop[:1]):
            if (b > y) != (e > y):
                hits.append(a+(y-b)*(d-a)/(e-b))
        return min(hits), max(hits)

    def head(z):
        hits = [b+(z-a)*(e-b)/(d-a) for (a, b), (d, e) in zip(loop, loop[1:]) if (a > z) != (d > z)]
        return max(hits, default=.09)
    ends = min(a for a, _ in loop)+.001, max(a for a, _ in loop)-.001
    parts = (("main_grille", -.352, .352), ("front_brake_duct", -.56, -.360), ("front_brake_duct", .360, .56))
    for name, lo, hi in parts:
        lo, hi = max(lo, ends[0]), min(hi, ends[1])
        cols = [lo+(hi-lo)*k/18. for k in range(19)]
        x = back+(.0 if name == "main_grille" else .002)
        put(name+"_core", strip([[Vector((q, y, z)) for z in cols for q, y in ((at, .085 if low else head(z)),)]
                                 for at, low in ((x, True), (x, False), (x-.004, False), (x-.004, True), (x, True))]), *core)
        for k in range(9 if name == "main_grille" else 7):
            y = .100+.0225*k if name == "main_grille" else .105+.028*k
            if y > .285:
                break
            a, b = span(y)
            a, b = max(a, lo), min(b, hi)
            if b-a < .02:
                continue
            put(name+"_fins", ([Vector((x+.0025, y+h, q)) for h in (-.0022, .0022) for q in (a, b)], [(0, 1, 3, 2)]), *fins)
    for side in (-1, 1):
        z = side*.356
        put("front_brake_duct_walls", plate([(back-.004, .085), (2.205, .085), (2.262, .305), (back-.004, .325)],
                                            z-.004, z+.004, lambda a, b, q: Vector((a, b, q))), *walls)
        put("grille_vanes", plate([(back-.004, .085), (2.10, .085), (2.125, .309), (back-.004, .330)],
                                  side*.122-.003, side*.122+.003, lambda a, b, q: Vector((a, b, q))),
            "M_GridVane", (.085, .092, .098, 1.))
        for y in (.165, .235):
            _, end = span(y)
            put("front_brake_duct_louvers",
                plate([(2.075, y-.003), (2.128, y+.010), (2.128, y+.013), (2.075, y)], side*.353, side*(end+.012),
                      lambda a, b, q: Vector((a, b, q))), *blades)

    # -- bonnet outlet: mesh over the forward floor and the cabin air hose on the right
    def floor_at(x, z, rise):
        p, _ = ray((x, 1.6, z), down)
        return Vector((p.x, p.y-fit.scoop_depth(p)+rise, p.z))
    xs, zs = [1.52+.20*i/8. for i in range(9)], [-.25+.5*i/12. for i in range(13)]
    put("bonnet_extractors_core", strip([[floor_at(x, z*(1.+.35*(1.72-x)), .009) for z in zs] for x in xs]), *core)
    edge = ([(xs[0], z) for z in zs]+[(x, zs[-1]) for x in xs[1:]]+[(xs[-1], z) for z in zs[-2::-1]]
            + [(x, zs[0]) for x in xs[-2:0:-1]])
    edge = [(x, z*(1.+.35*(1.72-x))) for x, z in edge]
    put("bonnet_extractors_walls",
        strip([[floor_at(1.62+(x-1.62)*k, z*k, h) for x, z in edge]
               for k, h in ((1.035, -.004), (1.03, .012), (.99, .012), (.985, .004))], closed=True), *walls)
    seat = floor_at(1.40, .25, 0.)
    aim = Vector((.42, .88, -.18)).normalized()
    hose = [(.075, -.030), (.075, .034), (.072, .038), (.065, .036), (.063, .012), (.045, .010), (.042, .016), (.004, .016)]
    u = aim.cross(ahead).normalized()
    v = aim.cross(u)
    put("bonnet_extractors_louvers",
        strip([[seat+aim*h+(u*math.cos(math.tau*i/28)+v*math.sin(math.tau*i/28))*r for i in range(28)]
               for r, h in hose], closed=True), *blades)

    # -- quarter intakes and the outlets behind the front wheels
    for side, piece, rim in fit.intakes:
        n = Vector((0, 0, side))
        middle = sum(rim, Vector())/len(rim)
        first = [p-n*.004+(p-middle)*.03 for p in rim]
        last = [middle+(p-middle)*.80+n*.052 for p in rim]
        put("side_duct_walls", strip([first, last], closed=True), *walls)
        flat = [(p.x, p.y) for p in last]
        level = sum(p.z for p in last)/len(last)

        def inner(a, b, q, last=last):
            near = min(last, key=lambda p: (p.x-a)**2+(p.y-b)**2)
            return Vector((a, b, near.z+q))
        verts, faces = plate(flat, 0., side*.003, inner)
        put("side_duct_core", (verts, faces), *core)
        lo, hi = min(p[1] for p in flat), max(p[1] for p in flat)
        for k in range(1, 9):
            y = lo+(hi-lo)*k/9.
            hits = sorted(a+(y-b)*(d-a)/(e-b) for (a, b), (d, e) in zip(flat, flat[1:]+flat[:1]) if (b > y) != (e > y))
            if len(hits) < 2 or hits[-1]-hits[0] < .02:
                continue
            a, b = hits[0]-.020, hits[-1]+.020
            put("side_duct_louvers", plate([(a, y-.0012), (b, y-.0012), (b, y+.0012), (a, y+.0012)],
                                           level-side*.006, level-side*.014, lambda p, q, r: Vector((p, q, r))), *blades)
    for side in fit.vents:
        def place(x, y, z, side=side):
            return Vector((.01*x, .01*z, -side*.01*y))
        put("side_duct_walls", tube([place(84.4, 88.4, 66.3), place(83.1, 89.2, 63.9), place(80., 89.3, 59.5), place(77.8, 89.3, 54.8), place(76.2, 89.3, 50.4), place(75.9, 89., 47.)], .004, 8), *walls)
        # root on the fender's inner face, tip next to the door side
        for (xa, za), (xb, zb), (xt, zt) in (((87., 66.), (85.6, 63.7), (83.6, 63.9)), ((84.8, 62.), (83.5, 59.3), (80.5, 59.5)),
                                             ((82.5, 57.2), (81., 54.5), (78.3, 54.8)), ((80.5, 52.7), (79.4, 50.3), (76.7, 50.4))):
            quad = [place(xb+1.2, 95.4, zb-.1), place(xt-.5, 89.3, zt), place(xt+.45*(xa-xt), 91.8, zt+.62*(za-zt)), place(xa+1., 95.4, za+.2)]
            verts = quad+[p+Vector((.004, 0, side*.002)) for p in quad]
            faces = [(0, 1, 2, 3), (7, 6, 5, 4)]+[(i, (i+4), (i+1) % 4+4, (i+1) % 4) for i in range(4)]
            put("side_duct_louvers", (verts, faces if side > 0 else [f[::-1] for f in faces]), *blades)

    # -- four blades over each front wheel
    for side, piece, rim in fit.beds:
        def bed(t, w, rise, side=side):
            inner = car(LOUVER_BED[0]).lerp(car(LOUVER_BED[3]), t)
            outer = car(LOUVER_BED[1]).lerp(car(LOUVER_BED[2]), t)
            q = inner.lerp(outer, w)
            p, _ = ray((q.x, 1.4, side*q.z), down)
            return p+up*rise
        ws = [-.02+1.04*i/8. for i in range(9)]
        verts, faces = strip([[bed(t, .06+.88*i/10., -.012) for i in range(11)] for t in (.06, .28, .5, .72, .94)])
        put("fender_vents_core", (verts, faces), *core)
        put("fender_vents_walls", strip([[p+up*.008+(p-sum(rim, Vector())/len(rim))*.025 for p in rim],
                                         [p-up*.010-(p-sum(rim, Vector())/len(rim))*.06 for p in rim]], closed=True), *walls)
        for k in range(4):
            rows = []
            for q in range(8):
                f = q/7.
                t = -.02+.25*k+.30*f
                rise = .003+.034*math.sin(.5*math.pi*f)
                row = [bed(t, w, rise) for w in ws]
                rows.append([bed(t, ws[0], -.006)]+row+[bed(t, ws[-1], -.006)])
            verts, faces = strip(rows)
            under = [v-up*.0035 for v in verts]
            n, w = len(verts), len(rows[0])
            faces += [tuple(i+n for i in reversed(f)) for f in faces]
            faces += [(n-w+i, n-w+i+1, 2*n-w+i+1, 2*n-w+i) for i in range(w-1)]
            put("fender_vents_louvers", (verts+under, faces), *blades)

    # -- door handles: a lens set in the skin
    for side, line in sides(HANDLE):
        middle = sum(line, Vector())/len(line)
        rows = []
        for scale, rise in ((1.02, -.004), (1.0, .002), (.95, .007), (.80, .012), (.5, .015), (.15, .016)):
            row = []
            for p in line:
                q = middle+(p-middle)*scale
                hit, n = ray((q.x, q.y, -side*1.4), (0, 0, side))
                row.append(hit+n*rise)
            rows.append(row)
        verts, faces = strip(rows, closed=True)
        faces.append(tuple(range(len(verts)-len(line), len(verts))))
        put("door_handles", (verts, faces))
        mirror(side, put, add)
        canards(side, put, ray)
        skirt(side, put, ray)
    splitter(put)
    tail(fit, put, ray)
    # shut line under the door, along the sill
    for side in (-1, 1):
        rows = []
        for i in range(24):
            x = -.14+.86*i/23.
            row = []
            for y, d in ((.2030, -.004), (.2037, .0008), (.2073, .0008), (.2080, -.004)):
                p, n = ray((x, y, side*1.4), (0, 0, -side))
                row.append(p+n*d)
            rows.append(row)
        put("door_shutlines", strip(rows), "M_GridDuct", (.033, .039, .045, 1.))


def headlamps(fit, add):
    clear, black = ("M_LampCoverClear", (.33, .43, .54, .09)), ("M_GridLens", (.018, .022, .031, 1.))
    bright, light = ("M_GridReflector", (.30, .32, .36, 1.)), ("M_GridHeadlight", (.74, .88, 1., 1.))
    carbon = ("M_Carbon", (.016, .019, .024, 1.))
    leds = [car(p) for p in ((172.66, 67.86, 66.34), (168.62, 80.68, 67.13), (182.36, 67.8, 60.01), (178.22, 80.2, 60.59))]
    for side, piece, rim in fit.lamps:
        n = piece.frame.n
        middle = sum(rim, Vector())/len(rim)
        verts, faces = piece.moved(lambda p, q: p-n*.0012)
        add("headlamp_covers", *clear, (verts, faces))

        def ring(scale, depth):
            return [middle+(p-middle)*scale-n*depth for p in rim]
        add("headlamp_housings_bezels", *carbon, strip([ring(1.03, -.004), ring(1.0, -.001), ring(.965, .003), ring(.925, .012)], closed=True))
        verts, faces = strip([ring(.985, -.002), ring(.95, .030), ring(.90, .062), ring(.80, .072), ring(.45, .074), ring(.08, .074)], closed=True)
        faces.append(tuple(range(len(verts)-len(rim), len(verts))))
        add("headlamp_housings", *black, (verts, faces))
        # LED banks face forwards behind the raked cover, each three rows of chips
        lateral = Vector((0, 0, 1))
        rake = Vector((-.62, .78, 0)).normalized()
        out = lateral.cross(rake)
        out = out if out.x > 0 else -out
        for led in leds:
            q = Vector((led.x-.045, led.y, led.z*side))

            def quad(w, h, lift, dy=0.):
                return [q+lateral*(a*w)+rake*(b*h+dy)+out*lift for a, b in ((-.5, -.5), (.5, -.5), (.5, .5), (-.5, .5))]
            frame, seat = quad(.070, .064, .0), quad(.064, .058, -.012)
            add("headlamp_reflectors", *bright, strip([frame, seat], closed=True))
            add("headlamp_reflectors", *bright, (quad(.066, .060, -.006), [(0, 1, 2, 3)]))
            for dy in (-.0185, 0., .0185):
                for part in range(4):
                    shift = lateral*(.0145*(part-1.5))
                    chip = [p+shift for p in quad(.0125, .0135, .0035, dy)]
                    dark = [p+shift for p in quad(.0135, .0150, -.0055, dy)]
                    add("headlamp_elements", *light, (chip+dark, [(0, 1, 2, 3)]+[(i, (i+1) % 4, (i+1) % 4+4, i+4) for i in range(4)]))
        # sensor blocks between the banks
        for a, b in ((0, 2), (1, 3)):
            q = leds[a].lerp(leds[b], .5)
            q = Vector((q.x-.053, q.y, q.z*side))
            for name, w, h, lift, paint in (("front_lamp_recesses_bezels", .046, .020, .004, carbon), ("front_lamp_recesses", .026, .014, .006, black)):
                near = [q+lateral*(i*w*.5)+rake*(j*h*.5)+out*lift for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
                far = [p-out*.03 for p in near]
                add(name, *paint, (near+far, [(0, 1, 2, 3)]+[(i, (i+1) % 4, (i+1) % 4+4, i+4) for i in range(4)]))


def tail_lamp(fit, add, ray):
    """One light line across the tail, seated in its dark band."""
    ys = [-.722+1.444*i/80. for i in range(81)]
    height, along, flat_normal = fit.light_line

    def station(z, dy, lift):
        return Vector((along(z, dy), height(z)+dy, z))+flat_normal(z)*(lift-.0055+LAMP_PROUD)

    def band(profile, reach=1., caps=True):
        rows = [[station(z*reach, dy, lift) for dy, lift in profile] for z in ys]
        verts, faces = strip(rows, closed=caps)
        if caps:
            m = len(profile)
            faces += [tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]
        return verts, faces
    add("rear_lamp_housings_bezels", "M_Carbon", (.016, .019, .024, 1.),
        band(((-.0165, -.0125), (-.0165, -.0055), (-.0135, -.0050), (-.0130, -.0090), (.0130, -.0090), (.0135, -.0050),
              (.0165, -.0055), (.0165, -.0125)), 1.004))
    add("rear_lamp_housings", "M_GridRedLens", (.047, .006, .009, 1.),
        band(((-.0145, -.0095), (-.0140, -.0070), (-.0068, -.0066), (.0068, -.0066), (.0140, -.0070), (.0145, -.0095)), 1.004))
    add("rear_lamps", "M_GridTaillight", (.61, .015, .029, 1.),
        band(((-.0058, -.0068), (-.0056, -.0053), (.0, -.0045), (.0056, -.0053), (.0058, -.0068)), .992))
    add("rear_lamp_covers", "M_LampCoverRed", (.18, .009, .014, .20),
        band(((-.0130, -.0060), (-.0118, -.0020), (-.0060, -.0004), (0., .0001), (.0060, -.0004), (.0118, -.0020), (.0130, -.0060)),
             1.004, caps=False))


def mirror(side, put, add):
    """Door mirror; left side measured."""
    def at(x, y, z):
        return Vector((.01*x, .01*z, -side*.01*y))
    n = 26
    # station: forward, inner and outer edge, top at the inner edge, underside at the inner edge
    pod = ((49.6, 83.8, 85.6, 85.5, 83.6), (48.6, 83.2, 87.0, 86.4, 82.4), (46.4, 82.9, 89.4, 87.8, 81.4),
           (43.6, 82.8, 92.2, 89.8, 80.8), (40.0, 82.9, 95.0, 91.7, 80.3), (36.0, 83.0, 97.9, 93.2, 80.0),
           (32.5, 83.2, 100.2, 93.7, 80.0), (29.0, 83.4, 101.8, 93.2, 80.0), (26.2, 83.7, 102.3, 92.0, 80.3),
           (24.4, 84.1, 102.0, 90.6, 80.9), (23.9, 84.7, 101.4, 89.9, 81.6), (25.2, 85.0, 101.0, 89.5, 82.0))

    def section(x, a, b, top, low, k=1.):
        """Flat inner side; roof and underside close towards the outer edge."""
        row, y0, w = [], .5*(a+b), .5*(b-a)
        for i in range(n):
            q = math.tau*i/n
            co, si = (math.copysign(abs(v)**e, v) for v, e in ((math.cos(q), .54), (math.sin(q), .60)))
            out = .5+.5*co
            up, down = top-2.2*out**1.5*(top-low)/13.6, low+2.6*out**1.5*(top-low)/13.6
            mid = .5*(up+down)
            row.append(at(x, y0+w*k*co, mid+(up-mid)*k*si))
        return row
    verts, faces = strip([section(*p) for p in pod], closed=True)
    faces.append(tuple(range(n)))
    add("mirror_caps", "M_Body", (.56, .025, .045, 1.), (verts, faces))
    glass = section(25.0, 85.0, 101.0, 89.5, 82.0, 1.012)
    add("mirror_glass", "M_GridMirror", (.19, .23, .26, 1.), (glass, [tuple(range(n))]))
    # flat foot rising from the door skin into the front half of the pod
    rows = []
    for x0, x1, y0, y1, z in ((40.2, 47.6, 79.5, 83.4, 72.4), (39.8, 49.4, 81.4, 84.8, 75.), (38.8, 50.6, 82.6, 86.6, 77.6),
                              (38.2, 50.6, 83., 89.2, 80.2), (39., 49.8, 83.4, 90., 82.6)):
        row = []
        for i in range(20):
            a = math.tau*i/20
            co, si = (math.copysign(abs(q)**.7, q) for q in (math.cos(a), math.sin(a)))
            row.append(at(.5*(x0+x1)+.5*(x1-x0)*co, .5*(y0+y1)+.5*(y1-y0)*si, z))
        rows.append(row)
    verts, faces = strip(rows, closed=True)
    faces += [tuple(range(20)), tuple(range(80, 100))]
    put("mirror_stems", (verts, faces))
    # dark wedge let into the outer face of the pod, thick at the nose
    rows = []
    for x, y, top, low in ((50.2, 85.2, 85.3, 81.6), (49., 87.2, 85.4, 81.2), (46.4, 89.7, 85.5, 81.9), (43.6, 92.4, 85.6, 82.7),
                           (40., 95.2, 85.7, 83.7), (36.4, 97.9, 85.7, 84.5)):
        rows.append([at(x, y-2.4, top), at(x, y+.1, top), at(x, y+.35, top-.25), at(x, y+.2, low+.2), at(x, y-.2, low), at(x, y-2.4, low)])
    verts, faces = strip(rows, closed=True)
    put("mirror_stems", (verts, faces+[tuple(range(6)), tuple(range(30, 36))]))


def parabola(values):
    """Least-squares second order fit through evenly spaced values."""
    n = len(values)
    t = [2.*i/(n-1)-1. for i in range(n)]
    s2, s4 = sum(q*q for q in t), sum(q**4 for q in t)
    m0, m1, m2 = sum(values), sum(q*v for q, v in zip(t, values)), sum(q*q*v for q, v in zip(t, values))
    c = (m2-m0*s2/n)/(s4-s2*s2/n)
    a = (m0-c*s2)/n
    return [a+m1/s2*q+c*q*q for q in t]


def solid(geometry, thick=.0015):
    """Give an open sheet a back face, so it is seen from both sides."""
    ids, verts, faces = {}, [], []
    remap = []
    for p in geometry[0]:
        key = tuple(round(q*1.e5) for q in p)
        if key not in ids:
            ids[key] = len(verts)
            verts.append(Vector(p))
        remap.append(ids[key])
    for f in geometry[1]:
        f = [remap[i] for i in f]
        f = tuple(q for k, q in enumerate(f) if q != f[k-1])
        if len(set(f)) > 2:
            faces.append(f)
    uses = {}
    for k, f in enumerate(faces):
        for a, b in zip(f, f[1:]+f[:1]):
            uses.setdefault((min(a, b), max(a, b)), []).append(k)
    if all(len(q) > 1 for q in uses.values()):
        return geometry
    # wind each island one way before its back is made
    done = set()
    for first in range(len(faces)):
        queue = [] if first in done else [first]
        done.add(first)
        while queue:
            k = queue.pop()
            for a, b in zip(faces[k], faces[k][1:]+faces[k][:1]):
                near = uses[min(a, b), max(a, b)]
                for j in near:
                    if len(near) == 2 and j not in done:
                        if (a, b) in zip(faces[j], faces[j][1:]+faces[j][:1]):
                            faces[j] = faces[j][::-1]
                        done.add(j)
                        queue.append(j)
    open_edges = [(a, b) for f in faces for a, b in zip(f, f[1:]+f[:1]) if len(uses[min(a, b), max(a, b)]) == 1]
    normal = [Vector() for _ in verts]
    for f in faces:
        c = sum((verts[i] for i in f), Vector())/len(f)
        n = sum(((verts[a]-c).cross(verts[b]-c) for a, b in zip(f, f[1:]+f[:1])), Vector())
        for i in f:
            normal[i] += n
    n = len(verts)
    back = [p-(q.normalized() if q.length_squared > 1.e-20 else q)*thick for p, q in zip(verts, normal)]
    return verts+back, faces+[tuple(i+n for i in reversed(f)) for f in faces]+[(b, a, a+n, b+n) for a, b in open_edges]


def canards(side, put, ray):
    for low, high, front, back in ((26.2, 37., 205.4, 177.), (15.0, 22.8, 205.4, 176.6)):
        rows, seats = [], []
        for i in range(15):
            t = i/14.
            x, z = front+(back-front)*t, low+(high-low)*t**1.7
            p, n = ray((.01*x, .01*z, side*1.4), (0, 0, -side))
            seats.append((p, Vector((n.x, 0, n.z)).normalized()))
        # a stiff blade: its root follows a fair curve, not each swelling of the skin
        reach = [p.z*side for p, _ in seats]
        fair = parabola(reach)
        seats = [(Vector((p.x, p.y, side*q)), n) for (p, n), q in zip(seats, fair)]
        for i, (p, _) in enumerate(seats):
            t = i/14.
            out = sum((seats[max(0, min(14, i+d))][1] for d in range(-4, 5)), Vector()).normalized()
            fade = ease((t-.70)/.30)
            w = max(.008, min(.050, (.01*lookup(BLADE, t, 1)-abs(p.z))/max(.4, abs(out.z))))
            lip = .003+.013*ease(t/.3)*(1.-fade)
            rows.append([p-out*.014-Vector((0, .002, 0)), p+out*w*.72, p+out*w+Vector((0, lip, 0)),
                         p+out*(w+.0035)+Vector((0, lip, 0)), p+out*(w*.76+.003)-Vector((0, .0045, 0)), p-out*.014-Vector((0, .0065, 0))])
        verts, faces = strip(rows, closed=True)
        m = len(rows[0])
        put("front_canards", (verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]))
        # three mounting tabs below each blade
        for t, drop, half in ((.10, .030, .022), (.53, .016, .018), (.93, .020, .013)):
            x, z = front+(back-front)*t, low+(high-low)*t**1.7
            tab = []
            for a, d in ((-1.25, .002), (-.8, -.35), (-.45, -.85), (0, -1.), (.45, -.85), (.8, -.35), (1.25, .002)):
                h = max(.128, .01*z+(d*drop if d < 0 else d)-.004)
                p, n = ray((.01*x+a*half, h, side*1.4), (0, 0, -side))
                tab.append((p, n))
            face = [p+n*.004 for p, n in tab]
            root = [p-n*.004 for p, n in tab]
            m = len(tab)
            put("front_canards", (face+root, [tuple(range(m))]+[(k, (k+1) % m, (k+1) % m+m, k+m) for k in range(m)]))


def skirt(side, put, ray):
    def at(x, y, z):
        return Vector((.01*x, .01*z, -side*.01*y))
    # floor edge, winglet and the upright sill board they carry
    def bar(rows):
        verts, faces = strip(rows, closed=True)
        m = len(rows[0])
        put("rocker_blades", (verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]))
    xs = [76.-160.*i/16. for i in range(17)]
    bar([[at(x, 76., 6.6), at(x, 76., 8.), at(x, 94.6-2.2*ease((x-60.)/16.), 8.), at(x, 95.6-2.2*ease((x-60.)/16.), 7.7),
          at(x, 95.6-2.2*ease((x-60.)/16.), 7.)] for x in xs])
    bar([[at(x, 80.6, 7.2), at(x, 82.2, 7.2), at(x, 83.4, 21.5), at(x, 81.8, 21.5)] for x in xs])
    wing = [74.-120.*i/14. for i in range(15)]
    bar([[at(x, 81., 12.2), at(x, 81., 13.0), at(x, 82.+9.6*ease((x+48.)/26.), 13.2), at(x, 82.6+9.6*ease((x+48.)/26.), 11.2),
          at(x, 82.2+9.6*ease((x+48.)/26.), 11.0), at(x, 81.4+9.*ease((x+48.)/26.), 12.4)] for x in wing])


def splitter(put):
    rows = []
    n = 48

    def crest(y, column):
        return sum(lookup(SPLITTER, abs(y+d), column) for d in (-8., -5., -2.5, 0., 2.5, 5., 8.))/7.
    for i in range(n+1):
        y = 99.5*(2.*i/n-1.)
        x, z = crest(y, 1), crest(y, 2)
        section = ((157.5, 6.6), (157.5, 8.2), (196., 8.6), (min(x-12., 209.), 9.8), (x-6., z-.7), (x-2., z-.05), (x-.5, z-.15),
                   (x, z-.9), (x-.4, z-2.), (x-3., z-4.), (x-9., 7.6), (x-18., 6.6))
        rows.append([Vector((.01*p, .01*q, -.01*y)) for p, q in section])
    verts, faces = strip(rows, closed=True)
    m = len(rows[0])
    put("front_splitter", (verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]))
    # box that carries the blade on the floor behind the grille
    put("front_splitter", plate([(1.86, .049), (2.03, .049), (2.03, .160), (1.86, .160)], -.52, .52,
                                lambda a, b, q: Vector((a, b, q))))
    # raised guide on each end, ahead of the wheel
    for side in (-1, 1):
        rows = []
        for k in range(19):
            x = 197.-39.5*k/18.
            wave = 5.5*math.exp(-((x-186.)/7.5)**2)
            rows.append([Vector((.01*x, .01*q, -side*.01*y)) for y, q in
                         ((93.7, 7.4), (93.7, 8.4+.9*wave), (96.7, 8.6+wave), (99.1, 8.4+wave), (99.5, 8.+wave), (99.5, 7.))])
        verts, faces = strip(rows, closed=True)
        put("front_splitter", (verts, faces+[tuple(range(6)), tuple(range(len(verts)-6, len(verts)))]))


def tail(fit, put, ray):
    channel, sill = ("M_RearChannel", (.021, .028, .034, 1.)), ("M_RearCarbonSill", (.039, .046, .052, 1.))
    black, soot, steel = ("M_ExhaustRecess", (.006, .007, .008, 1.)), ("M_ExhaustSoot", (.004,)*3+(1.,)), ("M_GridExhaust", (.23, .195, .159, 1.))
    # dark bay behind the panel
    ys = [-88.+176.*i/36. for i in range(37)]
    deep = -1.74
    top = [Vector((panel_x(y, 51.)+.022, .512, -.01*y)) for y in ys]
    lid = [Vector((panel_x(y, 51.)+.030+.05*ease((abs(y)-60.)/28.), .512+.075*(1.-ease((abs(y)-58.)/28.)), -.01*y)) for y in ys]
    put("rear_valence", strip([top, lid]), *channel)
    put("rear_valence", strip([top, [Vector((deep, .56, -.0098*y)) for y in ys]]), *channel)
    for side in (-1, 1):
        put("rear_valence", strip([[Vector((-1.90, h, side*.880)) for h in (.20, .36, .515)],
                                   [Vector((deep, h, side*.862)) for h in (.20, .36, .565)]]), *channel)
    put("rear_valence_back", strip([[Vector((deep, h, -.0098*y)) for y in ys] for h in (.11, .35, .565)]), *channel)

    # diffuser: flat between the wheels, level trailing edge with an upright strip
    def floor(q, t):
        x = -1.255-1.045*q
        return Vector((x, .074+.180*ease(q)**1.15, t*.576))
    rows = [[floor(j/16., 2.*k/24.-1.) for k in range(25)] for j in range(17)]
    lip = [Vector((-2.302, .279, p.z)) for p in rows[-1]]
    put("rear_diffuser", strip(rows+[lip, [p+Vector((.007, .001, 0)) for p in lip], [p+Vector((.014, .004, 0)) for p in rows[-1]]]), *channel)
    for side in (-1, 1):
        # hangers up to the panel, and the guide outside the tunnel
        put("rear_diffuser", plate([(-2.296, .262), (-2.262, .262), (-2.215, .300), (-2.232, .300)], side*.553, side*.571,
                                   lambda a, b, q: Vector((a, b, q))), *channel)
        put("rear_valence", strip([[Vector((x, .168+.03*ease((-x-1.72)/.4), side*z)) for z in (.560, .66, .752)]
                                    for x in (-1.72, -1.85, -1.98, -2.10)]), *channel)
        for z in FIN_Y:
            top_edge = [(floor(q/10., 0.).x, floor(q/10., 0.).y+.004) for q in range(3, 11)]
            put("rear_diffuser_fins", plate([(top_edge[0][0], .060)]+top_edge+[(-2.300, .066)], side*(z-.003), side*(z+.003),
                                            lambda a, b, q: Vector((a, b, q))), *sill)
        path = spline([Vector((x, 0, z)) for x, z in GUIDE], closed=False, step=.05, corner=80.)
        rows = []
        for p in path:
            q = ease((-1.80-p.x)/.484)
            foot, head = .066+.018*q, .180+.020*q
            rows.append([Vector((p.x, h, side*(p.z+d))) for h, d in ((foot, -.003), (head, -.003), (head, .003), (foot, .003))])
        verts, faces = strip(rows, closed=True)
        put("rear_diffuser_fins", (verts, faces+[(0, 1, 2, 3), tuple(range(len(verts)-4, len(verts)))]), *sill)
        wall = [(floor(q/10., 0.).x, floor(q/10., 0.).y+.004) for q in range(3, 11)]
        put("rear_diffuser_fins", plate([(wall[0][0], .10)]+wall+[(-2.300, .196), (-1.80, .176)], side*.5545, side*.5605,
                                         lambda a, b, q: Vector((a, b, q))), *sill)
        # tail pipe
        aim = Vector((-.996, .087, 0))
        u, v = Vector((.087, .996, 0)), Vector((0, 0, 1))
        middle = Vector((-2.302, .348, side*.053))

        def ring(r, d):
            return [middle+aim*d+(u*math.cos(math.tau*i/40)+v*math.sin(math.tau*i/40))*r for i in range(40)]
        put("exhaust_surrounds", strip([ring(.0465, -.07), ring(.0465, -.004), ring(.0462, -.0006), ring(.0452, 0.),
                                        ring(.0442, -.0008), ring(.0440, -.004), ring(.0440, -.016)], closed=True), *steel)
        verts, faces = strip([ring(.0440, -.016), ring(.0436, -.05), ring(.043, -.15), ring(.040, -.19)], closed=True)
        put("exhaust_outlets", (verts, faces+[tuple(range(120, 160))]), *soot)
        put("exhaust_recess_trim", tube([Vector((-2.12, .336, side*.054)), Vector((-2.09, .32, side*.10)),
                                         Vector((-2.075, .295, side*.18)), Vector((-2.075, .285, side*.26)),
                                         Vector((-2.075, .283, side*.42))], [.046, .043, .038, .038, .040], 18), *black)
    # heat shield round the arch above the pipes, and the rain light
    arch = spline([Vector((panel_x(y, z)-.004, .01*z, -.01*y)) for y, z in
                   ((-17.8, 38.1), (-12.4, 42.4), (-6., 43.4), (0, 43.5), (6., 43.4), (12.4, 42.4), (17.8, 38.1))], closed=False, step=.012)
    crown = Vector((0, .36, 0))
    inner = [Vector((p.x, p.y, p.z))+(Vector((p.x, crown.y, 0))-p).normalized()*.013 for p in arch]
    put("exhaust_recess_trim", strip([[p+Vector((.012, 0, 0)) for p in arch], arch, inner, [p+Vector((.09, 0, 0)) for p in inner]]), *black)
    box = [(-.052, .447), (.052, .447), (.053, .511), (-.053, .511)]

    def lens(k, d):
        return [Vector((panel_x(0, 48.)-d, .479+(h-.479)*k, z*k)) for z, h in box]
    put("rear_lamp_housings_bezels", strip([lens(1.06, -.012), lens(1.06, .004), lens(.98, .005), lens(.95, .001)], closed=True))
    put("rear_lamp_housings", (lens(1., .0025), [(0, 1, 2, 3)]), "M_GridRedLens", (.047, .006, .009, 1.))
    for h, row in ((.496, 4), (.479, 3), (.462, 4)):
        for k in range(row):
            q = Vector((panel_x(0, 48.)-.002, h, .021*(k-.5*(row-1))))
            put("rear_lamp_housings", tube([q, q+Vector((-.005, 0, 0))], [.0068, .0045], 10), "M_GridRedLens", (.047, .006, .009, 1.))


def wing_parts():
    """Main plane, end plates and swan necks: name -> pieces, model metres."""
    out = {"rear_wing": [], "rear_wing_stays": [], "rear_wing_endplate_l": [], "rear_wing_endplate_r": []}
    section = spline([Vector((.01*x, .01*z, 0)) for x, z in WING], step=.018, corner=70., fillet=0.)
    rows = [[Vector((p.x, p.y, z)) for p in section] for z in [-.919+1.838*i/12. for i in range(13)]]
    verts, faces = strip(rows, closed=True)
    m = len(section)
    out["rear_wing"].append((verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]))
    edge = [(p.x, p.y) for p in spline([Vector((.01*x, .01*z, 0)) for x, z in ENDPLATE], step=.02, corner=80.)]
    for name, side in (("rear_wing_endplate_l", -1), ("rear_wing_endplate_r", 1)):
        out[name].append(plate(edge, side*.915, side*.925, lambda a, b, q: Vector((a, b, q))))
    return out


def swan_necks(ray):
    pieces = []
    outer = [(.01*x, .01*z) for x, z in STAY]
    window = [(.01*x, .01*z) for x, z in STAY_WINDOW]
    for side in (-1, 1):
        z = side*.447
        pieces.append(plate(outer, z-.007, z+.007, lambda a, b, q: Vector((a, b, q)), window))
        rows = []
        for k, h in ((1., -.004), (1., .003), (.86, .004)):
            row = []
            for i in range(28):
                a = math.tau*i/28
                co, si = (math.copysign(abs(q)**.45, q) for q in (math.cos(a), math.sin(a)))
                p = ray((-1.833+.100*k*co, 1.05, z+.034*k*si), (0, -1, 0))[0]
                row.append(Vector((p.x, p.y+h, p.z)))
            rows.append(row)
        verts, faces = strip(rows, closed=True)
        pieces.append((verts, faces+[tuple(range(56, 84))]))
    return pieces
