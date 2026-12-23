"""Landmarks of the Maserati MC20 in docs/car-references/measurements/mc20/sources.csv, in photo pixels.

Several cars of the same model are combined, so only standard body features are used.
"""
PICKS = {
'side': {'hubF-': (365, 883), 'hubR-': (1519, 904), 'lampTop-': (218, 716), 'lampLow-': (100, 782), 'windFoot-': (542, 683), 'handle-': (1045, 762), 'trident-': (1213, 608), 'qTop-': (1180, 565), 'qLow-': (1160, 652), 'tailOut-': (1718, 712), 'covF-': (1230, 530), 'dot-': (516, 793), 'roof': (965, 494)},
'oblique': {'hubF-': (913, 628), 'hubR-': (1762, 455), 'badge': (168, 517), 'lampTop-': (728, 440), 'lampLow-': (435, 562), 'mouth-': (337, 697), 'windFoot-': (1085, 343), 'handle-': (1480, 370), 'trident-': (1480, 202), 'qTop-': (1432, 163), 'qLow-': (1462, 254), 'dot-': (1075, 480)},
'front2': {'wideF': (344, 890), 'wideF-': (1577, 890), 'badge': (970, 882), 'lampTop': (397, 703), 'lampTop-': (1530, 705), 'lampLow': (525, 873), 'lampLow-': (1410, 876), 'hoodC': (736, 817), 'hoodC-': (1199, 819), 'mouth': (597, 1053), 'mouth-': (1342, 1058), 'windFoot': (530, 625), 'windFoot-': (1388, 628), 'roof': (970, 378)},
'front': {'wideF': (318, 770), 'wideF-': (1503, 760), 'badge': (950, 878), 'lampTop': (362, 625), 'lampTop-': (1455, 603), 'lampLow': (475, 845), 'lampLow-': (1392, 823), 'hoodC': (697, 787), 'hoodC-': (1180, 777), 'mouth': (560, 1047), 'mouth-': (1325, 1020), 'windFoot': (510, 480), 'windFoot-': (1262, 475), 'roof': (900, 224)},
'high': {'badge': (347, 748), 'lampTop-': (1265, 533), 'lampLow-': (952, 827), 'hoodC-': (688, 703), 'hoodC': (225, 619), 'mouth-': (810, 1050), 'windFoot-': (1250, 330), 'windFoot': (510, 290)},
'rearq': {'hubF': (1780, 628), 'hubR': (980, 803), 'handle': (1355, 557), 'trident': (1103, 382), 'qTop': (1105, 327), 'qLow': (1210, 440), 'tailOut': (790, 555), 'tailIn': (360, 530), 'covF': (1038, 340), 'pipe': (325, 785), 'pipe-': (122, 745), 'dot': (1703, 541), 'fin': (497, 393)},
'rearq2': {'hubF-': (123, 480), 'hubR-': (745, 773), 'handle-': (415, 448), 'trident-': (666, 270), 'qTop-': (690, 207), 'qLow-': (565, 328), 'tailOut-': (943, 537), 'tailIn-': (1485, 495), 'covF-': (740, 232), 'deck-': (1270, 470), 'deck': (1745, 400), 'pipe-': (1520, 805), 'pipe': (1765, 730), 'dot-': (168, 401), 'fin': (1318, 303)},
'rear2': {'tailOut': (1603, 705), 'tailOut-': (232, 648), 'tailIn': (1052, 705), 'tailIn-': (530, 673), 'covF': (1398, 345), 'covF-': (722, 350), 'deck': (1270, 657), 'deck-': (425, 620), 'pipe': (1000, 1083), 'pipe-': (560, 1042), 'fin': (913, 468)},
}
SIZES = {'side': (1920, 1280), 'oblique': (1920, 887), 'front2': (1920, 1279), 'front': (1920, 1280), 'high': (1567, 1175), 'rearq': (1920, 1114), 'rearq2': (1920, 1105), 'rear2': (1920, 1440)}
g = lambda x, y, z: ((x,), (y,), (z,))
KNOWN = {'wideF': (135., 98.2, (50.,)), 'hubF': (135., 91.5, 33.97), 'hubR': (-135., 91.5, 34.55), 'badge': ((230.,), 0., (55.,)), 'fin': ((-165.,), 0., (100.,)), 'roof': (5., 0., 122.1), 'lampTop': g(170, 78, 72), 'lampLow': g(200, 58, 58), 'windFoot': g(90, 70, 82), 'handle': g(-25, 92, 65), 'trident': g(-60, 72, 100), 'qTop': g(-55, 62, 110), 'qLow': g(-52, 78, 90),
 'tailOut': g(-185, 84, 76), 'tailIn': g(-215, 38, 74), 'covF': g(-70, 60, 112), 'dot': g(98, 94, 57), 'mouth': g(212, 48, 35), 'hoodC': g(185, 32, 72), 'deck': g(-205, 50, 90), 'pipe': g(-222, 28, 40)}
GUESS = {'side': (30, -640, 110, 1.57, -.06, 0), 'oblique': (480, -330, 130, 2.5, -.12, 0), 'front2': (560, 0, 120, 3.14, -.1, 0), 'front': (560, -20, 170, 3.14, -.2, 0), 'high': (420, -140, 190, 2.85, -.3, 0),
 'rearq': (-480, 330, 120, -.6, -.1, 0), 'rearq2': (-430, -330, 130, .65, -.12, 0), 'rear2': (-480, 60, 170, -.1, -.2, 0)}
FOCAL = 1900.
FREE = tuple(PICKS)
