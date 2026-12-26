"""Landmarks of the Ferrari 296 GTB in docs/car-references/measurements/296gtb/sources.csv, in photo pixels (1920 wide).

One and the same car (Autocar India's test car) in all five photographs.
"""
PICKS = {
'side': {'hubF-': (634, 873), 'hubR-': (1482, 879), 'lampTop-': (507, 749), 'shield-': (742, 738), 'handle-': (1115, 763), 'fuel-': (1307, 664), 'qTop-': (1205, 639), 'tailOut-': (1689, 732), 'seamR-': (1538, 756), 'roof': (1048, 597)},
'front': {'wideF': (523, 825), 'wideF-': (1572, 810), 'lampTop': (547, 713), 'lampTop-': (1553, 719), 'lampLow': (736, 780), 'lampLow-': (1359, 782), 'lampMid': (656, 808), 'lampMid-': (1436, 812), 'badge': (1045, 824), 'eye': (812, 896), 'eye-': (1274, 896), 'sens': (607, 887), 'sens-': (1485, 889), 'windFoot': (662, 637), 'windFoot-': (1436, 640), 'windTop': (776, 481), 'windTop-': (1326, 483), 'roof': (1046, 451)},
'rear': {'wideR-': (352, 840), 'wideR': (1659, 840), 'tailOut-': (449, 588), 'tailOut': (1573, 619), 'tailIn-': (666, 577), 'tailIn': (1361, 599), 'horse': (1012, 645.5), 'reflO-': (516, 867), 'reflO': (1491, 894), 'reflI-': (694, 887), 'reflI': (1312, 898), 'pipe': (1007, 746), 'stop-': (905, 405), 'stop': (1122, 417), 'eyeR': (999, 970), 'park-': (490, 858), 'park': (1517, 884)},
'oblique': {'hubF': (979, 903), 'hubR': (371, 861), 'lampTop': (1098, 775), 'lampLow': (1324, 817), 'lampMid': (1289, 837), 'shield': (893, 749), 'windFoot': (910, 719), 'windTop': (822, 602), 'handle': (605, 759), 'fuel': (557, 647), 'badge': (1527, 837), 'eye': (1424, 893), 'eye-': (1613, 883), 'sens': (1244, 895)},
'rearq': {'hubF-': (466, 942), 'hubR-': (925, 954.5), 'shield-': (518, 809), 'handle-': (699, 824), 'fuel-': (901, 705), 'tailOut-': (1090, 776), 'tailOut': (1613, 776), 'tailIn-': (1218, 767), 'tailIn': (1544, 767), 'horse': (1403, 799), 'reflO-': (1154, 943), 'reflI-': (1249, 948), 'reflI': (1538, 940), 'reflO': (1602, 934), 'pipe': (1410, 856), 'stop-': (1038, 669), 'stop': (1141, 671), 'eyeR': (1398, 984), 'park-': (1138, 934), 'park': (1611, 919), 'qTop-': (851, 680), 'seamR-': (949, 797)},
}
SIZES = {k: (1920, 1280) for k in PICKS}
g = lambda x, y, z: ((x,), (y,), (z,))
KNOWN = {'hubF': (130., (91.,), 33.97), 'hubR': (-130., (91.,), 36.07), 'wideR': ((-130.,), 97.9, (60.,)), 'wideF': ((130.,), (96.,), (60.,)), 'roof': ((0.,), 0., 118.7), 'badge': ((230.,), 0., (55.,)), 'horse': ((-215.,), 0., (77.,)), 'pipe': ((-215.,), 0., (60.,)), 'eyeR': ((-220.,), 0., (30.,)),
 'lampTop': g(165, 85, 72), 'lampLow': g(200, 50, 60), 'lampMid': g(200, 65, 55), 'shield': g(95, 93, 75), 'handle': g(-20, 90, 67), 'fuel': g(-75, 68, 98), 'qTop': g(-45, 62, 107), 'tailOut': g(-195, 80, 82), 'tailIn': g(-212, 45, 82), 'seamR': g(-150, 95, 74), 'eye': g(220, 35, 42), 'sens': g(205, 70, 43), 'windFoot': g(85, 62, 85), 'windTop': g(20, 45, 113),
 'reflO': g(-215, 75, 40), 'reflI': g(-222, 47, 38), 'stop': g(-55, 17, 112), 'park': g(-215, 78, 42)}
GUESS = {'side': (10, -1100, 90, 1.57, -.03, 0), 'front': (900, 0, 130, 3.14, -.08, 0), 'rear': (-900, 20, 110, 0, -.05, 0), 'oblique': (750, 620, 120, -2.45, -.07, 0), 'rearq': (-800, -520, 70, .57, 0, 0)}
FOCAL = {'side': 3700., 'front': 4000., 'rear': 5500., 'oblique': 2900., 'rearq': 2600.}
FREE = tuple(PICKS)
# enlargements the outlines were read from: x0, y0 and photo pixels per enlargement pixel
CROP = {'a1': (515, 690, .36), 'a2': (640, 440, .28), 'a3': (990, 560, .45333), 'a4': (990, 360, .45333), 'a5': (330, 690, .306667), 'a6': (1170, 590, .38), 'a7': (440, 570, .32), 'a8': (1080, 750, .386667), 'a9': (740, 590, .326667), 'a10': (720, 630, .266667), **{k: (0, 0, 1) for k in ('px', 'side', 'front', 'rear', 'oblique', 'rearq')}}
