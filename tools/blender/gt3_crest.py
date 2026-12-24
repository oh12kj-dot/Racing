"""Mercedes-AMG GT3 EVO (2020): openings, shut lines and fittings.

Coordinates are photographed points in centimetres (forward of mid-wheelbase,
left of centre, above the road), solved in docs/car-references/gt3/measurements/
crest. The left side is measured and mirrored unless noted.
"""
import math

from mathutils import Vector

from gt3_carve import DUCT, PAINT, SEAL, Carver, car, ease, mirrored, newell, spline
from gt3_flare import Fittings, across, lookup, plate, sides, solid, strip, tube, whole

# ---- openings: half outlines run from the centre line outwards --------------------------------------
MOUTH = ((217.9, 0, 51.3), (217.6, 6.9, 51.3), (217.1, 13.8, 51.2), (216.5, 20.7, 51.), (215.7, 27.7, 50.5), (214.4, 34.8, 50.),
         (212.8, 41.9, 48.4), (210.7, 48.9, 46.1), (208.5, 55., 41.5), (206.5, 59.6, 35.5), (204.3, 64.2, 29.4),
         (202.7, 67.6, 22.5), (203.5, 64.4, 16.3), (207.3, 57.1, 14.1), (211., 49.4, 13.5), (213.8, 41.8, 13.5),
         (216., 34.5, 13.4), (217.6, 27.4, 13.3), (219.4, 13.5, 13.2), (220.1, 0, 13.))
BEAM = ((220.7, 0, 21.9), (219.7, 17.8, 21.7), (218.4, 27., 21.8), (216.3, 36.3, 21.9), (213.3, 45.9, 22.6), (208.8, 56., 22.8),
        (203.3, 66.7, 23.4))
# upright grille bars: top and foot
BARS = (((219.2, 9.1, 49.9), (216.8, 9.1, 22.)), ((218.3, 18.1, 49.7), (215.9, 18.2, 21.9)), ((217.1, 27.3, 49.3), (214.7, 27.4, 22.)),
        ((215.3, 36.3, 48.5), (213.1, 36.4, 22.1)), ((212.6, 45.6, 46.), (210.7, 45.5, 22.3)), ((209., 54.7, 39.4), (207.6, 54.6, 22.6)))
LAMP = ((202.9, 57.4, 53.2), (198.8, 60.3, 55.7), (196.5, 63.5, 57.8), (193.3, 66.8, 60.), (187.6, 70.6, 62.4), (181.3, 74.8, 64.6),
        (174.5, 79.6, 66.5), (171.3, 83., 66.9), (171.6, 85., 65.6), (175.6, 85.6, 62.8), (179., 85.5, 59.6), (180.4, 85.6, 55.9),
        (181.7, 85., 51.6), (184.6, 83.2, 49.4), (188.2, 81.2, 48.), (190.9, 77.7, 46.1), (194.1, 73.6, 45.),
        (197.3, 69.5, 44.1), (200.3, 65.4, 43.5), (203., 61.6, 43.9), (204.1, 59.4, 46.7), (204.9, 57.8, 49.8))
SCOOP = ((185.5, 0, 70.5), (184.9, 8., 70.4), (183.3, 17.5, 70.1), (178.1, 21.3, 70.8), (173., 25.4, 71.6), (168.2, 28.8, 72.7),
         (162.5, 30.9, 74.), (155.2, 32.6, 75.5), (147.2, 33.8, 77.3), (139., 34.5, 78.2), (128., 34.7, 78.4), (112., 34.2, 79.), (100., 32., 80.3), (95., 26., 81.), (94., 0, 82.))
# dark lower corner under the canard
CORNER_VOID = ((205., 61.5, 13.), (201.9, 66.5, 13.4), (197.1, 74.6, 14.9), (193.6, 80.3, 15.7), (188.6, 90., 15.5), (186.9, 93.2, 13.6),
               (186.9, 93.2, 8.), (205., 61.5, 8.))
# outlet behind the front wheel
INTAKE = ((73.7, 95.8, 65.2), (79.1, 96.8, 64.5), (84.3, 97.9, 63.1), (86.7, 98.9, 58.8), (84.7, 99.2, 53.5), (81.6, 99.5, 48.8),
          (78.7, 99.8, 44.), (75.3, 100., 39.4), (71.6, 99.9, 35.2), (67.5, 99.8, 31.3), (62.7, 99.8, 28.4), (57.5, 100., 26.2),
          (52., 99.8, 25.7), (46.5, 99.1, 26.4), (41.5, 98.4, 28.6), (38.6, 97.5, 32.), (38.4, 97., 45.), (38.2, 96., 58.),
          (39.6, 95., 64.), (45., 95., 66.4), (55., 95.2, 66.5), (65., 95.5, 66.2))
LOUVER_BED = ((145., 81., 77.2), (143.5, 96.5, 73.4), (112.5, 97., 75.4), (113., 71., 78.5))
SILL_NET = ((52.8, 101., 20.2), (46., 100.2, 21.6), (38.6, 99.5, 22.), (28.7, 99., 23.), (18.7, 99., 24.1), (-3.2, 99.4, 24.3),
            (-14.4, 100.1, 14.3), (1.1, 100.6, 14.4), (21., 100.9, 13.6), (33.4, 101.1, 13.4), (44.5, 101.6, 13.4))
SILL_BARS = (((50.4, 20.2), (41.3, 13.2)), ((38.6, 21.6), (27.9, 13.2)), ((28.2, 22.6), (17.5, 13.5)), ((18.7, 23.8), (6.1, 14.)),
             ((10.7, 24.2), (-2.9, 14.6)))
DISH = ((-15.3, 99.3, 20.), (-18., 99., 23.4), (-24., 98.4, 24.5), (-29.4, 98.4, 23.2), (-31.3, 98.5, 20.), (-29.4, 98.9, 16.8),
        (-24., 99.2, 15.5), (-18., 99.3, 16.6))
SILL_REAR = ((-46.3, 98.6, 14.4), (-43.2, 98.5, 15.2), (-41.7, 98.3, 18.8), (-42.5, 98., 24.4), (-46.8, 97.7, 28.5), (-53.9, 97.3, 30.8),
             (-61.5, 97., 31.6), (-68.3, 97.2, 30.8), (-72.1, 97.8, 28.8), (-76.7, 98.6, 22.9), (-81.5, 99.6, 16.), (-80.5, 99.4, 14.2),
             (-66.3, 98.2, 14.3))
TAIL_LAMP = ((-225.7, 35.2, 72.1), (-223.5, 38.3, 74.2), (-221.2, 42., 75.9), (-217.4, 49.6, 76.8), (-214.2, 55.4, 77.1),
             (-206.1, 64.3, 77.2), (-197.5, 74., 77.5), (-192., 80.6, 77.6), (-188.6, 84.4, 77.6), (-185., 86., 77.4), (-182., 86., 77.),
             (-180.5, 86., 76.), (-181.1, 86., 74.3), (-183.2, 86., 72.4), (-186.3, 85.8, 70.4), (-190.2, 85.2, 69.3), (-196.6, 82., 68.3),
             (-203.9, 77., 68.1), (-211.1, 71., 68.3),
             (-218., 62.5, 68.4), (-222.3, 50.7, 68.6), (-225.1, 42., 69.1), (-225.7, 37.8, 70.5))
# lower edge of the rear panel out to its tip, then the inner edge of the corner outlet and the flank's rear edge
APRON = ((-228.3, 0, 43.7), (-227.9, 16.4, 43.7), (-227.2, 29.3, 43.6), (-225.9, 42.2, 43.8), (-223.2, 55.3, 42.9), (-220.5, 62., 41.2),
         (-216.9, 67.2, 36.2), (-214.1, 70.8, 30.), (-209.6, 74.2, 23.2), (-209.4, 75.2, 23.2), (-210., 74.2, 28.), (-209.5, 74.1, 34.),
         (-208.5, 74.6, 42.), (-207.7, 76.6, 47.3), (-205.6, 80.4, 50.5), (-203.1, 85.1, 53.4), (-197.7, 91., 54.6), (-190., 96.6, 53.6),
         (-187., 98.6, 51.), (-188.7, 98.4, 46.1), (-190.5, 97.8, 41.3), (-192.7, 97.2, 36.7), (-194.8, 96.6, 32.1), (-197.1, 96., 27.6),
         (-199.7, 95.4, 23.2), (-202.5, 94.8, 17.6), (-202.5, 94.6, 4.))
# ---- shut lines ----------------------------------------------------------------------------------
BONNET = ((208.3, 0, 62.2), (207.8, 5.8, 62.2), (206., 17., 62.), (204.3, 28.3, 61.3), (202.7, 34.1, 61.), (199.3, 40.2, 61.3),
          (196.7, 46.3, 60.8), (194.6, 52.5, 60.4), (190., 59.5, 62.2), (183.1, 62.2, 65.3), (175.2, 64.1, 68.3), (167., 66.4, 70.7),
          (156., 68., 73.2), (141., 70., 76.), (125., 71., 78.), (100., 72.5, 80.), (76., 74., 81.5))
CORNER = ((192.6, 78., 38.2), (196.3, 73., 38.3), (201.6, 65., 38.2), (202.7, 64.6, 35.5), (202.3, 66.7, 31.9), (201.5, 69.2, 27.8),
          (200.3, 71.6, 23.7), (197.8, 75.1, 21.7), (194.9, 79.2, 21.4), (191., 85.7, 21.8), (189.5, 89., 22.))
DOOR = ((30.6, 91., 80.6), (32.8, 93.5, 77.1), (34.5, 95.7, 71.1), (35.2, 96.6, 64.7), (36., 97., 58.3), (36.9, 97., 51.9), (37.1, 96.8, 45.5),
        (36.9, 96.5, 39.), (35.4, 96.9, 33.4), (32.4, 97.2, 31.), (16.2, 97.6, 32.3), (-.9, 97.9, 33.8), (-22.8, 97.5, 36.), (-39.8, 97.1, 38.7),
        (-57., 96.6, 40.9), (-73.8, 97.4, 44.5), (-77.4, 98.1, 46.3), (-80.5, 98.8, 48.8), (-82.9, 99.3, 52.), (-84.5, 99.5, 55.7),
        (-85.9, 99.6, 59.5), (-87., 99.5, 63.4), (-88.1, 99.1, 67.3), (-89.3, 98.5, 71.2), (-90.2, 97.3, 75.1), (-90.3, 95.2, 79.2),
        (-89.7, 90.5, 83.2))
FLANK = ((-186., 98.8, 52.), (-184., 99.5, 51.8), (-176.6, 100.8, 51.2), (-168.6, 102.3, 49.5))
TRUNK = ((-229.2, 0, 72.), (-229., 16., 72.), (-227.9, 25.3, 71.8), (-226., 34., 71.8))
HANDLE = (-61.2, 72.6, 11.8, 4.3)


def carve(mesh, tree, body):
    """Cut every opening of the photographed car; returns the pieces kept for the fittings."""
    c = Carver(mesh, tree)
    fit = Fittings()
    fit.carver = c
    ahead, astern, up = Vector((1, 0, 0)), Vector((-1, 0, 0)), Vector((0, 1, 0))

    # halve the bonnet's quads like the uncut skin does, so the catches sit evenly on both sides
    faces = []
    for ids, slot, smooth in c.mesh.faces:
        ring = [c.at(i) for i in ids]
        if len(ids) == 4 and all(1.70 < p.x < 2. and .35 < abs(p.z) < .65 and p.y > .5 for p in ring):
            gap = []
            for a, b in ((0, 2), (1, 3)):
                p = ring[a].lerp(ring[b], .5)
                gap.append(abs(tree.ray_cast(Vector((p.x, abs(p.z), 1.4)), Vector((0, 0, -1)))[0].z-p.y))
            k = int(gap[1] < gap[0])
            faces += [((ids[k], ids[k+1], ids[k+2]), slot, smooth), ((ids[k], ids[k+2], ids[(k+3) % 4]), slot, smooth)]
        else:
            faces.append((ids, slot, smooth))
    c.mesh.faces = faces
    # the painted sill reaches lower than the shell's own floor line
    def flank_foot(ids):
        ring = [c.at(i) for i in ids]
        p, n = sum(ring, Vector())/len(ring), newell(ring).normalized()
        return abs(p.z) > .86 and p.y > .07 and n.z*math.copysign(1., p.z) > .3
    c.mesh.faces = [(ids, PAINT if slot == DUCT and flank_foot(ids) else slot, smooth) for ids, slot, smooth in c.mesh.faces]

    fit.mouth = c.cut(whole(MOUTH, fillet=.004), ahead, reach=.12)
    fit.mouth_rim = c.rim(fit.mouth, ((.0015, .0004), (.005, .003), (.007, .009), (.0075, .022)), (PAINT, PAINT, PAINT, SEAL))
    for side, line in sides(CORNER_VOID, fillet=.004):
        c.recess(line, .055, view=Vector((.75, 0, side*-.66)).normalized(), roll=.003, facing=.02)

    fit.lamps = []
    for side, line in sides(LAMP):
        piece = c.cut(line)
        rim = c.rim(piece, ((.0008, .0002), (.0022, .0012), (.0034, .0040), (.0042, .012)), (PAINT, SEAL, SEAL, SEAL))
        fit.lamps.append((side, piece, rim[0][0]))

    # Radiator exit: a step down behind the bonnet's front edge, its painted floor rising to the screen.
    def scoop(p):
        return .001+.066*ease((p.x-1.0)/.78)

    fit.scoop = c.cut(whole(SCOOP, fillet=.012), up)
    c.rim(fit.scoop, lambda p: tuple((min(i, .5*scoop(p)), min(d, scoop(p))) for i, d in
                                     ((.0015, .0004), (.004, .002), (.0055, .0065)))+((.0060, scoop(p)+.0005),),
          (PAINT, PAINT, SEAL, SEAL))
    c.floor(fit.scoop, scoop, PAINT)
    fit.scoop_depth = scoop

    # Behind the front wheel: open to the arch at its front, a painted dish running out onto the door.
    fit.vents, fit.beds, fit.nets = [], [], []

    def dish(p):
        return .002+.046*ease((p.x-.375)/.27)+.115*ease((p.x-.632)/.030)
    def score(side, box):
        """Split the skin along an outline without removing anything, so a colour can change on it."""
        piece = c.cut([Vector((x, y, -side*.98)) for x, y in box], Vector((0, 0, -side)), facing=.2)
        c.mesh.faces = c.mesh.faces+[(t, PAINT, True) for t in piece.triangles]
    for side in (1, -1):
        flat = Vector((0, 0, -side))
        points = [car(p) for p in INTAKE]
        points = spline(points if side > 0 else mirrored(points)[::-1], fillet=.006)
        c.rim(c.cut(points, flat), lambda p: ((.0012, .0003), (.0028, min(.0015, .3*dish(p))), (.004, min(.004, .6*dish(p))), (.004, dish(p)+.0005)),
              (PAINT, PAINT, PAINT, SEAL))
        dish_floor(c, points, side, dish)
        score(side, ((-.585, .10), (-.585, .169), (-.84, .182), (-.84, .10)))
        for line, depth, slot, wall in (
                (SILL_NET, .042, SEAL, SEAL),
                (DISH, .055, SEAL, SEAL),
                (SILL_REAR, lambda p: .003+.045*ease((-.42-p.x)/.34), lambda p: SEAL if p.y < .180-.05*(p.x+.80) and p.x < -.585 else PAINT, PAINT)):
            points = [car(p) for p in line]
            points = points if side > 0 else mirrored(points)[::-1]
            c.recess(spline(points, fillet=.006), depth, slot=slot, wall=wall, view=flat, roll=.004)
        fit.vents.append(side)
    for side, line in sides(LOUVER_BED, fillet=.012):
        piece = c.cut(line, up)
        rim = c.rim(piece, ((.001, .0003), (.002, .002), (.0022, .022)), (PAINT, SEAL, SEAL))
        fit.beds.append((side, piece, rim[0][0]))

    fit.tails = []
    for side, line in sides(TAIL_LAMP):
        piece = c.recess(line, TAIL_DEPTH, view=Vector((-.86, 0, side*-.51)).normalized(), roll=.0015, facing=.03, even=True)
        fit.tails.append((side, piece, [c.at(i) for i in max((q for q, _ in piece.chains), key=len)]))

    # the flanks stop level with the tray
    for side in (1, -1):
        box = [Vector((x, y, -side*.96)) for x, y in ((-2.3, 0.), (-1.60, 0.), (-1.60, .146), (-2.3, .150))]
        c.cut(box, Vector((0, 0, -side)), slots=(0, 1, 2, 3, 4), facing=-1.1, reach=.10)
    left = [car(p) for p in APRON]
    fit.apron = c.cut(spline(left+mirrored(left[1:])[::-1], fillet=.003), astern, facing=-.05, reach=.07)
    c.rim(fit.apron, ((.001, .0004), (.002, .002), (.002, .014)), (PAINT, PAINT, SEAL), along=astern)

    c.seam(across(BONNET))
    c.seam(across(TRUNK), depth=.004)
    for path, view in ((CORNER, None), (DOOR, 1), (FLANK, 1)):
        for side, line in sides(path, closed=False):
            c.seam(line, view=Vector((0, 0, -side)) if view else None)
    c.finish()

    def tucked(ids):
        ring = [c.at(i) for i in ids]
        p, n = sum(ring, Vector())/len(ring), newell(ring).normalized()
        return n.y > -.6 and n.z*math.copysign(1., p.z) < (.25 if abs(p.z) < .90 else .03 if abs(p.z) < .96 else -.05) and p.y < .60 and abs(p.z) < .99 and (-1.78 < p.x < -.90 or .90 < p.x < 1.74)
    def lower_lip(ids):
        return all(c.at(i).y < .1345 and c.at(i).x > 1.86 for i in ids)
    c.mesh.faces = [(ids, SEAL if slot == PAINT and (tucked(ids) or lower_lip(ids)) else slot, smooth) for ids, slot, smooth in c.mesh.faces]
    sill_flange(c)
    return fit


def dish_floor(c, outline, side, depth):
    """Even grid under the front outlet: painted up to its step, dark beyond it."""
    step, low, high = .637, min(p.y for p in outline), max(p.y for p in outline)
    rows = []
    for j in range(31):
        y = low+.0008+(high-low-.0016)*j/30.
        hits = [a.x+(b.x-a.x)*(y-a.y)/(b.y-a.y) for a, b in zip(outline, outline[1:]+outline[:1]) if (a.y > y) != (b.y > y)]
        a, b = min(hits)-.003, max(hits)+.003
        mid, end = min(step, b), min(.664, b)
        row = []
        for x in [a+(mid-a)*i/12. for i in range(13)]+[mid+(end-mid)*i/4. for i in range(1, 5)]+[end+(b-end)*i/3. for i in range(1, 4)]:
            q = c.tree.ray_cast(Vector((x, side*1.4, y)), Vector((0, -side, 0)), .7)[0]
            row.append(Vector((x, y, -q.y+side*depth(Vector((x, y, 0))))))
        rows.append(row)
    verts, faces = strip(rows)
    base = len(c.verts)
    c.verts.extend(tuple(p) for p in verts)
    for k, f in enumerate(faces):
        for t in (f[:3], (f[0], f[2], f[3])):
            if (verts[t[1]]-verts[t[0]]).cross(verts[t[2]]-verts[t[0]]).length_squared > 1.e-14:
                c.made.append((tuple(base+i for i in (t if side > 0 else t[::-1])), PAINT if k % 19 < 12 else SEAL, True))


def sill_flange(c):
    """The painted sill turns out under its crease and stops above the floor edge."""
    for side in (1, -1):
        def upper(x, y, side=side):
            """Skin above the crease; carried on level past the wheel openings."""
            for k in range(30):
                at = x-math.copysign(.005*k, x)
                q = c.tree.ray_cast(Vector((at, side*1.4, y)), Vector((0, -side, 0)), .5)[0]
                if q is not None:
                    return Vector((x, q.z, -q.y))
            raise ValueError(("no sill", x))
        rows = []
        for i in range(61):
            x = .955-1.92*i/60.
            row = [upper(x, y) for y in (.133, .128)]
            foot = side*-(1.038-.012*i/60.-.030*ease((x-.86)/.10)-.012*ease((-.90-x)/.07))
            low = .083+.007*i/60.
            a = row[1]
            line = [row[0]+Vector((0, 0, side*.004)), a+Vector((0, 0, side*-.0004))]
            for t in (.25, .5, .75, 1.):
                line.append(Vector((x, a.y+(low-a.y)*t, a.z+(foot-a.z)*t**.8)))
            line += [Vector((x, low-.002, foot+side*.004)), Vector((x, low, foot+side*.05))]
            rows.append(line)
        verts, faces = strip(rows)
        base = len(c.verts)
        c.verts.extend(tuple(p) for p in verts)
        c.mesh.faces.extend((tuple(base+k for k in (f if side > 0 else f[::-1])), PAINT, True) for f in faces)


# ---- fittings -------------------------------------------------------------------------------------
TAIL_DEPTH = .0125
# lit strokes of the headlamp and centres of the three small lenses under them, on the skin
STROKES = (((202.4, 61.2, 50.6), (200.8, 64.3, 51.3), (198.6, 66.6, 51.7), (197.9, 65.8, 54.)),
           ((198.2, 67.2, 51.6), (194.8, 71.6, 52.4), (192.4, 73.4, 53.2), (190.8, 72.6, 57.2)),
           ((191.2, 74.4, 52.8), (187., 78.4, 53.4), (184., 80.4, 54.6), (182.9, 80.6, 57.9)))
LENSES = ((200.2, 65.1, 46.9), (196.1, 70.7, 47.4), (192.3, 75.8, 48.9))
# plan of the splitter edge and of the step it carries: lateral, forward
SPLITTER = ((0, 227.2), (30, 227.), (50, 226.3), (64, 225.), (75, 222.6), (82, 219.3), (88, 215.5), (93, 211.3), (98, 205.3),
            (101.5, 199.), (103.6, 190.), (104.4, 180.), (104.3, 167.8))
STEP = ((0, 221.2), (30, 220.8), (50, 219.5), (64, 217.4), (75.6, 214.), (82.6, 211.2), (89., 207.6), (93.9, 201.4), (97.6, 192.), (99.5, 180.),
        (100., 168.2))
ENDPLATE = ((-200.2, 123.6), (-201.2, 125.4), (-206.1, 125.8), (-245., 127.7), (-246.9, 126.9), (-247.3, 125.), (-247.4, 111.6), (-245.6, 110.6),
            (-204.4, 102.7), (-202.2, 102.8), (-201.4, 104.2))
WING = ((-243.8, 127.3), (-233., 123.2), (-222., 120.7), (-211., 119.), (-204.8, 117.9), (-202.2, 116.9), (-201.6, 115.4), (-202.8, 114.),
        (-206.5, 113.2), (-213.5, 113.), (-222.5, 114.3), (-231.5, 117.6), (-243.6, 126.3))
STAY = ((-192.3, 120.2), (-194.3, 113.), (-197.7, 107.2), (-201.4, 100.9), (-204.8, 97.2), (-196.8, 88.8), (-196.8, 82.), (-200.2, 82.),
        (-200.6, 87.4), (-207., 94.4), (-212., 88.6), (-211., 82.), (-219.4, 80.), (-222.4, 88.), (-222.6, 93.9), (-215.7, 97.3), (-210.6, 102.1), (-204.3, 111.6),
        (-205., 114.5), (-214., 117.5), (-216., 122.4), (-206.3, 122.))
STAY_WINDOW = ((-200.3, 110.1), (-202.4, 110.7), (-208.6, 101.6), (-207.1, 100.1), (-205.4, 100.9))
# frame of the open rear, lower edge of the panel side and inner edge: (forward, left, up)
FRAME_OUT = ((-227.4, 16., 42.6), (-226.8, 30., 42.6), (-225.3, 42.6, 42.6), (-222.6, 55., 41.6), (-219.8, 61.6, 39.6), (-216.4, 66.6, 34.8),
             (-213.4, 70.8, 28.6), (-210.2, 75., 22.6), (-206.4, 81., 22.), (-203.8, 87.5, 21.8), (-202.2, 92., 22.), (-201., 94.6, 23.),
             (-200., 95., 25.), (-198.6, 95.2, 28.4))
FRAME_IN = ((-226.9, 16.6, 40.4), (-226.2, 31.3, 40.4), (-224.7, 44.9, 40.1), (-223.6, 57., 38.9), (-222.8, 63.1, 34.6), (-220.4, 66.8, 28.4),
            (-216.6, 71.2, 21.4), (-209.8, 75.5, 17.7), (-207.4, 80.4, 16.9), (-205., 87.5, 16.3), (-203.4, 92., 16.4), (-202., 94.4, 17.6),
            (-200.6, 95.6, 20.4), (-199.2, 95.7, 25.))
TAIL_X, FRONT_X = -2.33, -1.30
TAIL_BOW = ((0., -.024), (.16, -.021), (.315, .007), (.453, .038), (.616, .082), (.64, .090))
# underside bays from the centre out: lateral limits and roof height at the trailing edge (m)
BAYS = ((0., .155, .331), (.155, .314, .329), (.314, .445, .288), (.445, .53, .256))


def bez(points, count):
    """Evenly spaced points along a short open curve."""
    return even(spline([car(p) for p in points], closed=False, step=.004), count)


def even(line, count):
    """The same open line in equal steps."""
    run = [0.]
    for p, q in zip(line, line[1:]):
        run.append(run[-1]+(q-p).length)
    out, i = [], 0
    for k in range(count):
        s = run[-1]*k/(count-1.)
        while i < len(line)-2 and run[i+1] < s:
            i += 1
        out.append(line[i].lerp(line[i+1], max(0., min(1., (s-run[i])/max(1.e-9, run[i+1]-run[i])))))
    return out


def fittings(fit, add):
    """Lamps, ducts, aero and mirrors. add(name, material, colour, (verts, faces)) in model metres."""
    c = fit.carver
    store = add

    def add(name, material, colour, geometry):
        store(name, material, colour, geometry if name in ("headlamp_covers", "rear_lamp_covers", "mirror_glass") else solid(geometry))
    ahead, up, down = Vector((1, 0, 0)), Vector((0, 1, 0)), Vector((0, -1, 0))
    carbon = (.016, .019, .024, 1.)

    def ray(p, d, reach=3.):
        o, a = Vector((p[0], -p[2], p[1])), Vector((d[0], -d[2], d[1]))
        q, n, _, _ = c.tree.ray_cast(o, a, reach)
        if q is None:
            raise ValueError(("no skin", tuple(round(v, 3) for v in p)))
        return Vector((q.x, q.z, -q.y)), Vector((n.x, n.z, -n.y))

    def put(name, geometry, material="M_Carbon", colour=carbon):
        add(name, material, colour, geometry)

    headlamps(fit, add)
    tail_lamps(fit, add)
    nose(fit, put)
    bonnet(fit, put, ray)
    for side in fit.vents:
        flank(side, put, ray)
        mirror(side, put, add)
        canard(side, put, ray)
        skirt(side, put)
    fender_blades(fit, put, ray)
    splitter(put)
    tail(fit, put, ray)


WALLS = ("M_GT3DuctReturn", (.018, .021, .025, 1.))
CORE = ("M_GT3CoolerCore", (.029, .034, .038, 1.))
FINS = ("M_GT3CoolerFins", (.195, .218, .232, 1.))
BLADES = ("M_GT3Louver", (.049, .055, .061, 1.))


def nose(fit, put):
    """Grille with its upright bars over a cross beam, open ducts under it."""
    ring = max((r for r, _ in fit.mouth_rim), key=len)
    mid = Vector((0, .32, 0))
    back = 1.955
    # the front edge passes through the rolled lip, so the duct is held all the way round
    lead, first = ([p+Vector((dx, (p.y-mid.y)*k, p.z*.5*k)) for p in ring] for dx, k in ((.007, -.012), (.001, .012)))
    last = [Vector((back, mid.y+(p.y-mid.y)*.97, p.z*.97)) for p in ring]
    put("main_grille_walls", strip([lead, first, [a.lerp(b, .5) for a, b in zip(first, last)], last], closed=True), *WALLS)
    loop = [(p.z, p.y) for p in last]

    def cross(q, axis):
        """Extent of the back outline across a line of constant height (axis 1) or width (axis 0)."""
        hits = [a[1-axis]+(q-a[axis])*(b[1-axis]-a[1-axis])/(b[axis]-a[axis]) for a, b in zip(loop, loop[1:]+loop[:1]) if (a[axis] > q) != (b[axis] > q)]
        return (min(hits), max(hits)) if hits else None
    half = max(z for z, _ in loop)-.004
    split = .222

    def panel(name, lo, hi, over):
        rows = [[], []]
        for k in range(29):
            z = lo+(hi-lo)*k/28.
            low, top = cross(z, 0)
            low, top = (split, max(split+.001, top)) if over else (low, min(split, max(top, low+.001)))
            rows[0].append(Vector((back+.002, low, z)))
            rows[1].append(Vector((back+.002, top, z)))
        put(name+"_core", strip(rows), *CORE)
    panel("main_grille", -half, half, True)
    panel("main_grille", -.33, .33, False)
    for side in (-1, 1):
        panel("front_brake_duct", side*.33, side*half, False)

    def wires(name, y, lo, hi):
        put(name+"_fins", ([Vector((back+.006, y+h, q)) for h in (-.0016, .0016) for q in (lo, hi)], [(0, 1, 3, 2)]), *FINS)
    for k in range(20):
        y = split+.012+.0145*k
        span = cross(y, 1)
        if span and span[1]-span[0] > .05:
            wires("main_grille", y, *span)
    for k in range(5):
        y = .145+.0155*k
        lo, hi = cross(y, 1)
        wires("main_grille", y, -.33, .33)
        wires("front_brake_duct", y, lo, -.33)
        wires("front_brake_duct", y, .33, hi)

    # cross beam: thin leading edge, deep behind
    line = across(BEAM)
    rows = [[p+Vector((x, h, 0)) for x, h in ((-.075, -.004), (-.012, -.004), (0, -.0015), (0, .0015), (-.012, .004), (-.075, .004))] for p in line]
    verts, faces = strip(rows, closed=True)
    m = len(rows[0])
    put("grille_vanes", (verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]), "M_GridVane", (.085, .092, .098, 1.))
    for top, foot in BARS:
        for side in (1, -1):
            a, b = car(top), car(foot)
            a.z, b.z = a.z*side, b.z*side
            a, b = a+up_by(.008), b-up_by(.004)
            rows = []
            for k in range(9):
                t = k/8.
                p = a.lerp(b, t)+Vector((-.004+.012*4.*t*(1.-t)*.5, 0, 0))
                rows.append([p+Vector((x, 0, w)) for x, w in ((-.05, -.003), (-.006, -.0042), (0, -.0025), (0, .0025), (-.006, .0042), (-.05, .003))])
            verts, faces = strip(rows, closed=True)
            put("grille_vanes", (verts, faces+[tuple(range(6)), tuple(range(len(verts)-6, len(verts)))]), "M_GridVane", (.085, .092, .098, 1.))
    for side in (-1, 1):
        # carriers between the centre mesh and the brake ducts
        low, _ = cross(side*.33, 0)
        put("front_brake_duct_walls", plate([(back-.002, low-.004), (2.150, low-.004), (2.172, .127), (2.176, split-.003), (back-.002, split-.003)], side*.33-.022, side*.33+.022,
                                            lambda a, b, q: Vector((a, b, q))), *WALLS)
        lo, hi = cross(.185, 1)
        put("front_brake_duct_louvers", plate([(1.96, .176), (2.02, .184), (2.02, .187), (1.96, .179)], side*.35, side*(max(abs(lo), hi)+.003),
                                              lambda a, b, q: Vector((a, b, q))), *BLADES)


def up_by(h):
    return Vector((0, h, 0))


def bonnet(fit, put, ray):
    """Mesh on the hidden forward floor of the bonnet exit."""
    def floor_at(x, z, rise):
        p, _ = ray((x, 1.6, z), (0, -1, 0))
        return Vector((p.x, p.y-fit.scoop_depth(p)+rise, p.z))
    xs, zs = [1.655+.120*i/6. for i in range(7)], [-1.+2.*i/14. for i in range(15)]

    def half(x):
        return .235-.62*(x-1.655)
    put("bonnet_extractors_core", strip([[floor_at(x, z*half(x), .008) for z in zs] for x in xs]), *CORE)
    edge = ([(xs[0], z) for z in zs]+[(x, 1.) for x in xs[1:]]+[(xs[-1], z) for z in zs[-2::-1]]+[(x, -1.) for x in xs[-2:0:-1]])
    edge = [(x, z*half(x)) for x, z in edge]
    put("bonnet_extractors_walls", strip([[floor_at(1.715+(x-1.715)*k, z*k, h) for x, z in edge]
                                          for k, h in ((1.035, -.004), (1.03, .012), (.99, .012), (.985, .004))], closed=True), *WALLS)
    for x in (1.68, 1.71, 1.74):
        row = [floor_at(x, z*half(x)*1.01, .008) for z in zs]
        put("bonnet_extractors_louvers", strip([row, [p+Vector((-.010, .008, 0)) for p in row]]), *BLADES)


def flank(side, put, ray):
    """Everything set into the side: front outlet, sill mesh, exhaust, sill recess, latch and quarter cover."""
    def at(x, y, z):
        return Vector((.01*x, .01*z, -side*.01*y))

    def skin(x, z):
        return ray((.01*x, .01*z, side*1.5), (0, 0, -side))

    # mesh deep in the outlet, ahead of the painted dish
    outline = [(.71, .625), (.80, .615), (.835, .585), (.795, .50), (.735, .41), (.71, .385)]
    put("side_duct_core", plate(outline, 0, .002, lambda a, b, q: Vector((a, b, side*(.838+q)))), *CORE)
    put("side_duct_walls", strip([[Vector((a, b, side*.822)) for a, b in outline], [Vector((a, b, side*.842)) for a, b in outline], [Vector((.77+(a-.77)*1.10, .51+(b-.51)*1.07, side*.90)) for a, b in outline]], closed=True), *WALLS)
    for k in range(4):
        y = .43+.05*k
        put("side_duct_louvers", plate([(.70, y), (.745+.024*k, y), (.745+.024*k, y+.0025), (.70, y+.0025)], side*.840, side*.862,
                                       lambda a, b, q: Vector((a, b, q))), *BLADES)

    # sill mesh behind slanted bars flush with the skin
    low, high = ([p for p in SILL_NET[6:]]+[SILL_NET[0]]), SILL_NET[:7]
    rows = [[], []]
    for k in range(25):
        x = -9.+55.*k/24.
        a, b = (lookup(sorted((p[0], p[2]) for p in line), x) for line in (low, high))
        for row, z in zip(rows, (a+1.3, max(a+1.6, b-1.2))):
            row.append(skin(x, z)[0]-Vector((0, 0, side*.034)))
    put("side_duct_core", strip(rows), *CORE)
    frame = [skin(p[0], p[2])[0] for p in SILL_NET]
    mid = sum(frame, Vector())/len(frame)
    frame = spline(frame, step=.03, fillet=.006)
    put("side_duct_walls", strip([[p+Vector(((p.x-mid.x)*k, (p.y-mid.y)*k, -side*d)) for p in frame] for k, d in ((.004, .012), (.004, .046), (-.02, .046))], closed=True), *WALLS)
    for (x0, z0), (x1, z1) in SILL_BARS:
        rows = []
        for k in range(9):
            t = -.12+1.24*k/8.
            x, z = x0+(x1-x0)*t, z0+(z1-z0)*t
            p = skin(x, z)[0]
            rows.append([p+Vector((dx, 0, side*dz)) for dx, dz in ((-.013, -.030), (-.013, -.003), (.013, -.003), (.013, -.030))])
        verts, faces = strip(rows, closed=True)
        put("side_duct_louvers", (verts, faces+[tuple(range(4)), tuple(range(32, 36))]), *BLADES)

    # oval side exhaust set into its dish
    out = skin(-23.3, 20.)[0].z*side
    def ring(a, b, d, cx=-.250, n=40):
        return [Vector((cx+a*math.cos(math.tau*i/n), .2010+b*math.sin(math.tau*i/n), side*(out-d))) for i in range(n)]
    steel, soot, black = ("M_GridExhaust", (.23, .195, .159, 1.)), ("M_ExhaustSoot", (.004,)*3+(1.,)), ("M_ExhaustRecess", (.006, .007, .008, 1.))
    put("exhaust_surrounds", strip([ring(.0545, .0375, .055), ring(.0545, .0375, .012), ring(.0540, .0370, .0085), ring(.0525, .0355, .0075), ring(.0510, .0340, .0085), ring(.0500, .0330, .014),
                                    ring(.0495, .0325, .030)], closed=True), *steel)
    verts, faces = strip([ring(.0495, .0325, .030), ring(.0480, .0315, .043), ring(.0440, .0280, .0475)], closed=True)
    put("exhaust_outlets", (verts, faces+[tuple(range(80, 120))]), *soot)
    put("exhaust_recess_trim", strip([ring(.0770, .0425, .020, -.233), ring(.0750, .0405, .044, -.236), ring(.056, .0385, .050)], closed=True), *black)

    # oval latch flush in the door
    cx, cz, a, b = HANDLE
    rows = []
    for scale, rise in ((1.02, -.004), (1., .0008), (.94, .0026), (.6, .0036), (.2, .004)):
        row = []
        for i in range(28):
            t = math.tau*i/28
            p, n = skin(cx+a*scale*math.cos(t), cz+b*scale*math.sin(t))
            row.append(p+n*rise)
        rows.append(row)
    verts, faces = strip(rows, closed=True)
    put("door_handles", (verts, faces+[tuple(range(112, 140))]))
    # dark line where the sill board starts
    rows = []
    for i in range(30):
        x = .80-1.62*i/29.
        row = []
        for y, d in ((.1300, -.004), (.1307, .0008), (.1323, .0008), (.1330, -.004)):
            p, m_ = ray((x, y, side*1.5), (0, 0, -side))
            row.append(p+m_*d)
        rows.append(row)
    put("door_shutlines", strip(rows), "M_GridDuct", (.033, .039, .045, 1.))


def fender_blades(fit, put, ray):
    """Six blades across the crown of each front wing."""
    for side, piece, rim in fit.beds:
        def bed(t, w, rise, side=side):
            inner = car(LOUVER_BED[0]).lerp(car(LOUVER_BED[3]), t)
            outer = car(LOUVER_BED[1]).lerp(car(LOUVER_BED[2]), t)
            q = inner.lerp(outer, w)
            p, _ = ray((q.x, 1.4, side*q.z), (0, -1, 0))
            return p+Vector((0, rise, 0))
        ws = [-.02+1.04*i/8. for i in range(9)]
        middle = sum(rim, Vector())/len(rim)
        put("fender_vents_core", strip([[bed(t, .06+.88*i/10., -.018) for i in range(11)] for t in (.05, .28, .5, .72, .95)]), *CORE)
        put("fender_vents_walls", strip([[p+up_by(.008)+(p-middle)*.025 for p in rim], [p-up_by(.004)-(p-middle)*.05 for p in rim]], closed=True), *WALLS)
        for k in range(6):
            rows = []
            for q in range(7):
                f = q/6.
                t = -.01+k/6.+.19*f
                rise = -.0095+.0145*math.sin(.5*math.pi*f)
                rows.append([bed(t, ws[0], -.016)]+[bed(t, w, rise) for w in ws]+[bed(t, ws[-1], -.016)])
            verts, faces = strip(rows)
            n, w = len(verts), len(rows[0])
            verts += [v-up_by(.003) for v in verts]
            faces += [tuple(i+n for i in reversed(f)) for f in faces]
            faces += [(n-w+i, n-w+i+1, 2*n-w+i+1, 2*n-w+i) for i in range(w-1)]
            put("fender_vents_louvers", (verts, faces), *BLADES)


def headlamps(fit, add):
    clear, black = ("M_LampCoverClear", (.33, .43, .54, .09)), ("M_GridLens", (.018, .022, .031, 1.))
    bright, light = ("M_GridReflector", (.30, .32, .36, 1.)), ("M_GridHeadlight", (.74, .88, 1., 1.))
    carbon = ("M_Carbon", (.016, .019, .024, 1.))
    for side, piece, rim in fit.lamps:
        n = piece.frame.n
        middle = sum(rim, Vector())/len(rim)
        add("headlamp_covers", *clear, piece.moved(lambda p, q: p-n*.0012))

        def ring(scale, depth):
            return [middle+(p-middle)*scale-n*depth for p in rim]
        add("headlamp_housings_bezels", *carbon, strip([ring(1.03, -.004), ring(1., -.001), ring(.975, .003), ring(.95, .012)], closed=True))
        verts, faces = strip([ring(.985, -.002), ring(.96, .030), ring(.92, .058), ring(.82, .066), ring(.45, .070), ring(.08, .070)], closed=True)
        add("headlamp_housings", *black, (verts, faces+[tuple(range(len(verts)-len(rim), len(verts)))]))

        def seat(p, depth):
            q = car(p)
            return Vector((q.x, q.y, q.z*side))-n*depth
        for stroke in STROKES:
            path = [Vector((p.x, p.y, p.z*side))-n*.020 for p in bez(stroke, 16)]
            add("headlamp_elements", *light, tube(path, .0030, 8))
            add("headlamp_reflectors", *bright, tube([p-n*.011 for p in path], .0052, 8))
        # tray that carries the strokes, and the brow over them
        shelf = [[Vector((p.x, p.y, p.z*side))-n*d-up_by(h) for p in bez([s[0] for s in STROKES]+[STROKES[-1][-2]], 14)] for d, h in ((.022, .010), (.060, .016))]
        add("headlamp_reflectors", *bright, strip(shelf))
        for p in LENSES:
            q = seat(p, .030)
            axis = (ahead_of(side)*.8+n*.2).normalized()
            u = axis.cross(Vector((0, 1, 0))).normalized()
            v = axis.cross(u)

            def disc(r, d, count=24):
                return [q+axis*d+(u*math.cos(math.tau*i/count)+v*math.sin(math.tau*i/count))*r for i in range(count)]
            add("headlamp_reflectors", *bright, strip([disc(.0215, -.022), disc(.0205, -.001), disc(.0185, 0.), disc(.0160, -.012), disc(.0030, -.018)], closed=True))
            verts, faces = strip([disc(.0105, -.010), disc(.0095, -.0045), disc(.0050, -.002)], closed=True)
            add("headlamp_elements", *light, (verts, faces+[tuple(range(48, 72))]))


def ahead_of(side):
    return Vector((.94, 0, side*.34)).normalized()


def tail_lamps(fit, add):
    """Red lens over a row of light blocks; the lamp turns round the corner of the tail."""
    count = 64
    for side, piece, rim in fit.tails:
        verts = [q for q in piece.points().values()]
        frame, tree = piece.frame, fit.carver
        # stations fan out from a point inside the corner, inner end first
        hub = Vector((-1.75, 0, .40))

        def turn(p):
            return math.atan2(abs(p.z)-hub.z, hub.x-p.x)
        turns = [turn(p) for p in rim]
        ends = [min(turns)+.035, max(turns)-.030]
        stations = []
        for k in range(count):
            w = ends[0]+(ends[1]-ends[0])*k/(count-1.)
            hits = []
            for a, b in zip(rim, rim[1:]+rim[:1]):
                if (turn(a) > w) != (turn(b) > w):
                    hits.append(a.lerp(b, (w-turn(a))/(turn(b)-turn(a))))
            stations.append((min(h.y for h in hits), max(h.y for h in hits), w, max(abs(h.z) for h in hits)))

        def row(shares, lift, lo=0, hi=count):
            out = []
            for low, high, w, _ in stations[lo:hi]:
                line = []
                for t in shares:
                    y = low+(high-low)*t
                    out_x, out_z = -math.cos(w), math.sin(w)
                    q, m, _, _ = tree.tree.ray_cast(Vector((hub.x+out_x, -side*(hub.z+out_z), y)), Vector((-out_x, side*out_z, 0)), 1.)
                    q, m = Vector((q.x, q.z, -q.y)), Vector((m.x, m.z, -m.y))
                    line.append((q, m, lift))
                out.append(line)
            smooth = []
            for i, line in enumerate(out):
                near = out[max(0, i-3):i+4]
                smooth.append([p+sum((r[j][1] for r in near), Vector()).normalized()*d for j, (p, _, d) in enumerate(line)])
            return smooth
        cover = piece.moved(lambda p, q: p-q*.0010)
        add("rear_lamp_covers", "M_LampCoverRed", (.18, .009, .014, .20), cover)
        middle = sum(rim, Vector())/len(rim)
        normals = piece.normals()
        ids = max((q for q, _ in piece.chains), key=len)[::3]
        inward = []
        for i, k in enumerate(ids):
            step = tree.at(ids[(i+1) % len(ids)])-tree.at(ids[i-1])
            inward.append(normals[k].cross(step).normalized())

        def edge(inset, drop):
            return [tree.at(k)+v*inset-normals[k]*drop for k, v in zip(ids, inward)]
        add("rear_lamp_housings_bezels", "M_Carbon", (.016, .019, .024, 1.),
            strip([edge(-.004, .0060), edge(-.001, .0030), edge(.0015, .0012), edge(.0035, .0030), edge(.0040, .0105)], closed=True))
        shares = (.06, .25, .42, .58, .75, .94)
        add("rear_lamp_housings", "M_GridRedLens", (.047, .006, .009, 1.), strip(row(shares, -.0100)))
        # seventeen blocks on one lit strip
        rows = row((.36, .44, .56, .64), -.0045, 2, sum(s[3] < .80 for s in stations))
        add("rear_lamps", "M_GridTaillight", (.61, .015, .029, 1.), strip(rows))


def mirror(side, put, add):
    def at(x, y, z):
        return Vector((.01*x, .01*z, -side*.01*y))
    n = 26
    # station: forward, inner and outer edge, top at the inner edge, underside at the inner edge
    pod = ((7.3, 89.6, 93.9, 93.3, 89.6), (6.5, 87.8, 96.8, 94.5, 88.2), (4.8, 87., 99.1, 95.5, 87.5), (2.4, 86.5, 100.9, 96.1, 87.1),
           (-.4, 86.4, 102., 96.2, 86.9), (-3.4, 86.6, 102.9, 95.9, 86.9), (-6.2, 87., 103.4, 95.3, 87.), (-8., 87.5, 103.6, 94.8, 87.2),
           (-8.6, 88.1, 103.1, 94.3, 87.7), (-7.6, 88.5, 102.7, 93.9, 88.1))

    def section(x, a, b, top, low, k=1.):
        row, y0, w = [], .5*(a+b), .5*(b-a)
        for i in range(n):
            q = math.tau*i/n
            co, si = (math.copysign(abs(v)**e, v) for v, e in ((math.cos(q), .50), (math.sin(q), .52)))
            out = .5+.5*co
            high, foot = top-2.6*out**1.6*(top-low)/9.8, low+1.2*out**1.6*(top-low)/9.8
            mid = .5*(high+foot)
            row.append(at(x, y0+w*k*co, mid+(high-mid)*k*si))
        return row
    verts, faces = strip([section(*p) for p in pod], closed=True)
    add("mirror_caps", "M_Body", (.56, .025, .045, 1.), (verts, faces+[tuple(range(n))]))
    add("mirror_glass", "M_GridMirror", (.19, .23, .26, 1.), (section(-7.7, 88.5, 102.7, 93.9, 88.1, 1.012), [tuple(range(n))]))
    rows = []
    for x0, x1, y0, y1, z in ((3.8, 11.8, 78.6, 83.8, 81.2), (4., 11., 81.4, 85.6, 83.6), (3., 9.6, 83.6, 87.6, 86.), (1.4, 8., 85.8, 91., 88.),
                              (.6, 6.2, 86.6, 93., 89.4)):
        row = []
        for i in range(20):
            a = math.tau*i/20
            co, si = (math.copysign(abs(q)**.7, q) for q in (math.cos(a), math.sin(a)))
            row.append(at(.5*(x0+x1)+.5*(x1-x0)*co, .5*(y0+y1)+.5*(y1-y0)*si, z))
        rows.append(row)
    verts, faces = strip(rows, closed=True)
    put("mirror_stems", (verts, faces+[tuple(range(20)), tuple(range(80, 100))]))


def canard(side, put, ray):
    """One wide blade on each corner, curling up along the flank."""
    root = ((200.2, 70.4, 17.8), (196., 77.3, 19.), (191.6, 84.4, 20.2), (188.4, 91.3, 21.4), (186.6, 96.4, 23.4), (182.6, 101., 27.6), (176.6, 103., 33.4))
    tip = ((200.6, 71.6, 17.6), (201., 85., 17.1), (201.2, 99.7, 16.7), (195.5, 102., 17.2), (188.7, 103.2, 19.2), (180.2, 104., 24.2), (177.4, 104.3, 28.2),
           (175.8, 104.4, 33.5))
    a, b = (bez(q, 21) for q in (root, tip))
    top = []
    for p, q in zip(a, b):
        row = [p-(q-p).normalized()*.012]+[p.lerp(q, t) for t in (0., .33, .66, 1.)]
        top.append([Vector((r.x, r.y, r.z*side)) for r in row])
    verts, faces = strip(top)
    normal = Vector((-.25, .93, 0))
    m = len(verts)
    w = len(top[0])
    verts += [v-normal*.0045 for v in verts]
    edge = [i*w for i in range(21)], [i*w+w-1 for i in range(21)], list(range(w)), list(range(20*w, 21*w))
    faces += [tuple(i+m for i in reversed(f)) for f in faces]
    for line in edge:
        faces += [(i, j, j+m, i+m) for i, j in zip(line, line[1:])]
    put("front_canards", (verts, faces))
    # stay down to the bumper under the blade
    for x, y, z in ((194., 82., 17.2), (189.5, 91., 19.)):
        q, n = ray((.01*x+.4*.7, .01*(z-2.2), side*-.01*y), (-1, 0, 0))
        put("front_canards", ([q+n*.012+up_by(h) for h in (.026, 0.)]+[q-n*.006+up_by(h) for h in (0., .030)], [(0, 1, 2, 3)]))


def skirt(side, put):
    """Floor edge under the sill."""
    def at(x, y, z):
        return Vector((.01*x, .01*z, -side*.01*y))
    rows = []
    for i in range(25):
        x = 95.6-192.6*i/24.
        y = 103.9-1.2*i/24.-3.2*ease((x-84.)/12.)-1.4*ease((-88.-x)/9.)
        lift = 1.6*i/24.
        rows.append([at(x, 78., 5.6), at(x, 78., 9.2), at(x, y-5., 8.8+.4*lift), at(x, y-1.6, 8.4+.45*lift), at(x, y-.4, 8.1+.45*lift), at(x, y, 7.6+.5*lift), at(x, y-.4, 6.4+.5*lift),
                     at(x, y-2.4, 5.6)])
    verts, faces = strip(rows, closed=True)
    m = len(rows[0])
    put("rocker_blades", (verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]))


def plan(rows, count):
    """Even stations along a half plan (lateral, forward), mirrored over the centre: (forward, lateral)."""
    left = [Vector((.01*x, 0, -.01*y)) for y, x in rows]
    return even(spline(mirrored(left[1:])[::-1]+left, closed=False, step=.02, corner=70.), count)


def splitter(put):
    def board(rows, count, levels):
        """levels: (inset along the car, height) round the edge; closed towards the back."""
        line = plan(rows, count)
        out = []
        for i, p in enumerate(line):
            t = (line[min(i+1, count-1)]-line[max(i-1, 0)]).normalized()
            n = Vector((0, 1, 0)).cross(t)
            n = n if n.x*2.+n.z*p.z >= 0 else -n
            w = ease((abs(p.z)-.55)/.45)
            out.append([Vector((1.678 if d is None else max(1.678, p.x-n.x*d), h(w), p.z-n.z*(0. if d is None else d))) for d, h in levels])
        verts, faces = strip(out, closed=True)
        m = len(levels)
        put("front_splitter", (verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]))
    board(SPLITTER, 85, ((None, lambda w: .062), (None, lambda w: .098), (.040, lambda w: .1015), (.006, lambda w: .100+.004*w), (.001, lambda w: .0985+.004*w),
                         (0., lambda w: .096+.004*w), (0., lambda w: .077-.018*w), (.003, lambda w: .073-.018*w), (.05, lambda w: .066-.010*w)))
    # box that carries the blade on the floor behind the grille
    put("front_splitter", plate([(1.86, .049), (2.10, .049), (2.10, .128), (1.86, .160)], -.52, .52, lambda a, b, q: Vector((a, b, q))))
    board(STEP, 61, ((None, lambda w: .096), (None, lambda w: .132), (.018, lambda w: .131), (.003, lambda w: .124-.008*w), (0., lambda w: .120-.008*w), (.001, lambda w: .096)))


def tail_lights(put, ray):
    """High brake light on the rear face of the tail's lip."""
    red = ("M_GridRedLens", (.047, .006, .009, 1.))
    zs = [-.158+.316*i/20. for i in range(21)]

    def row(h, lift, grow=1.):
        """Along the skin at height h; the ends of the lamp are rounded."""
        out = []
        for z in zs:
            tall = .35+.65*ease((.166-abs(z))/.022)
            p, n = ray((-2.9, .8765+(h-.8765)*tall, z*grow), (1, 0, 0))
            out.append(p+Vector((-lift, 0, 0)))
        return out
    put("rear_lamp_housings", strip([row(.8870, -.004), row(.8855, .0045), row(.8765, .0065), row(.8675, .0045), row(.8660, -.004)]), *red)
    rows = [row(.8925, -.004, 1.03), row(.8915, .0030, 1.03), row(.8860, .0050, 1.01), row(.8850, .0020)]
    low = [row(1.753-h, d, g) for h, d, g in ((.8925, -.004, 1.03), (.8915, .0030, 1.03), (.8860, .0050, 1.01), (.8850, .0020, 1.))]
    put("rear_lamp_housings_bezels", strip(rows))
    put("rear_lamp_housings_bezels", strip(low))


def bowed(put):
    """The diffuser's trailing edge is bowed in plan: its outer end stands 11 cm further forward than its middle."""
    def moved(name, geometry, *paint):
        if name.startswith("rear_diffuser"):
            verts, faces = geometry
            out = []
            for p in verts:
                w = max(0., min(1., (p[0]-FRONT_X)/(TAIL_X-FRONT_X)))
                out.append(Vector((p[0]+lookup(TAIL_BOW, abs(p[2]))*w*w, p[1], p[2])))
            geometry = out, faces
        put(name, geometry, *paint)
    return moved


def tail(fit, put, ray):
    put = bowed(put)
    channel, sill = ("M_RearChannel", (.021, .028, .034, 1.)), ("M_RearCarbonSill", (.039, .046, .052, 1.))
    tail_lights(put, ray)

    def across_both(rows, name="rear_diffuser_fins", paint=sill):
        for side in (-1, 1):
            verts, faces = strip([[Vector((p.x, p.y, p.z*side)) for p in row] for row in rows], closed=True)
            m = len(rows[0])
            put(name, (verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]), *paint)
    # carbon frame round the open rear, running out into the tray under each corner outlet
    a, b = bez(FRAME_OUT, 40), bez(FRAME_IN, 40)
    rows = []
    for p, q in zip(a, b):
        back = Vector((.030, 0, 0))
        mid = p.lerp(q, .5)-Vector((.006, 0, 0))
        rows.append([p+back, p, p.lerp(mid, .6)-Vector((.003, 0, 0)), mid, q.lerp(mid, .5)-Vector((.003, 0, 0)), q, q+back])
    across_both(rows, "rear_valence", channel)
    # dark bay behind it
    lid = bez([(x+1.2, y, z+.6) for x, y, z in APRON[:9]], 40)
    deep = -1.785
    for side in (-1, 1):
        def m(p):
            return Vector((p.x, p.y, p.z*side))
        put("rear_valence", strip([[m(p) for p in lid], [Vector((deep, min(.47, p.y+.02), p.z*side)) for p in lid]]), *channel)
        put("rear_valence", strip([[m(p)+Vector((.02, 0, 0)) for p in b], [Vector((deep, p.y-.004, p.z*side)) for p in b]]), *channel)
        put("rear_valence_back", strip([[Vector((deep, h, -side*z)) for z in (0., .3, .6, .75)] for h in (.10, .25, .47)]), *channel)
        corner(side, put)

    # underside: roof bays rising to a level edge with a deep carbon lip
    def roof(low, q):
        return Vector((FRONT_X+(TAIL_X-FRONT_X)*q, .070+(low-.070)*ease(.04+.96*q)**.95 if q else .070, 0))

    def lip_top(z):
        return .347-.009*ease(abs(z)/.45)
    for side in (-1, 1):
        for z0, z1, low in BAYS:
            zs = [z0, .5*(z0+z1), z1]
            put("rear_diffuser", strip([[Vector((roof(low, q/12.).x, roof(low, q/12.).y, -side*z)) for z in zs] for q in range(13)]), *channel)
            put("rear_diffuser", strip([[Vector((TAIL_X+dx, h if h else lip_top(z), -side*z)) for z in zs] for dx, h in ((.002, low), (-.001, None), (.045, None))]), *channel)
        # upright fins, the inner pair carried up to the frame
        for z, low, top in ((.157, .331, .400), (.314, .329, .330), (.445, .288, .289)):
            line = [(roof(low, q/10.).x, roof(low, q/10.).y+.002) for q in range(3, 11)]
            if top > low+.01:
                line += [(TAIL_X, .345), (-2.268, top), (-2.262, top+.018), (-2.23, top+.018), (-2.22, .345)]
            else:
                line += [(TAIL_X, top)]
            put("rear_diffuser_fins", plate([(line[0][0], .058)]+line+[(-2.332, .124), (-2.10, .085)], side*z-.003, side*z+.003, lambda p, q, r: Vector((p, q, r))), *sill)
        # rounded outer wall
        curve = ((.525, .338), (.548, .334), (.572, .322), (.590, .300), (.602, .262), (.610, .200), (.620, .128))
        rows = []
        for k in range(9):
            t = k/8.
            x, s = TAIL_X+.56*t, 1.-.62*t
            rows.append([Vector((x, .062+(h-.062)*s, -side*z)) for z, h in curve])
        put("rear_diffuser_fins", strip(rows), *sill)
        rows = [[Vector((TAIL_X, h, -side*z)) for z, h in curve], [Vector((TAIL_X, max(.124, min(h-.022, .256)), -side*(z-(.004 if z < .59 else .014)))) for z, h in curve]]
        put("rear_diffuser_fins", strip(rows), *sill)


def corner(side, put):
    """Outlet in each rear corner: dark walls, mesh and three upright blades over the tray."""
    def at(x, y, z):
        return Vector((.01*x, .01*z, -side*.01*y))
    deep = -178.4
    inner = [(-209., 75., 23.4), (-209.4, 74.6, 28.), (-208.9, 74.5, 34.), (-207.9, 75., 42.), (-207., 77., 47.4), (-204.9, 80.8, 50.8), (-202.2, 85.4, 53.7),
             (-196.8, 91.2, 54.9), (-189.4, 96.8, 53.9), (-186.2, 98.2, 51.4)]
    line = [Vector((p.x, p.y, p.z*side)) for p in bez(inner, 30)]
    centre = at(deep, 87., 36.)
    put("rear_wheel_duct_walls", strip([line, [Vector((centre.x, centre.y+(p.y-centre.y)*.97, centre.z+(p.z-centre.z)*.94)) for p in line]]), *WALLS)
    outer = [(-186.2, 98., 51.), (-187.9, 98., 46.1), (-189.8, 97.4, 41.3), (-192., 96.8, 36.7), (-194.2, 96.2, 32.1), (-196.5, 95.6, 27.6), (-199., 95., 22.6)]
    line = [Vector((p.x, p.y, p.z*side)) for p in bez(outer, 24)]
    put("rear_wheel_duct_walls", strip([line, [Vector((centre.x, p.y, p.z)) for p in line]]), *WALLS)
    # tray floor
    put("rear_wheel_duct_walls", strip([[at(x, y, 21.6+.2*(k > 1)) for x, y in row] for k, row in enumerate((
        ((-209.6, 75.2), (-206., 81.), (-203.2, 88.), (-201.2, 95.2)), ((-195., 75.2), (-195., 81.), (-194., 88.), (-193., 96.)),
        ((deep, 75.2), (deep, 81.), (deep, 88.), (deep, 96.))))]), *WALLS)
    rows = [[at(deep+.4, y, z) for y in (76., 82., 89., 96.5)] for z in (22.4, 30., 38., 46., 51.)]
    put("rear_wheel_duct_core", strip(rows), *CORE)
    for k in range(9):
        z = 24.5+3.*k
        put("rear_wheel_duct_fins", ([at(deep+.1, y, z+h) for h in (-.16, .16) for y in (76., 96.5)], [(0, 1, 3, 2)]), *FINS)
    for y, x, top in ((81.6, -201.5, 50.6), (86., -199., 52.6), (90.6, -196., 53.4)):
        put("rear_wheel_duct_louvers", plate([(.01*x, .216), (.01*x, .01*top), (-1.80, .01*top), (-1.80, .216)], -side*(.01*y-.0018), -side*(.01*y+.0018),
                                             lambda a, b, q: Vector((a, b, q))), *BLADES)


def wing_parts():
    """Main plane and end plates: name -> pieces, model metres."""
    out = {"rear_wing": [], "rear_wing_stays": [], "rear_wing_endplate_l": [], "rear_wing_endplate_r": []}
    section = spline([Vector((.01*x, .01*z, 0)) for x, z in WING], step=.018, corner=70., fillet=0.)
    rows = [[Vector((p.x, p.y, z)) for p in section] for z in [-.930+1.860*i/12. for i in range(13)]]
    verts, faces = strip(rows, closed=True)
    m = len(section)
    out["rear_wing"].append((verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]))
    edge = [(p.x, p.y) for p in spline([Vector((.01*x, .01*z, 0)) for x, z in ENDPLATE], step=.02, corner=80.)]
    for name, side in (("rear_wing_endplate_l", -1), ("rear_wing_endplate_r", 1)):
        out[name].append(plate(edge, side*.927, side*.937, lambda a, b, q: Vector((a, b, q))))
    return out


def swan_necks(ray):
    pieces = []
    outer = [(.01*x, .01*z) for x, z in STAY]
    window = [(.01*x, .01*z) for x, z in STAY_WINDOW]
    for side in (-1, 1):
        z = side*.390
        pieces.append(plate(outer, z-.005, z+.005, lambda a, b, q: Vector((a, b, q)), window))
        # carrier bolted to the neck's flat, and its foot on the deck
        pieces.append(plate([(-2.045, .985), (-2.190, .950), (-2.222, .925), (-2.206, .860), (-2.135, .885)], z-side*.005, z+side*.022,
                            lambda a, b, q: Vector((a, b, q))))
        rows = []
        for k, h in ((1., -.004), (1., .003), (.86, .004)):
            row = []
            for i in range(28):
                a = math.tau*i/28
                co, si = (math.copysign(abs(q)**.45, q) for q in (math.cos(a), math.sin(a)))
                p = ray((-1.985+.040*k*co, 1.05, z+.034*k*si), (0, -1, 0))[0]
                row.append(Vector((p.x, p.y+h, p.z)))
            rows.append(row)
        verts, faces = strip(rows, closed=True)
        pieces.append((verts, faces+[tuple(range(56, 84))]))
    return pieces
