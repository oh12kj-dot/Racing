"""Landmarks of the 2024 Ford Mustang GT with the Performance Pack (one car, six maker pictures,
docs/car-references/measurements/mustang/sources.csv).

RAW is read on enlarged crops: (x0, y0, photo pixels per crop pixel)."""
_ = (0, 0, .66667)
CROP = {'front': _, 'rear': _, 'oblique': _, 'rear_oblique': _, 'lamp': (0, 0, .92308), 'sa': (0, 150, .41333), 'sb': (580, -350., .41333)}
RAW = {
'front': {'flF': (278, 800), 'flF-': (1512, 820), 'badge': (897, 785), 'ant': (882, 142), 'windTop': (552, 222), 'windTop-': (1228, 222), 'windFoot': (437, 430), 'windFoot-': (1343, 432), 'lampIn': (525, 722), 'lampIn-': (1283, 725), 'lampLow': (480, 770), 'lampLow-': (1322, 766), 'lampTop': (287, 652), 'lampTop-': (1503, 652), 'hoodL': (355, 670), 'hoodL-': (1445, 675), 'grP': (473, 855), 'grP-': (1333, 855), 'grL': (545, 928), 'grL-': (1262, 925),
 'scT': (687, 533), 'scT-': (1112, 533), 'scB': (707, 579), 'scB-': (1096, 580), 'fogL': (437, 1000), 'fogL-': (1370, 1000), 'fogI': (490, 940), 'fogI-': (1310, 945)},
'oblique': {'badge': (1503, 692), 'windTop': (683, 440), 'windFoot': (768, 558), 'windFoot-': (1105, 537), 'lampIn': (1303, 668), 'lampLow': (1282, 703), 'lampTop': (1043, 655), 'hoodL': (1173, 655), 'grP': (1310, 750), 'grP-': (1643, 712), 'grL': (1358, 790), 'scT': (1248, 563), 'scB': (1290, 580), 'scB-': (1473, 577), 'fogL': (1262, 862), 'fogI': (1285, 815), 'refT': (1053, 765), 'refB': (1073, 827),
 'hubF': (942, 829), 'hubR': (316, 790), 'doorT': (745, 560), 'doorB': (737, 853), 'qTip': (400, 520), 'qBelt': (430, 562), 'doorBR': (487, 822), 'handle': (469, 627), 'five': (772, 661)},
'lamp': {'badge': (256, 397), 'lampIn-': (604, 413), 'lampLow-': (655, 462), 'lampTop-': (1045, 353), 'hoodL-': (832, 393), 'grP-': (607, 565), 'grL-': (525, 620), 'scT-': (653, 147), 'scB-': (545, 202), 'scT': (347, 87), 'scB': (276, 140), 'fogL-': (722, 717), 'fogI-': (655, 650), 'refT-': (1033, 537), 'refB-': (998, 640), 'hubF-': (1148, 538)},
'sa': {'hubF-': (571, 1072), 'noseTip-': (58, 1135), 'lampTop-': (350, 835), 'refT-': (313, 980), 'refB-': (292, 1062), 'doorT-': (1088, 687), 'doorB-': (1040, 1130), 'five-': (911, 837)},
'sb': {'hubR-': (838, 2270), 'tailTip-': (1409, 2165), 'qTip-': (752, 1798), 'qBelt-': (427, 1887), 'doorBR-': (300, 2313), 'handle-': (333, 1992), 'refRT-': (1096, 2165), 'refRB-': (1115, 2240), 'ant': (497, 1657), 'spT-': (1385, 1826)},
'rear': {'flR': (1620, 790), 'flR-': (157, 740), 'badgeR': (912, 613), 'ant': (870, 108), 'tTI': (1293, 533), 'tTI-': (525, 532), 'tBI': (1298, 660), 'tBI-': (527, 658), 'plB': (1037, 884), 'plB-': (782, 884), 'plT': (1037, 756), 'plT-': (782, 756), 'rI': (1285, 955), 'rI-': (535, 960), 'rO': (1515, 953), 'rO-': (297, 957), 'ex1': (1350, 1040), 'ex1-': (465, 1042), 'ex2': (1432, 1038), 'ex2-': (384, 1042), 'spT': (1430, 408), 'spT-': (395, 405)},
'rear_oblique': {'badgeR': (208, 665), 'ant': (766, 433), 'tTI': (310, 627), 'tBI': (297, 703), 'plB': (198, 825), 'plT': (211, 755), 'plB-': (120, 810), 'plT-': (118, 738), 'rI': (278, 885), 'rO': (388, 905), 'ex1': (310, 945), 'ex2': (355, 953), 'spT': (417, 547),
 'hubF': (1573, 817), 'hubR': (836, 902), 'qTip': (808, 527), 'qBelt': (1040, 598), 'doorBR': (1120, 890), 'doorB': (1423, 868), 'handle': (1115, 672), 'five': (1472, 692), 'refRT': (683, 832), 'refRB': (660, 898)},
}
PICKS = {}
for k, d in RAW.items(): PICKS.setdefault('side' if k in ('sa', 'sb') else k, {}).update({n: (CROP[k][0]+u*CROP[k][2], CROP[k][1]+v*CROP[k][2]) for n, (u, v) in d.items()})
for p_, n_ in [('oblique', 'scB'), ('oblique', 'fogL'), ('side', 'qBelt-'), ('rear_oblique', 'plT-')]: PICKS[p_].pop(n_)   # misread: far off in every solution
# the top of the roof ties the scale to the published height (one landmark per photo: each sees its own crest)
for p_, n_, d_ in [('side', 'roofS', (663, 334)), ('front', 'roofF', (586, 104)), ('rear', 'roofR', (573, 88))]: PICKS[p_][n_] = d_
SIZES = {p: (1200, 800) for p in PICKS}
g = lambda x, y, z: ((x,), (y,), (z,))
SPAN = [('noseTip', 'tailTip', 472.0)]   # published length less the plan rounding where the side view touches the ends
KNOWN = {'flF': (135., 94.5, 62.), 'flR': (-138., 95.7, 65.), 'roofF': (-38., 0., 139.60000000000002), 'roofS': (-30., 0., 139.8), 'roofR': (-55., 0., 139.5), 'hubF': (135.95, 87.5, 34.3), 'hubR': (-135.95, 89., 35.1), 'noseTip': ((231.,), 52., (18.,)), 'tailTip': ((-239.,), 55., (50.,)), 'badge': ((232.,), 0., (60.,)), 'badgeR': ((-238.,), 0., (80.,)), 'ant': ((-75.,), 0., (140.,)),
 'windTop': g(20, 55, 130), 'windFoot': g(75, 70, 97), 'lampIn': g(222, 57, 72), 'lampLow': g(220, 62, 67), 'lampTop': g(190, 86, 76), 'hoodL': g(205, 80, 76), 'grP': g(228, 62, 58), 'grL': g(230, 52, 48), 'scT': g(165, 28, 96), 'scB': g(180, 27, 92), 'fogL': g(222, 66, 34), 'fogI': g(225, 58, 42), 'refT': g(180, 90, 55), 'refB': g(185, 90, 40),
 'doorT': g(70, 82, 95), 'doorB': g(78, 92, 25), 'qTip': g(-110, 68, 105), 'qBelt': g(-50, 82, 95), 'doorBR': g(-30, 93, 27), 'handle': g(-28, 90, 78), 'five': g(105, 92, 78), 'refRT': g(-195, 88, 58), 'refRB': g(-198, 88, 42),
 'tTI': g(-235, 48, 90), 'tBI': g(-240, 48, 74), 'plB': g(-242, 16, 50), 'plT': g(-238, 16, 64), 'rI': g(-240, 48, 42), 'rO': g(-225, 76, 42), 'ex1': g(-235, 57, 32), 'ex2': g(-232, 66, 32), 'spT': g(-225, 66, 108)}
GUESS = {'front': (800, 0, 130, 3.14, -.08, 0), 'rear': (-720, 0, 130, 0, -.07, 0), 'side': (0, -1040, 100, 1.57, 0, 0), 'oblique': (700, 550, 110, -2.48, -.05, 0), 'rear_oblique': (-600, 600, 120, -.785, -.05, 0), 'lamp': (560, -330, 180, 2.6, -.25, 0)}
FOCAL = 2400.
FREE = tuple(PICKS)
