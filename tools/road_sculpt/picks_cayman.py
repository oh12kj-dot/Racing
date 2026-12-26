"""Landmarks of the 718 Cayman GTS 4.0 (one car, docs/car-references/measurements/718/sources.csv).

RAW is read on an enlarged crop: (x0, y0, photo pixels per crop pixel)."""
CROP = {'side': (80, 380, 1840/1960), 'front': (200, 100, 1600/1960), 'rear': (200, 80, 1600/1960), 'oblique': (60, 150, 1900/1960), 'rearq2': (60, 250, 1900/1960)}
RAW = {
'side': {'noseTip-': (50, 484), 'tailTip-': (1909, 407), 'hubF-': (456, 437), 'hubR-': (1568, 437), 'windFoot-': (737, 203), 'doorSill-': (698, 470), 'winRear-': (1432, 123), 'bLow-': (1229, 189), 'ventTop-': (1343, 290), 'ventLow-': (1212, 443), 'handleF-': (1130, 270), 'tailFront-': (1703, 240), 'reflOut-': (1798, 402), 'aerial': (1257, 43), 'drlOut-': (138, 392), 'mark-': (262, 313)},
'front': {'badge': (989, 687), 'windFoot-': (1668, 441), 'windFoot': (303, 433), 'drlIn': (436, 935), 'drlIn-': (1546, 940), 'drlOut': (140, 903), 'drlOut-': (1840, 913), 'pdcIn': (655, 887), 'pdcIn-': (1326, 889), 'pdcOut': (190, 863), 'pdcOut-': (1789, 872), 'wash': (264, 740), 'wash-': (1712, 747), 'lampTip': (427, 732), 'lampTip-': (1553, 739), 'windTop': (510, 160), 'windTop-': (1480, 160)},
'oblique': {'badge': (362, 618), 'hubF-': (1070, 791), 'hubR-': (1770, 647), 'windFoot-': (1215, 447), 'windFoot': (598, 416), 'windTop-': (1280, 275), 'windTop': (840, 243), 'doorSill-': (1257, 795), 'winRear-': (1608, 335), 'bLow-': (1533, 400), 'ventTop-': (1668, 510), 'ventLow-': (1574, 698), 'handleF-': (1541, 507), 'drlIn-': (530, 788), 'drlOut-': (745, 781), 'pdcIn-': (398, 752), 'pdcOut-': (690, 755), 'pdcOut': (138, 722), 'wash-': (694, 676), 'wash': (113, 619), 'lampTip-': (616, 668), 'mark-': (902, 648)},
'rear': {'tailIn-': (473, 563), 'tailIn': (1520, 563), 'reflIn-': (343, 909), 'reflIn': (1644, 912), 'reflOut-': (104, 948), 'reflOut': (1872, 953), 'exh-': (665, 1142), 'exh': (1335, 1143), 'rgTop-': (497, 185), 'rgTop': (1458, 187), 'rgLow-': (527, 397), 'rgLow': (1440, 401), 'prIn-': (654, 770), 'prIn': (1339, 772), 'prOut-': (236, 780), 'prOut': (1748, 786), 'aerial': (972, 116)},
'rearq2': {'hubF': (1703, 575), 'hubR': (873, 598), 'doorSill': (1546, 612), 'winRear': (902, 225), 'bLow': (1113, 312), 'ventTop': (1090, 418), 'ventLow': (1165, 598), 'handleF': (1247, 404), 'tailIn': (447, 360), 'tailFront': (748, 358), 'reflIn': (460, 533), 'reflOut': (650, 565), 'exh': (335, 637), 'exh-': (143, 617), 'rgTop': (905, 163), 'rgLow': (598, 277), 'rgLow-': (335, 277), 'prIn': (316, 455), 'prOut': (505, 471), 'prIn-': (133, 445), 'aerial': (833, 133), 'mark': (1812, 458)},
}
PICKS = {p: {n: (CROP[p][0]+u*CROP[p][2], CROP[p][1]+v*CROP[p][2]) for n, (u, v) in d.items()} for p, d in RAW.items()}
PICKS['oblique'].pop('pdcOut')   # misread: far off in every solution
SIZES = {'side': (2000, 1333), 'front': (2000, 1333), 'rear': (2000, 1333), 'oblique': (2000, 1319), 'rearq2': (2000, 1333)}
g = lambda x, y, z: ((x,), (y,), (z,))
SPAN = [('noseTip', 'tailTip', 430.5)]   # published length less the plan rounding where the side view touches the ends
KNOWN = {'noseTip': ((214.,), 34., (18.,)), 'tailTip': ((-214.,), 42., (37.,)), 'hubF': (123.75, (83.,), 33.1), 'hubR': (-123.75, (84.,), 34.1), 'badge': ((195.,), 0., (70.,)), 'aerial': ((-55.,), 0., (127.,)),
 'windFoot': g(65, 62, 87), 'windTop': g(15, 48, 120), 'doorSill': g(70, 86, 28), 'winRear': g(-90, 62, 105), 'bLow': g(-50, 72, 92), 'ventTop': g(-72, 84, 68), 'ventLow': g(-45, 86, 34), 'handleF': g(-25, 85, 72), 'tailFront': g(-150, 82, 78),
 'reflOut': g(-172, 82, 42), 'reflIn': g(-200, 60, 45), 'drlOut': g(180, 75, 45), 'drlIn': g(205, 48, 42), 'mark': g(165, 84, 62), 'pdcIn': g(212, 30, 48), 'pdcOut': g(185, 70, 50), 'wash': g(180, 62, 58), 'lampTip': g(192, 50, 60),
 'tailIn': g(-205, 46, 75), 'exh': g(-205, 30, 28), 'rgTop': g(-70, 45, 122), 'rgLow': g(-155, 42, 95), 'prIn': g(-212, 30, 60), 'prOut': g(-190, 68, 58)}
# published height and width: top of the roof and widest points (horizontal only) of the head-on photographs
PICKS['front'].update({'flF': (239, 753), 'flF-': (1769, 753)}); PICKS['rear'].update({'flR': (1766, 668), 'flR-': (242, 668)})
PICKS['front']['roofF'] = (1000, 160); PICKS['rear']['roofR'] = (1003, 162); PICKS['side']['roofS'] = (1094, 407)
KNOWN.update({'flF': (125.0, 89.0, 60.0), 'flR': (-125.0, 89.9, 62.0), 'roofF': ((-20.0,), 0.0, 127.6), 'roofR': ((-35.0,), 0.0, 127.6), 'roofS': ((-20.0,), 0.0, 127.89999999999999)})
GUESS = {'side': (0, -1200, 110, 1.57, -.03, 0), 'front': (700, 0, 130, 3.14, -.1, 0), 'rear': (-700, 0, 140, 0, -.12, 0), 'oblique': (550, -420, 150, 2.45, -.12, 0), 'rearq2': (-520, 560, 130, -.8, -.08, 0)}
FOCAL = 5000.
FREE = tuple(PICKS)
