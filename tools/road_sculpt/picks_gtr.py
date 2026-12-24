"""Landmarks of the 2024 Nissan GT-R NISMO: three maker pictures plus two show photographs
(docs/car-references/measurements/gtr/sources.csv). The side photograph is the 2022 car; only parts
both years share are read from it.

RAW is read on enlarged crops: (x0, y0, photo pixels per crop pixel)."""
CROP = {'nf': (440, 100, 1.191), 'nr': (440, 120, 1.191), 'no': (200, 260, 1.38776), 'sa': (0, 390, .6), 'sb': (940, -259.8, .6), 'rearq': (0, 130, 1.01053)}
RAW = {
'nf': {'badge': (888, 658), 'lampTop': (160, 415), 'lampTop-': (1620, 415), 'lampIn': (338, 590), 'lampIn-': (1443, 590), 'lampLow': (320, 636), 'lampLow-': (1462, 636), 'lampOut': (133, 615), 'lampOut-': (1648, 615), 'windFoot': (322, 316), 'windFoot-': (1458, 314), 'windTop': (470, 88), 'windTop-': (1310, 86),
 'grTip': (365, 662), 'grTip-': (1415, 662), 'bonV': (567, 370), 'bonV-': (1212, 370), 'fogOut': (78, 795), 'fogOut-': (1703, 795), 'splTip': (22, 1065), 'splTip-': (1757, 1065), 'finTop': (30, 920), 'finTop-': (1750, 918), 'boxIn': (514, 843), 'boxIn-': (1264, 843), 'pdcOut': (114, 750), 'pdcOut-': (1665, 750), 'pdcIn': (455, 780), 'pdcIn-': (1324, 780), 'splLow': (345, 1097), 'splLow-': (1447, 1097), 'bonS': (333, 553), 'bonS-': (1449, 555)},
'no': {'badge': (366, 493), 'lampTop-': (1058, 333), 'lampTop': (283, 312), 'lampIn-': (709, 466), 'lampLow-': (722, 492), 'lampOut-': (876, 480), 'windFoot-': (1283, 250), 'windFoot': (597, 234), 'windTop': (835, 66), 'windTop-': (1340, 64), 'grTip-': (663, 513), 'bonV-': (757, 302), 'bonV': (418, 293), 'fogOut-': (880, 606), 'pdcOut-': (841, 575), 'pdcIn-': (574, 584), 'boxIn-': (540, 627), 'splTip-': (1013, 772), 'splTip': (40, 716), 'finTop-': (1003, 692), 'splLow-': (640, 797), 'bonS-': (735, 437),
 'hubF-': (1110, 630), 'hubR-': (1810, 573), 'doorF-': (1348, 652), 'doorR-': (1583, 603), 'beltR-': (1575, 213), 'qTip-': (1672, 200), 'dTop-': (1540, 95), 'handle-': (1620, 287), 'gtr-': (1282, 375)},
'sa': {'hubR': (652, 812), 'doorR': (1412, 888), 'beltR': (1262, 322), 'qTip': (880, 297), 'dTop': (1228, 143), 'handle': (1320, 447), 'fuel': (352, 448), 'slitT': (188, 390), 'slitB': (138, 535)},
'sb': {'hubF': (1133, 1893), 'doorF': (557, 1985), 'gtr': (765, 1618)},
'nr': {'badgeR': (890, 357), 'tA': (1555, 424), 'tA-': (225, 424), 'tB': (1362, 446), 'tB-': (417, 446), 'lid': (1385, 373), 'lid-': (398, 373), 'prIn': (1282, 613), 'prIn-': (498, 613), 'prOut': (1582, 600), 'prOut-': (198, 600), 'red': (930, 1025), 'red-': (855, 1025), 'redEnd': (1718, 845), 'redEnd-': (62, 845), 'finR': (1650, 347), 'finR-': (128, 350), 'exA': (1588, 951), 'exA-': (193, 951), 'exB': (1458, 960), 'exB-': (322, 960)},
'rearq': {'badgeR': (455, 405), 'tA': (1038, 525), 'tA-': (145, 393), 'tB': (826, 533), 'tB-': (203, 430), 'lid': (852, 462), 'prIn': (697, 690), 'prIn-': (198, 582), 'prOut': (997, 705), 'red': (451, 972), 'red-': (400, 957), 'redEnd': (1113, 945), 'redEnd-': (70, 685), 'finR': (1157, 450), 'exA': (1003, 1015), 'exB': (868, 1010),
 'hubR': (1450, 808), 'hubF': (1840, 452), 'qTip': (1435, 268), 'dTop': (1487, 92), 'beltR': (1563, 250), 'handle': (1637, 342), 'fuel': (1350, 498), 'slitT': (1222, 472), 'slitB': (1232, 655)},
}
PICKS = {}
for k, d in RAW.items(): PICKS.setdefault('side' if k in ('sa', 'sb') else k, {}).update({n: (CROP[k][0]+u*CROP[k][2], CROP[k][1]+v*CROP[k][2]) for n, (u, v) in d.items()})
for p_, n_ in [('no', 'hubR-'), ('no', 'lampTop'), ('no', 'splTip'), ('no', 'splTip-')]: PICKS[p_].pop(n_)   # misread: far off in every solution
# roof peak and tyre contacts tie the scale to the published height
for p_, d_ in {'nf': {'roof': (1498, 142)}, 'nr': {'roof': (1500, 148), 'gR': (2310, 1514), 'gR-': (690, 1514)}, 'side': {'roof': (890, 413), 'gS': (391, 1033), 'gSf': (1622, 1025)}}.items(): PICKS[p_].update(d_)
SIZES = {'nf': (3000, 1687), 'no': (3000, 1687), 'nr': (3000, 1687), 'side': (1920, 1440), 'rearq': (1920, 1440)}
g = lambda x, y, z: ((x,), (y,), (z,))
KNOWN = {'hubF': (139., 86.5, 35.6), 'hubR': (-139., 86., 35.4), 'roof': ((-30.,), 0., 136.8), 'gR': (-146., 80., 0.), 'gS': (-139., 88., 0.), 'gSf': (139., 86., 0.), 'badge': ((225.,), 0., (68.,)), 'badgeR': ((-214.,), 0., (90.,)), 'lampTop': g(170, 78, 88), 'lampIn': g(205, 58, 73), 'lampLow': g(206, 60, 68), 'lampOut': g(196, 80, 68), 'windFoot': g(72, 68, 98), 'windTop': g(20, 48, 130),
 'grTip': g(218, 55, 66), 'bonV': g(110, 34, 98), 'fogOut': g(205, 85, 52), 'splTip': g(195, 95, 18), 'finTop': g(190, 95, 36), 'boxIn': g(222, 38, 48), 'pdcOut': g(212, 80, 58), 'pdcIn': g(224, 45, 55), 'splLow': g(222, 60, 16), 'bonS': g(208, 58, 77),
 'doorF': g(65, 88, 25), 'doorR': g(-45, 92, 28), 'beltR': g(-28, 82, 97), 'qTip': g(-100, 76, 100), 'dTop': g(-30, 60, 127), 'handle': g(-28, 90, 84), 'gtr': g(98, 90, 78), 'fuel': g(-150, 86, 85), 'slitT': g(-205, 84, 92), 'slitB': g(-212, 84, 72),
 'tA': g(-215, 66, 80), 'tB': g(-218, 47, 78), 'lid': g(-210, 48, 88), 'prIn': g(-224, 40, 58), 'prOut': g(-218, 68, 58), 'red': g(-228, 4, 20), 'redEnd': g(-215, 84, 36), 'finR': g(-205, 78, 92), 'exA': g(-220, 70, 26), 'exB': g(-220, 57, 25)}
GUESS = {'nf': (900, 0, 95, 3.14, -.05, 0), 'nr': (-900, 0, 95, 0, -.04, 0), 'no': (700, -480, 120, 2.5, -.1, 0), 'side': (-40, 620, 120, -1.57, -.05, 0), 'rearq': (-420, 330, 175, -.6, -.2, 0)}
FOCAL = 3000.
FREE = tuple(PICKS)
