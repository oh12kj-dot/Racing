"""Landmarks of the 2023 Nissan Z Performance (one car, docs/car-references/measurements/z/sources.csv).

RAW is read on enlarged crops: (x0, y0, photo pixels per crop pixel)."""
CROP = {'front': (500, 440, 1.4326), 'rear': (440, 340, 1.5169), 'oblique': (560, 660, 1.3632), 'rearq': (380, 440, 1.5789), 'sa': (420, 960, .90416), 'sb': (1780, -39.7, .90416)}
RAW = {
'front': {'flF': (45, 790), 'flF-': (1748, 800), 'badge': (876, 574), 'windTop': (527, 67), 'windTop-': (1338, 67), 'lampIn': (292, 471), 'lampIn-': (1487, 474), 'lampLow': (326, 577), 'lampLow-': (1437, 584), 'grT': (372, 648), 'grT-': (1388, 655), 'grL': (371, 946), 'grL-': (1386, 952), 'chin': (361, 1042), 'chin-': (1393, 1050), 'hoodC': (307, 502), 'hoodC-': (1465, 508), 'pdc': (140, 671), 'pdc-': (1631, 681), 'finLow-': (1687, 975)},
'oblique': {'badge': (309, 480), 'windTop-': (1398, 83), 'windTop': (870, 85), 'lampIn-': (843, 420), 'lampLow-': (703, 510), 'grT-': (633, 562), 'grL-': (655, 790), 'grT': (90, 517), 'chin-': (620, 852), 'hoodC-': (790, 447), 'pdc-': (893, 592), 'finLow-': (972, 835), 'lampR-': (1113, 417), 'hubF-': (1212, 700), 'hubR-': (1783, 537), 'doorT-': (1393, 275), 'doorB-': (1425, 680), 'sillF-': (1322, 782), 'zq-': (1683, 212)},
'sa': {'hubR': (543, 812), 'qTip': (713, 238), 'zq': (665, 290), 'doorTR': (962, 325), 'doorBR': (1130, 838), 'reflF': (253, 505), 'reflR': (147, 503), 'tailOut': (123, 532), 'tailTip': (20, 635)},
'sb': {'hubF': (1025, 1917), 'noseTip': (1568, 1963), 'lampR': (1222, 1590), 'doorT': (415, 1465), 'doorB': (462, 1973), 'sillF': (725, 2060)},
'rear': {'flR': (1745, 650), 'flR-': (50, 665), 'badgeR': (907, 440), 'zr': (1243, 458), 'panT': (1303, 372), 'panT-': (510, 366), 'panL': (1303, 516), 'panL-': (510, 514), 'tailOut': (1688, 507), 'tailOut-': (115, 505), 'lid': (1553, 383), 'lid-': (257, 375), 'pr': (1250, 665), 'pr-': (568, 665), 'prO': (1637, 717), 'prO-': (167, 717), 'exh': (1330, 909), 'exh-': (471, 909), 'tipIn': (1703, 932), 'tipIn-': (97, 932), 'rgTop': (1303, 68), 'rgTop-': (455, 66), 'rgLow': (1343, 185), 'rgLow-': (441, 180), 'plT': (1070, 700), 'plT-': (747, 698), 'plB': (1068, 857), 'plB-': (747, 855)},
'rearq': {'badgeR': (327, 380), 'zr': (533, 399), 'panT': (580, 327), 'panL': (580, 440), 'panT-': (125, 330), 'panL-': (125, 430), 'tailOut': (970, 442), 'lid': (797, 328), 'pr': (496, 563), 'pr-': (114, 546), 'prO': (868, 622), 'exh': (598, 765), 'exh-': (107, 717), 'tipIn': (1058, 812), 'rgTop': (1150, 68), 'rgLow': (868, 178), 'plT': (408, 586), 'plT-': (228, 573), 'plB': (393, 708), 'plB-': (212, 693),
 'hubR': (1237, 690), 'hubF': (1790, 555), 'qTip': (1170, 147), 'zq': (1177, 193), 'doorTR': (1336, 236), 'doorBR': (1452, 660), 'reflF': (1120, 405), 'reflR': (1007, 406)},
}
PICKS = {}
for k, d in RAW.items(): PICKS.setdefault('side' if k in ('sa', 'sb') else k, {}).update({n: (CROP[k][0]+u*CROP[k][2], CROP[k][1]+v*CROP[k][2]) for n, (u, v) in d.items()})
for p_, n_ in [('rearq', 'rgLow')]: PICKS[p_].pop(n_)   # misread: far off in every solution
SIZES = {p: (3598, 2400) for p in PICKS}
g = lambda x, y, z: ((x,), (y,), (z,))
SPAN = []   # the side view touches the ends far off the centre line; the ends on the centre line are given in fit_z.py
KNOWN = {'flF': (126., 91.5, 60.), 'flR': (-130., 92.2, 62.), 'hubF': (127.5, (88.,), 34.3), 'hubR': (-127.5, (88.,), 33.8), 'noseTip': ((212.,), 50., (27.,)), 'tailTip': ((-205.,), 68., (58.,)), 'badge': ((205.,), 0., (69.,)), 'badgeR': ((-210.,), 0., (77.,)),
 'windTop': g(25, 50, 126), 'lampIn': g(185, 58, 78), 'lampLow': g(200, 55, 68), 'grT': g(208, 50, 62), 'grL': g(205, 50, 33), 'chin': g(208, 52, 24), 'hoodC': g(190, 58, 75), 'pdc': g(190, 78, 60), 'finLow': g(180, 84, 30), 'lampR': g(155, 82, 78), 'doorT': g(68, 86, 92), 'doorB': g(68, 90, 27), 'sillF': g(95, 90, 19),
 'qTip': g(-110, 72, 101), 'zq': g(-115, 76, 95), 'doorTR': g(-73, 80, 93), 'doorBR': g(-55, 90, 28), 'reflF': g(-168, 88, 66), 'reflR': g(-185, 85, 66), 'tailOut': g(-195, 78, 66),
 'zr': g(-208, 33, 75), 'panT': g(-206, 38, 85), 'panL': g(-210, 38, 68), 'lid': g(-200, 63, 84), 'pr': g(-215, 33, 50), 'prO': g(-195, 74, 45), 'exh': g(-205, 42, 24), 'tipIn': g(-180, 82, 20), 'rgTop': g(-85, 45, 122), 'rgLow': g(-165, 48, 104), 'plT': g(-215, 16, 46), 'plB': g(-210, 16, 30)}
# published height and width: top of the roof and widest points (horizontal only) of the head-on photographs
PICKS['front']['roofF'] = (1755, 509); PICKS['rear']['roofR'] = (1816, 373); PICKS['side']['roofS'] = (1641, 1042)
KNOWN.update({'roofF': (-30., 0., 131.3), 'roofR': (-42., 0., 131.2), 'roofS': (-28., 0., 131.4)})
GUESS = {'front': (700, 0, 110, 3.14, -.05, 0), 'rear': (-680, 0, 110, 0, -.05, 0), 'oblique': (620, -360, 120, 2.61, -.06, 0), 'rearq': (-560, 350, 110, -.57, -.05, 0), 'side': (0, 940, 100, -1.57, -.03, 0)}
FOCAL = {'front': 6496., 'oblique': 3998., 'rear': 6000., 'rearq': 4697., 'side': 2798.}   # EXIF focal length x 3598 px / 36 mm; the rear picture was cropped afterwards
FREE = ('rear',)
