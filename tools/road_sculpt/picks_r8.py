"""Landmarks of the Audi R8 V10 performance quattro (one car, docs/car-references/measurements/r8/sources.csv).

RAW is read on enlarged crops: (x0, y0, photo pixels per crop pixel)."""
CROP = {'sa': (200, 820, .75335), 'sb': (1500, 40.3, .75335), 'front': (450, 380, 1.0969), 'rear': (430, 340, 1.1327), 'oblique': (150, 540, 1.4031), 'rearq': (150, 580, 1.3776)}
RAW = {
'sa': {'noseTip-': (5, 888), 'hubF-': (720, 780), 'doorSill-': (1075, 865), 'mark-': (992, 455), 'gapWing-': (1048, 539), 'lampOut-': (333, 536), 'lampLow-': (285, 632)},
'sb': {'tailTip-': (1757, 1700), 'hubR-': (1174, 1768), 'winRear-': (472, 1183), 'bladeFoot-': (425, 1345), 'bladeTip-': (805, 1330), 'sbTop-': (392, 1450), 'sbRear-': (788, 1475), 'sbFoot-': (290, 1815)},
'front': {'badge': (981, 560), 'windFoot-': (1640, 352), 'windTop': (470, 118), 'windTop-': (1480, 105), 'lampIn': (523, 600), 'lampIn-': (1440, 590), 'lampOut': (150, 556), 'lampOut-': (1815, 533), 'lampLow': (137, 680), 'lampLow-': (1823, 655), 'fin': (90, 1023), 'fin-': (1878, 993), 'mouthLow': (567, 965), 'mouthLow-': (1400, 958), 'mouthMid': (470, 730), 'mouthMid-': (1500, 722), 'pdc': (642, 782), 'pdc-': (1322, 775)},
'oblique': {'badge': (340, 414), 'hubF-': (1085, 584), 'hubR-': (1834, 508), 'windFoot-': (1105, 268), 'windTop-': (1172, 95), 'windTop': (655, 93), 'doorSill-': (1240, 640), 'winRear-': (1480, 120), 'bladeFoot-': (1538, 230), 'bladeTip-': (1644, 222), 'sbTop-': (1597, 310), 'sbRear-': (1727, 325), 'sbFoot-': (1570, 555), 'mark-': (1205, 341), 'gapWing-': (1237, 404), 'lampIn-': (572, 443), 'lampOut-': (897, 399), 'lampLow-': (880, 477), 'fin-': (915, 682), 'mouthLow-': (535, 660), 'mouthLow': (122, 650), 'mouthMid-': (588, 517)},
'rear': {'badgeR': (980, 463), 'tailIn-': (625, 520), 'tailIn': (1337, 512), 'tailOut-': (150, 565), 'tailOut': (1810, 550), 'pr-': (734, 764), 'pr': (1228, 761), 'exh-': (313, 936), 'exh': (1657, 926), 'rgTop-': (562, 105), 'rgTop': (1412, 98), 'wingTip-': (207, 380), 'wingTip': (1752, 368), 'lid-': (430, 437), 'lid': (1530, 430)},
'rearq': {'badgeR': (367, 283), 'hubR': (1041, 528), 'hubF': (1787, 492), 'winRear': (1178, 98), 'bladeFoot': (1255, 210), 'bladeTip': (1097, 206), 'sbTop': (1345, 283), 'sbRear': (1197, 300), 'sbFoot': (1390, 525), 'mark': (1717, 294), 'gapWing': (1695, 348), 'tailIn': (540, 315), 'tailIn-': (208, 314), 'tailOut': (842, 335), 'pr-': (228, 457), 'pr': (453, 461), 'exh': (706, 556), 'exh-': (85, 547), 'rgTop': (1053, 62), 'rgTop-': (657, 73), 'wingTip': (825, 228), 'wingTip-': (110, 232), 'lid': (667, 263)},
}
PICKS = {}
for k, d in RAW.items(): PICKS.setdefault('side' if k in ('sa', 'sb') else k, {}).update({n: (CROP[k][0]+u*CROP[k][2], CROP[k][1]+v*CROP[k][2]) for n, (u, v) in d.items()})
SIZES = {p: (3000, 2000) for p in PICKS}
g = lambda x, y, z: ((x,), (y,), (z,))
SPAN = [('noseTip', 'tailTip', 440.0)]   # published length less the plan rounding where the side view touches the ends
KNOWN = {'noseTip': ((221.,), 20., (18.,)), 'tailTip': ((-218.,), 20., (40.,)), 'hubF': (132.5, (92.,), 32.75), 'hubR': (-132.5, (92.,), 34.55), 'badge': ((202.,), 0., (66.,)), 'badgeR': ((-208.,), 0., (76.,)),
 'windFoot': g(105, 65, 84), 'windTop': g(35, 48, 118), 'doorSill': g(75, 90, 25), 'winRear': g(-75, 62, 114), 'bladeFoot': g(-68, 76, 92), 'bladeTip': g(-103, 74, 94), 'sbTop': g(-62, 90, 78), 'sbRear': g(-97, 90, 74), 'sbFoot': g(-50, 94, 32),
 'mark': g(88, 92, 74), 'gapWing': g(82, 94, 65), 'lampOut': g(182, 78, 66), 'lampLow': g(190, 78, 52), 'lampIn': g(208, 45, 58), 'fin': g(195, 84, 18), 'mouthLow': g(220, 36, 24), 'mouthMid': g(218, 46, 46), 'pdc': g(220, 30, 42),
 'tailIn': g(-207, 34, 70), 'tailOut': g(-195, 80, 68), 'pr': g(-215, 25, 46), 'exh': g(-212, 65, 32), 'rgTop': g(-85, 45, 112), 'wingTip': g(-195, 72, 88), 'lid': g(-205, 52, 80)}
# published height and width: top of the roof and widest points (horizontal only) of the head-on photographs
PICKS['front'].update({'flF': (505, 1203), 'flF-': (2556, 1200)}); PICKS['rear'].update({'flR': (2586, 1070), 'flR-': (502, 1076)})
PICKS['front']['roofF'] = (1503, 413); PICKS['rear']['roofR'] = (1540, 374); PICKS['side']['roofS'] = (1548, 858)
KNOWN.update({'flF': (135.0, 96.0, 60.0), 'flR': (-135.0, 96.8, 62.0), 'roofF': ((-20.0,), 0.0, 123.6), 'roofR': ((-35.0,), 0.0, 123.6), 'roofS': ((-20.0,), 0.0, 123.89999999999999)})
GUESS = {'side': (0, -1900, 110, 1.57, -.03, 0), 'front': (1300, 0, 90, 3.14, -.06, 0), 'rear': (-1300, 0, 90, 0, -.06, 0), 'oblique': (1300, -800, 125, 2.58, -.06, 0), 'rearq': (-1200, 800, 90, -.6, -.06, 0)}
FOCAL = 11000.
FREE = tuple(PICKS)
