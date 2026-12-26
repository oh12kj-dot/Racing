"""GT3 daylight openings in metres, as a continuous roof, pillars and side glass.

The belt and the roof rail are independent curves: the door glass rises inwards,
not up and then back out along the lower half of a superellipse. Rows on either
side follow the same section. Shared rail vertices keep the mouldings attached.
"""
from dataclasses import dataclass
import math


@dataclass(frozen=True)
class Profile:
    rail: float             # roof shoulder as fraction of sill width
    sill: float             # side glass base, fraction of full car width
    tumble: float           # crown drop at roof rail
    arch: float             # crown height above front and rear headers
    sail: float             # quarter-light cut-off, fraction of rear slope
    post: float             # post in roof span; negative = unbroken side glass
    rake: float             # side light extension into front slope
    belt: float             # side glass base height relative to roof height
    rear_curve: float       # rear slope bowing
    front_curve: float = .14   # windscreen bowing on the centre line
    front_taper: float = .024  # sill narrowing towards the screen foot
    rear_taper: float = -.014  # sill narrowing towards the rear screen foot


PROFILES = {
    # Long nose with a compact, pulled-back cabin; continuous arched fastback;
    # upright touring coupe; high-shouldered pony car; low, cab-forward wedge.
    "crest": Profile(.817, .359, .071, .037, .29, .22, .69, .674, .25),
    "flare": Profile(.800, .363, .076, .055, .65, -.1, .74, .657, .65),
    "ridge": Profile(.812, .371, .061, .034, .42, .23, .75, .670, -.20, .05, -.020, .145),
    "mesa": Profile(.823, .377, .061, .036, .44, .26, .70, .697, .13),
    "ion":   Profile(.769, .374, .046, .025, .23, -.1, .78, .716, .10),
}


def build(exterior, width, roof, rear, rear_header, front_header, front,
          section, body_point, convert, striped):
    """Return shell, per-face material indices, sill weatherstrips and cage stations."""
    p = PROFILES[exterior]
    roof_span = front_header - rear_header
    front_span, back_span = front - front_header, rear_header - rear
    post = rear_header + p.post * roof_span
    a = front_header + p.rake * front_span
    c = rear_header - p.sail * back_span

    def smooth(t):
        t = min(1., max(0., t))
        return t*t*(3.-2.*t)

    # Include all glass/paint transitions explicitly so no trim depends on
    # face-centre quantisation, tessellation density or the Blender version.
    marks = [rear, rear+.075, rear+.105, rear_header-.085, rear_header-.058,
             rear_header, c-.022, c, front_header, front_header+.032,
             front_header+.050, front_header+.176, a, a+.022, front-.095,
             front-.074, front]
    if p.post >= 0:
        marks += [post-.026, post+.026]
    marks = sorted(set(marks))
    rows = [rear]
    for lo, hi in zip(marks, marks[1:]):
        n = max(1, math.ceil((hi-lo)/.025))
        rows.extend(lo+(hi-lo)*i/n for i in range(1, n+1))

    # Each half-profile runs from the roof spine to the inboard belt flange.
    # On the side, a deliberate 4 mm recess ends at the rubber gasket, not
    # at a vertex normal displaced into the neighbouring opaque pillar.
    top_us = [i/18 for i in range(17)] + [.933, .965, .985, 1.]
    side_vs = [.04, .09, .14, .155, .19, .26, .34, .42, .5, .58, .66, .74,
               .81, .87, .89, .93, .98, 1.]
    middle = len(top_us) - 1
    half = middle + len(side_vs) + 1
    stride = half*2 + 1
    verts, faces, slots, stations = [], [], [], []
    seals = [[], []]
    start = body_point(rear, 0., 1.)[1]
    end = body_point(front, 0., 1.)[1]
    for j, x in enumerate(rows):
        f = max(0., (x-front_header)/front_span)
        r = max(0., (rear_header-x)/back_span)
        h = min(1., max(0., (x-rear_header)/roof_span))
        edge = max(f, r)
        # Bow the fastback separately from the windscreen. Rounded header
        # turn-in tends to a straight screen at the foot of the A-pillar.
        crown = roof - p.arch*(2*h-1)**2
        slope = p.front_curve if f else p.rear_curve
        turn = min(1., edge/.22)
        t = edge - .10*(1.-edge)*turn*(2.-turn)
        crown += ((end if f else start)-crown)*(t-slope*t*(1.-t))
        sw = width*p.sill*(1. - p.front_taper*h - p.rear_taper*r)
        w = sw*(p.rail + (.937-p.rail)*smooth(edge))
        body_hw = section(x)[0]
        deck = body_point(x, min(.876, sw/body_hw), 1.)[1]
        base = roof*(p.belt + .032*(1.-h))
        base = max(deck+.015, base)
        # Feather both closures into the real skin including wheel shoulders;
        # the short cowl and rear folds never cross the occupant volume.
        close = smooth((edge-.63)/.37)
        bottom = base + (deck-.018-base)*close
        rail = max(bottom+.042, crown-p.tumble*(1.-.45*edge))
        rail += (deck+.009-rail)*close
        pts = []
        for u in top_us:
            y = crown + (rail-crown)*(.42*u**2 + .58*u**5)
            rim = body_point(x, w*u/body_hw, 1.)[1]
            y += (rim-.011-y)*smooth((edge-.84)/.16)
            pts.append((w*u, y))
        rail = pts[-1][1]
        for v in side_vs:
            inset = .004*smooth((v-.14)/.015)*smooth((.89-v)/.02)
            z = w + (sw-w)*(1.-(1.-v)**1.32) - inset
            y = rail + (bottom-rail)*(v-.045*math.sin(math.pi*v))
            pts.append((z, y))
        pts.append((sw+.013, min(deck-.022,bottom-.009)))
        for side, seal in zip((-1,1), seals):
            seal.extend(convert(x, y, side*(z+.0015)) for z,y in pts[-5:-2])
        stations.append(dict(x=x, y_bottom=bottom-.142, y_top=crown, half_width=sw))
        verts.extend(convert(x, y, -z) for z,y in reversed(pts[1:]))
        verts.extend(convert(x, y, z) for z,y in pts)
        if not j:
            continue
        mid = (rows[j-1]+x)/2
        screen = front_header+.050 < mid < front-.095
        back = rear+.105 < mid < rear_header-.085
        light = c < mid < a and (p.post < 0 or abs(mid-post) > .026)
        for k in range(stride-1):
            i = (j-1)*stride + k
            faces.append((i, i+1, i+stride+1, i+stride))
            b = int(abs(k-half+.5))
            slot = 1  # body paint
            if b < middle:
                u = (top_us[b]+top_us[b+1])*.5
                if u < .933 and (screen or back):
                    slot = 2 if screen and mid < front_header+.176 else 0
                elif (u < .965 and (rear+.075 < mid < rear_header-.058 or
                                    front_header+.032 < mid < front-.074)):
                    slot = 3  # ceramic border
                elif rear_header <= mid <= front_header and striped(u*w/(width*.5)):
                    slot = 2
            elif b < half-1:
                v = side_vs[b-middle]
                if light and .19 <= v <= .87:
                    slot = 0
                elif c-.022 < mid < a+.022 and .09 <= v <= .93:
                    slot = 3
            slots.append(slot)
    seal_faces = [(j*3+k, j*3+k+1, j*3+k+4, j*3+k+3)
                  for j in range(len(rows)-1) for k in range(2)]
    return verts, faces, slots, [(vs, seal_faces) for vs in seals], stations
