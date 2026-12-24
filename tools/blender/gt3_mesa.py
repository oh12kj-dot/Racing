"""Ford Mustang GT3 EVO (2026): openings, shut lines and fittings.

Coordinates are photographed points in centimetres (forward of mid-wheelbase,
left of centre, above the road), solved in docs/car-references/gt3/measurements/
mesa. The left side is measured and mirrored unless noted. The two-deck front
wings and three-lens lamps of the EVO come from less certain photographs.
"""
import math

from mathutils import Vector

from gt3_carve import DUCT, PAINT, SATIN, SEAL, Carver, car, ease, mirrored, newell, spline
from gt3_crest import BLADES, CORE, FINS, WALLS, bez, even, plan, up_by
from gt3_flare import Fittings, across, lookup, plate, sides, solid, strip, tube, whole

ALL = (0, 1, 2, 3, 4)
# ---- openings: half outlines run from the centre line outwards --------------------------------------
BAND = ((226., 0, 59.7), (225.4, 11.8, 59.8), (224.8, 29., 60.1), (222.3, 43., 60.), (216.4, 54.2, 60.4), (209.9, 57., 53.7), (212.4, 56., 52.),
        (217.4, 52.8, 48.8), (220.7, 49.2, 46.), (221.7, 43., 45.6), (222.4, 36.8, 45.5), (221.9, 33.4, 48.2), (224.6, 13., 48.5), (225., 0, 48.5))
LAMP = ((215.4, 56.1, 60.9), (208.1, 63.4, 61.6), (198.1, 72.3, 62.4), (188.6, 80., 63.3), (183.4, 85.5, 63.8), (179.6, 87.9, 63.8), (180.7, 88.5, 62.3),
        (182.6, 88.6, 60.2), (183.2, 87.4, 58.), (184.3, 84.1, 55.9), (188.2, 78.4, 54.7), (197.4, 71.2, 54.3), (209.2, 58.9, 53.5))
MOUTH = ((225.7, 0, 34.5), (225.4, 14.9, 34.4), (225., 29.6, 34.3), (224.9, 41.2, 33.8), (223.9, 45.8, 32.6), (222.8, 47.9, 28.1), (221., 50.1, 18.4),
         (221.3, 47.5, 16.), (224., 40., 15.), (225.7, 31.4, 14.), (226.5, 15., 14.), (226.7, 0, 14.))
SURROUND = ((226., 0, 40.3), (226.4, 16., 40.2), (224.8, 35.5, 39.8), (222.5, 50., 39.6), (218.1, 59.2, 38.5), (215.7, 62.8, 35.8), (212.2, 67.5, 28.8),
            (207.6, 73.1, 22.5), (204., 79.5, 15.8), (204., 79.5, 5.), (222., 40., 5.), (226., 0, 5.))
VENT = ((186.6, 27.4, 79.4), (184.9, 36.3, 78.7), (182.7, 46.1, 77.8), (178.9, 51.7, 78.4), (172.1, 57.3, 80.2), (164., 61.3, 81.6), (156., 62.8, 82.2),
        (142., 61.8, 83.4), (126., 59., 84.6), (110., 53.5, 85.6), (104.5, 43., 87.), (106., 33., 87.6), (119., 29.9, 87.9), (132.1, 29.3, 87.6), (155.9, 28.4, 85.9),
        (174.4, 27.7, 82.8))
VENT_DEEP = .060
GILL = ((124., 82.9, 80.9), (127.2, 85.6, 79.8), (130.2, 91.5, 77.8), (131.4, 96.6, 75.4), (127.4, 97.6, 74.8), (124.8, 92., 77.4), (120.4, 86., 79.5), (118., 83.4, 81.1))
SLOT1 = ((98.4, 84.9, 83.1), (104.6, 91.5, 79.6), (109.6, 97.2, 75.3), (109., 98.2, 72.), (105.8, 98.9, 68.5), (101.3, 98.9, 63.6), (101.2, 98.7, 68.), (102., 98.0, 74.),
         (99.6, 94.2, 78.2), (94.6, 86.4, 82.2))
SLOT2 = ((66., 84., 81.5), (72.2, 90.7, 78.6), (77.5, 94.4, 74.6), (77.7, 95.8, 68.9), (75.5, 96.3, 57.7), (72.8, 95.8, 47.9), (69.5, 94.6, 37.9), (64.2, 91.2, 36.7),
         (63.4, 90.2, 47.4), (63.9, 90.7, 58.9), (64.9, 89.9, 71.1), (64.8, 87.6, 78.8))
INTAKE = ((-73.8, 88., 72.4), (-84.8, 90.9, 73.2), (-89.6, 92.5, 73.), (-91.2, 93.6, 70.8), (-90.5, 94.9, 65.7), (-87.3, 95., 60.4), (-80.9, 93.2, 54.6),
          (-74.3, 91.3, 50.2), (-69.2, 90.2, 47.6), (-70., 90., 53.), (-72.4, 89.9, 61.9))
TAIL_LAMP = ((-217., 74.4, 82.6), (-220.6, 70.6, 84.6), (-225.6, 65., 85.2), (-230.2, 56., 85.3), (-234.6, 46.6, 85.3), (-236., 45.2, 80.), (-232.7, 46.4, 71.2), (-228.9, 59.7, 71.),
             (-223.1, 73.1, 71.3), (-220.9, 75.5, 72.4), (-217.9, 75.9, 75.9), (-216.2, 75.2, 80.4))
PANEL = ((-242., 0, 85.), (-240., 22.3, 85.), (-235.2, 45.9, 84.9), (-235.4, 44.8, 80.), (-232.6, 45.9, 71.2), (-237.4, 33.3, 68.4), (-239.1, 22.2, 67.7), (-240.9, 0, 67.6))
HEX = ((-244., 0, 61.3), (-244., 26.8, 61.1), (-243.2, 30.5, 58.3), (-239.6, 39.1, 49.3), (-239.6, 41.5, 44.), (-243.7, 0, 40.))
APRON = ((-243.5, 0, 40.6), (-241.4, 21.9, 40.6), (-240., 37.1, 40.8), (-239.4, 42.7, 44.4), (-238.2, 47.7, 45.), (-233.2, 63.3, 44.6), (-227.1, 73.6, 43.4), (-222., 79.5, 36.),
         (-216., 80.5, 26.), (-214., 80.5, 8.), (-240., 0, 8.))
# ---- shut lines
BONNET = ((198.6, 72.6, 62.9), (196.8, 74.6, 63.6), (189.8, 77.3, 67.8), (183.8, 78.2, 71.2), (175.1, 79.1, 74.5), (167.5, 79.9, 77.4), (160.3, 80.8, 79.3), (152.1, 81.7, 79.9),
          (144.2, 82., 80.5), (131.4, 81.8, 81.5), (105.7, 83.2, 83.3), (92., 83.8, 83.6), (80.5, 83.6, 84.), (76.7, 77.7, 84.4))
BUMPER = ((179.2, 88.4, 64.4), (172., 92.7, 64.8), (167.8, 97., 62.8), (164.6, 99.4, 61.4))
DOOR = ((55.8, 81.1, 83.2), (59., 85.7, 79.6), (61.4, 88.8, 70.5), (62.3, 90.3, 60.5), (61.6, 90., 47.5), (60.1, 88.7, 35.4), (58.8, 88.2, 25.2), (55., 88.2, 24.4),
        (12.5, 88.4, 24.9), (-20.5, 87.9, 25.6), (-52., 85.9, 25.4), (-56.6, 86.2, 28.), (-61.3, 88.2, 36.7), (-65.6, 89.9, 47.1), (-70., 90., 58.3), (-72.9, 89.1, 68.8),
        (-71.7, 86.1, 77.9), (-70., 80.7, 85.8))
# step in the wing ahead of the crown slot
WING_STEP = ((160., 82.5, 79.5), (168.5, 84., 77.), (162.6, 92.2, 73.9), (157.3, 97.1, 72.3), (149.3, 98.9, 72.4))
LID = ((-170.2, 51.7, 91.2), (-178.7, 59., 90.2), (-194.9, 61.8, 89.9), (-211., 63.4, 90.1), (-219.5, 63.6, 88.6), (-223.6, 64.3, 86.6))
QUARTER = ((-217.6, 76.8, 77.4), (-204.8, 84.7, 72.7), (-191.2, 89.9, 66.7), (-183.4, 98.2, 62.3), (-174., 100.4, 57.))
# carbon below the paint: forward, height of the edge seen from the side
SILL_EDGE = ((-106., 36.4), (-97.8, 36.1), (-80.4, 35.5), (-61.8, 34.1), (-55.4, 24.8), (-20.5, 25.), (12.5, 24.3), (60.8, 23.2), (76., 23.4), (96., 23.6))
TAIL_EDGE = ((-172., 33.4), (-179.6, 34.1), (-185.1, 34.7), (-192.8, 35.5), (-199., 36.1), (-205.8, 36.9), (-213., 38.), (-218.3, 38.9), (-226., 41.), (-226., 5.), (-172., 5.))
TAIL_FOOT = ((-172., 14.4), (-177., 14.5), (-193., 17.5), (-210., 21.), (-218.8, 23.5), (-224.1, 29.8), (-228., 37.5), (-233., 44.4))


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
        if len(ids) == 4 and all(1.92 < p.x < 2.22 and .28 < abs(p.z) < .60 and p.y > .5 for p in ring):
            gap = []
            for a, b in ((0, 2), (1, 3)):
                p = ring[a].lerp(ring[b], .5)
                q = tree.ray_cast(Vector((p.x, abs(p.z), 1.4)), Vector((0, 0, -1)))[0]
                gap.append(abs(q.z-p.y) if q else 0.)
            k = int(gap[1] < gap[0])
            faces += [((ids[k], ids[k+1], ids[k+2]), slot, smooth), ((ids[k], ids[k+2], ids[(k+3) % 4]), slot, smooth)]
        else:
            faces.append((ids, slot, smooth))
    c.mesh.faces = faces

    def tint(outline, view, **keys):
        """Give the skin inside an outline the carbon colour without removing it."""
        piece = c.cut(outline, view, **keys)
        c.mesh.faces = c.mesh.faces+[(t, SATIN, True) for t in piece.triangles]

    tint(whole(SURROUND, fillet=.004), ahead, facing=.05, reach=.12)
    tint(whole(PANEL, fillet=.004), astern, reach=.12)
    tint(whole(HEX, fillet=.004), astern, reach=.12)
    for side in (1, -1):
        flat = Vector((0, 0, -side))
        for edge, low in ((SILL_EDGE, 5.), (TAIL_EDGE, None)):
            line = [(x, z) for x, z in edge]
            if low:
                line += [(96., low), (-106., low)]
            tint([Vector((.01*x, .01*z, -side*.95)) for x, z in line], flat, facing=.05, reach=.16)

    fit.band = c.cut(whole(BAND, fillet=.006), ahead, reach=.12)
    fit.band_rim = c.rim(fit.band, ((.0012, .0004), (.004, .003), (.0055, .009), (.006, .020)), (PAINT, SATIN, SEAL, SEAL))
    fit.mouth = c.cut(whole(MOUTH, fillet=.012), ahead, reach=.12, slots=ALL)
    fit.mouth_rim = c.rim(fit.mouth, ((.0025, .0008), (.007, .004), (.010, .011), (.011, .024)), (SATIN, SATIN, SATIN, SEAL))

    fit.lamps = []
    for side, line in sides(LAMP):
        piece = c.cut(line)
        rim = c.rim(piece, ((.0008, .0002), (.0022, .0012), (.0034, .0040), (.0042, .012)), (PAINT, SEAL, SEAL, SEAL))
        fit.lamps.append((side, piece, rim[0][0]))

    # Bonnet exits: a deep step behind the front edge, painted floor rising to the screen.
    def ramp(p):
        return .001+VENT_DEEP*ease((p.x-1.02)/.70)
    fit.ramp = ramp
    fit.exits = []
    for side, line in sides(VENT, fillet=.012):
        piece = c.cut(line, up)
        rim = c.rim(piece, lambda p: tuple((min(i, .5*ramp(p)), min(d, ramp(p))) for i, d in ((.0015, .0004), (.004, .002), (.0055, .0065)))+((.0060, ramp(p)+.0005),),
                    (PAINT, PAINT, PAINT, SATIN))
        c.floor(piece, ramp, lambda p: SATIN if p.x > 1.735 else PAINT)
        fit.exits.append((side, piece, rim[0][0]))

    # gills over and behind the front wheel
    fit.gills = []
    for side, line in sides(GILL, fillet=.004):
        piece = c.cut(line, Vector((0, .80, side*-.60)).normalized(), facing=.02)
        rim = c.rim(piece, ((.001, .0003), (.002, .002), (.0022, .024)), (PAINT, SEAL, SEAL))
        fit.gills.append((side, piece, rim[0][0]))
    for side, line in sides(SLOT1, fillet=.004):
        c.recess(line, .050, view=Vector((0, .50, side*-.86)).normalized(), roll=.0025, facing=.02)
    # dish in the wing behind the wheel, and the scoop behind the door: painted ramp, dark throat
    for shape, back, deep in ((SLOT2, ((36., 60.6), (47.4, 62.2), (58.9, 62.9), (71.1, 63.6), (82., 64.)), .062),
                              (INTAKE, ((47., -68.4), (50., -68.9), (61.9, -72.), (74., -73.2)), .080)):
        for side, line in sides(shape, fillet=.005):
            view = Vector((0, .12, side*-.99)).normalized()
            hi, lo = max(p.y for p in line), min(p.y for p in line)

            def share(p, line=line, back=back):
                y = max(lo+.002, min(hi-.002, p.y))
                hits = [a.x+(b.x-a.x)*(y-a.y)/(b.y-a.y) for a, b in zip(line, line[1:]+line[:1]) if (a.y > y) != (b.y > y)]
                a, b = min(hits), max(hits)
                a, b = (a, b) if back[0][1] > 0 else (b, a)
                return max(0., min(1., (p.x-a)/(b-a))) if abs(b-a) > 1.e-4 else 0.

            def sink(p, share=share, deep=deep):
                t = share(p)
                return .0010+(.35*deep*ease(t/.75)+.65*deep*ease((t-.68)/.10))*ease(min(hi-p.y, p.y-lo)/.025)
            c.rim(c.cut(line, view, facing=.02), lambda p, sink=sink: ((.0010, min(.0003, .3*sink(p))), (.0024, min(.0015, .4*sink(p))), (.0032, min(.004, .7*sink(p))), (.0034, sink(p)+.0004)),
                  (PAINT, PAINT, PAINT, SEAL))
            grid_floor(c, line, side, sink, back[0][1] > 0)

    fit.tails = []
    for side, line in sides(TAIL_LAMP):
        piece = c.recess(line, TAIL_DEPTH, view=Vector((-.93, 0, side*-.36)).normalized(), roll=.0015, facing=.03, even=True)
        fit.tails.append((side, piece, [c.at(i) for i in max((q for q, _ in piece.chains), key=len)]))

    # open rear: flanks end on the swept edge, nothing below the bumper's frame
    for side in (1, -1):
        line = [(-2.70, 0.), (-1.60, 0.), (-1.60, .144)]+[(.01*x, .01*z) for x, z in TAIL_FOOT]+[(-2.70, .444)]
        c.cut([Vector((x, y, -side*.86)) for x, y in line], Vector((0, 0, -side)), slots=ALL, facing=-1.1, reach=.155)
    left = [car(p) for p in APRON]
    c.cut(spline(left+mirrored(left[1:-1])[::-1], fillet=.003), astern, facing=-1.1, reach=.20, slots=ALL)

    for path, view in ((BONNET, None), (BUMPER, None), (LID, None), (QUARTER, None), (WING_STEP, None), (DOOR, 1)):
        for side, line in sides(path, closed=False):
            c.seam(line, view=Vector((0, 0, -side)) if view else None)
    # front end of the lid, over the lip
    hump(c)
    # black cowl at the foot of the windscreen, and the shelf under the rear one
    cowl = [(83., 1.7), (82.5, 13.), (81.7, 25.), (80.8, 36.), (80.2, 45.), (76.4, 55.), (71., 64.5), (64.5, 73.), (58., 77.)]
    shelf = [(-174.5, 1.7), (-173.8, 20.), (-172.2, 40.), (-169.5, 50.), (-164.5, 60.), (-161.2, 65.), (-157., 69.5), (-150., 71.), (-141., 70.)]
    for line in (cowl, shelf):
        half = [Vector((.01*x, 1.6, .01*z)) for x, z in line]
        tint(half+[Vector((p.x, p.y, -p.z)) for p in half[::-1]], up, reach=.9)  # no corner on the centre seam
    c.finish()

    def tucked(ids):
        ring = [c.at(i) for i in ids]
        p, n = sum(ring, Vector())/len(ring), newell(ring).normalized()
        return n.y > -.6 and n.z*math.copysign(1., p.z) < (.25 if abs(p.z) < .86 else .03 if abs(p.z) < .94 else -.05) and p.y < .62 and abs(p.z) < .97 and (-1.76 < p.x < -.92 or .92 < p.x < 1.74)

    def under_glass(ids):
        p = sum((c.at(i) for i in ids), Vector())/len(ids)
        front, rear = (.01*lookup([(z, x) for x, z in line], 100.*abs(p.z)) for line in (cowl, shelf[:7]))
        return p.y > .80 and (.30 < p.x < front and abs(p.z) < .76 or rear < p.x < -1.25 and abs(p.z) < .70)

    def lower_lip(ids):
        return all(c.at(i).y < .150 and c.at(i).x > 1.72 for i in ids)
    c.mesh.faces = [(ids, SEAL if slot in (PAINT, SATIN) and tucked(ids) or slot == PAINT and under_glass(ids) else SATIN if slot == PAINT and (lower_lip(ids) or c.at(ids[0]).x < -1.7 and max(c.at(i).y for i in ids) < .25 and min(c.at(i).y for i in ids) < .205) else slot, smooth) for ids, slot, smooth in c.mesh.faces]
    return fit


def grid_floor(c, outline, side, depth, forward, rows=26):
    """Even grid under an opening in the side: painted ramp, dark beyond its step."""
    low, high = min(p.y for p in outline), max(p.y for p in outline)
    steps = [i/9.*.70 for i in range(10)]+[.70+.10*i/4. for i in range(1, 5)]+[.90, 1.]
    grid = []
    for j in range(rows):
        y = low+.0006+(high-low-.0012)*j/(rows-1.)
        hits = [a.x+(b.x-a.x)*(y-a.y)/(b.y-a.y) for a, b in zip(outline, outline[1:]+outline[:1]) if (a.y > y) != (b.y > y)]
        a, b = min(hits)-.0025, max(hits)+.0025
        a, b = (a, b) if forward else (b, a)
        row = []
        for t in steps:
            x = a+(b-a)*t
            q = c.tree.ray_cast(Vector((x, side*1.4, y)), Vector((0, -side, 0)), .9)[0]
            row.append(Vector((x, y, -q.y+side*depth(Vector((x, y, 0))))))
        grid.append(row)
    verts, faces = strip(grid)
    base = len(c.verts)
    c.verts.extend(tuple(p) for p in verts)
    flip = (side > 0) != forward
    n = len(steps)-1
    for k, f in enumerate(faces):
        for t in (f[:3], (f[0], f[2], f[3])):
            if (verts[t[1]]-verts[t[0]]).cross(verts[t[2]]-verts[t[0]]).length_squared > 1.e-14:
                c.made.append((tuple(base+i for i in (t[::-1] if flip else t)), PAINT if k % n < 9 else SEAL, True))


def hump(c):
    """Painted fairing in the middle of the deck, behind the rear screen."""
    rows = []
    for i in range(31):
        t = i/30.
        x = -1.80-.37*t
        top = .064*ease(t/.30)*ease((1.-t)/.62)
        row = []
        for k in range(33):
            w = math.sin(.5*math.pi*(k/16.-1.))
            z = .222*w
            q = c.tree.ray_cast(Vector((x, -z, 1.4)), Vector((0, 0, -1)))[0]
            h = top*(1.-abs(w)**8)**1.5
            row.append(Vector((x, (q.z if q else .93)-.003+h, z)))
        rows.append(row)
    verts, faces = strip(rows)
    base = len(c.verts)
    c.verts.extend(tuple(p) for p in verts)
    flip = newell([verts[i] for i in faces[len(faces)//2]]).y < 0.
    c.mesh.faces.extend((tuple(base+k for k in (f[::-1] if flip else f)), PAINT, True) for f in faces)


# ---- fittings -------------------------------------------------------------------------------------
TAIL_DEPTH = .0105
# corners of the three red bars: top outer, top inner, foot inner, foot outer
BARS = (((-222.5, 70.2, 83.8), (-228.4, 64.7, 83.8), (-225.4, 66.2, 72.1), (-223., 71.9, 72.2)), ((-230.4, 60.9, 84.), (-232.4, 56.1, 84.2), (-228.3, 58.5, 72.1), (-226.4, 63.6, 72.1)),
        ((-234.5, 51.7, 84.4), (-236.5, 46.9, 84.5), (-231., 49.1, 72.2), (-229.7, 54.5, 72.1)))
# plan of the splitter edge and of the bumper's foot over it: lateral, forward
SPLITTER = ((0, 236.2), (20, 235.5), (30, 234.), (40, 232.), (50.7, 229.), (61.5, 224.), (73., 217.3), (84.3, 207.8), (92., 200.5), (97., 195.7), (99.4, 190.), (101.4, 182.), (102.1, 175.7))
STEP = ((0, 226.5), (28, 225.7), (41, 222.7), (52, 217.6), (63, 211.5), (75, 203.6), (86, 195.4), (92.5, 187.5), (97.5, 178.), (98.5, 174.))
ENDPLATE = ((-216.1, 129.5), (-228.8, 130.8), (-242.3, 130.9), (-256.2, 129.4), (-257., 128.4), (-257.4, 122.3), (-254.6, 115.4), (-252.8, 114.), (-234.3, 108.5), (-228.9, 108.2),
            (-219.4, 109.3), (-218.4, 110.4), (-216.8, 119.6))
WING = ((-256.2, 129.), (-245.4, 124.9), (-234.4, 122.4), (-223.4, 120.7), (-217.2, 119.6), (-214.6, 118.6), (-214., 117.1), (-215.2, 115.7), (-218.9, 114.9), (-225.9, 114.7),
        (-234.9, 116.), (-243.9, 119.3), (-256., 128.))
STAY = ((-146.4, 107.), (-165.5, 115.1), (-207.4, 133.9), (-211.2, 134.4), (-246.8, 133.5), (-248.4, 132.4), (-245.5, 124.5), (-234., 121.9), (-218., 119.4), (-212.6, 121.), (-207.9, 126.1),
        (-167.2, 101.4), (-160., 101.6), (-152., 103.8))
STAY_WINDOW = ((-154.6, 107.4), (-165., 111.6), (-165.2, 105.2), (-158.6, 105.6))
# carbon frame round the open rear, outer and inner edge from the wheel to the centre line
FRAME_OUT = ((-177.2, 87.4, 17.8), (-193.2, 85.4, 20.8), (-208., 83.4, 24.2), (-215., 82.4, 29.), (-219., 81.4, 37.), (-222.9, 78.2, 45.4), (-227.1, 73.4, 47.8), (-233.6, 59.4, 48.6), (-239.7, 39.6, 49.),
             (-241.4, 33.4, 46.2), (-243., 28., 44.6), (-243.9, 14.6, 44.3), (-244.2, 0., 44.3))
FRAME_IN = ((-177.6, 89.2, 14.4), (-193.6, 87.2, 17.2), (-209.4, 85., 20.6), (-219.4, 82.6, 24.), (-224.4, 79.6, 30.6), (-227.4, 75.4, 39.4), (-230.2, 71.6, 42.), (-236., 61.6, 42.8), (-242.6, 46.2, 43.2),
            (-245.4, 40.8, 40.6), (-247.4, 35.6, 38.9), (-249., 21.9, 38.7), (-249.4, 0., 38.8))
OPENS = (((60.3, 17.5), (58., 17.5), (56.3, 12.4), (54., 10.6), (56.2, 10.8), (58.9, 12.8)), ((55.1, 17.1), (52.5, 16.9), (49.1, 12.4), (46.4, 10.7), (50.4, 10.8), (53.7, 12.8)),
         ((46.9, 16.9), (43., 17.1), (39.9, 12.8), (36.8, 10.7), (43., 10.7), (45.8, 13.6)), ((36.5, 16.8), (30., 16.8), (26.2, 12.3), (22.8, 10.7), (33.5, 10.7), (35.3, 13.5)),
         ((23.1, 16.7), (13.6, 16.7), (9.1, 12.3), (6., 10.7), (18.4, 10.7), (21.6, 13.5)), ((5.4, 16.7), (-8., 16.6), (-12.6, 12.4), (-16.6, 10.9), (-.1, 10.7), (3.5, 13.4)))
POCKET = ((-62.2, 19.8), (-65.8, 20.1), (-89.6, 13.3), (-62.4, 12.9))
EXHAUST = (-54.2, 17., 5.2, 3.7)
SILL_FOOT, SILL_OUT = .098, ((-1.06, .960), (-.90, .972), (-.50, .974), (0., .968), (.50, .960), (.66, .950), (.73, .930), (.78, .895))
SILL_CREASE = ((-1.06, .264), (-.93, .263), (-.63, .249), (-.40, .234), (.12, .220), (.58, .214), (.78, .214))
TAIL_X, FRONT_X = -2.46, -1.30
STRAKES = (.324, .495)


def fittings(fit, add):
    """Lamps, ducts, aero and mirrors. add(name, material, colour, (verts, faces)) in model metres."""
    c = fit.carver
    store = add

    def add(name, material, colour, geometry):
        store(name, material, colour, geometry if name in ("headlamp_covers", "rear_lamp_covers", "mirror_glass") else solid(geometry))
    carbon = (.016, .019, .024, 1.)

    def ray(p, d, reach=3.):
        o, a = Vector((p[0], -p[2], p[1])), Vector((d[0], -d[2], d[1]))
        q, n, _, _ = c.tree.ray_cast(o, a, reach)
        if q is None:
            raise ValueError(("no skin", tuple(round(v, 3) for v in p)))
        return Vector((q.x, q.z, -q.y)), Vector((n.x, n.z, -n.y))

    def put(name, geometry, material="M_Carbon", colour=carbon):
        add(name, material, colour, geometry)

    headlamps(fit, add, ray)
    tail_lamps(fit, add, ray)
    upper_grille(fit, put, add, ray)
    lower_grille(fit, put)
    bonnet(fit, put, ray)
    gills(fit, put, ray)
    for side in (1, -1):
        flank(side, put, ray)
        sill(side, put)
        mirror(side, put, add)
        canards(side, put, ray)
        screen_louvers(side, put)
    splitter(put)
    tail(fit, put, ray)


STEEL, SOOT, BLACK = ("M_GridExhaust", (.23, .195, .159, 1.)), ("M_ExhaustSoot", (.004,)*3+(1.,)), ("M_ExhaustRecess", (.006, .007, .008, 1.))
LIGHT, MIRROR, LENS = ("M_GridHeadlight", (.74, .88, 1., 1.)), ("M_GridReflector", (.30, .32, .36, 1.)), ("M_GridLens", (.018, .022, .031, 1.))
VANE = ("M_GridVane", (.085, .092, .098, 1.))


def lens(add, q, axis, scale=1., cells=False):
    """Round lamp: bowl, bright core; or a cluster of small round cores."""
    u = axis.cross(Vector((0, 1, 0))).normalized()
    v = axis.cross(u)

    def disc(r, d, at=(0., 0.), count=20):
        o = q+u*at[0]+v*at[1]
        return [o+axis*d+(u*math.cos(math.tau*i/count)+v*math.sin(math.tau*i/count))*r*scale for i in range(count)]
    add("headlamp_reflectors", *MIRROR, strip([disc(.0215, -.022), disc(.0205, -.001), disc(.0185, 0.), disc(.0160, -.012), disc(.0030, -.018)], closed=True))
    spots = [(0., 0.)] if not cells else [(a*scale, b*scale) for a, b in ((-.0095, .0075), (.0095, .0075), (-.0118, -.0072), (0., -.0072), (.0118, -.0072))]
    size = .0105 if not cells else .0052
    for at in spots:
        verts, faces = strip([disc(size, -.010, at), disc(.9*size, -.0045, at), disc(.5*size, -.002, at)], closed=True)
        add("headlamp_elements", *LIGHT, (verts, faces+[tuple(range(40, 60))]))


def upper_grille(fit, put, add, ray):
    """Dark centre between two carbon pods, each with a square duct and a round lamp; small lamp under them."""
    ring = max((r for r, _ in fit.band_rim), key=len)[::3]
    mid = Vector((0, .54, 0))
    lead, first = ([p+Vector((dx, (p.y-mid.y)*k, p.z*.3*k)) for p in ring] for dx, k in ((.006, -.010), (.001, .010)))
    last = [Vector((max(1.80, p.x-.17), mid.y+(p.y-mid.y)*.90, p.z*.985)) for p in ring]
    put("main_grille_walls", strip([lead, first, last], closed=True), *WALLS)
    # closed behind the pods, cooler in the middle
    rows = [[Vector((1.947, .506+.072*j/4., z)) for z in [-.225+.45*i/10. for i in range(11)]] for j in range(5)]
    put("main_grille_walls", strip([[Vector((1.936, y, z)) for z in (-.61, -.24, 0., .24, .61)] for y in (.440, .625)]), *WALLS)
    put("main_grille_core", strip(rows), *CORE)
    for k in range(4):
        y = .512+.020*k
        put("main_grille_fins", ([Vector((1.951, y+h, z)) for h in (-.0014, .0014) for z in (-.215, .215)], [(0, 1, 3, 2)]), *FINS)
    put("grille_vanes", strip([[Vector((x, y, z)) for z in [-.212+.424*i/8. for i in range(9)]] for x, y in ((2.03, .552), (2.12, .545), (2.12, .541), (2.03, .548))]), *VANE)

    def skin(y, z, side, depth):
        p, _ = ray((2.9, .01*z, -side*.01*y), (-1, 0, 0))
        return p-Vector((depth, 0, 0))

    def face(side, depth):
        return lambda a, b, q: skin(a, b, side, depth-q)
    hole = [(24.6, 53.7), (23.6, 54.4), (23.7, 57.8), (24.6, 58.5), (34., 58.6), (34.9, 57.9), (34.4, 54.6), (33.6, 53.8)]
    lamp = (44.1, 54.5)
    fog = [(lamp[0]+4.7*math.copysign(abs(math.cos(a))**.75, math.cos(a)), lamp[1]+3.7*math.copysign(abs(math.sin(a))**.75, math.sin(a))) for a in [math.tau*i/24 for i in range(24)]]
    for side in (1, -1):
        put("headlamp_housings_bezels", plate([(20.6, 59.9), (21.2, 55.), (21.6, 50.4), (30., 50.2), (37.6, 50.), (37.6, 54.5), (37.6, 59.9), (30., 59.9)], -.004, 0., face(side, .014), hole))
        put("headlamp_housings_bezels", plate([(37.6, 59.9), (37.6, 54.5), (37.6, 50.), (39.6, 48.8), (45.5, 48.6), (50.6, 49.6), (52.4, 51.4), (50.4, 55.6), (48.6, 59.6), (43., 59.9)], -.004, 0., face(side, .014), fog))
        # outer frame of the pod, flush with the paint
        put("headlamp_housings_bezels", plate([(49.6, 59.6), (53.4, 59.7), (56.2, 53.8), (52.4, 49.), (48.8, 46.4), (49.8, 48.6), (53.4, 51.6)], -.004, 0., face(side, .004)))
        # inner cheek
        rows = [[skin(y, z, side, d) for z, y in ((59.4, 20.6), (55., 21.2), (50.3, 21.6))] for d in (.012, .16)]
        put("main_grille_walls", strip(rows), *WALLS)
        # square duct
        rows = [[skin(a, b, side, d) for a, b in hole] for d in (.012, .10)]
        verts, faces = strip(rows, closed=True)
        put("headlamp_housings", (verts, faces+[tuple(range(8, 16))]), *LENS)
        rows = [[skin(a, b, side, d) for a, b in fog] for d in (.012, .055)]
        verts, faces = strip(rows, closed=True)
        put("headlamp_housings", (verts, faces+[tuple(range(24, 48))]), *LENS)
        axis = Vector((.96, 0, -side*.28)).normalized()
        lens(add, skin(*lamp, side, .030), axis, 1.55, cells=True)
        # tray and small lamp under the pod
        tray = [[skin(y, z, side, d) for y in (34.5, 37.5, 42., 47., 51.)] for z, d in ((50.2, .055), (47.2, .035), (46.2, .012), (45.1, .006))]
        put("headlamp_housings_bezels", strip(tray))
        lens(add, skin(43.4, 48.6, side, .028), axis, .62)
        put("headlamp_housings_bezels", plate([(19., 48.5), (33., 48.4), (36.4, 45.9), (49., 45.9), (52.6, 48.8), (52., 49.4), (48.4, 46.9), (37., 46.9), (33.6, 49.2), (19., 49.3)], -.004, 0., face(side, .006)))


def lower_grille(fit, put):
    """Wide mesh under the bumper beam: centre cell between two uprights, outer cells ahead of the brakes."""
    ring = max((r for r, _ in fit.mouth_rim), key=len)[::3]
    mid = Vector((0, .24, 0))
    back = 2.085
    lead, first = ([p+Vector((dx, (p.y-mid.y)*k, p.z*.5*k)) for p in ring] for dx, k in ((.008, -.012), (.001, .012)))
    last = [Vector((back, mid.y+(p.y-mid.y)*.97, p.z*.97)) for p in ring]
    put("mesa_lower_grille_walls", strip([lead, first, [a.lerp(b, .5) for a, b in zip(first, last)], last], closed=True), *WALLS)
    loop = [(p.z, p.y) for p in last]

    def cross(q, axis):
        hits = [a[1-axis]+(q-a[axis])*(b[1-axis]-a[1-axis])/(b[axis]-a[axis]) for a, b in zip(loop, loop[1:]+loop[:1]) if (a[axis] > q) != (b[axis] > q)]
        return (min(hits), max(hits)) if hits else None
    half = max(z for z, _ in loop)-.004

    def panel(name, lo, hi):
        rows = [[], []]
        for k in range(29):
            z = lo+(hi-lo)*k/28.
            low, top = cross(z, 0)
            rows[0].append(Vector((back+.002, low, z)))
            rows[1].append(Vector((back+.002, top, z)))
        put(name+"_core", strip(rows), *CORE)
    panel("mesa_lower_grille", -.325, .325)
    for side in (-1, 1):
        panel("front_brake_duct", side*.325, side*half)

    def wires(name, y, lo, hi):
        put(name+"_fins", ([Vector((back+.006, y+h, q)) for h in (-.0016, .0016) for q in (lo, hi)], [(0, 1, 3, 2)]), *FINS)
    for k in range(13):
        y = .158+.0142*k
        span = cross(y, 1)
        if not span:
            continue
        wires("mesa_lower_grille", y, max(span[0], -.325), min(span[1], .325))
        if span[1] > .345:
            wires("front_brake_duct", y, span[0], -.325)
            wires("front_brake_duct", y, .325, span[1])
    for side in (-1, 1):
        low, top = cross(side*.33, 0)
        carrier = [(back-.002, low-.004), (2.18, low-.006), (2.243, .134), (2.215, .200), (2.215, .310), (2.236, .347), (2.18, top+.006), (back-.002, top+.004)]
        put("front_brake_duct_walls", plate(carrier, side*.33-.005, side*.33+.005, lambda a, b, q: Vector((a, b, q))), *WALLS)
        lo, hi = cross(.176, 1)
        put("front_brake_duct_louvers", plate([(2.088, .172), (2.165, .180), (2.165, .183), (2.088, .175)], side*.333, side*(max(abs(lo), hi)+.003), lambda a, b, q: Vector((a, b, q))), *BLADES)
    for y in (.205, .262):
        lo, hi = cross(y, 1)
        put("mesa_lower_grille_louvers", plate([(2.088, y-.003), (2.13, y), (2.13, y+.003), (2.088, y)], lo-.004, hi+.004, lambda a, b, q: Vector((a, b, q))), *BLADES)


def bonnet(fit, put, ray):
    """Cooler behind the front edge of each bonnet exit, with the EVO's cross blades over it."""
    for side, piece, rim in fit.exits:
        def at(x, y, rise):
            p, _ = ray((.01*x, 1.6, -side*.01*y), (0, -1, 0))
            return Vector((p.x, p.y-fit.ramp(p)+rise, p.z))

        def span(x):
            return 28.6, lookup(((158., 61.6), (164., 60.), (172.1, 56.2), (178.9, 50.6), (182.7, 45.), (185.4, 33.)), x)
        rows = []
        for i in range(6):
            x = 174.+9.4*i/5.
            a, b = span(x)
            rows.append([at(x, a+(b-a)*j/10., .006) for j in range(11)])
        put("bonnet_extractors_core", strip(rows), *CORE)
        loop = rows[0]+[r[-1] for r in rows[1:]]+rows[-1][-2::-1]+[r[0] for r in rows[-2:0:-1]]
        middle = sum(loop, Vector())/len(loop)
        put("bonnet_extractors_walls", strip([[p+(p-middle)*k+up_by(h) for p in loop] for k, h in ((.02, -.004), (.02, .010), (-.02, .010), (-.02, .001))], closed=True), *WALLS)
        for k in range(7):
            x = 162.6+3.2*k
            a, b = span(x)
            line = [(a-.2+(b-a+1.2)*j/10.) for j in range(11)]
            deep = 100.*fit.ramp(Vector((.01*x, 0, 0)))
            low, high = [at(x+1.6, y, .01*(.12*deep)) for y in line], [at(x-.9, y, .01*(.46*deep)) for y in line]
            verts, faces = strip([low, high, [p-up_by(.0025) for p in high], [p-up_by(.0025) for p in low]], closed=True)
            put("bonnet_extractors_louvers", (verts, faces), *WALLS)


def gills(fit, put, ray):
    """Slot in the crown of each front wing."""
    for side, piece, rim in fit.gills:
        middle = sum(rim, Vector())/len(rim)
        n = piece.frame.n
        put("fender_vents_walls", strip([[p+n*.004+(p-middle)*.02 for p in rim], [p-n*.018 for p in rim]], closed=True), *WALLS)
        a, b = [car(p) for p in GILL[0:4]], [car(p) for p in GILL[7:3:-1]]
        rows = []
        for p, q in zip(a, b):
            line = [p.lerp(q, t) for t in (.14, .5, .86)]
            rows.append([Vector((v.x, v.y-.015, v.z*side)) for v in line])
        rows = [[p.lerp(q, t) for p, q in zip(rows[i], rows[i+1])] for i in range(3) for t in (.12, .5, .88)]
        put("fender_vents_core", strip(rows), *CORE)
        for t, d in ((.34, .007), (.68, .007)):
            rows = []
            for p, q in zip(a, b):
                line = p.lerp(q, t)
                rows.append([Vector((line.x+dx, line.y, line.z*side))-n*dd for dx, dd in ((.004, d-.004), (-.006, d+.010), (-.004, d+.010), (.006, d-.004))])
            verts, faces = strip(rows, closed=True)
            put("fender_vents_louvers", (verts, faces), *BLADES)


def headlamps(fit, add, ray):
    clear = ("M_LampCoverClear", (.33, .43, .54, .09))
    carbon = ("M_Carbon", (.016, .019, .024, 1.))
    for side, piece, rim in fit.lamps:
        n = piece.frame.n
        rim = rim[::2]
        middle = sum(rim, Vector())/len(rim)
        add("headlamp_covers", *clear, piece.moved(lambda p, q: p-n*.0012))

        def ring(scale, depth):
            return [middle+(p-middle)*scale-n*depth for p in rim]
        add("headlamp_housings_bezels", *carbon, strip([ring(1.03, -.004), ring(1., -.001), ring(.975, .003), ring(.95, .012)], closed=True))
        verts, faces = strip([ring(.985, -.002), ring(.965, .024), ring(.93, .044), ring(.82, .050), ring(.45, .054), ring(.08, .054)], closed=True)
        add("headlamp_housings", *LENS, (verts, faces+[tuple(range(len(verts)-len(rim), len(verts)))]))

        def seat(p, depth):
            q = car(p)
            return ray(Vector((q.x, q.y, q.z*side))+n*.12, -n, .3)[0]-n*depth
        axis = (Vector((.90, 0, -side*.43))*.8+n*.2).normalized()
        for p, size in (((206.4, 63.4, 57.6), 1.15), ((198.8, 70.6, 58.2), 1.15), ((190.6, 78., 58.9), 1.10)):
            lens(add, seat(p, .030), axis, size)
        # lit edge along the foot and up the outer end
        path = [ray(Vector((p.x, p.y, p.z*side))+n*.12, -n, .3)[0]-n*.016 for p in bez(((207.8, 60.6, 54.9), (197.6, 71.4, 55.6), (188.6, 78.8, 56.1), (185., 83.8, 57.2), (184.4, 85.4, 59.2), (183.2, 86., 61.4)), 22)]
        add("headlamp_elements", *LIGHT, tube(path, .0028, 8))
        add("headlamp_reflectors", *MIRROR, tube([p-n*.010 for p in path], .0050, 8))


def tail_lamps(fit, add, ray):
    """Three red bars in a dark lens."""
    for side, piece, rim in fit.tails:
        cover = piece.moved(lambda p, q: p-q*.0010)
        add("rear_lamp_covers", "M_LampCoverRed", (.18, .009, .014, .20), cover)
        tree = fit.carver
        normals = piece.normals()
        ids = max((q for q, _ in piece.chains), key=len)[::3]
        inward = []
        for i, k in enumerate(ids):
            step = tree.at(ids[(i+1) % len(ids)])-tree.at(ids[i-1])
            inward.append(normals[k].cross(step).normalized())

        def edge(inset, drop):
            return [tree.at(k)+v*inset-normals[k]*drop for k, v in zip(ids, inward)]
        add("rear_lamp_housings_bezels", "M_Carbon", (.016, .019, .024, 1.),
            strip([edge(-.004, .0060), edge(-.001, .0030), edge(.0015, .0012), edge(.0035, .0030), edge(.0040, .0092)], closed=True))
        view = piece.frame.n

        def on(p, lift):
            """The skin straight behind a point, moved out by lift."""
            q = Vector((p.x, p.y, p.z*side))
            hit, m = ray(q+view*.12, -view, .3)
            return hit+view*lift
        for t in (.025, .975):  # beyond both ends of the lit part
            line = [car(b[i]).lerp(car(b[3-i]), t) for b in BARS for i in (0, 1)]
            line = [line[0]*1.5-line[1]*.5]+line+[line[-1]*1.5-line[-2]*.5]  # into the lamp's rim at both ends
            line = [a.lerp(b, k/6.) for a, b in zip(line, line[1:]) for k in range(6)]+line[-1:]  # follows the curved floor
            out = .003 if sum(p.y for p in line) > sum(car(b[i]).lerp(car(b[3-i]), .5).y for b in BARS for i in (0, 1))/6.*len(line) else -.003
            rows = [[on(p+up_by(h), lift) for p in line] for h, lift in ((-out, -.0108), (out, -.0108), (out, -.0045))]  # the outer edge folds up through the pocket wall
            add("rear_lamp_housings_bezels", "M_Carbon", (.016, .019, .024, 1.), strip(rows))
        for bar in BARS:
            a, b, c, d = (car(p) for p in bar)
            for name, paint, grow, lifts in (("rear_lamp_housings", ("M_GridRedLens", (.047, .006, .009, 1.)), 0., (-.0112, -.0100)), ("rear_lamps", ("M_GridTaillight", (.61, .015, .029, 1.)), .38, (-.0080, -.0072))):
                rows = []
                for j in range(17):
                    t = j/16. if not grow else .08+.84*j/16.
                    p, q = a.lerp(d, t), b.lerp(c, t)
                    p, q = p.lerp(q, .5*grow), q.lerp(p, .5*grow)
                    rows.append([on(p, lifts[0])]+[on(p.lerp(q, u), lifts[1]) for u in (0., .25, .5, .75, 1.)]+[on(q, lifts[0])])
                add(name, *paint, strip(rows))


# carbon strip lying on the rear screen's edge: across it from outside in, front to back
STRIP = (((-96.5, 119.6, 56.1), (-96.8, 120.9, 52.7), (-97.0, 121.8, 49.2), (-99.0, 121.7, 45.8)),
          ((-102.9, 118.1, 56.0), (-104.6, 118.6, 52.5), (-106.4, 118.6, 48.8), (-108.1, 118.4, 45.2)),
          ((-112.8, 115.5, 55.9), (-114.2, 116.0, 52.1), (-115.8, 116.1, 48.3), (-117.2, 115.9, 44.6)),
          ((-122.6, 113.0, 55.7), (-123.9, 113.7, 51.8), (-125.1, 113.9, 47.8), (-126.4, 113.7, 44.0)),
          ((-132.5, 110.4, 55.5), (-133.5, 111.3, 51.5), (-134.5, 111.5, 47.4), (-135.5, 111.2, 43.4)),
          ((-142.4, 107.3, 55.0), (-143.1, 108.1, 51.0), (-143.9, 108.4, 46.8), (-144.6, 108.2, 42.8)),
          ((-152.2, 104.0, 54.6), (-152.7, 104.9, 50.5), (-153.3, 105.2, 46.4), (-153.8, 105.2, 42.3)),
          ((-162.1, 100.3, 54.2), (-162.4, 101.2, 50.1), (-162.6, 101.6, 45.9), (-162.9, 101.8, 41.9)),
          ((-172.0, 94.8, 53.8), (-172.0, 95.7, 49.7), (-172.0, 96.2, 45.6), (-172.0, 96.2, 41.5)))


def screen_louvers(side, put):
    """Carbon strip beside the rear screen with its row of louvres."""
    at = [[Vector((.01*x, .01*y+.0035, .01*z*side)) for x, y, z in row] for row in STRIP]
    put("side_duct_walls", strip([[p+up_by(-.012) for p in at[0]]]+at+[[p+Vector((-.03, -.035, 0)) for p in at[-1]]]), "M_GT3DuctReturn", (.018, .021, .025, 1.))

    def on(t, u):
        t, u = t*(len(at)-1), u*3.
        i, j = min(int(t), len(at)-2), min(int(u), 2)
        a, b = (at[k][j].lerp(at[k][j+1], u-j) for k in (i, i+1))
        return a.lerp(b, t-i)
    for k in range(7):
        t0, t1 = .20+.052*k, .20+.052*(k+.62)
        quad = [on(t0, .18), on(t1, .18), on(t1+.012, .80), on(t0+.012, .80)]
        put("side_duct_core", ([p+up_by(.0012) for p in quad], [(0, 1, 2, 3)]), *CORE)
        put("side_duct_louvers", ([quad[0]+up_by(-.002), quad[3]+up_by(-.002), quad[3]+Vector((-.014, .009, 0)), quad[0]+Vector((-.014, .009, 0))], [(0, 1, 2, 3)]), *BLADES)


def flank(side, put, ray):
    """Set into the side: slot blades, marker lamps, latch."""
    def skin(x, z):
        return ray((.01*x, .01*z, side*1.5), (0, 0, -side))

    # guide blades deep in the two slots and in the intake behind the door
    for x, z in ((72.6, 50.), (73.6, 56.), (75.4, 64.), (75.6, 71.)):
        p = skin(x, z)[0]
        put("side_duct_louvers", plate([(p.x-.050, p.y), (p.x+.022, p.y), (p.x+.022, p.y+.003), (p.x-.050, p.y+.003)], p.z-side*.070, p.z-side*.040, lambda a, b, q: Vector((a, b, q))), *BLADES)
    for x, z in ((-79.4, 55.), (-84.6, 60.), (-87.6, 65.), (-88.6, 70.)):
        p = skin(x, z)[0]
        put("side_duct_louvers", plate([(p.x-.040, p.y), (p.x+.052, p.y), (p.x+.052, p.y+.003), (p.x-.040, p.y+.003)], p.z-side*.088, p.z-side*.060, lambda a, b, q: Vector((a, b, q))), *BLADES)
    for line, depth in ((SLOT2[2:6], .061), (INTAKE[3:7], .079)):
        rows = [[], []]
        for x, _, z in line:
            p = skin(x+(-1.5 if x > 0 else 1.6), z)[0]
            for row, dx in zip(rows, (0., -.022 if x > 0 else .020)):
                row.append(p+Vector((dx, 0, -side*(depth-.002))))
        put("side_duct_core", strip(rows), *CORE)
        put("side_duct_walls", strip([[p+Vector((0, 0, side*.030)) for p in rows[0]], [p-Vector((0, 0, side*.004)) for p in rows[0]]]), *WALLS)

    # marker lamps ahead of the front and behind the rear wheel
    for (x0, z0), (x1, z1), wide in (((166.9, 66.6), (170.4, 57.4), 1.6), ((-186.6, 69.8), (-190.8, 60.6), 1.6)):
        rows = []
        for w, lift in ((-1., -.003), (-.92, .0065), (0., .0085), (.92, .0065), (1., -.003)):
            row = []
            for k in range(9):
                t = k/8.
                p, n = skin(x0+(x1-x0)*t+wide*w*min(1., .55+4.*t*(1.-t)), z0+(z1-z0)*t)
                row.append(p+n*lift)
            rows.append(row)
        put("headlamp_housings_bezels", strip(rows))
    # flush latch near the back of the door
    cx, cz, a, b = -53., 72.4, 12., 2.7
    rows = []
    for scale, rise in ((1.02, -.004), (1., .0008), (.94, .0026), (.6, .0036), (.2, .004)):
        row = []
        for i in range(28):
            t = math.tau*i/28
            x = a*scale*math.cos(t)
            p, n = skin(cx+x, cz+b*scale*math.sin(t)+.05*x)
            row.append(p+n*rise)
        rows.append(row)
    verts, faces = strip(rows, closed=True)
    put("door_handles", (verts, faces+[tuple(range(112, 140))]))
    # dark joint between door and sill board
    rows = []
    for i in range(30):
        x = 57.-110.*i/29.
        z = lookup(sorted(SILL_EDGE), x)
        rows.append([skin(x, z+h)[0]+skin(x, z+h)[1]*d for h, d in ((-.15, -.004), (-.05, .0008), (.10, .0008), (.17, -.004))])
    put("door_shutlines", strip(rows), "M_GridDuct", (.033, .039, .045, 1.))


def sill(side, put):
    """Carbon box under the door: ledge, slanted openings, side exhaust with its trailing pocket."""
    def out(x):
        return lookup(SILL_OUT, x)

    def crease(x):
        return lookup(SILL_CREASE, x)

    def wall(depth=0.):
        """(forward, height) on the outer face; it leans in slightly under the crease."""
        return lambda a, b, q: Vector((a, b, -side*(out(a)-.06*(.21-b)-depth-q)))

    def loop(points):
        return [(p.x, p.y) for p in spline([Vector((.01*x, .01*z, 0)) for x, z in points], step=.012, fillet=.004)]
    cx, cz, ra, rb = (.01*v for v in EXHAUST)

    def ring(k, n=32, dx=0.):
        return [(cx+dx+ra*k*math.cos(math.tau*i/n), cz+rb*k*math.sin(math.tau*i/n)) for i in range(n)]
    # panels between slanted joints, each with one window
    joints = [(.765, .765)]+[(.01*a, .01*b) for a, b in ((56.7, 52.4), (49.8, 45.), (39.9, 35.4), (26.6, 21.2), (9.6, 4.8))]+[(-.20, -.20), (-.608, -.608), (-1.005, -1.053)]
    windows = [loop(p) for p in OPENS]+[ring(1.06), loop(POCKET)]
    for (t0, f0), (t1, f1), window in zip(joints, joints[1:], windows):
        n = 8
        top = [(t0+(t1-t0)*i/n, crease(t0+(t1-t0)*i/n)) for i in range(n+1)]
        foot = [(f1+(f0-f1)*i/n, SILL_FOOT) for i in range(n+1)]
        put("rocker_blades", plate(top+foot, 0., .006, wall(), window))
    # ledge from the door to the crease, and the board under it
    xs = [.765-1.77*i/40. for i in range(41)]

    def inner(x):
        return .862 if x > -.55 else .862+.10*ease((-.55-x)/.42)
    put("rocker_blades", strip([[Vector((x, crease(x)+.022-.018*ease((-.45-x)/.2), -side*inner(x))) for x in xs], [Vector((x, crease(x)+.007, -side*(out(x)-.022))) for x in xs],
                                [Vector((x, crease(x)+.002, -side*(out(x)-.012))) for x in xs], [Vector((x, crease(x)-.004, -side*(out(x)-.0105))) for x in xs]]))
    ends = [.765-1.818*i/40. for i in range(41)]
    put("rocker_blades", strip([[Vector((x, SILL_FOOT+.003, -side*(out(x)-.020))) for x in ends], [Vector((x, SILL_FOOT-.004, -side*(out(x)-.008))) for x in ends], [Vector((x, SILL_FOOT-.010, -side*(out(x)-.020))) for x in ends],
                                [Vector((x, SILL_FOOT-.012, -side*.80)) for x in ends]]))
    # dark duct behind the openings, with the turning vanes seen through them
    back = [.755-.96*i/12. for i in range(13)]
    put("exhaust_recess_trim", strip([[Vector((x, y, -side*(out(x)-.055))) for x in back] for y in (.092, .20)]), *BLACK)
    put("side_duct_walls", strip([[Vector((x, .20, -side*(out(x)-d))) for x in back] for d in (.056, .008)]), *WALLS)
    for a, _ in joints[1:6]:
        put("side_duct_louvers", plate([(a+.012, .203), (a+.016, .203), (a-.030, .102), (a-.034, .102)], 0., .040, wall(.008)), *BLADES)
    # exhaust
    face = wall()

    def hoop(k, d):
        return [face(a, b, 0.)+Vector((0, 0, side*d)) for a, b in ring(k)]
    put("exhaust_surrounds", strip([hoop(.90, .050), hoop(.90, .010), hoop(.885, .0065), hoop(.86, .0055), hoop(.835, .0065), hoop(.82, .012), hoop(.81, .028)], closed=True), *STEEL)
    verts, faces = strip([hoop(.81, .028), hoop(.79, .042), hoop(.72, .047)], closed=True)
    put("exhaust_outlets", (verts, faces+[tuple(range(64, 96))]), *SOOT)
    put("exhaust_recess_trim", strip([hoop(1.07, .003), hoop(1.05, .040), hoop(.88, .048)], closed=True), *BLACK)
    # pocket behind it: walls run in and meet a sloping floor
    edge = loop(POCKET)
    rows = [[face(a, b, 0.)+Vector((0, 0, side*.003)) for a, b in edge], [face(a, b, 0.)+Vector((0, 0, side*(.006+.042*ease((a+.90)/.26)))) for a, b in edge]]
    verts, faces = strip(rows, closed=True)
    put("exhaust_recess_trim", (verts, faces+[tuple(range(len(edge), 2*len(edge)))]), *BLACK)


def mirror(side, put, add):
    def at(x, y, z):
        return Vector((.01*x, .01*z, -side*.01*y))
    n = 26
    # station: forward, inner and outer edge, top and underside
    pod = ((31.4, 82.6, 92.6, 94.4, 88.6), (30., 81., 95., 95.3, 88.), (27., 80.2, 96., 95.8, 87.6), (23., 79.8, 96.4, 95.9, 87.3), (19.6, 79.7, 96.5, 95.7, 87.2), (17.6, 79.9, 96.5, 95.4, 87.2),
           (17., 80.3, 96.1, 95., 87.6), (18., 80.7, 95.7, 94.6, 88.))

    def section(x, a, b, top, low, k=1.):
        row, y0, w = [], .5*(a+b), .5*(b-a)
        for i in range(n):
            q = math.tau*i/n
            co, si = (math.copysign(abs(v)**e, v) for v, e in ((math.cos(q), .42), (math.sin(q), .42)))
            out = .5-.5*co
            high = top-3.2*max(0., out-.55)**1.4*2.2
            mid = .5*(high+low)
            row.append(at(x, y0+w*k*co, mid+(high-mid)*k*si))
        return row
    verts, faces = strip([section(*p) for p in pod], closed=True)
    add("mirror_caps", "M_Body", (.56, .025, .045, 1.), (verts, faces+[tuple(range(n))]))
    add("mirror_glass", "M_GridMirror", (.19, .23, .26, 1.), (section(17.9, 80.7, 95.7, 94.6, 88., 1.01), [tuple(range(n))]))
    rows = []
    for x0, x1, y0, y1, z in ((30.6, 48.4, 80., 86.4, 79.8), (30.8, 47.6, 80.4, 86.8, 82.4), (26., 38.6, 82.6, 90., 84.6), (20.4, 31.4, 86.6, 94., 86.6), (19.4, 29.8, 87.2, 95., 88.2)):
        row = []
        for i in range(20):
            a = math.tau*i/20
            co, si = (math.copysign(abs(q)**.7, q) for q in (math.cos(a), math.sin(a)))
            row.append(at(.5*(x0+x1)+.5*(x1-x0)*co, .5*(y0+y1)+.5*(y1-y0)*si, z))
        rows.append(row)
    verts, faces = strip(rows, closed=True)
    put("mirror_stems", (verts, faces+[tuple(range(20)), tuple(range(80, 100))]))


def canards(side, put, ray):
    """Two blades on each front corner (EVO): outer edges from two photographs, roots on the skin."""
    decks = (((213.6, 71.6, 33.2), (204., 80.6, 34.2), (193.4, 89.6, 36.8), (184., 95.8, 40.2), (173.9, 99.6, 44.5)),
             ((219.2, 64.9, 18.3), (209.6, 77.6, 19.2), (198.6, 88.8, 21.2), (187.3, 96.6, 23.9), (177., 101.2, 29.4)))
    for edge in decks:
        rows = []
        for k, p in enumerate(bez(edge, 17)):
            t = k/16.
            inward = Vector((-.72-.1*t, 0, .69+.05*t)).normalized()
            q = Vector((p.x, p.y+.004, -p.z))+Vector((0, 0, 0))
            q = Vector((p.x, p.y, p.z*side))
            d = Vector((-(1.-t)*.75-.12, 0, side*(.55+.45*t))).normalized()
            hit = fit_ray(ray, q, d)
            root = hit+d*.010 if hit is not None else q+d*.09
            rows.append([root.lerp(q, u) for u in (0., .35, .7, 1.)])
        verts, faces = strip(rows)
        normal = Vector((-.20, .95, 0))
        m, w = len(verts), 4
        verts += [v-normal*.0042 for v in verts]
        faces += [tuple(i+m for i in reversed(f)) for f in faces]
        for line in ([i*w for i in range(17)], [i*w+w-1 for i in range(17)], list(range(w)), list(range(16*w, 17*w))):
            faces += [(i, j, j+m, i+m) for i, j in zip(line, line[1:])]
        put("front_canards", (verts, faces))


def fit_ray(ray, p, d, reach=.16):
    try:
        return ray(p, d, reach)[0]
    except ValueError:
        return None


def splitter(put):
    def board(rows, count, levels, back):
        """levels: (inset along the car, height) round the edge; closed towards the back."""
        line = plan(rows, count)
        out = []
        for i, p in enumerate(line):
            t = (line[min(i+1, count-1)]-line[max(i-1, 0)]).normalized()
            n = Vector((0, 1, 0)).cross(t)
            n = n if n.x*2.+n.z*p.z >= 0 else -n
            w = ease((abs(p.z)-.20)/.65)
            out.append([Vector((back if d is None else max(back, p.x-n.x*d), h(w), p.z-n.z*(0. if d is None else d))) for d, h in levels])
        verts, faces = strip(out, closed=True)
        m = len(levels)
        put("front_splitter", (verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]))
    board(SPLITTER, 85, ((None, lambda w: .060), (None, lambda w: .090), (.040, lambda w: .108-.036*w), (.006, lambda w: .108-.038*w), (.001, lambda w: .1065-.038*w),
                         (0., lambda w: .104-.038*w), (0., lambda w: .091-.040*w), (.003, lambda w: .087-.038*w), (.05, lambda w: .080-.030*w)), 1.757)
    # box that carries the blade on the floor behind the grille
    put("front_splitter", plate([(1.90, .049), (2.14, .049), (2.14, .135), (1.90, .165)], -.52, .52, lambda a, b, q: Vector((a, b, q))))
    board(STEP, 61, ((None, lambda w: .080), (None, lambda w: .152), (.020, lambda w: .150), (.004, lambda w: .138-.010*w), (0., lambda w: .130-.010*w), (.001, lambda w: .085-.02*w)), 1.742)


def bow(z):
    """The diffuser's back edge is nearly straight; its corners stand slightly further forward."""
    return .035*ease((abs(z)-.30)/.40)


def tail(fit, put, ray):
    channel, board = ("M_RearChannel", (.021, .028, .034, 1.)), ("M_RearCarbonSill", (.039, .046, .052, 1.))

    def both(rows, name, paint, closed=True):
        for side in (-1, 1):
            verts, faces = strip([[Vector((p.x, p.y, p.z*side)) for p in row] for row in rows], closed=closed)
            m = len(rows[0])
            put(name, (verts, faces+([tuple(range(m)), tuple(range(len(verts)-m, len(verts)))] if closed else [])), *paint)
    # frame: from the wheel along the foot of the flank, round the corner, across under the plate
    a, b = bez(FRAME_OUT, 56), bez(FRAME_IN, 56)
    rows = []
    for k, (p, q) in enumerate(zip(a, b)):
        turn = ease((k-14.)/14.)
        inward = Vector((.030*turn, 0, .018*(1.-turn)))       # car() puts the left side at negative z
        lift = Vector((-.004*turn, 0, -.004*(1.-turn)))
        rows.append([p+inward, p+lift*.2, p.lerp(q, .30)+lift*1.6, p.lerp(q, .72)+lift*2., q+lift, q+Vector((.004*turn, .004, 0)), q+inward*1.2+Vector((0, .008, 0))])
    full = rows+[[Vector((p.x, p.y, -p.z)) for p in row] for row in rows[-2::-1]]
    verts, faces = strip(full, closed=True)
    put("rear_valence", (verts, faces+[tuple(range(7)), tuple(range(len(verts)-7, len(verts)))]), *channel)
    # bay above the diffuser: roof, side cheeks and back wall
    deep = -1.80
    lid = [q+Vector((.035, .010, 0)) for q in b if q.x < -2.23]
    both([lid, [Vector((deep, min(.50, p.y+.05), p.z*.98)) for p in lid]], "rear_valence", channel, False)
    cheek = [q+Vector((0, .006, .012)) for q in b if q.x >= -2.26]
    both([cheek, [Vector((min(p.x+.02, deep) if p.x < deep else p.x, p.y+.02, -.735)) for p in cheek]], "rear_valence", channel, False)
    both([[Vector((deep, h, -z)) for z in (0., .3, .6, .74)] for h in (.10, .28, .50)], "rear_valence_back", channel, False)
    # links between bumper and diffuser
    both([[Vector((-2.36+.010*math.cos(math.tau*i/10.), y, -.516+.010*math.sin(math.tau*i/10.))) for i in range(10)] for y in (.318, .355, .440)], "rear_diffuser_fins", board)

    # underside: roof rising to a level edge, rounded outer corners, thin side plates
    def roof(q):
        return FRONT_X+(TAIL_X-FRONT_X)*q, .070+.240*ease(.04+.96*q)**.95
    profile = ((0., .310), (.20, .310), (.40, .310), (.520, .309), (.556, .303), (.578, .288), (.590, .262), (.602, .200), (.612, .128))
    rows = []
    for k in range(15):
        x, h = roof(k/14.)
        rows.append([Vector((x+bow(z)*(k/14.)**2, .070+(y-.070)*(h-.070)/.240, -z*(.80+.20*k/14.))) for z, y in profile])
    skin = [[Vector((p.x-(.0012 if k == 14 else 0.), p.y+.016*min(1., (p.y-.10)/.12), p.z-(.012 if j > 4 else .006*(j > 3)))) for j, p in enumerate(row)] for k, row in enumerate(rows) if k > 5]
    # level roof first, rounded corners and side walls after it
    both([r[:5] for r in rows], "rear_diffuser", channel, False)
    both([r[:5] for r in skin], "rear_diffuser", channel, False)
    both([r[4:] for r in rows], "rear_diffuser_fins", board, False)
    both([r[4:] for r in skin], "rear_diffuser_fins", board, False)
    both([rows[-1], skin[-1]], "rear_diffuser_fins", board, False)
    for side in (-1, 1):
        for z in STRAKES:
            line = [(roof(q/10.)[0], roof(q/10.)[1]+.002) for q in range(4, 11)]
            put("rear_diffuser_fins", plate([(line[0][0], .066)]+line+[(TAIL_X+.004, .114), (-2.20, .092)], side*z-.0025, side*z+.0025, lambda p, q, r: Vector((p, q, r))), *board)
        put("rear_diffuser_fins", plate([(-1.76, .56), (-1.76, .735), (-2.44, .742), (-2.445, .604)], .1135, .1175, lambda p, q, r: Vector((p, r, side*q))), *board)
        corner(side, put)
    rear_details(put, ray)


def corner(side, put):
    """Rear corner behind the wheel: liner and mesh seen between frame and diffuser."""
    def at(x, y, z):
        return Vector((.01*x, .01*z, -side*.01*y))
    deep = -181.
    outer = [(-181.6, 86.6, 19.), (-193., 84.8, 21.), (-208., 82.6, 24.4), (-216., 81.2, 29.4), (-220.6, 79.6, 36.4), (-224.4, 76., 41.4), (-229., 70.2, 42.6)]
    line = [Vector((p.x, p.y, p.z*side)) for p in bez(outer, 26)]
    put("rear_wheel_duct_walls", strip([line, [Vector((.01*deep, p.y+.01, p.z*.985)) for p in line]]), *WALLS)
    put("rear_wheel_duct_walls", strip([[at(x, 65., z) for z in (33.6, 38., 43.6)] for x in (-226., -204., deep)]), *WALLS)
    rows = [[at(deep-.4, y, z) for y in (65.4, 69., 73., 77.)] for z in (20.6, 26., 31., 36.)]
    put("rear_wheel_duct_core", strip(rows), *CORE)
    put("rear_wheel_duct_walls", strip([[at(deep, y, z) for y in (64.8, 75., 85.)] for z in (18.6, 43.8)]), *WALLS)
    for k in range(8):
        z = 20.4+3.*k
        put("rear_wheel_duct_fins", ([at(deep-.8, y, z+h) for h in (-.16, .16) for y in (65., 84.6)], [(0, 1, 3, 2)]), *FINS)
    for y in (70., 75.4, 80.6):
        put("rear_wheel_duct_louvers", plate([(-1.965, .187), (-1.99, .435), (-1.812, .438), (-1.812, .186)], -side*(.01*y-.0018), -side*(.01*y+.0018), lambda a, b, q: Vector((a, b, q))), *BLADES)


def rear_details(put, ray):
    """On the rear face: catches, rain light, towing eyes and the slot in the bumper."""
    def skin(y, z):
        return ray((-2.9, .01*z, -.01*y), (1, 0, 0))

    def pad(y0, z0, a, b, levels, turn=0., n=28, power=.7):
        rows = []
        for scale, rise in levels:
            row = []
            for i in range(n):
                q = math.tau*i/n
                u, v = (math.copysign(abs(f)**power, f) for f in (math.cos(q), math.sin(q)))
                v *= 1.-.22*u*(1. if y0 > 0 else -1.)
                p, m = skin(y0+a*scale*u, z0+b*scale*v+turn*a*u)
                row.append(p+m*rise)
            rows.append(row)
        verts, faces = strip(rows, closed=True)
        return verts, faces+[tuple(range(len(verts)-n, len(verts)))]
    red, lit = ("M_GridRedLens", (.047, .006, .009, 1.)), ("M_GridTaillight", (.61, .015, .029, 1.))
    latch = ((1.02, -.004), (1., .0022), (.90, .0030), (.86, .0004), (.72, .0004), (.68, .0042), (.2, .0048))
    for side in (-1, 1):
        for y, z, a, b in ((24.9, 71.3, 6., 2.5), (22.8, 50.1, 6.7, 3.4)):
            put("rear_lamp_housings_bezels", pad(side*y, z, a, b, latch))
        put("rear_lamp_housings_bezels", pad(side*59.4, 58.7, 2.4, 2.4, ((1.12, -.003), (1.08, .002), (1., .002), (.96, .0006), (.3, .0006)), power=1.))
    put("rear_lamp_housings_bezels", pad(-59., 50.8, 6.6, .9, ((1.05, -.003), (1., .0008), (.5, .0010)), power=.4))
    put("rear_lamp_housings_bezels", pad(0., 57.6, 5.6, 3.4, ((1.03, -.004), (1., .0020), (.92, .0026), (.3, .0026)), power=.3))
    put("rear_lamp_housings", pad(0., 57.6, 5.2, 3., ((1.03, -.004), (1., .0030), (.90, .0036), (.3, .0036)), power=.3), *red)
    put("rear_lamp_covers", pad(0., 57.6, 5.4, 3.2, ((1.03, .0022), (1., .0094), (.95, .0104), (.3, .0104)), power=.3), "M_LampCoverRed", (.18, .009, .014, .20))
    for j, count in ((1, 4), (0, 3), (-1, 4)):
        for i in range(count):
            put("rear_lamps", pad(.01+2.3*(i-.5*(count-1)), 57.6+1.7*j, .75, .62, ((1., .0042), (.85, .0050), (.3, .0056)), n=12, power=1.), *lit)


def wing_parts():
    """Main plane and end plates: name -> pieces, model metres."""
    out = {"rear_wing": [], "rear_wing_stays": [], "rear_wing_endplate_l": [], "rear_wing_endplate_r": []}
    section = spline([Vector((.01*x, .01*z, 0)) for x, z in WING], step=.018, corner=70., fillet=0.)
    rows = [[Vector((p.x, p.y, z)) for p in section] for z in [-.905+1.810*i/12. for i in range(13)]]
    verts, faces = strip(rows, closed=True)
    m = len(section)
    out["rear_wing"].append((verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]))
    edge = [(p.x, p.y) for p in spline([Vector((.01*x, .01*z, 0)) for x, z in ENDPLATE], step=.02, corner=80.)]
    for name, side in (("rear_wing_endplate_l", -1), ("rear_wing_endplate_r", 1)):
        out[name].append(plate(edge, side*.903, side*.913, lambda a, b, q: Vector((a, b, q))))
    return out


def swan_necks(ray):
    pieces = []
    outer = [(.01*x, .01*z) for x, z in STAY]
    window = [(.01*x, .01*z) for x, z in STAY_WINDOW]
    for side in (-1, 1):
        z = side*.500
        lean = .016
        pieces.append(plate(outer, -.0045, .0045, lambda a, b, q: Vector((a, b, z+q+side*lean*(b-1.00)/.34)), window))
        # foot let into the roof pillar
        pieces.append(plate([(-1.47, 1.066), (-1.66, 1.024), (-1.68, .955), (-1.60, .955), (-1.46, 1.02)], z-side*.010, z+side*.010, lambda a, b, q: Vector((a, b, q))))
        # flange the foot is bolted through
        rows = []
        for k, h in ((1., -.004), (1., .003), (.86, .004)):
            row = []
            for i in range(28):
                a = math.tau*i/28
                co, si = (math.copysign(abs(q)**.45, q) for q in (math.cos(a), math.sin(a)))
                p = ray((-1.56+.048*k*co, 1.6, z+.0345*k*si), (0, -1, 0))[0]
                row.append(Vector((p.x, p.y+h, p.z)))
            rows.append(row)
        verts, faces = strip(rows, closed=True)
        pieces.append((verts, faces+[tuple(range(56, 84))]))
    return pieces
