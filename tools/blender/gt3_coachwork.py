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
from gt3_fidelity import arch_press
from gt3_ridge_tail import shift as ridge_tail_shift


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

    # Upper shoulder return, strongest door break, sill pinch and wing height
    # (in metres). Distinct transverse as well as longitudinal geometry.
    shoulder: tuple = (.883,.985,.946,.945,.982,.864,.998,.767,.996,.496,.990,.271,.984,.139)
    wing: float = 1.166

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
        ((-2360, 901, 135, 803, 792, 756, 0, 0),
         (-2210, 947, 125, 843, 829, 801, 0, 0),
         (-2000, 977, 119, 858, 844, 853, 4, 0),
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
         ( 1218,1022,  96, 801, 732, 844, 0, 0),
         ( 1490,1016, 101, 786, 713, 835, 0, 0),
         ( 1740, 991, 105, 754, 692, 773, 4, 0),
         ( 2025, 967, 101, 694, 651, 714, 0, 0),
         ( 2186, 942, 106, 646, 606, 667, 0, 0),
         ( 2386, 918, 106, 590, 550, 649, 0, 0))),
    # Rear-engine 992 race car: uninterrupted roof arc, high light pods
    # on the outer front fenders and an abrupt, near-vertical rear apron.
    "flare": Design(
        (1244,446,-524,1217,-1580,781,-2120,427),
        (-702,-638,799,703), (238,105,159,71),
        ((-2304,904,128,861,845,812, 0, 0),
         (-2178,956,109,898,869,865, 0, 0),
         (-2020,982,108,902,867,884, 0, 0),
         (-1760,1001,98,851,849,929, 0, 0),
         (-1380,1023,92,826,833,918, 0, 0),
         (-1150,1017,94,806,809,923, 6, 0),
         ( -976,992,93,784,790,890,18, 5),
         ( -795,949,92,770,771,846,38,19),
         ( -641,919,92,761,758,806,59,31),
         ( -165,906,91,750,742,779,36,23),
         (  402,914,88,739,724,773,22,17),
         (  752,960,93,731,710,806, 9, 4),
         ( 1044,986,94,727,705,843, 0, 0),
         ( 1310,1019,99,709,662,879, 0, 0),
         ( 1599,1013,95,653,624,842, 0, 0),
         ( 1840,992,92,585,563,787, 0, 0),
         ( 2117,959,94,494,497,738, 0, 0),
         ( 2315,925,92,436,452,683, 0, 0)),
        (.866,.983,.923,.940,.966,.849,.992,.733,.993,.455,.984,.247,.977,.111), 1.214),

    # Front-engine M4 GT3 EVO: high cowl and broad, nearly level shoulder,
    # crisp belt and a long squared deck dropping behind the rear glass.
    "ridge": Design(
        (1302,-4,-970,935,-2090,845,-2285,398),
        (-665,-560,738,712),(145,59,132,92),
        ((-2680,962,142,908,902,848, 0, 0),
         (-2480,990,137,922,914,850, 0, 0),
         (-2290,1006,115,930,918,841, 0, 0),
         (-1990,1014,103,930,916,823, 0, 0),
         (-1650,1004,103,900,896,815, 0, 0),
         (-1385,994,99,880,878,822, 4, 0),
         (-1104,1000,95,868,868,858, 6, 3),
         ( -896,973,91,862,864,880,12, 9),
         ( -539,935,96,850,852,866,28,16),
         (   44,916,92,842,838,840,35,21),
         (  557,921,92,850,838,814,30,17),
         (  859,948,89,868,848,797,16,13),
         ( 1021,983,92,878,856,784, 5, 6),
         ( 1390,1017,98,865,838,776, 0, 0),
         ( 1650,1016,99,833,802,757, 0, 0),
         ( 1910,1016,96,762,735,694, 0, 0),
         ( 2090,1000,99,697,674,630, 0, 0),
         ( 2320,965,99,597,580,560, 0, 0)),
        (.896,.958,.965,.931,.991,.912,1.,.840,.990,.484,.996,.221,.995,.147), 1.272),

    # Mustang GT3: long rising hood, deep-set horizontal brow, notchback
    # quarters and a pronounced flare before the rear wheel opening.
    "mesa": Design(
        (1250,117,-996,880,-1870,827,-2130,493),
        (-849,-765,700,635),(138,47,110,56),
        ((-2315,956,114,907,900,877, 0, 0),
         (-2174,987,110,934,933,925, 0, 0),
         (-1925,1006,102,917,915,949, 0, 0),
         (-1636,1012,94,888,896,951, 0, 0),
         (-1326,1016,98,867,876,953, 0, 0),
         (-1022,998,99,837,839,919,10, 6),
         ( -863,956,91,814,814,877,25,11),
         ( -574,925,92,808,801,828,35,17),
         ( -206,921,95,799,798,819,42,24),
         (  212,928,92,799,795,816,39,19),
         (  674,960,94,812,795,821,28,14),
         (  918,998,96,830,808,852, 5, 2),
         ( 1329,1015,95,862,786,888, 0, 0),
         ( 1662,1001,93,846,775,857, 0, 0),
         ( 1974,982,90,804,732,790, 0, 0),
         ( 2207,968,91,744,704,741, 0, 0),
         ( 2405,946,91,682,673,685, 0, 0)),
        (.895,.995,.946,.982,.989,.951,.999,.814,.987,.528,.998,.275,.997,.164),1.205),

    # Huracan GT3 EVO2: cab-forward screen, rising hip blades leading into
    # the angular engine cover, wide flat shoulders and a low spear nose.
    "ion": Design(
        (1140,576,-405,1417,-1520,761,-2026,514),
        (-633,-486,798,689),(213,79,135,107),
        ((-2220,937,136,802,795,784, 0, 0),
         (-2054,981,120,844,850,837, 0, 0),
         (-1883,1005,99,872,875,902, 0, 0),
         (-1508,1021,95,873,868,886, 0, 0),
         (-1260,1020,91,842,835,891, 4, 1),
         (-1024,1014,95,816,813,883,23, 9),
         ( -811,988,93,793,789,856,52,17),
         ( -559,963,91,769,760,824,78,40),
         ( -274,938,88,742,728,785,61,39),
         (   90,934,87,712,705,755,48,26),
         (  394,947,89,703,695,751,29,16),
         (  809,972,88,695,683,776,13, 6),
         ( 1124,1012,91,676,662,799, 0, 0),
         ( 1327,1021,94,657,650,803, 0, 0),
         ( 1510,1002,89,627,638,783, 0, 0),
         ( 1740,989,91,558,570,705, 0, 0),
         ( 2029,974,89,473,491,607, 0, 0),
         ( 2324,921,89,382,410,547, 0, 0)),
        (.902,.992,.966,.987,.994,.966,1.,.821,.967,.439,.996,.222,.998,.162),1.113),
}


def smooth(t):
    t = max(0., min(1., t))
    return t*t*(3.-2.*t)


def quarter_ramp(t, shoulder):
    """C2 step with a bounded central derivative of 1 / (1 - shoulder).

    A cubic smoothstep is 1.5 times steeper at mid span. On a tightly
    wrapped bumper this can send rows backwards past the previous row.
    Integrate a smoothstep at each end, retaining the exact end positions.
    """
    t = max(0., min(1., t))
    d = min(t, 1.-t)
    if d < shoulder:
        a = d / shoulder
        y = shoulder*a**3*(1.-.5*a)
    else:
        y = d - .5*shoulder
    y /= 1.-shoulder
    return y if t <= .5 else 1.-y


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
        self.name = spec["name"]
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

        if self.name == "GT Ridge":
            # The bonnet shut line runs just inboard of the lamps, well
            # outside the crease that shapes the bonnet itself.
            self.upper[1:9] = [(.16,1.),(.32,1.),(.47,1.),(.61,1.),(.735,1.),
                               (.768,1.),(.808,1.),(.852,.990)]

        # Each break belongs to the corresponding hand-drawn cross section.
        self.upper[9:13] = list(zip(design.shoulder[:8:2],design.shoulder[1:8:2]))
        self.upper[14:17] = list(zip(design.shoulder[8::2],design.shoulder[9::2]))

    def clearance(self, x, z, bottom, outer=False):
        return max(w.roof_at(x,z,bottom,outer) for w in self.wells)

    def point(self, x, u, v):
        beam, sill, centre, edge, crown, scallop, rocker = self.curves(x)
        t = abs(u)
        # Unlike the scalloped door, the lower quarter behind the rear
        # wheel is a single pressed face. Fair the sill into the bumper
        # outboard of the vents; retain the upper shelf and wheel cut.
        wrap = 0.
        if self.name in ("GT Ion","GT Mesa") and x < -self.axle-.31 and t > .86 and v < .69:
            outer = smooth((t-.86)/.106)
            weight = outer*.815*smooth((-x-self.axle-.31)/.154)*smooth((.69-v)/.13)
            flank = .976+.023*smooth(v/.67)
            t += (flank-t)*weight
            u = math.copysign(t,u)
            wrap = outer*smooth((.60-v)/.30)
        # Three independent loft strips meet at the bonnet break and
        # arch shoulder. Use a pressed return rather than a balloon section.
        if t <= self.break_u:
            h = centre + (edge-centre)*smooth(t/self.break_u)
        else:
            h = edge + (crown-edge)*smooth((t-self.break_u)/(.786-self.break_u))
        w = beam - scallop*smooth((.76-v)/.362) + (scallop+rocker)*smooth((.355-v)/.266)
        # Die-formed belt and rocker: the cut lines rise towards each
        # rear wheel. The stamping fades before either swept wheelhouse.
        door = smooth((self.axle-abs(x)-.437)/.246)*smooth((t-.84)/.15)
        if door:
            heights = {
                "GT Crest": (.688,.049,.031,.240,.031,.018),
                "GT Flare": (.591,.037,.015,.306,.077,.022),
                "GT Ridge": (.701,.055,.025,.292,.047,.029),
                "GT Mesa":  (.734,.074,.029,.298,.038,.024),
                "GT Ion":   (.716,.101,.020,.308,.126,.036),
            }
            h0,rise,bite,h1,rake,low = heights[self.name]
            belt = v - h0 + x*rise
            sill_line = v - h1 + x*rake
            w -= door*(bite*smooth(-belt/.119)*smooth((v-.331)/.21)
                       + low*smooth(sill_line/.098)*smooth((.526-v)/.18))
        z = arch_press(self.name, t, x, v, self.axle, beam, u*w)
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
        if self.name=="GT Ridge" and x < -.9 and t > .5:
            # The rear haunch leans in above the tyre up to the shoulder crease.
            z *= 1.-.050*smooth((v-.42)/.50)*smooth((-x-.9)/.25)*smooth((t-.5)/.4)
        # Each end returns to the tyre with a tangent along the outer flank.
        # Surface position stays defined at any radial (u,v) on the end face;
        # ducts, LED buckets and bezel lips can therefore query the same skin.
        f = smooth((x-self.axle-.448)/(self.nose-self.axle-.448))
        r = smooth((-x-self.axle-.445)/(-self.tail-self.axle-.445))
        xf = (.048 + self.sweep*t**3 + self.hem*smooth((v-.54)/.48)
              + .016*smooth((.24-v)/.24))
        if self.name=="GT Ridge":
            # Short nose: bound the wrap or the corner folds behind itself.
            f = quarter_ramp((x-self.axle-.405)/(self.nose-self.axle-.405), .20)
        if f:
            # Local apron reveals in the *same* skin as the front wings.
            # Lateral and vertical aperture dimensions stay single-valued.
            corner = smooth((t-.50)/.44)
            base = smooth((.40-v)/.31)
            brow = smooth((v-.65)/.29)
            if self.name=="GT Crest":
                xf += .055*corner + .047*base*corner - .028*(1.-corner)*(1.-brow)
            elif self.name=="GT Flare":
                xf += .095*brow*corner + .047*base - .045*(1.-corner)*(1.-brow)
            elif self.name=="GT Ridge":
                xf += .080*corner*(1.-brow) + .024*base - .028*(1.-corner)
            elif self.name=="GT Mesa":
                xf += .065*smooth((.67-v)/.18)*smooth((v-.3)/.20) + .054*corner*base
            else:
                xf += .082*(1.-brow)*corner + .051*base - .034*(1.-corner)*brow
        xr = (.049 + self.camber*t**3.12 + self.tuck*smooth((.52-v)/.52)
              + .031*smooth((v-.63)/.37))
        if r:
            # Taper the extremities back into the side. These bends
            # continue through the shelf rather than adding fascia patches.
            # Separate shoulder, light shelf, lower return and wheel wake.
            # r vanishes before the wheel sweep. The coordinates are shared
            # by the deck, vents, LED seats, diffuser lip and painted returns.
            below = smooth((.71-v)/.51)
            side = smooth((t-.47)/.44)
            toe = smooth((.36-v)/.36)
            if self.name=="GT Crest":
                # Rounded rear quarters flowing around the light blades;
                # lower carbon return cut in under the broad bumper.
                xr = (.039+.284*t**2.5+.092*below+.073*toe
                      +.057*smooth((v-.857)/.14)-.024*side*below)
                z *= 1.-r*(.048*below+.033*toe+.023*smooth((v-.82)/.18))
                y += r*(.059*toe+.046*side*below)
            elif self.name=="GT Flare":
                # Continuous convex haunch with an undercut beneath the
                # light blade. The deck curves into the rear window.
                xr = (.031 + .265*t**2.25 + .090*below
                      + .073*toe + .058*smooth((v-.816)/.184))
                z *= 1.-r*(.042*below+.060*toe+.020*smooth((v-.78)/.22))
                y += r*(.081*toe+.053*side*below-.028*(1.-side)*v**4)
            elif self.name=="GT Ridge":
                # M4: double break on the painted bumper. A tucked middle
                # section catches a separate highlight above the carbon tray.
                # Upright lamp and boot-lid face, then a carbon bumper that
                # stands proud low down. In plan the corners sweep forward
                # hard, which needs the bounded ramp to avoid a fold.
                xr = (.140 + .025*math.exp(-((v-.80)/.09)**2) - .115*(1.-.50*t**4)*smooth((.58-v)/.24)
                      + .075*smooth((.30-v)/.26) + .21*t**1.4 + .10*t**8)
                r = quarter_ramp((-x-self.axle-.445)/(-self.tail-self.axle-.445), .15)
                z *= 1.-r*(.019*below+.053*toe)
                y += r*(.056*toe+.061*side*smooth((.44-v)/.44))
            elif self.name=="GT Mesa":
                # Racing Mustang: raised lower corners, gently recessed
                # vertical returns outboard of the diffuser and swept deck.
                rib = math.exp(-((t-.834)/.114)**2)
                xr = (.029 + .188*t**4.1 + .089*below + .096*toe
                      + .044*rib*below + .056*smooth((v-.87)/.13))
                z *= 1.-r*(.046*below+.050*toe)
                y += r*(.084*toe+.056*side*below)
            elif self.name=="GT Ion":
                # Low mid-engine stern. Sweep the corner upwards along
                # the diagonal from the exhaust bridge to the wheel outlet.
                diagonal = smooth((.85-.54*t-v)/.28)
                xr = (.022 + .195*t**3.1 + .104*below + .060*toe
                      + .036*diagonal + .061*smooth((v-.815)/.185))
                z *= 1.-r*(.031*below+.048*toe)
                y += r*(.065*toe+.073*side*below-.033*v**4)
            # Rolled joint under the tail plate and a reverse deck lip.
            # Width and depth are limited by the 30-step pressed end cap.
            crease = {"GT Crest": .645,"GT Flare": .699,"GT Ridge": .677,
                      "GT Mesa": .718,"GT Ion": .688}[self.name]
            xr += .017 * math.exp(-((v-crease-.054*t**3)/.041)**2)
            xr -= (.006 if self.name=="GT Ridge" else .023) * math.exp(-((v-.935)/.043)**2)*(1.-t**4)
            if wrap:
                # Keep the diffuser and inboard lamp pockets fixed. Spread
                # the sweep along the quarter instead of over the central
                # rows; ease back only the outermost toe of the bumper.
                position = (-x-self.axle-.445)/(-self.tail-self.axle-.445)
                ramp = quarter_ramp(position, .145 if self.name=="GT Ion" else .155)
                xr -= (.032 if self.name=="GT Ion" else .018)*wrap*smooth((.37-v)/.37)
                r += wrap*(ramp-r)
        x += r*xr - f*xf
        if self.name=="GT Ridge" and .45 < x < 1.95 and y > .71:
            # The fender crown falls away outboard above the rear of the arch
            # and dips ahead of the axle, as the louvre rows show.
            a = abs(z)
            rear = smooth((x-.45)/.60)*(1.-smooth((x-1.05)/.32))
            axle = smooth((x-1.20)/.15)*smooth((1.62-x)/.15)
            front = smooth((x-1.50)/.17)*smooth((1.95-x)/.25)
            dy = (-.033*rear*smooth((a-.835)/.13) - .023*front
                  + axle*(.007-.021*smooth((a-.86)/.17)))
            # The arch lip itself keeps its measured height.
            y += dy*smooth((y-.71)/.055)*smooth((a-.70)/.10)
        if self.name=="GT Ridge" and x < -1.68:
            # Behind the wheel the body draws in above a crease that falls
            # from the tip of the tail lamp to the bumper corner. The lamp
            # wraps along that inner wall; the bumper keeps its full width.
            wall = .840 - .024*smooth((-x-1.90)/.24) - .034*smooth((-x-2.13)/.25)
            crease = .722 - .085*smooth((-x-1.86)/.42)
            # Outboard of the diffuser the panel stops well above the floor and
            # its lower edge rises rearwards, leaving the back of the tyre open.
            foot = lower + (r*(.056+.061*smooth((t-.47)/.44)) if r else 0.)
            low = .262 + .083*smooth((-x-1.84)/.40)
            if foot < low and y < .48:
                lift = smooth((-x-1.80)/.08)*smooth((t-.70)/.12)
                y += lift*(low-foot)*(.48-y)/(.48-foot)
            y += .048*smooth((-x-1.68)/.21)*smooth((v-.84)/.07)*smooth((t-.80)/.12)
            z *= 1.-(1.-min(1.,wall/(beam*.975)))*smooth((-x-1.68)/.21)*smooth((y-crease+.055)/.085)
            # Boot face and rear corners, placed fore and aft by the measured points.
            x += ridge_tail_shift(x,y,z)
        return x, y, z

    def locate(self, station, lateral, height):
        """Design coordinates (u, v) of a photographed point on an end face, mm."""
        z, y = lateral*.001, height*.001
        beam, sill, centre = self.curves(station)[:3]
        u, v = z/beam, (y-sill)/(centre-sill)
        for _ in range(40):
            _, y0, z0 = self.point(station,u,v)
            _, yu, zu = self.point(station,u+1.e-4,v)
            _, yv, zv = self.point(station,u,v+1.e-4)
            a, b, c, d = zu-z0, zv-z0, yu-y0, yv-y0
            det = a*d-b*c
            if abs(det) < 1.e-14:
                break
            du = 1.e-4*((z-z0)*d-(y-y0)*b)/det
            dv = 1.e-4*((y-y0)*a-(z-z0)*c)/det
            u += max(-.05,min(.05,du))
            v += max(-.05,min(.05,dv))
            if abs(du)+abs(dv) < 1.e-7:
                break
        _, y0, z0 = self.point(station,u,v)
        if abs(y-y0)+abs(z-z0) > .001:
            raise ValueError((self.name,"cannot seat photographed point",lateral,height,u,v))
        return u, v

    def door(self, s, front):
        lo, hi = self.design.doors[2:4] if front else self.design.doors[0:2]
        return .001*(lo + (hi-lo)*smooth((s-.27)/.088))
