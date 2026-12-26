"""GT3 bodies fitted to measured photographs.

A plain loft gives the panels their parameters (station, girth) and carries no
styling of its own. A smooth displacement field, solved from triangulated
points, edges and outlines, then carries it onto the measured car
(docs/car-references/gt3/MEASURE-GT3.md). The field is defined in space, so the
cabin, the body and every query of the skin move together.

Metres, +X forward, +Y up, +Z right. The field is symmetric about Z = 0.
"""
import json
import math
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path

from gt3_coachwork import Coachwork, Rails, quarter_ramp, smooth


class Field:
    """Uniform cubic B-spline displacement on a regular grid."""

    def __init__(self, data):
        self.origin, self.step, self.shape = data["origin"], data["step"], data["shape"]
        self.c = [v*1.e-4 for v in data["coefficients"]]    # tenths of a millimetre

    @classmethod
    def load(cls, name):
        path = Path(__file__).with_name("gt3_fields") / (name+".json")
        return cls(json.loads(path.read_text())) if path.exists() else None

    @staticmethod
    def weights(t):
        s = 1.-t
        return (s*s*s/6., (3.*t*t*t-6.*t*t+4.)/6., (3.*s*s*s-6.*s*s+4.)/6., t*t*t/6.)

    def __call__(self, x, y, z):
        a, (nx, ny, nz) = abs(z), self.shape
        cell = []
        for q, o, n in ((x, self.origin[0], nx), (y, self.origin[1], ny), (a, self.origin[2], nz)):
            f = max(0., min(n-3.0001, (q-o)/self.step))
            i = int(f)
            cell.append((i, self.weights(f-i)))
        (i, wx), (j, wy), (k, wz) = cell
        dx = dy = dz = 0.
        c = self.c
        for p in range(4):
            for q in range(4):
                w = wx[p]*wy[q]
                base = 3*(((i+p)*ny+j+q)*nz+k)
                for r in range(4):
                    b, v = base+3*r, w*wz[r]
                    dx += v*c[b]
                    dy += v*c[b+1]
                    dz += v*c[b+2]
        return x+dx, y+dy, math.copysign(a+dz, z) if z else 0.


@dataclass(frozen=True)
class Body:
    # x, half-beam, sill, centre deck, deck at the seam, shoulder (mm)
    sections: tuple
    # x, lateral position of the bonnet / engine-lid seam (mm)
    seam: tuple
    # forward sweep of the front face and of the tail: centre, amount, exponent, top roll
    front: tuple
    back: tuple
    # rear face, forward of its rearmost point: (height fraction, set-back mm)
    fascia: tuple
    # extra sweep of the lid and lip towards the haunch: amount (m), start and run (w)
    lip: tuple
    # door shut lines: (height, x) from the shoulder down (mm)
    door_front: tuple
    door_rear: tuple
    # cabin edges by station (x, lateral, height): top and foot of the side glass
    glass_top: tuple
    glass_foot: tuple
    # centre line of screen, roof and backlight (x, height)
    crown: tuple
    # lateral edge of windscreen and backlight (x, half-width)
    screen_edge: tuple
    # forward bow in plan of the row at each station (x, bow)
    bow: tuple
    # stations: backlight foot and head, windscreen head, end of sun strip, foot
    marks: tuple
    # where the backlight and its pillars sink into the deck: x, lateral, height
    deck: tuple
    # side opening and the glass within it: rear end, rear and front of the glass, front end
    side: tuple = (-1190, -1130, 420, 570)
    # stations between which the rear pillar changes to a hollow flank that runs out level on the haunch
    hollow: tuple = ()
    # extra body stations (m) behind the front wheel
    stations: tuple = ()
    # how far the hidden lower edge of the cabin reaches under its foot: x, depth
    tuck: tuple = ((0, 75), (1, 75))
    # keep the shoulder rounding clear of the steep ends of the wheel arches
    even_shoulder: bool = False
    # how far the foot of the side glass stands ahead of its top: station, shift
    rake: tuple = ((0, 0), (1, 0))
    # an opaque cover instead of a rear window
    cover: bool = False
    # the wings lie close over the real tyre profile instead of the wider liner envelope
    snug: bool = False


BODIES = {
    "GT Crest": Body(
        ((-2360, 960, 125, 880, 845, 640),
         (-2200, 1000, 120, 900, 850, 760),
         (-2000, 1020, 115, 940, 860, 800),
         (-1800, 1040, 110, 900, 860, 830),
         (-1600, 1048, 105, 880, 855, 848),
         (-1315, 1050, 95, 880, 865, 860),
         (-1100, 1042, 85, 880, 865, 855),
         (-900, 1010, 85, 870, 860, 850),
         (-700, 990, 85, 870, 860, 850),
         (-400, 985, 85, 860, 850, 835),
         (0, 980, 85, 855, 845, 825),
         (380, 978, 85, 855, 845, 815),
         (600, 985, 85, 850, 835, 800),
         (820, 1030, 85, 840, 825, 790),
         (1000, 1042, 90, 830, 815, 785),
         (1315, 1048, 110, 795, 785, 775),
         (1600, 1040, 115, 745, 735, 740),
         (1850, 1015, 115, 680, 675, 700),
         (2050, 1000, 115, 610, 615, 650),
         (2210, 990, 115, 520, 540, 560)),
        ((-2360, 510), (-2080, 526), (-1700, 560), (-1300, 640), (-900, 690), (0, 740), (380, 755),
         (900, 735), (1240, 710), (1470, 690), (1660, 660), (1810, 610), (1960, 520), (2210, 400)),
        (.02, .44, 3.2, .06), (.0, .50, 5.0, .0),
        ((1., 105), (.95, 118), (.90, 122), (.84, 90), (.75, 60), (.66, 20), (.60, 0), (.50, 10), (.40, 65),
         (.31, 90), (0., 110)),
        (.0, .34, .34),
        ((840, 330), (769, 341), (719, 358), (682, 364), (600, 376), (494, 389), (391, 383), (333, 368), (200, 350)),
        ((900, -600), (200, -600)),
        ((380, 750, 862), (250, 735, 885), (120, 715, 915), (40, 697, 950), (-55, 675, 990), (-160, 648, 1045),
         (-260, 628, 1097), (-370, 612, 1128), (-480, 605, 1143), (-590, 603, 1156), (-705, 602, 1155),
         (-820, 606, 1138), (-930, 612, 1125), (-1040, 616, 1113), (-1150, 622, 1095), (-1260, 640, 1050),
         (-1330, 700, 978), (-1400, 780, 905), (-1500, 840, 863), (-1650, 850, 842), (-1800, 840, 812)),
        ((380, 758, 855), (200, 770, 862), (0, 775, 868), (-300, 778, 871), (-700, 777, 878), (-900, 772, 888),
         (-1050, 765, 900), (-1150, 755, 915), (-1250, 738, 945), (-1330, 705, 972), (-1400, 782, 899),
         (-1500, 842, 857), (-1650, 852, 836), (-1800, 842, 806)),
        ((520, 800), (430, 862), (338, 925), (235, 989), (126, 1044), (27, 1110), (-86, 1180), (-202, 1220),
         (-323, 1234), (-443, 1252), (-573, 1262), (-695, 1271), (-817, 1269), (-938, 1259), (-1068, 1241),
         (-1187, 1217), (-1303, 1182), (-1414, 1136), (-1537, 1092), (-1651, 1049), (-1763, 1004), (-1874, 962)),
        ((380, 725), (200, 650), (0, 575), (-200, 540), (-1150, 505), (-1800, 500)),
        ((380, 110), (200, 90), (0, 60), (-400, 0), (-1150, -20), (-1800, -60)),
        (-1800, -1150, -200, 0, 380),
        ((-2030, 0, 934), (-2025, 200, 931), (-2010, 350, 922), (-1995, 450, 908), (-1970, 540, 876),
         (-1930, 640, 842), (-1890, 740, 812), (-1850, 830, 780)),
        (-1330, -840, 40, 100), (-1330, -1450), (.862, .870, .878, .886, .900),
        ((-1500, 75), (-1420, 95), (-1330, 125), (-1250, 110), (-1150, 75))),
    "GT Flare": Body(
        ((-2420, 960, 240, 860, 850, 620),
         (-2200, 1000, 200, 890, 870, 680),
         (-1900, 1030, 180, 900, 885, 775),
         (-1600, 1045, 180, 920, 905, 845),
         (-1250, 1050, 185, 940, 905, 850),
         (-900, 1035, 185, 910, 885, 845),
         (-700, 990, 195, 880, 865, 840),
         (-450, 900, 205, 860, 850, 835),
         (0, 895, 205, 850, 840, 825),
         (450, 900, 205, 840, 825, 810),
         (700, 915, 200, 845, 825, 790),
         (850, 965, 195, 845, 820, 780),
         (1050, 1040, 180, 830, 800, 780),
         (1300, 1050, 160, 790, 770, 775),
         (1550, 1030, 145, 730, 725, 760),
         (1800, 1010, 140, 660, 660, 700),
         (2050, 1000, 140, 590, 590, 620),
         (2270, 990, 140, 520, 520, 540)),
        ((-2420, 460), (-1700, 450), (-1400, 500), (-1000, 520), (600, 600), (900, 610),
         (1400, 575), (1545, 547), (1828, 469), (2092, 385), (2270, 330)),
        (.02, .44, 3.2, .06), (.0, .50, 5.0, .0),
        ((1., 200), (.95, 198), (.87, 232), (.80, 236), (.75, 240), (.70, 205), (.65, 140), (.59, 75), (.52, 20),
         (.45, 5), (.36, 60), (.10, 110), (0., 130)),
        (.27, .34, .34),
        ((840, 612), (791, 655), (745, 685), (692, 713), (600, 740), (300, 742), (150, 735)),
        ((845, -492), (814, -513), (775, -531), (733, -542), (684, -542), (644, -537), (593, -515),
         (523, -485), (442, -447), (392, -418), (349, -388), (309, -350), (266, -295), (236, -240), (200, -160)),
        ((620, 726, 815), (570, 754, 812), (520, 749, 839), (450, 735, 894), (370, 715, 948), (280, 693, 1000),
         (180, 663, 1053), (80, 640, 1094), (-20, 624, 1123), (-120, 613, 1138), (-220, 607, 1143),
         (-350, 603, 1140), (-500, 602, 1129), (-650, 600, 1110), (-800, 604, 1078), (-950, 612, 1037),
         (-1070, 618, 997), (-1140, 624, 967), (-1190, 636, 935), (-1420, 610, 920)),
        ((620, 727, 813), (570, 756, 806), (400, 767, 812), (200, 779, 814), (0, 782, 821), (-200, 778, 829),
         (-400, 769, 838), (-600, 752, 848), (-800, 726, 860), (-950, 704, 871), (-1080, 675, 888),
         (-1140, 660, 900), (-1190, 638, 930), (-1420, 612, 915)),
        ((780, 840), (620, 925), (450, 1015), (300, 1095), (170, 1165), (60, 1215), (-60, 1245), (-190, 1258),
         (-320, 1258), (-450, 1255), (-570, 1250), (-700, 1240), (-830, 1220), (-960, 1190), (-1080, 1153),
         (-1210, 1112), (-1340, 1066), (-1460, 1022), (-1590, 975)),
        ((620, 719), (527, 697), (471, 682), (410, 668), (358, 656), (298, 646), (240, 636), (150, 612), (0, 580),
         (-830, 503), (-1420, 501)),
        ((620, 150), (300, 110), (0, 60), (-400, 0), (-830, -30), (-1420, -110)),
        (-1420, -880, 90, 318, 620),
        ((-1628, 0, 951), (-1626, 200, 949), (-1612, 330, 936), (-1578, 444, 922), (-1530, 500, 908), (-1480, 545, 903),
         (-1440, 590, 900))),
    "GT Mesa": Body(
        ((-2470, 795, 125, 890, 882, 830),
         (-2300, 840, 120, 926, 895, 865),
         (-2100, 888, 115, 941, 907, 885),
         (-1850, 952, 110, 955, 904, 888),
         (-1700, 1003, 104, 962, 916, 882),
         (-1550, 1018, 99, 962, 940, 890),
         (-1360, 1020, 95, 1000, 996, 893),
         (-1250, 1016, 91, 1024, 1026, 892),
         (-1100, 1010, 85, 965, 968, 880),
         (-960, 976, 85, 920, 928, 862),
         (-900, 960, 85, 905, 912, 855),
         (-700, 900, 85, 885, 875, 830),
         (-300, 885, 85, 880, 870, 825),
         (200, 890, 85, 880, 870, 820),
         (560, 900, 85, 885, 865, 815),
         (760, 955, 85, 888, 860, 810),
         (950, 1000, 85, 882, 850, 800),
         (1150, 1025, 90, 878, 840, 795),
         (1360, 1040, 105, 868, 815, 780),
         (1600, 1008, 110, 845, 793, 745),
         (1720, 998, 110, 822, 765, 690),
         (1850, 948, 110, 790, 722, 600),
         (2050, 866, 110, 745, 690, 555),
         (2270, 765, 110, 615, 605, 530)),
        ((-2470, 600), (-2250, 652), (-2000, 665), (-1700, 756), (-1550, 740), (-1400, 703), (-1260, 674), (-1180, 696), (-1050, 718), (-900, 736), (0, 775), (500, 780),
         (900, 840), (1250, 835), (1440, 820), (1600, 808), (1750, 791), (1900, 773), (1985, 757), (2100, 640), (2270, 420)),
        (.02, .22, 3.0, .04), (.0, .24, 4.0, .0),
        ((1., 85), (.96, 40), (.93, 40), (.89, 75), (.85, 145), (.82, 142), (.77, 105), (.72, 68), (.66, 40), (.60, 45),
         (.48, 60), (.36, 40), (.28, 40), (0., 110)),
        (.040, .0, .75),
        ((850, 585), (772, 599), (710, 610), (638, 610), (566, 610), (493, 603), (420, 594), (346, 588), (278, 574), (229, 559)),
        ((893, -700), (792, -735), (741, -743), (650, -735), (560, -690), (475, -659), (408, -650), (342, -615), (281, -587), (260, -578)),
        ((650, 762, 868), (560, 755, 884), (440, 748, 905), (320, 741, 985), (250, 722, 1023), (167, 710, 1074), (75, 687, 1112),
         (-30, 672, 1160), (-150, 664, 1185), (-300, 660, 1196), (-420, 662, 1194), (-560, 664, 1181), (-650, 662, 1170),
         (-760, 660, 1156), (-850, 658, 1139), (-940, 658, 1122), (-1030, 660, 1103), (-1130, 664, 1083), (-1230, 659, 1054),
         (-1270, 666, 1036), (-1400, 700, 985), (-1550, 740, 940), (-1700, 760, 915), (-1900, 760, 895), (-2020, 750, 885)),
        ((650, 775, 862), (440, 778, 880), (200, 779, 884), (-2, 779, 887), (-190, 768, 885), (-400, 765, 888), (-500, 758, 890),
         (-672, 750, 897), (-786, 748, 908), (-908, 735, 925), (-1050, 718, 955), (-1179, 696, 991), (-1250, 676, 1025),
         (-1270, 672, 1032), (-1400, 703, 979), (-1550, 742, 934), (-1700, 762, 909), (-1900, 762, 889), (-2020, 752, 879)),
        ((910, 872), (860, 880), (779, 910), (702, 950), (628, 998), (552, 1043), (476, 1088), (403, 1132), (326, 1169), (232, 1205),
         (150, 1231), (65, 1254), (-20, 1272), (-107, 1285), (-194, 1295), (-296, 1301), (-384, 1300), (-472, 1298),
         (-561, 1291), (-648, 1281), (-736, 1271), (-837, 1252), (-930, 1231), (-1030, 1204), (-1121, 1157), (-1354, 1094),
         (-1567, 1031), (-1703, 986), (-1877, 942), (-2020, 925)),
        ((650, 745), (540, 742), (424, 720), (302, 702), (160, 665), (20, 580), (-150, 560), (-1000, 560), (-2020, 545)),
        ((650, 255), (440, 200), (240, 140), (20, 70), (-400, 20), (-1000, -20), (-2020, -60)),
        (-1570, -1030, 20, 235, 650),
        ((-1745, 0, 972), (-1740, 200, 971), (-1728, 380, 965), (-1705, 500, 950), (-1672, 600, 927), (-1630, 700, 897), (-1610, 760, 880)),
        (-1265, -1225, 440, 620), (-1270, -1500), (.60, .66, .72, .78, .84, .90, .96, 1.02), even_shoulder=True),
    "GT Ion": Body(
        ((-2090, 960, 130, 876, 866, 740),
         (-1900, 990, 125, 874, 868, 790),
         (-1700, 1010, 120, 870, 866, 815),
         (-1500, 1025, 115, 865, 862, 820),
         (-1310, 1028, 110, 862, 858, 815),
         (-1100, 1025, 105, 855, 848, 800),
         (-900, 1015, 100, 845, 835, 775),
         (-700, 990, 95, 830, 812, 750),
         (-500, 935, 85, 815, 800, 735),
         (-300, 920, 80, 810, 790, 725),
         (0, 920, 78, 805, 780, 705),
         (300, 925, 72, 800, 765, 690),
         (600, 935, 72, 790, 745, 690),
         (800, 960, 80, 780, 770, 730),
         (950, 1010, 90, 790, 780, 740),
         (1100, 1020, 90, 800, 782, 745),
         (1310, 1018, 95, 798, 760, 715),
         (1500, 1016, 100, 762, 728, 695),
         (1650, 1012, 105, 712, 690, 665),
         (1800, 1005, 108, 655, 650, 635),
         (1900, 1000, 110, 610, 612, 600),
         (2000, 990, 110, 562, 585, 575),
         (2100, 980, 110, 515, 540, 520),
         (2200, 972, 110, 462, 470, 450),
         (2300, 965, 110, 400, 392, 385),
         (2400, 960, 110, 345, 345, 350)),
        ((-2090, 440), (-2024, 440), (-1788, 470), (-1520, 520), (-1064, 640), (-770, 660), (-440, 710), (0, 785), (600, 800),
         (900, 810), (1143, 790), (1300, 770), (1490, 720), (1630, 670), (1800, 600), (1910, 523), (2133, 441), (2165, 425), (2400, 380)),
        (.0, .44, 1.8, .04), (.0, .26, 3.2, .0),
        ((1., 20), (.95, 40), (.90, 80), (.82, 95), (.70, 90), (.64, 40), (.55, 20), (.46, 35), (.34, 80), (.23, 110), (0., 130)),
        (.0, .34, .34),
        ((735, 815), (700, 835), (655, 865), (589, 882), (372, 878), (186, 855)),
        ((811, -316), (775, -388), (733, -460), (717, -475), (650, -478), (600, -462), (490, -410), (440, -380), (370, -340), (322, -305),
         (247, -245), (228, -150)),
        ((1143, 813, 795), (1000, 780, 836), (880, 755, 870), (760, 742, 907), (590, 730, 962), (430, 715, 1003), (281, 700, 1032), (140, 684, 1048),
         (0, 670, 1052), (-178, 655, 1048), (-380, 640, 1030), (-546, 625, 1010), (-640, 600, 1003), (-750, 565, 990), (-900, 540, 975),
         (-1100, 515, 955), (-1300, 490, 930), (-1520, 465, 902), (-1700, 455, 878), (-1790, 452, 862)),
        ((1143, 820, 787), (1010, 818, 762), (900, 815, 730), (800, 812, 710), (640, 810, 720), (490, 808, 734), (249, 810, 765), (130, 803, 773),
         (0, 790, 783), (-250, 750, 808), (-440, 705, 836), (-773, 665, 874), (-810, 665, 846), (-900, 665, 838), (-1064, 650, 832), (-1300, 615, 828), (-1500, 580, 830), (-1790, 530, 825)),
        ((1290, 827), (1180, 867), (1080, 904), (980, 937), (890, 973), (790, 1002), (690, 1031), (568, 1068), (500, 1092), (400, 1118), (290, 1135),
         (190, 1143), (0, 1146), (-120, 1143), (-220, 1136), (-400, 1115), (-600, 1085), (-746, 1060), (-1000, 1018), (-1300, 962), (-1520, 922),
         (-1700, 889), (-1790, 873)),
        ((1143, 760), (875, 680), (700, 630), (512, 585), (400, 540), (0, 500), (-1790, 440)),
        ((1143, 150), (875, 110), (512, 56), (200, 20), (0, 0), (-1790, 0)),
        (-1790, -1600, 512, 640, 1143),
        ((-1860, 0, 866), (-1857, 250, 865), (-1845, 400, 858), (-1825, 470, 850), (-1810, 520, 842)),
        (-565, -535, 1030, 1100), (), (.70, .76, .82, .88, .94), even_shoulder=True,
        rake=((-1300, 0), (-546, -227), (-300, 0), (1200, 0)), cover=True, snug=True),
}


def table(rows, q):
    """Monotone lookup through (key, value) rows in millimetres, any key order."""
    rows = sorted(rows)
    if q <= rows[0][0]:
        return rows[0][1]
    for (a, u), (b, v) in zip(rows, rows[1:]):
        if q <= b:
            return u+(v-u)*(q-a)/(b-a)
    return rows[-1][1]


class MeasuredCoachwork(Coachwork):
    def __init__(self, design, spec, field=True):
        super().__init__(design, spec)
        self.body = BODIES[self.name]
        self.curves = Rails(tuple(row+(0, 0) for row in self.body.sections))
        self.tail, self.nose = self.curves.knots[0], self.curves.knots[-1]
        self.seam = Rails(tuple(self.body.seam))
        self.field = Field.load(self.name.split()[-1].lower()) if field else None
        # Girth stations: bonnet, seam, fender crown, rounded shoulder, flank.
        b = self.break_u = .55
        self.upper = [(0., 1.), (.12, 1.), (.24, 1.), (.35, 1.), (.46, 1.), (b, 1.),
                      (.63, 1.), (.71, 1.), (.79, 1.), (.862, .985), (.922, .945),
                      (.966, .875), (.991, .78), (1., .66), (1., .50), (1., .30),
                      (1., .14), (.985, 0.)]

    def arch_floor(self, x, t, z, sill):
        """Lower edge of the skin: painted arch lip outside, tyre envelope inside."""
        if abs(abs(x)-self.axle) >= .52:
            return sill
        band = (z-.014, z, z+.014)
        lip = max(well.skirt_at(x, sill) for well in self.wells)
        if self.body.snug and x > 0:
            lip = max(sill, lip-.012)  # the photographed arch stands lower than the shared ellipse
        outer = max(lip, *(self.clearance(x, q, sill, True) for q in band))
        inner = max(well.hidden_roof_at(x, q, sill) for well in self.wells for q in band)
        if self.body.snug:
            # looking one mesh station towards the wheel, so that no edge cuts the tyre's shoulder
            hub = math.copysign(self.axle, x)
            near = x+max(-.022, min(.022, hub-x))
            inner = max(self.clearance(s, q, sill) for s in (x, near) for q in band+(z+.035, z+.075))
        return inner+(outer-inner)*smooth((t-.794)/.118)

    def base(self, x, u, v, lower=None):
        beam, sill, centre, edge, crown = self.curves(x)[:5]
        lower_set = lower
        t, b = abs(u), self.break_u
        seam = self.seam(x)[0]
        # The seam keeps its measured lateral position; the rest shares the beam.
        z = seam*t/b if t <= b else seam+(beam-seam)*(t-b)/(1.-b)
        if t <= b:
            h = centre+(edge-centre)*smooth(t/b)
        else:
            h = edge+(crown-edge)*smooth((t-b)/(.80-b))
        if lower is None:
            lower = self.arch_floor(x, t, z, sill)
        if lower > sill:
            h = max(h, lower+(.010-.0055*smooth((t-.885)/.05) if self.body.snug else .024))
        if lower_set is None or self.arch_floor(x, t, z, sill) >= h-.02:
            y = lower+(h-lower)*v
        else:
            # bend only the skin next to the arch, not the whole wing above it
            start = self.arch_floor(x, t, z, sill)
            shift = lower-start
            power = max(1., min(2.4, .85*(h-start)/max(1.e-6, shift)))
            y = start+(h-start)*v+shift*(1.-v)**power
        dx = abs(abs(x)-self.axle)/.55
        if self.body.even_shoulder and dx < 1.:
            # the shoulder's roundness follows a slow bump over the wheel, not the steep arch edge
            low = sill+(.66-sill)*(1.-dx*dx)**2
            half = max(h-.5*(h-low), lower+.012)
            y = h-(h-half)*(1.-v)/.5 if v >= .5 else lower+(half-lower)*v/.5
        f = quarter_ramp((x-self.axle-.445)/(self.nose-self.axle-.445), .20)
        r = quarter_ramp((-x-self.axle-.445)/(-self.tail-self.axle-.445), .20)
        w = z/beam
        for amount, sign, (root, sweep, power, roll) in ((f, -1., self.body.front), (r, 1., self.body.back)):
            if amount:
                back = 0.
                if sign > 0:
                    # the face is styled by height, so the falling haunch keeps the bumper level;
                    # lid and tail lip end well inside the haunches
                    q = max(0., min(1., (y-sill)/(centre-sill)))
                    width, start, run = self.body.lip
                    back = .001*table(self.body.fascia, q)+width*smooth((w-start)/run)*smooth((q-.47)/.30)
                # never carry the flank back past itself: the ramp climbs 1.25 times its mean slope
                set_back = root+sweep*w**power+roll*smooth((v-.55)/.45)+back
                limit = .74*abs((self.nose if sign < 0 else self.tail)+sign*(self.axle+.445))
                knee = .6*limit
                if set_back > knee:
                    set_back = limit-(limit-knee)*math.exp((knee-set_back)/(limit-knee))
                x += sign*amount*set_back
        return x, y, math.copysign(z, u) if u else 0.

    def point(self, x, u, v):
        if not self.field:
            return self.base(x, u, v)
        lower = None
        if abs(abs(x)-self.axle) < .60:
            lower = self._lower(round(x, 7), round(abs(u), 7))
        return self.field(*self.base(x, u, v, lower))

    @lru_cache(maxsize=None)
    def _lower(self, x, u):
        """Undisplaced edge height that puts the displaced edge on the true wheel arch."""
        sill = self.curves(x)[1]
        free = self.field(*self.base(x, u, 0., sill))[1]
        lower = self.arch_floor(x, u, abs(self.base(x, u, 0., sill)[2]), sill)
        for _ in range(8):
            p = self.field(*self.base(x, u, 0., lower))
            lower += .9*(self.arch_floor(p[0], u, abs(p[2]), free)-p[1])
        return max(sill-.03, lower)

    def door(self, s, front):
        """Shut line station for a girth parameter, from its height on the skin."""
        rows = self.body.door_front if front else self.body.door_rear
        x = .001*rows[len(rows)//2][1]
        return self._door_station(round(s, 9), front, x, rows)

    def _door_station(self, s, front, x, rows):
        cache = self.__dict__.setdefault("_doors", {})
        key = (s, front)
        if key not in cache:
            for _ in range(12):
                u, v = self.loop(s)
                px, py, _ = self.point(x, u, v)
                x += .8*(.001*table(rows, 1000.*py)-px)
            cache[key] = x
        return cache[key]

    def flank_rows(self, top, foot, count=46):
        """Even girth spacing over the shoulder and flank at mid car."""
        n = 240
        at = [self.point(.10, *self.loop(top+(foot-top)*i/n)) for i in range(n+1)]
        run = [0.]
        for a, b in zip(at, at[1:]):
            run.append(run[-1]+math.dist(a, b))
        rows, i = [], 0
        for k in range(1, count):
            while run[i+1] < run[-1]*k/count:
                i += 1
            t = (run[-1]*k/count-run[i])/(run[i+1]-run[i])
            rows.append(top+(foot-top)*(i+t)/n)
        return rows

    def loop(self, s):
        if "_skin" not in self.__dict__:
            import gt3_body
            profile = self.upper+[(0.86, 0), (0.76, 0), (0.62, 0), (0.39, 0), (0.16, 0), (0, 0)]
            profile += [(-u, v) for u, v in reversed(profile[1:-1])]
            self._skin = gt3_body.Skin(self.point, profile)
        return self._skin.uv(s)

    def cabin(self, convert, striped, width):
        """Roof, pillars and glass as one shell; same result as gt3_greenhouse.build."""
        rows, columns, points = self.cabin_grid()
        body = self.body
        rear, back, head, strip, foot = (m*.001 for m in body.marks)
        gap = [m/1000. for m in self.body.side]
        rows, points = self.reach_deck(rows, columns, points)
        band = rows[self.SINK]
        stride = len(columns)*2-1
        verts, faces, slots, stations, seals = [], [], [], [], ([], [])
        for x, half in zip(rows, points):
            verts.extend(convert(px, y, -z) for px, y, z in reversed(half[1:]))
            verts.extend(convert(*p) for p in half)
            for side, seal in zip((-1, 1), seals):
                seal.extend(convert(px, y, side*(z+.0015)) for px, y, z in half[-5:-2])
            stations.append(dict(x=x, y_bottom=half[-3][1]-.142, y_top=half[0][1], half_width=half[-3][2]))
        middle = len(columns)-1
        for j in range(1, len(rows)):
            mid = (rows[j-1]+rows[j])/2
            for k in range(stride-1):
                i = (j-1)*stride+k
                a, b = verts[i:i+2], verts[i+stride:i+stride+2]
                faces.append((i, i+1, i+stride+1, i+stride))
                zone = columns[max(int(abs(k-middle+.5)), 0)+1][0]
                slot = 1
                if zone == "screen":
                    if mid < band:
                        slot = 3
                    elif rear-.2 < mid < back and not body.cover or strip < mid < foot:
                        slot = 0
                    elif head < mid < strip:
                        slot = 2
                elif zone == "edge" and (mid < back and not body.cover or mid > strip):
                    slot = 3
                elif zone in ("rim", "glass") and gap[0] < mid < gap[3]:
                    slot = 0 if zone == "glass" and gap[1] < mid < gap[2] else 3
                slots.append(slot)
        seal_faces = [(j*3+k, j*3+k+1, j*3+k+4, j*3+k+3) for j in range(len(rows)-1) for k in range(2)]
        return verts, faces, slots, [(vs, seal_faces) for vs in seals], stations

    SINK = 3

    def reach_deck(self, rows, columns, points):
        """Displaced sections, carried on from the last station down into the engine deck."""
        move = self.field or (lambda *p: p)
        points = [[move(*p) for p in section] for section in points]
        line = [tuple(.001*q for q in p) for p in self.body.deck]
        first, second = points[0], points[1]
        count, target = 7, []
        wide = max(p[2] for p in first)
        for p in first:
            f = min(p[2]/wide, 1.)*line[-1][1]
            target.append((table([(q[1], q[0]) for q in line], f), table([(q[1], q[2]) for q in line], f), f))
        extra = []
        for k in range(count, 0, -1):
            t = k/count
            row = []
            for p, q, e in zip(first, second, target):
                reach = math.dist(p, e)
                pace = reach/max(1.e-6, math.dist(p, q))
                run = [(a-b)*pace for a, b in zip(p, q)]
                h1, h2, h3 = 2*t**3-3*t*t+1, 3*t*t-2*t**3, t**3-2*t*t+t
                row.append(tuple(h1*a+h2*c+h3*d for a, c, d in zip(p, e, run)))
            extra.append(row)
        step = .021
        return [rows[0]-step*k for k in range(count, 0, -1)]+rows, extra+points

    def cabin_grid(self):
        """Undeformed half sections: stations, column kinds and their points."""
        b = self.body
        top, foot = Rails(tuple(sorted(b.glass_top))), Rails(tuple(sorted(b.glass_foot)))
        crown, edge, bow, tuck = (Rails(tuple(sorted(q))) for q in (b.crown, b.screen_edge, b.bow, b.tuck))
        marks = sorted(m*.001 for m in b.marks)+[]
        stops = sorted(set(marks+[m/1000. for m in b.side]))
        rows = [stops[0]]
        for lo, hi in zip(stops, stops[1:]):
            n = max(1, math.ceil((hi-lo)/.030))
            rows.extend(lo+(hi-lo)*i/n for i in range(1, n+1))
        columns = ([("screen", i/13.) for i in range(14)]+[("edge", 1.)]+[("pillar", i/6.) for i in range(1, 7)]
                   + [("rim", .06)]+[("glass", .06+.88*i/6.) for i in range(1, 7)]+[("rim", 1.)]
                   + [("flange", 0.), ("flange", 1.)])
        points = []
        for x in rows:
            zt, yt = top(x)
            lean = .001*table(b.rake, 1000.*x)
            zf, yf = foot(x+lean)
            ze = min(edge(x)[0], zt-.012)
            dx = bow(x)[0]
            line = []
            for kind, q in columns:
                if kind in ("screen", "edge", "pillar"):
                    z = (ze-.022)*q if kind == "screen" else ze if kind == "edge" else ze+(zt-ze)*q
                    u = z/zt
                    px = x+dx*(1.-u*u)
                    y = crown(px)[0]
                    fall = .30*u*u+.70*u**6
                    if b.hollow and kind == "pillar":
                        t = smooth((x-.001*b.hollow[0])/(.001*b.hollow[1]-.001*b.hollow[0]))
                        v = ze/zt
                        start = .30*v*v+.70*v**6
                        fall += t*(start+(1.-start)*(1.-(1.-q)**1.5*(1.+1.5*q))-fall)
                    y -= (y-yt)*fall
                elif kind == "flange":
                    px, z, y = x+lean, zf-(.002 if not q else .030), yf-(.012 if not q else tuck(x)[0])
                else:
                    inset = .004 if kind == "glass" and q < .93 else 0.
                    px, z, y = x+lean*q, zt+(zf-zt)*q-inset, yt+(yf-yt)*q
                line.append((px, y, z))
            points.append(line)
        return rows, columns, points
