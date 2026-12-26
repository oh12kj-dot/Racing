"""Landmarks of the Toyota GR Supra 3.0 (A90; the outer body is unchanged 2019-), six photographs
(docs/car-references/measurements/supra/sources.csv).

RAW is read on enlarged crops: (x0, y0, photo pixels per crop pixel)."""
from calib import undistort
CROP = {'front2': (260, 130, .78889), 'rear': (190, 110, .82778), 'oblique': (0, 70, 1.01053), 'oblique3': (0, 60, 1.01053), 'rearq': (0, 70, 1.01053), 'sa': (290, 480, .46097), 'sb': (1010, -64.1, .47326), 'px': (0, 0, 1)}
RAW = {
'front2': {'flF': (28, 850), 'flF-': (1780, 830), 'badge': (878, 840), 'windTop': (507, 68), 'windTop-': (1363, 73), 'windFoot': (377, 313), 'windFoot-': (1505, 330), 'lampIn': (337, 706), 'lampIn-': (1447, 724), 'lampTip': (606, 937), 'lampTip-': (1159, 944), 'lampO': (83, 680), 'lampO-': (1724, 703), 'pdcC': (614, 1097), 'pdcC-': (1134, 1107), 'pilL': (612, 1278), 'pilL-': (1136, 1296), 'pdcO': (153, 1003), 'pdcO-': (1621, 1031), 'finBot': (119, 952), 'finBot-': (1671, 984), 'chinO': (131, 1178), 'chinO-': (1646, 1213), 'fogC': (203, 1137), 'fogC-': (1570, 1167)},
'oblique': {'badge': (179, 449), 'lampIn-': (524, 422), 'lampTip-': (288, 521), 'lampO-': (779, 437), 'windTop-': (1310, 65), 'windFoot-': (1250, 252), 'pdcC-': (257, 616), 'pilL-': (258, 732), 'pdcO-': (573, 621), 'finBot-': (672, 607), 'chinO-': (670, 765), 'fogC-': (597, 712), 'hubF-': (959, 627), 'hubR-': (1757, 485), 'doorT-': (1225, 250), 'doorM-': (1267, 348), 'doorB-': (1276, 630), 'qTip-': (1628, 130), 'handle-': (1600, 291), 'ventT-': (1018, 268), 'ventB-': (1160, 336), 'refT-': (858, 458), 'refB-': (800, 567), 'archH-': (1055, 408), 'dcR-': (1675, 385)},
'oblique3': {'badge': (182, 506), 'lampIn-': (493, 481), 'lampTip-': (278, 574), 'lampO-': (722, 492), 'windTop-': (1262, 93), 'windFoot-': (1180, 280), 'pdcC-': (257, 659), 'pilL-': (257, 764), 'pdcO-': (535, 665), 'finBot-': (629, 645), 'chinO-': (605, 800), 'fogC-': (557, 744), 'hubF-': (909, 662), 'hubR-': (1727, 468), 'doorT-': (1163, 282), 'doorM-': (1200, 378), 'doorB-': (1217, 637), 'qTip-': (1588, 130), 'handle-': (1548, 298), 'ventT-': (952, 312), 'ventB-': (1095, 373), 'refT-': (797, 508), 'refB-': (746, 612), 'archH-': (985, 452), 'dcR-': (1628, 382)},
'sa': {'hubF-': (508, 826), 'doorT-': (1130, 376), 'doorM-': (1061, 518), 'doorB-': (1081, 909), 'ventT-': (785, 378), 'ventB-': (893, 485), 'refT-': (265, 592), 'refB-': (191, 712), 'archH-': (597, 561)},
'sb': {'hubR-': (927, 1980), 'qTip-': (790, 1375), 'handle-': (405, 1632), 'dcR-': (560, 1788), 'refRT-': (1190, 1742), 'refRB-': (1282, 1880), 'tailOut-': (1445, 1685)},
'px': {'noseTip-': (300, 880), 'tailTip-': (1781, 802), 'pdcO-': (310.5, 816), 'lampO-': (390, 736), 'pdcRO-': (1747.4, 830.7)},
'rear': {'flR': (1782, 830), 'flR-': (18, 780), 'badgeR': (962, 597), 'tailIn': (1278, 675), 'tailIn-': (630, 672), 'tailOut': (1703, 745), 'tailOut-': (131, 742), 'lidC': (1590, 592), 'lidC-': (289, 560), 'gr': (1367, 944), 'pdcR': (1287, 1141), 'pdcR-': (617, 1146), 'pdcRO': (1695, 1040), 'pdcRO-': (164, 1047), 'exh': (1508, 1226), 'exh-': (371, 1235), 'rgTop': (1312, 143), 'rgTop-': (492, 128), 'refl': (1593, 1110), 'refl-': (288, 1125), 'reflI': (1375, 1135), 'reflI-': (522, 1145), 'finR': (1737, 918), 'finR-': (94, 922)},
'rearq': {'badgeR': (185, 278), 'tailIn': (310, 327), 'tailIn-': (124, 316), 'tailOut': (595, 402), 'lidC': (481, 298), 'gr': (314, 470), 'pdcR': (256, 570), 'pdcR-': (74, 538), 'pdcRO': (498, 565), 'exh': (385, 650), 'exh-': (55, 585), 'rgTop': (852, 78), 'refl': (400, 588), 'reflI': (304, 575), 'finR': (643, 530),
 'hubR': (909, 596), 'hubF': (1746, 480), 'qTip': (888, 157), 'handle': (1165, 323), 'doorM': (1560, 315), 'doorB': (1552, 560), 'dcR': (1116, 437), 'refRT': (805, 422), 'refRB': (747, 530), 'ventT': (1598, 232), 'ventB': (1608, 290)},
}
PICKS = {}
for k, d in RAW.items(): PICKS.setdefault('side' if k in ('sa', 'sb', 'px') else k, {}).update({n: (CROP[k][0]+u*CROP[k][2], CROP[k][1]+v*CROP[k][2]) for n, (u, v) in d.items()})
for p_, n_ in [('oblique3', 'chinO-'), ('rear', 'lidC-')]: PICKS[p_].pop(n_)   # misread: far off in every solution
# the top of the roof ties the scale to the published height (one landmark per photo: each sees its own crest)
for p_, n_, d_ in [('side', 'roofS', (1152, 492)), ('front2', 'roofF', (1003, 120)), ('rear', 'roofR', (922, 119))]: PICKS[p_][n_] = d_
SIZES = {'front2': (1920, 1280), 'rear': (1920, 1280), 'oblique': (1920, 1031), 'oblique3': (1920, 1023), 'rearq': (1920, 962), 'side': (1920, 1440)}
DIST = {'side': .03}   # telephone picture: barrel distortion that brings the published length into line with the parking sensors
for p_, k_ in DIST.items(): PICKS[p_] = {n: tuple(undistort(q, SIZES[p_], k_)) for n, q in PICKS[p_].items()}
g = lambda x, y, z: ((x,), (y,), (z,))
SPAN = []   # the side view touches the ends far off the centre line; the ends on the centre line are given in fit_supra.py
KNOWN = {'flF': (123., 92.5, 60.), 'flR': (-122., 92.6, 62.), 'roofF': (-38., 0., 129.4), 'roofS': (-35., 0., 129.6), 'roofR': (-55., 0., 129.29999999999998), 'hubF': (123.5, 86., 33.), 'hubR': (-123.5, 86.5, 33.8), 'noseTip': ((203.,), 50., (22.,)), 'tailTip': ((-215.,), 32., (45.,)), 'badge': ((205.,), 0., (66.,)), 'badgeR': ((-208.,), 0., (88.,)),
 'windTop': g(20, 48, 123), 'windFoot': g(62, 72, 93), 'lampIn': g(190, 48, 74), 'lampTip': g(210, 26, 58), 'lampO': g(155, 80, 72), 'pdcC': g(215, 25, 45), 'pilL': g(218, 25, 24), 'pdcO': g(190, 74, 46), 'finBot': g(182, 80, 50), 'chinO': g(188, 74, 25), 'fogC': g(200, 64, 30), 'doorT': g(65, 75, 91), 'doorM': g(75, 86, 77), 'doorB': g(70, 92, 27), 'qTip': g(-80, 68, 102), 'handle': g(-35, 85, 78), 'ventT': g(100, 74, 90), 'ventB': g(85, 82, 82), 'refT': g(160, 86, 66), 'refB': g(172, 86, 52), 'archH': g(118, 86, 75), 'dcR': g(-60, 86, 62), 'refRT': g(-160, 90, 66), 'refRB': g(-175, 88, 50),
 'tailIn': g(-212, 35, 78), 'tailOut': g(-195, 78, 72), 'lidC': g(-190, 62, 86), 'gr': g(-215, 42, 58), 'pdcR': g(-218, 34, 44), 'pdcRO': g(-195, 76, 50), 'exh': g(-215, 58, 34), 'rgTop': g(-90, 38, 118), 'refl': g(-208, 66, 42), 'reflI': g(-215, 43, 42), 'finR': g(-190, 82, 58)}
GUESS = {'front2': (600, 0, 130, 3.14, -.1, 0), 'rear': (-600, 0, 130, 0, -.1, 0), 'oblique': (520, -420, 140, 2.45, -.1, 0), 'oblique3': (520, -420, 150, 2.45, -.1, 0), 'rearq': (-520, 480, 150, -.75, -.1, 0), 'side': (0, -900, 150, 1.57, -.05, 0)}
FOCAL = 2600.
FREE = tuple(PICKS)
