"""Landmarks of the Aston Martin DB11 / DB11 AMR in docs/car-references/measurements/db11/sources.csv, in photo pixels.

Several cars of the same body are combined; AMR-only trim is taken from front, oblique2 and rearq2.
"""
PICKS = {
'side': {'hubF': (1558, 490), 'hubR': (360, 487), 'lampTop': (1658, 298), 'lampLow': (1840, 373), 'ventT': (1262, 312), 'handle': (738, 300), 'qTip': (442, 186), 'bLow': (665, 237), 'tailTip': (175, 275), 'roof': (790, 87)},
'oblique': {'hubF': (1038, 618), 'hubR': (180, 523), 'badge': (1692, 451), 'lampTop': (1155, 395), 'lampLow': (1470, 505), 'grC': (1432, 595), 'grP': (1453, 553), 'ventT': (800, 385), 'handle': (450, 344), 'qTip': (330, 215), 'bLow': (455, 283), 'windFoot': (835, 303)},
'oblique2': {'hubF-': (1264, 783), 'hubR-': (1775, 497), 'badge': (447, 660), 'lampTop-': (1150, 535), 'lampLow-': (785, 730), 'grC-': (848, 855), 'grP-': (808, 797), 'handle-': (1618, 363), 'windFoot-': (1360, 375)},
'front2': {'badge': (958, 635), 'lampTop': (195, 483), 'lampTop-': (1715, 455), 'lampLow': (443, 700), 'lampLow-': (1478, 690), 'grC': (362, 895), 'grC-': (1565, 870), 'grP': (393, 810), 'grP-': (1535, 787), 'windFoot': (385, 325), 'windFoot-': (1525, 305), 'wideF': (90, 650), 'wideF-': (1825, 640)},
'front': {'badge': (973, 595), 'lampTop': (375, 465), 'lampTop-': (1580, 465), 'lampLow': (500, 655), 'lampLow-': (1445, 655), 'grC': (437, 812), 'grC-': (1513, 812), 'grP': (465, 740), 'grP-': (1488, 740), 'windFoot': (600, 383), 'windFoot-': (1350, 383), 'roof': (965, 240)},
'lamp': {'hubF-': (1357, 657), 'hubR-': (1784, 497), 'badge': (452, 406), 'lampTop-': (1243, 345), 'lampLow-': (840, 490), 'grC-': (905, 640), 'grP-': (870, 565), 'windFoot-': (1420, 275)},
'rearq': {'hubF': (1780, 546), 'hubR': (1017, 620), 'ventT': (1632, 360), 'handle': (1282, 363), 'qTip': (950, 228), 'bLow': (1185, 290), 'tailTip': (828, 335), 'tailIn': (418, 368), 'tailIn-': (165, 350), 'split': (530, 365), 'badgeR': (277, 350), 'pipe': (628, 605)},
'rear2': {'hubF': (1742, 482), 'hubR': (1373, 763), 'handle': (1496, 397), 'qTip': (1200, 270), 'bLow': (1402, 330), 'tailTip': (1168, 455), 'tailIn': (617, 536), 'tailIn-': (243, 508), 'split': (790, 530), 'badgeR': (405, 508), 'pipe': (925, 850)},
'rearhigh': {'hubF-': (413, 575), 'hubR-': (813, 820), 'handle-': (633, 544), 'bLow-': (705, 495), 'tailTip-': (978, 622), 'tailIn-': (1357, 652), 'split-': (1258, 668), 'badgeR': (1465, 617), 'pipe-': (1175, 877)},
'rearq2': {'hubF': (1838, 557), 'hubR': (928, 758), 'ventT': (1725, 400), 'handle': (1358, 406), 'qTip': (930, 250), 'bLow': (1238, 330), 'tailTip': (560, 385)},
}
SIZES = {'side': (1920, 703), 'oblique': (1920, 849), 'oblique2': (1920, 1200), 'front2': (1920, 1334), 'front': (1920, 1280), 'lamp': (1920, 982), 'rearq': (1920, 868), 'rear2': (1920, 1159), 'rearhigh': (1920, 1280), 'rearq2': (1920, 1080)}
g = lambda x, y, z: ((x,), (y,), (z,))
KNOWN = {'hubF': (140.25, 93., 35.6), 'hubR': (-140.25, 93., 35.7), 'wideF': (140.25, 97.5, (55.,)), 'roof': ((-30.,), 0., 128.5), 'badge': ((220.,), 0., (70.,)), 'badgeR': ((-222.,), 0., (82.,)), 'lampTop': g(170, 78, 78), 'lampLow': g(210, 60, 62), 'grC': g(220, 52, 42), 'grP': g(218, 50, 50),
 'ventT': g(70, 90, 75), 'handle': g(-50, 92, 77), 'qTip': g(-118, 70, 102), 'bLow': g(-65, 80, 91), 'windFoot': g(80, 72, 92), 'tailTip': g(-185, 84, 82), 'tailIn': g(-222, 35, 76), 'split': g(-218, 52, 76), 'pipe': g(-215, 58, 38)}
GUESS = {'side': (0, 700, 130, -1.57, -.06, 0), 'oblique': (480, 420, 140, -2.4, -.12, 0), 'oblique2': (450, -280, 190, 2.6, -.25, 0), 'front2': (520, 0, 140, 3.14, -.15, 0), 'front': (560, 0, 140, 3.14, -.15, 0), 'lamp': (520, -260, 120, 2.7, -.1, 0),
 'rearq': (-480, 400, 140, -.7, -.12, 0), 'rear2': (-470, 200, 170, -.4, -.2, 0), 'rearhigh': (-520, -300, 220, .5, -.25, 0), 'rearq2': (-330, 420, 120, -.9, -.08, 0)}
FOCAL = 1900.
FREE = tuple(PICKS)
