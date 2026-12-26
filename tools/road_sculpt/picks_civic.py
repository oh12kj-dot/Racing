"""Landmarks of the Civic Type R (FL5) in docs/car-references/measurements/civic/sources.csv.

Each photo was read on an enlarged crop: (x0, y0, photo pixels per crop pixel). Several cars of
the same model are combined, so only standard body features are used.
"""
CROP = {'oblique': (0, 50, 1.28), 'rearq': (0, 50, 1.28), 'front2': (150, 60, 1.1), 'rear2': (100, 50, 1.16667), 'rear': (200, 0, 1.), 'front': (150, 50, 1.03333), 'high': (150, 0, 1.1),
 'oblique2': (0, 150, 1.28), 'rearq2': (0, 150, 1.28), 'lamp': (0, 150, 1.28)}
RAW = {
'oblique': {'hubF': (719, 506), 'hubR': (136, 401), 'badge': (1302, 365), 'lampOut': (820, 337), 'grLow': (1212, 424), 'panelLow': (1097, 565), 'ventTop': (944, 453), 'scoop': (1062, 257), 'scoop-': (1252, 240), 'windFoot': (615, 213), 'windFoot-': (1080, 186), 'windTop': (525, 60), 'windTop-': (858, 47), 'winRear': (148, 153), 'cLow': (192, 180), 'bLow': (352, 197)},
'oblique2': {'hubF': (725, 592), 'hubR': (108, 422), 'badge': (1338, 490), 'lampOut': (848, 428), 'grLow': (1243, 546), 'panelLow': (1085, 677), 'ventTop': (972, 557), 'scoop': (1100, 362), 'scoop-': (1290, 352), 'windFoot': (640, 275), 'windFoot-': (1098, 270), 'windTop': (552, 106), 'windTop-': (893, 117), 'winRear': (133, 161), 'cLow': (183, 200), 'bLow': (352, 235), 'fin': (425, 58)},
'high': {'badge': (333, 820), 'lampOut-': (770, 783), 'grLow-': (462, 885), 'ventTop-': (697, 908), 'panelLow-': (580, 1003), 'panelLow': (132, 885), 'scoop-': (550, 706), 'scoop': (300, 650), 'windFoot-': (905, 597), 'windFoot': (357, 470), 'windTop-': (956, 367), 'windTop': (543, 275), 'hubF-': (840, 902), 'hubR-': (1298, 580), 'fin': (998, 150)},
'front2': {'badge': (759, 782), 'lampOut': (147, 548), 'lampOut-': (1370, 550), 'grLow': (490, 857), 'grLow-': (1043, 858), 'panelLow': (250, 1018), 'panelLow-': (1258, 1028), 'ventTop': (100, 785), 'ventTop-': (1418, 790), 'scoop': (500, 487), 'scoop-': (1020, 487), 'windFoot': (333, 303), 'windFoot-': (1190, 310), 'windTop': (485, 72), 'windTop-': (1050, 72)},
'lamp': {'badge': (428, 462), 'lampOut-': (1092, 383), 'lampOut': (95, 310), 'grLow-': (632, 543), 'grLow': (240, 508), 'ventTop-': (1005, 560), 'panelLow-': (842, 725), 'scoop-': (735, 293), 'scoop': (343, 263)},
'front': {'badge': (452, 518), 'grLow-': (790, 653), 'ventTop-': (1395, 640), 'panelLow-': (1155, 932), 'windFoot-': (1283, 208), 'windFoot': (487, 212), 'windTop-': (1190, 40), 'scoop-': (880, 255), 'scoop': (393, 260)},
'rearq': {'hubR': (818, 510), 'hubF': (1362, 392), 'badgeR': (265, 255), 'tailTip': (706, 262), 'tailSplit': (510, 312), 'tailIn': (402, 282), 'fin': (556, 31), 'rgTop': (716, 78), 'slitTop': (564, 414), 'slitLow': (600, 524), 'pipe': (260, 543), 'winRear': (650, 184), 'cLow': (810, 212), 'bLow': (1048, 204)},
'rearq2': {'hubR': (738, 541), 'hubF': (1379, 472), 'badgeR': (229, 270), 'tailTip': (643, 299), 'tailSplit': (447, 340), 'tailIn': (358, 302), 'fin': (524, 61), 'rgTop': (672, 122), 'slitTop': (495, 434), 'slitLow': (523, 540), 'pipe': (210, 542), 'winRear': (597, 223), 'cLow': (751, 261), 'bLow': (1013, 260)},
'rear': {'badgeR': (697, 653), 'tailSplit': (1302, 732), 'tailSplit-': (200, 697), 'tailIn': (1095, 697), 'tailIn-': (335, 678), 'fin': (795, 137), 'slitTop': (1413, 897), 'slitTop-': (102, 832), 'slitLow': (1392, 1043), 'slitLow-': (147, 970), 'pipe': (710, 1168)},
'rear2': {'badgeR': (808, 521), 'tailSplit': (1322, 578), 'tailSplit-': (215, 588), 'tailIn': (1176, 552), 'tailIn-': (413, 557), 'fin': (736, 35), 'slitTop': (1403, 725), 'slitTop-': (113, 748), 'slitLow': (1358, 852), 'slitLow-': (152, 885), 'pipe': (788, 1027)},
}
PICKS = {p: {n: (CROP[p][0]+u*CROP[p][2], CROP[p][1]+v*CROP[p][2]) for n, (u, v) in d.items()} for p, d in RAW.items()}
SIZES = {'oblique': (1920, 942), 'rearq': (1920, 955), 'front2': (1920, 1440), 'rear2': (1920, 1440), 'rear': (1920, 1440), 'front': (1920, 1337), 'high': (1920, 1280), 'oblique2': (1920, 1368), 'rearq2': (1920, 1261), 'lamp': (1920, 1280)}
g = lambda x, y, z: ((x,), (y,), (z,))
KNOWN = {'hubF': (136.75, (91.,), 32.08), 'hubR': (-136.75, (91.,), 32.08), 'badge': ((222.,), 0., (69.,)), 'badgeR': ((-222.,), 0., (88.,)), 'fin': ((-60.,), 0., (145.,)), 'pipe': ((-222.,), 0., (30.,)),
 'lampOut': g(172, 80, 75), 'grLow': g(216, 42, 57), 'panelLow': g(210, 66, 27), 'ventTop': g(195, 88, 52), 'scoop': g(145, 38, 93), 'windFoot': g(92, 68, 95), 'windTop': g(20, 55, 134), 'winRear': g(-140, 68, 100), 'cLow': g(-110, 76, 97), 'bLow': g(-25, 78, 95),
 'tailTip': g(-170, 80, 88), 'tailSplit': g(-208, 65, 78), 'tailIn': g(-218, 47, 80), 'rgTop': g(-95, 50, 130), 'slitTop': g(-200, 86, 60), 'slitLow': g(-200, 86, 38)}
GUESS = {'oblique': (480, 330, 110, -2.5, -.1, 0), 'oblique2': (480, 330, 150, -2.5, -.15, 0), 'high': (560, -380, 420, 2.5, -.55, 0), 'front2': (520, 0, 170, 3.14, -.25, 0), 'lamp': (480, -150, 140, 2.8, -.15, 0), 'front': (450, -110, 120, 2.9, -.1, 0),
 'rearq': (-480, 330, 110, -.6, -.1, 0), 'rearq2': (-520, 330, 150, -.6, -.15, 0), 'rear': (-480, 40, 170, 0, -.2, 0), 'rear2': (-450, 20, 170, 0, -.2, 0)}
FOCAL = 1900.
FREE = tuple(PICKS)
