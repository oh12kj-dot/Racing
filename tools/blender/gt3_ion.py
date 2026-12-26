"""Lamborghini Huracan GT3 EVO2 (2023): openings, shut lines and fittings.

Coordinates are photographed points in centimetres (forward of mid-wheelbase,
left of centre, above the road), solved in docs/car-references/gt3/measurements/
ion. The left side is measured and mirrored unless noted.
"""
import math

from mathutils import Vector
from mathutils.geometry import tessellate_polygon

from gt3_carve import DUCT, PAINT, SATIN, SEAL, Carver, car, ease, inside, mirrored, newell, spline
from gt3_crest import BLADES, CORE, FINS, WALLS, bez, plan, up_by
from gt3_flare import Fittings, across, lookup, plate, sides, solid, strip, tube, whole
from gt3_mesa import LENS, LIGHT, MIRROR, SOOT, STEEL, fit_ray, lens

ALL = (0, 1, 2, 3, 4)
# ---- nose: half outlines run from the centre line outwards -----------------------------------------
DARK = ((239.8, 0, 34.7), (239.7, 14.2, 34.7), (239., 26.7, 34.8), (233.7, 36.5, 34.6), (226.9, 50.3, 35.3), (217.9, 67.3, 36.8), (210.1, 79.5, 37.5), (201.5, 87.8, 37.9),
        (196.1, 91.9, 32.5), (193.4, 94.5, 26.6), (188.9, 97., 25.1), (178.2, 98.6, 12.8), (178.2, 101., 4.), (225., 50., 4.), (225., 0, 4.))
# middle opening: outer edge of the channel either side of the mesh; MESH is the half width of the mesh itself by height
MOUTH = ((236.4, 0, 32.6), (236.4, 29.2, 32.4), (235., 30.6, 31.), (227., 33.8, 14.8), (226.5, 32.6, 13.6), (226., 0, 13.2))
MESH = ((14.6, 28.6), (30.6, 29.6))
TRIANGLE = ((231.2, 35.2, 29.7), (227., 48., 25.), (219., 60.6, 19.6), (216.4, 61.8, 17.6), (216.4, 60.2, 16.), (225.7, 37.2, 15.5))
LAMP = ((180.6, 80., 60.4), (211.9, 48.1, 48.3), (214., 51.9, 45.2), (213.8, 55.1, 43.9), (212.3, 58.4, 44.1), (206.5, 66.6, 46.4), (201.5, 73.6, 48.3), (196.7, 76.3, 51.6), (188.8, 78.8, 56.8))
VENT = ((179., 9.8, 66.8), (194.7, 11.7, 59.9), (194.2, 23.7, 60.), (190., 34.9, 61.3), (167.7, 45.2, 69.2), (156., 47.1, 72.7), (152., 45.4, 73.7), (157.1, 13.8, 74.4), (163.3, 11.8, 72.3))
SCOOP = ((189.7, 52.7, 59.5), (189.8, 41.5, 60.7), (197.1, 43.2, 57.5), (206.1, 44.4, 52.9), (198.7, 48.5, 55.9))
OVAL = ((205.2, 42.6, 53.6), (202.8, 41.8, 54.9), (202.4, 40., 55.3), (203.4, 37.7, 55.1), (207., 35., 53.6), (210.8, 33.2, 51.9), (213.3, 33.6, 50.4), (213.6, 35.8, 49.8),
        (213., 38.3, 49.9), (210.7, 40., 51.1))
GILL = ((114., 82.5, 77.7), (135., 78.6, 76.), (154.9, 74.4, 71.2), (156., 76., 70.4), (152., 86.5, 70.6), (149.6, 90.2, 71.), (144., 92.4, 72.4), (134.2, 94., 76.4), (118., 94.2, 74.6), (115.5, 88.6, 77.2))
INTAKE = ((-64.3, 94.5, 54.8), (-56.1, 92.6, 53.2), (-53.6, 92.9, 48.), (-49., 93.8, 37.7), (-42.3, 93.4, 28.7), (-34.6, 93.1, 20.), (-47.9, 95.9, 16.), (-52.6, 96.3, 23.7),
          (-57.3, 96.3, 34.1), (-61.5, 95.4, 45.2))
# ---- tail
FACE = ((-199., 0, 80.9), (-198.8, 45., 80.8), (-196.4, 55.5, 80.1), (-191.1, 68.7, 79.1), (-186.2, 76.9, 77.9), (-177.6, 87.4, 67.3), (-178.2, 87.2, 66.2), (-183.4, 83.3, 58.9), (-195.1, 70.3, 58.8),
        (-195.2, 54.9, 62.7), (-197.3, 39.1, 65.4), (-199.9, 16.6, 65.4), (-199.9, 0, 65.4))
TAIL_LAMP = ((-177.9, 86.9, 67.4), (-181.5, 81., 72.7), (-186.1, 76.7, 77.4), (-191.1, 68.6, 78.6), (-196.2, 55.4, 79.6), (-198.6, 45.2, 80.3), (-196.4, 43., 75.2), (-194.5, 54.5, 74.7),
             (-191.2, 65.3, 73.9), (-186.6, 73.7, 72.7), (-183.8, 79.8, 65.9), (-178.6, 86.4, 66.4))
HOLE = ((-187.4, 71.9, 70.1), (-196.5, 40., 70.3), (-197., 40.4, 66.6), (-196.6, 43.8, 66.3), (-194.9, 70.3, 59.7), (-184.6, 81.4, 59.7), (-185.9, 74.2, 68.1))
GRILLE = ((-197., 2., 79.6), (-197., 40.4, 79.4), (-196.6, 41., 76.3), (-197., 2., 76.1))
CORNER = ((-176.5, 98.2, 67.), (-176.5, 94.2, 68.), (-176.8, 90.4, 66.), (-177.8, 91.6, 63.), (-180., 90.8, 55.7), (-182.3, 91.2, 41.1), (-183., 92.2, 37.6), (-188.6, 78.8, 37.4),
          (-188.6, 79., 35.6), (-187.3, 82.6, 29.9), (-183.6, 94., 28.9), (-181.6, 96., 30.), (-181.6, 96., 33.), (-181.9, 95., 37.), (-181.7, 94.8, 41.1), (-178.7, 94.6, 58.9))
BAY = ((-199.4, 0, 63.8), (-199.4, 36., 63.8), (-204.9, 51.5, 52.6), (-203., 58.4, 46.2), (-198.1, 63.3, 35.1), (-197.1, 64.9, 32.5), (-195.6, 66.6, 30.4), (-195.2, 67., 26.),
       (-190., 67., 4.), (-199., 0, 4.))
FOOT = ((-166., 23.4), (-171., 23.8), (-177.6, 25.), (-181.2, 27.), (-185.7, 27.6), (-190., 28.8), (-195.2, 30.2), (-199., 32.6))
# ---- shut lines
BONNET = ((217.6, 0, 48.), (217.2, 19.3, 48.1), (215.4, 36.7, 48.8), (213.4, 42., 49.), (210.4, 46.2, 50.), (203., 50.2, 54.), (191.2, 55., 59.), (173.6, 62.7, 66.), (162.6, 66.5, 69.), (142.7, 72., 75.),
          (128., 75.5, 77.6), (113., 79., 78.8))
TOW_LID = ((229.4, 0, 41.2), (228.4, 5., 41.9), (227.8, 18., 42.), (236.6, 15., 36.3), (237., 0, 36.3))
BUMPER = ((177.4, 82.6, 61.7), (174.8, 84.6, 62.4), (164.9, 92.7, 64.7), (159.4, 97., 65.6))
DOOR = ((83., 89.5, 71.9), (87.1, 94.7, 64.8), (87.2, 96.1, 37.4), (85.9, 94.4, 18.8), (74.2, 92.5, 17.8), (30.8, 92.7, 21.1), (.9, 93.2, 23.), (-21.5, 92.4, 23.4), (-24.5, 92.2, 24.8), (-30.5, 91.3, 32.2),
        (-38., 91., 42.), (-44., 91.3, 54.7), (-48.3, 88., 70.4), (-46., 87.9, 73.3), (-38.9, 85.2, 77.5), (-31.9, 77., 81.2))
HAUNCH = ((-90., 102., 29.3), (-72.9, 99.9, 31.5), (-60.4, 96.6, 34.1))
QUARTER = ((-175., 99., 68.4), (-170.6, 101., 66.6), (-163.4, 100., 61.2))
FRAME = ((-197.6, 40.4, 64.9), (-202.5, 59.2, 55.9), (-197., 69.9, 45.2), (-186.2, 80.8, 28.6))  # white blade beside the bay
SPOILER = ((-203.2, 44.2, 85.9), (-199.8, 45.7, 81.9))
COWL = ((150.6, 1.7), (149.6, 14.), (147.6, 27.), (143.6, 40.), (137., 53.), (127.6, 65.), (117.6, 73.), (107., 77.6))
SILL_EDGE = ((-90., 18.8), (-52., 19.6), (-34., 20.2), (73., 14.4), (87., 13.8), (87., 3.), (-90., 3.))
TAIL_DEPTH = .0105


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
        if len(ids) == 4 and all(2.05 < p.x < 2.32 and .24 < abs(p.z) < .54 and p.y > .38 for p in ring):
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

    def tint(outline, view, even=False, **keys):
        """Give the skin inside an outline the carbon colour without removing it."""
        piece = c.cut(outline, view, **keys)
        if even:
            c.relax(piece)
        c.mesh.faces = c.mesh.faces+[(t, SATIN, True) for t in piece.triangles]

    tint(whole(DARK, fillet=.004), ahead, even=True, facing=.0, reach=.12)
    tint(whole(FACE, fillet=.003), astern, facing=.03, reach=.12)
    for side in (1, -1):
        tint([Vector((.01*x, .01*z, -side*.95)) for x, z in SILL_EDGE], Vector((0, 0, -side)), facing=.05, reach=.16)

    lip = ((.0015, .0006), (.0045, .0035), (.006, .010), (.0065, .030))
    fit.mouth = c.cut(whole(MOUTH, fillet=.006), ahead, reach=.12)
    c.relax(fit.mouth)
    fit.mouth_rim = c.rim(fit.mouth, lip, (SATIN, SATIN, SEAL, SEAL), ahead)
    fit.triangles = []
    for side, line in sides(TRIANGLE, fillet=.008):
        piece = c.cut(line, ahead, reach=.12)
        fit.triangles.append((side, piece, c.rim(piece, lip, (SATIN, SATIN, SEAL, SEAL), ahead)[0][0]))

    fit.lamps = []
    for side, line in sides(LAMP):
        piece = c.cut(line)
        rim = c.rim(piece, ((.0008, .0002), (.0022, .0012), (.0034, .0040), (.0042, .012)), (PAINT, SEAL, SEAL, SEAL))
        fit.lamps.append((side, piece, rim[0][0]))

    # Bonnet exits: a deep hole behind the front edge, black floor rising to the screen.
    def ramp(p):
        return .001+.100*ease((p.x-1.50)/.36)
    fit.ramp = ramp
    fit.exits = []
    for side, line in sides(VENT, fillet=.010):
        piece = c.cut(line, up)
        rim = c.rim(piece, lambda p: tuple((min(i, .5*ramp(p)), min(d, ramp(p))) for i, d in ((.0015, .0004), (.004, .002), (.0055, .0065)))+((.0060, ramp(p)+.0005),),
                    (PAINT, PAINT, SATIN, SATIN))
        c.floor(piece, ramp, SATIN)
        fit.exits.append((side, piece, rim[0][0]))
    # small scoops beside the lamps, deep at the back; blanked oval ducts
    for side, line in sides(SCOOP, fillet=.003):
        c.recess(line, lambda p: .001+.034*ease((2.062-p.x)/.13), slot=PAINT, roll=.0015)
    for side, line in sides(OVAL):
        c.recess(line, .0035, slot=SATIN, roll=.0012)

    fit.gills = []
    for side, line in sides(GILL, fillet=.006):
        piece = c.cut(line, Vector((.15, .94, side*-.30)).normalized(), facing=.05)
        rim = c.rim(piece, ((.001, .0003), (.0025, .002), (.003, .0055)), (SATIN, SATIN, SEAL))  # the tyre comes up close below
        fit.gills.append((side, piece, rim[0][0]))
    fit.intakes = []
    for side, line in sides(INTAKE, fillet=.006):
        piece = c.cut(line, Vector((.10, 0, -side)).normalized(), facing=.02)
        rim = c.rim(piece, ((.0015, .0005), (.0045, .003), (.006, .010), (.0065, .030)), (PAINT, PAINT, SEAL, SEAL))
        fit.intakes.append((side, piece, rim[0][0]))

    fit.tails = []
    for side, line in sides(TAIL_LAMP, fillet=.003):
        piece = c.recess(line, TAIL_DEPTH, view=Vector((-.93, 0, side*-.36)).normalized(), roll=.0015, facing=.03, even=True, edge=SATIN)
        fit.tails.append((side, piece))
    for side, line in sides(HOLE, fillet=.006):
        c.recess(line, .055, roll=.0025, edge=SATIN, facing=.03)
    for side, line in sides(GRILLE, fillet=.004):
        c.recess(line, .035, roll=.0015, edge=SATIN, view=astern)
    for side, line in sides(CORNER, fillet=.004):
        c.recess(line, .040, roll=.0020, view=Vector((-.80, 0, side*-.60)).normalized(), facing=.02)

    # open rear: nothing below the foot of the bumper, and the wide bay between the white blades
    for side in (1, -1):
        line = [(-2.40, 0.), (-1.62, 0.), (-1.62, .234)]+[(.01*x, .01*z) for x, z in FOOT[1:]]+[(-2.40, .330)]
        c.cut([Vector((x, y, -side*.86)) for x, y in line], Vector((0, 0, -side)), slots=ALL, facing=-1.1, reach=.20)
    left = [car(p) for p in BAY]
    fit.bay = spline(left+mirrored(left[1:-1])[::-1], fillet=.006)
    fit.bay_piece = c.cut(fit.bay, astern, facing=-1.1, reach=.20, slots=ALL)

    c.seam(across(BONNET), view=Vector((.45, .89, 0)).normalized())
    c.seam(whole(TOW_LID, fillet=.006), closed=True, width=.003)
    for path, view in ((BUMPER, 0), (DOOR, 1), (HAUNCH, 1), (QUARTER, 1), (FRAME, 0), (SPOILER, 0)):
        for side, line in sides(path, closed=False):
            c.seam(line, view=Vector((0, 0, -side)) if view else None)
    # filler: a round lid in the right haunch, a plain skin on the left
    spot = car((-73.1, -74.1, 82.4))
    p, n = c.skin(spot)
    u = n.cross(Vector((0, 0, 1))).normalized()
    v = n.cross(u)
    spokes = [u*math.cos(math.tau*i/36)+v*math.sin(math.tau*i/36) for i in range(36)]
    fit.filler = (p, n, [c.skin(p+w*.088)[0]-p for w in spokes])
    fit.filler_piece = c.recess([p+w*.088 for w in spokes], .034, slot=SEAL, roll=.002, view=n)
    # black cowl at the foot of the windscreen
    half = [Vector((.01*x, 1.6, .01*z)) for x, z in COWL]
    tint(half+[Vector((p.x, p.y, -p.z)) for p in half[::-1]], up, reach=.95)  # no corner on the centre seam
    c.finish()

    def tucked(ids):
        ring = [c.at(i) for i in ids]
        p, n = sum(ring, Vector())/len(ring), newell(ring).normalized()
        return n.y > -.6 and n.z*math.copysign(1., p.z) < (.25 if abs(p.z) < .86 else .03 if abs(p.z) < .94 else -.05) and p.y < .62 and abs(p.z) < .97 and (-1.70 < p.x < -.92 or .92 < p.x < 1.70)

    def under_glass(ids):
        p = sum((c.at(i) for i in ids), Vector())/len(ids)
        return p.y > .60 and .20 < p.x < .01*lookup([(z, x) for x, z in COWL], 100.*abs(p.z)) and abs(p.z) < .76
    def under_nose(ids):
        return all(c.at(i).x > 2.02 and c.at(i).y < .345 for i in ids)
    c.mesh.faces = [(ids, SEAL if slot in (PAINT, SATIN) and tucked(ids) or slot == PAINT and under_glass(ids) else SATIN if slot == PAINT and under_nose(ids) else slot, smooth) for ids, slot, smooth in c.mesh.faces]
    return fit


# ---- fittings -------------------------------------------------------------------------------------
CARBON = ("M_Carbon", (.016, .019, .024, 1.))
CHANNEL, BOARD = ("M_RearChannel", (.021, .028, .034, 1.)), ("M_RearCarbonSill", (.039, .046, .052, 1.))
RED = ("M_GridRedLens", (.047, .006, .009, 1.))
LIT = ("M_GridTaillight", (.61, .015, .029, 1.))
# running lights: outline strokes with their short branches
DRL = (((183.8, 78., 58.9), (192.3, 75.4, 55.2), (197.4, 73.2, 51.9), (200.8, 69.7, 50.2), (204.2, 66.4, 48.4)), ((200.8, 69.7, 50.2), (199.6, 68.8, 51.7), (198.3, 65., 53.6)),
       ((200.6, 61.2, 52.7), (205.7, 60.3, 49.5), (210.6, 56.8, 46.4), (212.0, 55.9, 45.5)), ((210.6, 56.8, 46.4), (208.4, 53.6, 49.3), (208.1, 53.1, 49.7)))
# tail lamp strokes: centre line, half width at both ends
STROKES = ((((-180.0, 83.4, 68.4), (-183.6, 77.9, 72.4), (-186.6, 74.3, 74.9)), 1.35, 1.6), (((-186.6, 74.3, 74.9), (-190.4, 67.6, 75.9), (-194.9, 56.4, 76.8)), 1.45, .8),
           (((-186.4, 74.8, 75.6), (-186.8, 74.8, 77.)), .55, .45), (((-192.6, 63.4, 78.1), (-196., 54.6, 78.8), (-197.6, 47.4, 79.4)), .35, .30))
LEG = ((-184.4, 79.6, 63.9), (-186., 76.8, 67.2), (-187.6, 74., 70.2))
# plan of the splitter edge: lateral, forward, height
SPLITTER = ((0, 249.1, 13.5), (10, 248.4, 13.5), (20, 245.6, 13.2), (30, 243.6, 13.1), (40, 240.7, 12.7), (50, 236.4, 11.3), (60, 230.8, 9.), (70, 225.2, 8.), (80, 218.3, 7.7), (90, 209., 8.), (96, 203., 8.4), (100, 197.5, 8.8),
            (102.3, 190., 8.4), (102.7, 183., 7.8), (102.6, 164., 7.6))
CANARD = ((205.1, 77.6, 14.7), (199., 85.2, 15.4), (191.1, 91.5, 17.), (182.6, 98.2, 22.4), (176.8, 101.3, 28.7))
SILL = ((-93., 102.6, 15.4, 8.4), (-70., 101.6, 15.9, 8.9), (-48., 100.6, 16., 9.3), (0., 98.6, 14.2, 8.9), (73., 96., 11.4, 8.2), (87.5, 95.2, 10.8, 7.6))
# engine cover: ridge of the snorkel, of the fin on it, half width of the base
HUMP = ((-46., 117.4), (-56., 117.2), (-75., 114.8), (-96., 109.8), (-116., 104.6), (-135., 99.), (-150., 93.6), (-157., 90.4))
CREST = ((-90., 110.6), (-96., 110.9), (-116.2, 108.), (-143.4, 104.6), (-178.4, 99.9), (-179.4, 99.), (-184.8, 95.4), (-175.6, 86.))
BASE = ((-46., 15.), (-52., 17.6), (-66., 19.1), (-100., 17.6), (-130., 14.4), (-155., 10.8), (-157., 10.2))
SHOULDER = ((-46., 6.2), (-56., 7.2), (-75., 7.), (-96., 5.2), (-116., 3.6), (-135., 2.6), (-157., 2.))
MIRROR_SIDE = ((57.6, 77.1), (57.6, 73.), (58.7, 72.1), (69.3, 72.1), (76.6, 76.3), (72.8, 79.5), (61.1, 80.6))
WING = ((-223., 110.), (-216., 108.4), (-208., 107.), (-200., 106.3), (-194., 105.7), (-191.2, 104.6), (-190.4, 103.2), (-191.6, 101.7), (-196., 100.7), (-202., 100.9), (-210., 103.4), (-217., 106.6), (-222.9, 109.5))
ENDPLATE = ((-223.7, 110.6), (-189.3, 108.9), (-188.4, 107.7), (-192.3, 97.), (-194., 95.8), (-219.9, 96.6), (-221.7, 98.2))
STAY = ((-151.4, 89.), (-152.1, 91.4), (-166.1, 101.), (-178.8, 113.8), (-184.6, 118.2), (-189., 119.8), (-193.5, 119.5), (-201.7, 115.7), (-208.7, 111.2), (-198.5, 111.2), (-192.2, 114.4), (-186.5, 113.8), (-181.4, 97.8),
        (-178.8, 92.7), (-178.8, 85.))
STAY_WINDOWS = (((-182., 109.4), (-178.8, 109.4), (-163.6, 99.7), (-170.8, 99.7)), ((-174.4, 95.), (-172.6, 92.), (-166.6, 97.4), (-161.6, 92.2), (-166.1, 90.2), (-174.6, 88.8), (-176.4, 92.)))


def honeycomb(outline, pitch, width, place, joined=False):
    """Flat ribbons along hexagon edges inside a 2D outline; place(a, b) sets them in the car.
    Joined ribbons share their pointed ends and run on into the wall."""
    xs, ys = [p[0] for p in outline], [p[1] for p in outline]
    r = pitch/math.sqrt(3.)
    out = []
    for j in range(int((max(ys)-min(ys))/(1.5*r))+3):
        for i in range(int((max(xs)-min(xs))/pitch)+3):
            cx, cy = min(xs)+(i-.5*(j % 2)-.5)*pitch, min(ys)+(j-.5)*1.5*r
            tips = [(cx+r*math.sin(math.tau*k/6.), cy+r*math.cos(math.tau*k/6.)) for k in range(4)]
            for a, b in zip(tips, tips[1:]):
                if joined:
                    if not (inside(outline, *a) or inside(outline, *b)):
                        continue
                    n = (-(b[1]-a[1])/r*.5*width, (b[0]-a[0])/r*.5*width)
                    ends = [(a[0]+(b[0]-a[0])*t+n[0]*w, a[1]+(b[1]-a[1])*t+n[1]*w) for t, w in ((0., 0.), (.08, 1.), (.92, 1.), (1., 0.), (.92, -1.), (.08, -1.))]
                    out.append(([place(*p) for p in ends], [(0, 1, 2, 3), (0, 3, 4, 5)]))
                    continue
                q = [(a[0]+(b[0]-a[0])*t/4., a[1]+(b[1]-a[1])*t/4.) for t in range(5)]
                q = [p for p in q if inside(outline, *p)]
                if len(q) < 2:
                    continue
                a2, b2 = q[0], q[-1]
                n = (-(b2[1]-a2[1]), b2[0]-a2[0])
                m = math.hypot(*n)
                n = (n[0]/m*.5*width, n[1]/m*.5*width)
                out.append(([place(a2[0]+n[0], a2[1]+n[1]), place(b2[0]+n[0], b2[1]+n[1]), place(b2[0]-n[0], b2[1]-n[1]), place(a2[0]-n[0], a2[1]-n[1])], [(0, 1, 2, 3)]))
    return out


def sheet(loop, place, rows=9, columns=8, inset=.05, spread=0.):
    """Even grid filling an outline given in two coordinates."""
    low, high = min(b for _, b in loop), max(b for _, b in loop)
    grid = []
    for j in range(rows):
        q = low+(high-low)*(inset+(1.-2.*inset)*j/(rows-1.))
        hits = [a[0]+(q-a[1])*(b[0]-a[0])/(b[1]-a[1]) for a, b in zip(loop, loop[1:]+loop[:1]) if (a[1] > q) != (b[1] > q)]
        a, b = min(hits), max(hits)
        a, b = a+(b-a)*(inset-spread), b-(b-a)*(inset-spread)
        grid.append([place(a+(b-a)*k/columns, q) for k in range(columns+1)])
    return strip(grid)


def facing(geometry, direction):
    """Turn every face of an open sheet towards a direction; such a sheet needs no back."""
    verts, faces = geometry
    out = []
    for f in faces:
        n = newell([Vector(verts[i]) for i in f])
        out.append(tuple(f) if n.dot(direction) >= 0. else tuple(reversed(f)))
    return verts, out


def fittings(fit, add):
    """Lamps, ducts, aero and mirrors. add(name, material, colour, (verts, faces)) in model metres."""
    c = fit.carver
    store = add

    def add(name, material, colour, geometry):
        store(name, material, colour, geometry if name in ("headlamp_covers", "rear_lamp_covers", "mirror_glass") else solid(geometry))

    def show(name, geometry, paint, direction):
        """Mesh wires and what lies behind them are only ever seen from the front."""
        store(name, *paint, facing(geometry, direction))

    def ray(p, d, reach=3., tree=c.tree):
        o, a = Vector((p[0], -p[2], p[1])), Vector((d[0], -d[2], d[1]))
        q, n, _, _ = tree.ray_cast(o, a, reach)
        if q is None:
            raise ValueError(("no skin", tuple(round(v, 3) for v in p)))
        return Vector((q.x, q.z, -q.y)), Vector((n.x, n.z, -n.y))

    def put(name, geometry, paint=CARBON):
        add(name, *paint, geometry)

    headlamps(fit, add, ray)
    front_mesh(fit, put, show, ray)
    bonnet(fit, put, ray)
    gills(fit, put)
    engine_cover(put, lambda x, y: ray((.01*x, 1.8, -.01*y), (0, -1, 0), tree=fit.cabin))
    tail_lamps(fit, add, ray)
    rear(fit, put, ray)
    splitter(put)
    for side in (1, -1):
        flank(fit, side, put, show, ray)
        sill(side, put)
        mirror(side, put, add)
        canard(side, put, ray)


def headlamps(fit, add, ray):
    clear = ("M_LampCoverClear", (.33, .43, .54, .09))
    for side, piece, rim in fit.lamps:
        n = piece.frame.n
        rim = rim[::2]
        middle = sum(rim, Vector())/len(rim)
        add("headlamp_covers", *clear, piece.moved(lambda p, q: p-n*.0012))

        def ring(scale, depth):
            return [middle+(p-middle)*scale-n*depth for p in rim]
        add("headlamp_housings_bezels", *CARBON, strip([ring(1.03, -.004), ring(1., -.001), ring(.99, .003), ring(.98, .012)], closed=True))
        verts, faces = strip([ring(1., -.002), ring(.995, .024), ring(.975, .044), ring(.86, .050), ring(.45, .054), ring(.08, .054)], closed=True)
        add("headlamp_housings", *LENS, (verts, faces+[tuple(range(len(verts)-len(rim), len(verts)))]))

        def seat(p, depth):
            q = car(p)
            return ray(Vector((q.x, q.y, q.z*side))+n*.12, -n, .3)[0]-n*depth
        axis = (Vector((.93, 0, -side*.36))*.8+n*.2).normalized()
        for p, size in (((194.5, 69.4, 55.3), 1.7), ((205.6, 57.9, 50.8), 1.35)):
            lens(add, seat(p, .034), axis, size)
        for stroke in DRL:
            path = [ray(Vector((p.x, p.y, p.z*side))+n*.12, -n, .3)[0]-n*.0115 for p in bez(stroke, 14)]
            path = [middle+(p-middle)*.91 for p in path]
            add("headlamp_elements", *LIGHT, tube(path, .0056, 8))
            add("headlamp_reflectors", *MIRROR, tube([p-n*.013 for p in path], .0076, 8))


def front_mesh(fit, put, show, ray):
    """Black mesh across the middle and in the two side openings."""
    def on(depth, lean=0.):
        # the middle mesh leans back from the bumper towards its foot
        return lambda a, b: ray((2.9, b, a), (-1, 0, 0))[0]-Vector((depth+lean*max(0., min(1., (.306-b)/.16)), 0, 0))

    def group(prefix, piece, rim, pitch, lean):
        ring = rim[::2]
        loop = [(p.z, p.y) for p in ring]
        if lean:
            # the sides of the channel run in to the narrower mesh
            loop = [(math.copysign(min(abs(z), .01*lookup(MESH, 100.*y)), z), y) for z, y in loop]
            foot = [on(.022, lean)(z, y) for z, y in loop]
            put(prefix+"_walls", strip([[p+Vector((.008, 0, 0)) for p in ring], foot, [p-Vector((.010, 0, 0)) for p in foot]], closed=True), WALLS)
        else:
            put(prefix+"_walls", strip([[p+Vector((.008, 0, 0)) for p in ring], [p-Vector((.012, 0, 0)) for p in ring]], closed=True), WALLS)
        show(prefix+"_core", sheet(loop, on(.030, lean), 8, 14, .01, .05), CORE, Vector((1, 0, 0)))
        for quad in honeycomb(loop, pitch, .0026, on(.020, lean)):
            show(prefix+"_fins", quad, FINS, Vector((1, 0, 0)))
        return loop
    loop = group("main_grille", fit.mouth, fit.mouth_rim[0][0], .017, .016)

    def bar(prefix, loop, y, paint, depth=.024, lean=0.):
        hits = [a[0]+(y-a[1])*(b[0]-a[0])/(b[1]-a[1]) for a, b in zip(loop, loop[1:]+loop[:1]) if (a[1] > y) != (b[1] > y)]
        lo, hi = min(hits)-.004, max(hits)+.004
        rows = [[on(d, lean)(lo+(hi-lo)*k/16., y+h) for k in range(17)] for d, h in ((depth, -.0015), (depth, .0015), (depth+.012, .0015), (depth+.012, -.0015))]
        put(prefix, strip(rows, closed=True), paint)
    bar("main_grille_louvers", loop, .295, BLADES, lean=.016)
    bar("grille_vanes", loop, .165, ("M_GridVane", (.085, .092, .098, 1.)), lean=.016)
    for side, piece, rim in fit.triangles:
        loop = group("front_brake_duct", piece, rim, .024, 0)
        bar("front_brake_duct_louvers", loop, .205, BLADES)


def bonnet(fit, put, ray):
    """Black step in the floor of each bonnet exit over the open front part."""
    for side, piece, rim in fit.exits:
        def at(x, y, rise):
            p, _ = ray((.01*x, 1.6, -side*.01*y), (0, -1, 0))
            return Vector((p.x, p.y-fit.ramp(p)+rise, p.z))
        # cooler at the bottom of the hole
        rows = [[at(x, y, .004) for y in (13.4+(b-13.4)*j/8. for j in range(9))] for x, b in ((180.6, 36.8), (184., 34.6), (188., 32.), (192., 25.))]
        put("bonnet_extractors_core", strip(rows), CORE)
        loop = rows[0]+[r[-1] for r in rows[1:]]+rows[-1][-2::-1]+[r[0] for r in rows[-2:0:-1]]
        middle = sum(loop, Vector())/len(loop)
        put("bonnet_extractors_walls", strip([[p+(p-middle)*k+up_by(h) for p in loop] for k, h in ((.02, -.006), (.02, .006), (-.02, .006), (-.02, -.002))], closed=True), WALLS)
        # shelf: level with the floor behind, ends in a sharp edge folded down
        def deck(x, y):
            p, _ = ray((.01*x, 1.6, -side*.01*y), (0, -1, 0))
            return Vector((p.x, p.y-min(fit.ramp(p)+.004, .036+.0012*(177.6-x)), p.z))
        ys = [10.6+13.*j/8. for j in range(9)]
        rows = [[deck(x, y) for y in ys] for x in (162., 166., 170., 174., 177.4)]
        rows += [[p+Vector((.002, -.004, 0)) for p in rows[-1]], [p+Vector((-.004, -.050, 0)) for p in rows[-1]]]
        put("bonnet_extractors_louvers", strip(rows), BLADES)
        put("bonnet_extractors_louvers", strip([[r[-1] for r in rows[:5]], [r[-1]+up_by(-.055) for r in rows[:5]]]), BLADES)


def gills(fit, put):
    """Carbon panel with six slats in the crown of each front wing."""
    a, b = bez([GILL[0], GILL[1], GILL[2]], 40), bez([GILL[8], GILL[7], GILL[6], GILL[5]], 40)
    for side, piece, rim in fit.gills:
        n = piece.frame.n
        rim = rim[::2]
        middle = sum(rim, Vector())/len(rim)
        put("fender_vents_walls", strip([[p+n*.004+(p-middle)*.03 for p in rim], [p-n*.002 for p in rim]], closed=True), WALLS)

        def line(k, d, span=(-.01, .25, .5, .75, 1.01)):
            p, q = (Vector((v.x, v.y, v.z*side)) for v in (a[k], b[k]))
            out = []
            for t in span:
                hit, _, _, _ = fit.carver.tree.ray_cast(Vector((p.lerp(q, t).x, -p.lerp(q, t).z, 1.2)), Vector((0, 0, -1)))
                out.append(Vector((hit.x, hit.z, -hit.y))-n*d)
            return out
        put("fender_vents_core", strip([line(k, .0050, (.07, .3, .5, .7, .93)) for k in range(3, 37, 3)]), CORE)
        for k in range(6):
            s = 3+6*k
            put("fender_vents_louvers", strip([line(s, -.0030), line(s+2, -.0010), line(s+4, .0036), line(s+4, .0046), line(s+2, .0008), line(s, -.0012)], closed=True), BLADES)


def engine_cover(put, top):
    """Slots in the cover, roof intake with its long hump and the fin behind it."""
    def on(x, y, lift):
        p, n = top(x, y)
        return p+n*lift if n.y > 0 else p-n*lift
    for side in (1, -1):
        for k in range(5):
            outer, inner = (-93.-13.*k, 52.4-.7*k), (-106.-11.6*k, 32.-.2*k)

            def row(dx, lift):
                return [on(outer[0]+(inner[0]-outer[0])*j/6.+dx, side*(outer[1]+(inner[1]-outer[1])*j/6.), lift) for j in range(7)]
            put("side_duct_core", strip([row(-3.4, .0012), row(-.2, .0012)]), CORE)
            # raised lip ahead of the slot, falling back to the cover
            put("side_duct_louvers", strip([row(4.6, -.002), row(2., .0045), row(-.3, .0085), row(.1, .0055), row(.4, -.002)]), BLADES)
    # hump
    def half(x, k):
        """Outline of one half section: foot, shoulder, ridge."""
        w, s, h = lookup(sorted(BASE), x), lookup(sorted(SHOULDER), x), lookup(sorted(HUMP), x)
        foot = 100.*top(x, w)[0].y-.8
        h = max(h, foot+.2)
        pts = [(w, foot), (w-.4, foot+.24*(h-foot)), (s+.45*(w-s), foot+.62*(h-foot)), (s+.8, h-.9), (s-.6, h-.1), (0., h)]
        return [(y*(1.-k), z-(1.2*k*10. if z > foot+.1 else 0.)) for y, z in pts]
    xs = [-46.-1.8*i for i in range(6)]+[-57.-5.*i for i in range(21)]
    rows = []
    for x in xs:
        # the mouth leans back: its foot starts behind its brow
        def lean(z, x=x):
            return x-max(0., (117.4-z))*.72*max(0., 1.-(-46.-x)/24.)
        pts = half(x, 0.)
        rows.append([Vector((.01*lean(z), .01*z, -.01*y)) for y, z in pts]+[Vector((.01*lean(z), .01*z, .01*y)) for y, z in pts[-2::-1]])
    put("roof_snorkel", strip(rows))
    mouth = rows[0]
    mid = sum(mouth, Vector())/len(mouth)
    inner = [mid+(p-mid)*.90+Vector((-.002, 0, 0)) for p in mouth]
    back = [p+Vector((-.16, -.006, 0)) for p in inner]
    verts, faces = strip([mouth, [mid+(p-mid)*.94+Vector((.003, 0, 0)) for p in mouth], inner, back], closed=True)
    put("roof_snorkel", (verts, faces+[tuple(range(len(verts)-len(mouth), len(verts)))]))
    # fin: from inside the hump to its raked end
    ridge = [(.01*x, .01*z) for x, z in CREST]
    foot = [(-1.70, .872), (-1.62, .885), (-1.50, .905), (-1.36, .935), (-1.10, 1.0), (-.92, 1.05)]
    put("roof_snorkel", plate(ridge+foot, -.0065, .0065, lambda a, b, q: Vector((a, b, q))))


def tail_lamps(fit, add, ray):
    """Y-shaped light in a slim dark lens, and the second leg on the edge of the opening under it."""
    for side, piece in fit.tails:
        view = piece.frame.n
        add("rear_lamp_covers", "M_LampCoverRed", (.18, .009, .014, .20), piece.moved(lambda p, q: p-q*.0010))
        tree = fit.carver
        normals = piece.normals()
        ids = max((q for q, _ in piece.chains), key=len)[::3]
        inward = [normals[k].cross(tree.at(ids[(i+1) % len(ids)])-tree.at(ids[i-1])).normalized() for i, k in enumerate(ids)]

        def edge(inset, drop):
            return [tree.at(k)+v*inset-normals[k]*drop for k, v in zip(ids, inward)]
        add("rear_lamp_housings_bezels", *CARBON, strip([edge(-.003, .0060), edge(-.001, .0030), edge(.0012, .0012), edge(.0025, .0030), edge(.0028, .0092)], closed=True))

        def on(p, lift):
            q = Vector((p.x, p.y, p.z*side))
            return ray(q+view*.12, -view, .3)[0]+view*lift

        def stroke(points, a, b, count, lifts):
            line = bez(points, count)
            rows = []
            leg = points is LEG
            rise = 0.
            for k, p in enumerate(line):
                t = line[min(k+1, count-1)]-line[max(k-1, 0)]
                out = Vector((-view.x, 0, view.z*side)).cross(t).normalized()*.01*(a+(b-a)*k/(count-1.))
                if leg:
                    # all layers share one hull over the skin, so that none hides the light
                    wide = out*(.0125/out.length)
                    knots = [-1.+k/4. for k in range(9)]
                    skin = [on(p+wide*w, 0.) for w in knots]
                    chord = [skin[0].lerp(skin[-1], (w+1.)*.5) for w in knots]
                    rise = max([rise]+[(q-c).dot(view) for q, c in zip(skin, chord)])
                    share = out.length/.0125
                    rows.append([(skin[0].lerp(skin[-1], .5+.5*w*share), lift)
                                 for w, lift in ((-1., lifts[0]), (-1., lifts[1]), (1., lifts[1]), (1., lifts[0]))])
                    continue
                rows.append([on(p-out, lifts[0])]+[on(p+out*w, lifts[1]) for w in (-1., -.4, .4, 1.)]+[on(p+out, lifts[0])])
            if leg:
                rows = [[p+view*(rise+lift) for p, lift in row] for row in (rows[1:-1] if a < .8 else rows)]
            return strip(rows)
        # dark red bed below the strokes, pushed through the wall of the pocket all round
        middle = sum((tree.at(k) for k in ids), Vector())/len(ids)
        bed = [edge(-.003, .0098), edge(.004, .0098)]
        add("rear_lamp_housings", *RED, strip(bed, closed=True))
        add("rear_lamp_housings", *RED, piece.moved(lambda p, q: p-q*.0098))
        for points, a, b in STROKES:
            add("rear_lamps", *LIT, stroke(points, a, b, 13, (-.0086, -.0070)))
        add("rear_lamp_housings_bezels", *CARBON, stroke(LEG, 1.25, 1.1, 25, (-.0060, .0006)))
        add("rear_lamp_housings", *RED, stroke(LEG, .95, .85, 25, (-.0020, .0012)))
        add("rear_lamps", *LIT, stroke(LEG, .65, .4, 25, (.0020, .0034)))
        add("rear_lamp_covers", "M_LampCoverRed", (.18, .009, .014, .20), stroke(LEG, 1., .9, 25, (.0014, .0070)))


def rear(fit, put, ray):
    """The open bay: exhausts, carbon board with the rain light, dark back, diffuser."""
    def both(rows, name, paint, closed=False, caps=False):
        for side in (1, -1):
            verts, faces = strip([[Vector((p.x, p.y, p.z*side)) for p in row] for row in rows], closed=closed)
            m = len(rows[0])
            put(name, (verts, faces+([tuple(range(m)), tuple(range(len(verts)-m, len(verts)))] if caps else [])), paint)

    def skin(y, z):
        return ray((-2.9, .01*z, -.01*y), (1, 0, 0))[0]
    # folded edge of the bay and the walls behind it
    edge = [Vector((skin(100.*-p.z, 100.*p.y).x, p.y, p.z)) for p in bez(BAY[1:7], 40)]
    mid = Vector((0, .44, 0))

    def shrunk(k, dx):
        return [Vector((p.x+dx, mid.y+(p.y-mid.y)*k, p.z*k)) for p in edge]
    both([shrunk(1.012, .006), shrunk(1., .0015), shrunk(.985, .004), shrunk(.98, .020), [Vector((-1.74, min(.64, p.y+.01), p.z)) for p in shrunk(.99, 0.)]], "rear_valence", CHANNEL)
    top = edge[0]
    lid = [Vector((skin(y, 63.8).x, .638, -.01*y)) for y in (0., 9., 18., 27., 36.)]
    both([[p+Vector((.006, .008, 0)) for p in lid], [p+Vector((.0015, 0, 0)) for p in lid], [p+Vector((.004, -.004, 0)) for p in lid], [Vector((-1.74, .645, p.z)) for p in lid]], "rear_valence", CHANNEL)
    both([[Vector((-1.745, h, -z)) for z in (0., .25, .5, .665)] for h in (.12, .30, .48, .66)], "rear_valence_back", CHANNEL)
    # underside of the bumper corners, over the open wheel
    foot = [car(p) for p in ((-195.2, 66.2, 30.6), (-190., 74.2, 29.), (-185.7, 81.5, 27.8), (-180., 89., 26.4), (-174.8, 95.4, 25.))]
    foot = [Vector((p.x+.004, p.y, p.z)) for p in foot]
    both([foot, [Vector((max(-1.705, p.x+.02), p.y+.012, p.z)) for p in foot]], "rear_valence", CHANNEL)

    # band under the tail lamps, brought out to an edge with a flat plaque in the middle
    rows = []
    for k in range(25):
        y = 53.*(k/12.-1.)
        out = .013*ease((53.-abs(y))/12.)+.006*ease((17.-abs(y))/3.)
        a, b, d = skin(y, 75.), skin(y, 72.6), skin(y, 70.6)
        rows.append([a+Vector((.004, .001, 0)), a.lerp(b, .3)-Vector((out, 0, 0)), b-Vector((out, 0, 0)), d-Vector((.4*out, 0, 0)), d+Vector((.004, -.001, 0))])
    put("rear_valence", strip(rows), CHANNEL)

    # exhausts
    for side in (1, -1):
        at = [Vector((.01*x, .01*z, -side*.01*y)) for x, y, z in ((-203.6, 28.4, 54.2), (-198., 28.6, 54.4), (-191., 30., 55.), (-184., 34., 56.), (-174.2, 41., 57.))]
        path = spline(at, closed=False, step=.02)
        ax = (path[0]-path[1]).normalized()
        put("exhaust_surrounds", tube(path, [.0365+.008*ease(k/6.-1.) for k in range(len(path))], 20, caps=False), STEEL)
        u = ax.cross(Vector((0, 1, 0))).normalized()
        v = ax.cross(u)

        def ring(r, d):
            return [path[0]+ax*d+(u*math.cos(math.tau*i/24.)+v*math.sin(math.tau*i/24.))*r for i in range(24)]
        put("exhaust_surrounds", strip([ring(.0365, 0.), ring(.0360, .0012), ring(.0345, .0012), ring(.0340, -.004), ring(.0340, -.030)], closed=True), STEEL)
        verts, faces = strip([ring(.0342, -.024), ring(.0330, -.060)], closed=True)
        put("exhaust_outlets", (verts, faces+[tuple(range(24, 48))]), SOOT)

    # carbon board across the bay: level middle, falling to the blades, two raised pads
    level = ((0., 50.2), (21., 50.), (31., 47.3), (45., 46.8), (62., 46.))
    face = ((0., -209.6), (30., -209.2), (45., -205.6), (62., -199.4))
    rows = []
    for k in range(37):
        y = 61.*(k/18.-1.)
        x, z = lookup(face, abs(y)), lookup(level, abs(y))
        pad = 1.6*ease((abs(y)-7.)/2.)*ease((33.-abs(y))/6.)
        rows.append([Vector((.01*a, .01*b, -.01*y)) for a, b in ((x+26., z+.6), (x+1., z+.5), (x-.2, z+.3), (x-.2, z-.4), (x+.5, z-.9), (x-.1-pad, z-3.4), (x+.6-pad, 38.6), (x+2.4, 37.), (x+24., 36.))])
    put("rear_diffuser_fins", strip(rows, closed=True), BOARD)
    # rain light in the middle of the board
    def block(y0, z0, a, b, x0, x1, name, paint, n=24):
        loop = [(a*math.copysign(abs(math.cos(t))**.35, math.cos(t)), b*math.copysign(abs(math.sin(t))**.35, math.sin(t))) for t in [math.tau*i/n for i in range(n)]]
        rows = [[Vector((.01*x, .01*(z0+v*s), -.01*(y0+q*s))) for q, v in loop] for x, s in ((x1, 1.), (x0+.3, 1.), (x0, .95), (x0, .3))]
        verts, faces = strip(rows, closed=True)
        put(name, (verts, faces+[tuple(range(3*n, 4*n))]), paint)
    block(0., 44., 4.6, 5.9, -210.8, -207., "rear_lamp_housings_bezels", CARBON)
    block(0., 44., 3.9, 5.2, -211.1, -208., "rear_lamp_housings", RED)
    for j in range(7):
        for y in ((-2., 2.) if j % 2 == 0 else (0.,)):
            block(y, 48.2-1.4*j, .85, .62, -211.6, -210.6, "rear_lamp_housings", RED, 12)

    # diffuser: tunnel roof, two inner and two outer blades, lower steps outside them
    def roof(q):
        return -1.30-.811*q, .085+.220*ease(.05+.95*q)**.95
    rows = [[Vector((roof(k/14.)[0], roof(k/14.)[1], -z)) for z in (0., .15, .31, .467)] for k in range(15)]
    both(rows, "rear_diffuser", CHANNEL)
    both([[p+up_by(.008) for p in row] for row in rows[6:]], "rear_diffuser", CHANNEL)
    both([rows[-1], [p+Vector((-.0015, .004, 0)) for p in rows[-1]], [p+up_by(.008) for p in rows[-1]]], "rear_diffuser", CHANNEL)
    for side in (1, -1):
        for z, tail_x, high, low, front in ((.276, -2.107, .304, .103, -1.62), (.467, -2.111, .305, .103, -1.36)):
            line = [(x, h+.006) for x, h in (roof(q/14.) for q in range(15)) if x <= front]
            put("rear_diffuser_fins", plate([(front, .075)]+line+[(tail_x, high+.006), (tail_x, low), (-1.80, .078)], side*z-.0025, side*z+.0025, lambda a, b, q: Vector((a, b, q))), BOARD)
        put("rear_diffuser_fins", plate([(-1.36, .085), (-1.55, .130), (-1.742, .195), (-1.742, .092), (-1.55, .072)], side*.621-.0025, side*.621+.0025, lambda a, b, q: Vector((a, b, q))), BOARD)
    both([[Vector((x, h, -z)) for z in (.465, .54, .622)] for x, h in ((-1.36, .084), (-1.55, .128), (-1.65, .160), (-1.742, .192))], "rear_diffuser_fins", BOARD)
    # brackets that hang the diffuser from the board
    for z in (-.30, .30):
        put("rear_diffuser_fins", plate([(-1.96, .295), (-1.93, .295), (-1.93, .375), (-1.96, .375)], z-.004, z+.004, lambda a, b, q: Vector((a, b, q))), BOARD)


def splitter(put):
    line = [Vector((.01*x, .01*z, -.01*y)) for y, x, z in SPLITTER]
    line = spline(mirrored(line[1:])[::-1]+line, closed=False, step=.045, corner=70.)
    back = 1.64
    rows = []
    for i, p in enumerate(line):
        t = line[min(i+1, len(line)-1)]-line[max(i-1, 0)]
        n = Vector((0, 1, 0)).cross(Vector((t.x, 0, t.z))).normalized()
        n = n if n.x*2.+n.z*p.z >= 0 else -n

        def at(d, h):
            return Vector((max(back, p.x-n.x*d), p.y+h, p.z-n.z*d))
        # the board runs back level under the bumper
        inner = Vector((back, 0, p.z))
        rows.append([Vector((inner.x, .062, inner.z*.985)), Vector((inner.x, .082, inner.z*.985)), at(.10, .002) if p.x > back+.11 else Vector((back, .082, inner.z*.985)), at(.007, .0005), at(.002, -.001), at(0., -.004), at(0., -.012), at(.004, -.0145), at(.05, -.015)])
    # box that carries the blade on the floor behind the grille
    put("front_splitter", plate([(1.97, .047), (2.14, .047), (2.14, .170), (1.97, .170)], -.52, .52, lambda a, b, q: Vector((a, b, q))))
    verts, faces = strip(rows, closed=True)
    put("front_splitter", (verts, faces+[tuple(range(9)), tuple(range(len(verts)-9, len(verts)))]))
    # end plates at the back corners, up to the wheel arch
    for side in (1, -1):
        put("front_splitter", plate([(1.655, .066), (1.655, .152), (1.72, .148), (1.84, .078), (1.84, .066)], 1.008, 1.013, lambda a, b, q: Vector((a, b, -side*q))))
        put("front_splitter", plate([(1.655, .980), (1.655, 1.013), (1.80, 1.013), (1.80, .955)], .118, .121, lambda a, b, q: Vector((a, q, -side*b))))


def canard(side, put, ray):
    """One long blade on each front corner."""
    rows = []
    for k, p in enumerate(bez(CANARD, 19)):
        t = k/18.
        q = Vector((p.x, p.y, p.z*side))
        d = Vector((-(1.-t)*.70-.10, .30, side*(.60+.40*t))).normalized()
        hit = fit_ray(ray, q, d)
        root = hit+d*.010 if hit is not None else q+d*.07
        rows.append([root.lerp(q, u) for u in (0., .35, .7, 1.)])
    verts, faces = strip(rows)
    m, w = len(verts), 4
    verts += [v+Vector((.0012, -.0042, 0)) for v in verts]
    faces += [tuple(i+m for i in reversed(f)) for f in faces]
    for line in ([i*w for i in range(19)], [i*w+w-1 for i in range(19)], list(range(w)), list(range(18*w, 19*w))):
        faces += [(i, j, j+m, i+m) for i, j in zip(line, line[1:])]
    put("front_canards", (verts, faces))


def sill(side, put):
    """Board along the foot of the door, level on top, sharp outer edge."""
    rows = []
    for i in range(45):
        x = SILL[0][0]+(SILL[-1][0]-SILL[0][0])*i/44.
        y, top, low = (lookup(SILL, x, k) for k in (1, 2, 3))
        rows.append([Vector((.01*x, .01*b, -side*.01*a)) for a, b in ((86., top+1.4), (y-3., top+.7), (y-.5, top+.25), (y, top-.2), (y+.1, low+.5), (y-.3, low), (y-1.2, low-1.4), (86., low-1.8))])
    verts, faces = strip(rows, closed=True)
    put("rocker_blades", (verts, faces+[tuple(range(8)), tuple(range(len(verts)-8, len(verts)))]))


def mirror(side, put, add):
    def at(x, y, z):
        return Vector((.01*x, .01*z, -side*.01*y))
    outline = spline([Vector((x, z, 0)) for x, z in MIRROR_SIDE], step=1.2, corner=60., fillet=.8)
    cx, cz = 63.5, 76.4
    rows = []
    for y, k in ((90.6, .30), (90.9, .62), (92.4, .86), (95.5, .97), (100., 1.), (105., .99), (108.4, .92), (110.3, .76), (111., .46)):
        y = 101.3+(y-100.8)*.88
        rows.append([at(57.8+(p.x-57.6)*k*1.16, y, cz+(p.y-cz)*(.35+.65*k)+2.7+.096*(y-101.3)) for p in outline])
    verts, faces = strip(rows, closed=True)
    m = len(outline)
    add("mirror_caps", "M_Body", (.56, .025, .045, 1.), (verts, faces+[tuple(range(m)), tuple(range(len(verts)-m, len(verts)))]))
    glass = [at(57.5, 101.3+7.6*math.copysign(abs(math.cos(t))**.7, math.cos(t)), 78.9+.73*math.copysign(abs(math.cos(t))**.7, math.cos(t))+3.1*math.copysign(abs(math.sin(t))**.7, math.sin(t))) for t in [math.tau*i/24. for i in range(24)]]
    add("mirror_glass", "M_GridMirror", (.19, .23, .26, 1.), (glass, [tuple(range(24))]))
    rows = []
    for x0, x1, y0, y1, z in ((54., 70.4, 84.6, 90.4, 63.6), (55., 69.8, 87.6, 92., 66.4), (60., 68.8, 94., 97.6, 68.8), (61.4, 68.4, 98.4, 101.8, 72.), (61.6, 68.2, 98.6, 102., 76.2)):
        rows.append([at(.5*(x0+x1)+.5*(x1-x0)*math.cos(t), .5*(y0+y1)+.5*(y1-y0)*math.sin(t), z) for t in [math.tau*i/20. for i in range(20)]])
    verts, faces = strip(rows, closed=True)
    put("mirror_stems", (verts, faces+[tuple(range(20)), tuple(range(80, 100))]))


def flank(fit, side, put, show, ray):
    """Mesh in the intake behind the door, flush latch, filler, catches on the cover."""
    piece, rim = next((p, r) for s, p, r in fit.intakes if s == side)
    n = piece.frame.n
    ring = rim[::2]
    put("side_duct_walls", strip([[p+n*.022 for p in ring], [p-n*.002 for p in ring]], closed=True), WALLS)

    def on(x, z, depth):
        return ray((x, z, -side*1.5), (0, 0, side))[0]-n*depth
    loop = [(p.x, p.y) for p in ring]
    show("side_duct_core", sheet(loop, lambda a, b: on(a, b, .026), 14, 5, .06), CORE, n)
    for quad in honeycomb(loop, .026, .0030, lambda a, b: on(a, b, .014), True):
        show("side_duct_louvers", quad, BLADES, n)
    for z in (.27, .41):
        hits = [a[0]+(z-a[1])*(b[0]-a[0])/(b[1]-a[1]) for a, b in zip(loop, loop[1:]+loop[:1]) if (a[1] > z) != (b[1] > z)]
        a, b = min(hits)-.004, max(hits)+.004
        put("side_duct_louvers", strip([[on(a+(b-a)*k/6., z+h, d) for k in range(7)] for h, d in ((-.002, .017), (.002, .017), (.002, .026), (-.002, .026))], closed=True), BLADES)
    # latch near the back of the door
    rows = []
    for scale, rise in ((1.02, -.004), (1., .0008), (.94, .0026), (.6, .0036), (.2, .004)):
        row = []
        for i in range(28):
            t = math.tau*i/28
            x = 9.4*scale*math.cos(t)
            p, m = ray((.01*(-32.+x), .01*(64.4+1.9*scale*math.sin(t)-.26*x), -side*1.5), (0, 0, side))
            row.append(p+m*rise)
        rows.append(row)
    verts, faces = strip(rows, closed=True)
    put("door_handles", (verts, faces+[tuple(range(112, 140))]))
    if side < 0:
        p, n, spokes = fit.filler

        def ring(r, d):
            return [p+n*d+w*(r/.088) for w in spokes]  # follows the crown of the haunch
        verts, faces = strip([ring(.092, -.004), ring(.0885, .0012), ring(.083, .0012), ring(.080, -.024), ring(.060, -.024), ring(.056, -.011), ring(.030, -.010)], closed=True)
        put("door_handles", (verts, faces+[tuple(range(216, 252))]))
    # dark joint between door and board
    rows = []
    for h, d in ((-.35, -.004), (-.15, .0008), (.15, .0008), (.35, -.004)):
        row = []
        for i in range(30):
            x = 84.-116.*i/29.
            p, m = ray((.01*x, .01*(lookup(SILL, x, 2)+1.7+h), -side*1.5), (0, 0, side))
            row.append(p+m*d)
        rows.append(row)
    put("door_shutlines", strip(rows), ("M_GridDuct", (.033, .039, .045, 1.)))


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
        out[name].append(plate(edge, side*.928, side*.937, lambda a, b, q: Vector((a, b, q))))
    return out


def swan_necks(ray):
    pieces = []
    loops = [[(.01*x, .01*z) for x, z in line] for line in (STAY,)+STAY_WINDOWS]
    flat = [Vector((a, b, 0.)) for loop in loops for a, b in loop]
    tris = tessellate_polygon([[Vector((a, b, 0.)) for a, b in loop] for loop in loops])
    n = len(flat)
    for side in (-1, 1):
        z = side*.446
        verts = [Vector((p.x, p.y, z+q)) for q in (-.0045, .0045) for p in flat]
        faces = [tuple(t) for t in tris]+[tuple(i+n for i in reversed(t)) for t in tris]
        base = 0
        for loop in loops:
            m = len(loop)
            faces += [(base+k, base+(k+1) % m, base+(k+1) % m+n, base+k+n) for k in range(m)]
            base += m
        pieces.append((verts, faces))
        # clamp on the wing and the flange on the cover
        pieces.append(plate([(-2.085, 1.050), (-2.085, 1.118), (-1.990, 1.118), (-1.985, 1.050)], z-.014, z+.014, lambda a, b, q: Vector((a, b, q))))
        pieces.append(plate([(-1.500, .912), (-1.500, .920), (-1.790, .873), (-1.790, .850)], z-.036, z+.036, lambda a, b, q: Vector((a, b, q))))
    return pieces
