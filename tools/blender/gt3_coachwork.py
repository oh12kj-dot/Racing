"""Coach-built GT3 body surfaces. Coordinates are millimetres in the design
tables, then metres with +X forward, Y vertical, +Z to the driver's right.

These are original, photo-informed curves, not homologation points. Each row
describes an actual section of the vehicle. No source mesh, wrapping, scaling
of a donor shell or displacement of vertices from another car is involved.
"""
from bisect import bisect_right
from dataclasses import dataclass
from functools import lru_cache
import math

from gt3_wheelhouse import wheelhouses


@dataclass(frozen=True)
class Design:
    # roof crown, front/rear header, front/rear screen foot, internal belt,
    # rear wing support X, half-width of bonnet centre seam
    cabin: tuple
    # rear and front door shut lines at shoulder and rocker
    doors: tuple
    # outboard bumper sweep, bonnet edge return, tail camber and rear tuck
    ends: tuple
    # x, half-beam, sill height, centre deck, bonnet break, shoulder,
    # side scallop at the pressed character line, rocker extension
    sections: tuple

    def prepare_visual_spec(self, spec):
        """Only called on the generator's private copy. Leave the axles fixed."""
        d = spec["dimensions"]
        axle = d["wheelbase"]*.5
        d["front_overhang"] = .001*self.sections[-1][0] - axle
        d["rear_overhang"] = -.001*self.sections[0][0] - axle
        spec["visual"]["body_profile"]["roof_height"] = self.cabin[0]*.001
        spec["visual"]["rear_wing"]["offset_x"] = .001*self.cabin[6]


# AMG GT3 (2020). A forward radiator, valley on either side of the central
# power dome, raised fender and compact cockpit immediately ahead of the axle.
# The long edge of the side scallop terminates before the rear tyre.
DESIGNS = {
    "crest": Design(
        (1214, -36, -888, 747, -1645, 774, -2110, 468),
        (-880, -721, 595, 491),
        (176, 91, 231, 101),
        ((-2360, 896, 153, 781, 774, 760, 0, 0),
         (-2210, 959, 144, 814, 811, 807, 0, 0),
         (-2000, 985, 121, 833, 835, 854, 4, 0),
         (-1610,1014, 109, 836, 848, 884, 0, 0),
         (-1300,1024, 104, 828, 830, 887, 0, 0),
         (-1080,1007, 101, 803, 805, 863, 5, 4),
         ( -880, 969,  97, 787, 784, 827,12,12),
         ( -664, 931,  93, 765, 769, 799,32,23),
         ( -300, 913,  90, 764, 764, 775,53,27),
         (   90, 917,  89, 765, 759, 763,59,27),
         (  496, 934,  88, 775, 758, 759,45,23),
         (  706, 961,  87, 786, 756, 780,28,17),
         (  903, 996,  90, 794, 755, 816,11, 6),
         ( 1218,1024,  96, 789, 742, 845, 0, 0),
         ( 1490,1019, 101, 777, 727, 835, 0, 0),
         ( 1740, 995, 105, 750, 703, 790, 4, 0),
         ( 2025, 971, 108, 710, 682, 728, 0, 0),
         ( 2186, 947, 109, 670, 650, 675, 0, 0),
         ( 2386, 910, 110, 600, 604, 647, 0, 0))),
}


def smooth(t):
    t = max(0., min(1., t))
    return t*t*(3.-2.*t)


class Rails:
    """Monotone cubics through the authored stations; no cross-car averaging."""

    def __init__(self, table):
        self.knots = tuple(row[0]*.001 for row in table)
        self.rows = tuple(tuple(x*.001 for x in row[1:]) for row in table)
        self.d = tuple(b-a for a,b in zip(self.knots, self.knots[1:]))
        assert min(self.d) > 0
        slopes = [tuple((v-u)/dx for u,v in zip(a,b))
                  for a,b,dx in zip(self.rows, self.rows[1:], self.d)]
        self.tangent = [slopes[0]]
        for a,b in zip(slopes,slopes[1:]):
            self.tangent.append(tuple(2.*u*v/(u+v) if u*v > 0. else 0. for u,v in zip(a,b)))
        self.tangent.append(slopes[-1])

    @lru_cache(maxsize=4096)
    def __call__(self, x):
        i = max(0, min(bisect_right(self.knots, x)-1, len(self.d)-1))
        t = max(0.,min(1.,(x-self.knots[i])/self.d[i]))
        s = smooth(t)
        left, right = self.d[i]*t*(1.-t)**2, -self.d[i]*t*t*(1.-t)
        return tuple(u+(v-u)*s+left*a+right*b for u,v,a,b in
                     zip(self.rows[i], self.rows[i+1], self.tangent[i], self.tangent[i+1]))


class Coachwork:
    def __init__(self, design, spec):
        self.design = design
        self.curves = Rails(design.sections)
        self.tail, self.nose = self.curves.knots[0], self.curves.knots[-1]
        self.wells = wheelhouses(spec)
        self.sweep, self.hem, self.camber, self.tuck = (v*.001 for v in design.ends)
        self.break_u = design.cabin[-1]*.001
        self.axle = spec["dimensions"]["wheelbase"]*.5
        self.upper = [
            (0.,1.),(.102,1.),(.188,1.),(.278,1.),(.371,1.),(self.break_u,1.),
            (.579,1.),(.698,1.),(.791,.998),(.883,.985),(.946,.945),
            (.982,.864),(.998,.767),(1.,.662),(.996,.496),(.990,.271),
            (.984,.139),(.974,0.)]

    def clearance(self, x, z, bottom, outer=False):
        return max(w.roof_at(x,z,bottom,outer) for w in self.wells)

    def point(self, x, u, v):
        beam, sill, centre, edge, crown, scallop, rocker = self.curves(x)
        t = abs(u)
        # Three independent loft strips meet at the bonnet break and
        # arch shoulder. Use a pressed return rather than a balloon section.
        if t <= self.break_u:
            h = centre + (edge-centre)*smooth(t/self.break_u)
        else:
            h = edge + (crown-edge)*smooth((t-self.break_u)/(.786-self.break_u))
        w = beam - scallop*smooth((.76-v)/.362) + (scallop+rocker)*smooth((.355-v)/.266)
        z = u*w
        # Axle-local wheel boxes: rolling contact and suspension are inputs,
        # not shaped by drawing a hole through the finished skin.
        lower = sill
        if abs(abs(x)-self.axle) < .52:
            lateral = abs(z)
            band = (lateral-.014, lateral, lateral+.014)
            lip = max(well.skirt_at(x,sill) for well in self.wells)
            outer = max(lip, *(self.clearance(x,b,sill,True) for b in band))
            inner = max(well.hidden_roof_at(x,b,sill) for well in self.wells for b in band)
            lower = inner + (outer-inner)*smooth((t-.794)/.118)
            h = max(h,lower+.024)
        y = lower + (h-lower)*v
        # Each end returns to the tyre with a tangent along the outer flank.
        # Surface position stays defined at any radial (u,v) on the end face;
        # ducts, LED buckets and bezel lips can therefore query the same skin.
        f = smooth((x-self.axle-.448)/(self.nose-self.axle-.448))
        r = smooth((-x-self.axle-.445)/(-self.tail-self.axle-.445))
        xf = (.048 + self.sweep*t**3 + self.hem*smooth((v-.54)/.48)
              + .016*smooth((.24-v)/.24))
        xr = (.049 + self.camber*t**3.12 + self.tuck*smooth((.52-v)/.52)
              + .031*smooth((v-.63)/.37))
        return x - f*xf + r*xr, y, z

    def door(self, s, front):
        lo, hi = self.design.doors[2:4] if front else self.design.doors[0:2]
        return .001*(lo + (hi-lo)*smooth((s-.27)/.088))
