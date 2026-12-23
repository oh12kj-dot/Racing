"""Landmarks of the ZL1 1LE photographed for docs/car-references/measurements/camaro/sources.csv (pixels of the 1.1x enlargement)."""
_G = {
'front': {'lampOut': (447, 550), 'lampOut-': (1532, 540), 'lampIn': (697, 622), 'lampIn-': (1324, 612), 'badge': (1022, 617), 'mouthTop': (670, 697), 'mouthTop-': (1365, 686), 'mouthLow': (693, 905), 'mouthLow-': (1345, 888),
  'ductLow': (617, 888), 'ductLow-': (1412, 870), 'windTop': (672, 285), 'windTop-': (1212, 283), 'windFoot': (585, 415), 'windFoot-': (1318, 408), 'hoodTip': (1020, 522), 'hoodSide': (512, 440), 'hoodSide-': (1445, 437)},
'oblique': {'lampOut-': (705, 695), 'lampIn-': (432, 745), 'badge': (240, 718), 'mouthTop-': (393, 813), 'mouthLow-': (390, 985), 'ductLow-': (455, 985), 'windTop-': (1292, 352), 'windTop': (925, 352), 'windFoot': (715, 480), 'windFoot-': (1190, 505),
  'hubF-': (955, 897), 'hubR-': (1770, 688), 'winRear-': (1615, 405), 'pillarLow-': (1550, 455), 'markF-': (792, 877), 'markR-': (1832, 607), 'doorLow-': (1243, 882)},
'side': {'hubR': (460, 810), 'hubF': (1615, 809), 'winRear': (600, 495), 'pillarLow': (778, 548), 'cap': (580, 597), 'markF': (1773, 768), 'markR': (288, 735), 'doorLow': (1308, 868), 'doorBack': (825, 840)},
'rear': {'tailTopIn-': (705, 525), 'tailTopIn': (1198, 520), 'tailLowIn-': (697, 598), 'tailLowIn': (1210, 592), 'chmsl-': (828, 480), 'chmsl': (1072, 477), 'plateTop-': (830, 700), 'plateTop': (1075, 700), 'plateLow-': (830, 822), 'plateLow': (1077, 820),
  'pipeOut-': (530, 983), 'pipeOut': (1390, 985), 'pipeIn-': (607, 987), 'pipeIn': (1305, 987), 'refl-': (632, 893), 'refl': (1280, 890), 'badgeR': (950, 560)},
'rearq': {'tailTopIn': (258, 466), 'tailLowIn': (260, 517), 'chmsl-': (130, 438), 'chmsl': (198, 434), 'plateTop-': (120, 590), 'plateTop': (188, 592), 'plateLow-': (108, 673), 'plateLow': (178, 677), 'pipeOut': (335, 813), 'pipeIn': (285, 808), 'refl': (258, 736),
  'badgeR': (168, 496), 'hubR': (865, 768), 'hubF': (1675, 695), 'winRear': (917, 375), 'pillarLow': (1103, 440), 'cap': (982, 496), 'markR': (715, 678), 'doorLow': (1502, 765), 'doorBack': (1190, 770)},
}
PICKS = {v: {k: (a/1.1, b/1.1) for k, (a, b) in d.items()} for v, d in _G.items()}
SIZES = {'front': (1800, 1199), 'side': (1800, 1199), 'rear': (1800, 1199), 'oblique': (1800, 1200), 'rearq': (1800, 1198)}
g = lambda x, y, z: ((x,), (y,), (z,))
KNOWN = {'hubF': (140.55, (88.,), 33.28), 'hubR': (-140.55, (88.,), 33.88), 'badge': (228., 0., (72.,)), 'badgeR': ((-240.,), 0., (87.,)), 'hoodTip': ((212.,), 0., (90.,)), 'plateTop': (-235.5, (16.7,), (68.,)), 'plateLow': ((-238.,), (16.7,), (52.,)),
 'lampOut': g(210, 78, 82), 'lampIn': g(228, 45, 72), 'mouthTop': g(232, 48, 60), 'mouthLow': g(232, 45, 25), 'ductLow': g(225, 58, 28), 'windTop': g(15, 55, 128), 'windFoot': g(75, 68, 98), 'hoodSide': g(160, 75, 95),
 'winRear': g(-103, 72, 116), 'pillarLow': g(-55, 85, 100), 'markF': g(190, 92, 45), 'markR': ((-190.,), 93.3, (55.,)), 'doorLow': g(60, 92, 18), 'doorBack': ((-40.,), 92., (26.,)), 'cap': ((-108.,), 93.8, (90.,)),
 'tailTopIn': g(-238, 42, 95), 'tailLowIn': g(-240, 42, 80), 'chmsl': g(-236, 21, 100), 'pipeOut': g(-240, 78, 27), 'pipeIn': g(-240, 62, 27), 'refl': g(-240, 58, 42)}
GUESS = {'front': (640, 0, 125, 3.14, -.1, 0), 'side': (0, 560, 120, -1.57, -.08, 0), 'rear': (-650, 0, 135, 0, -.12, 0), 'oblique': (560, -330, 160, 2.6, -.18, 0), 'rearq': (-560, 330, 150, -.5, -.15, 0)}
FOCAL = 2000.
FREE = tuple(PICKS)
