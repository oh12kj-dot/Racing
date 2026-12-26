"""Landmarks of the GR86 photographed for docs/car-references/measurements/gr86/sources.csv (photo pixels)."""
PICKS = {
'front': {'lampOut': (240, 850), 'lampOut-': (1606, 848), 'lampIn': (480, 1078), 'lampIn-': (1408, 1086), 'badge': (952, 1100), 'mouthTop-': (1404, 1163), 'mouthLow': (415, 1412), 'mouthLow-': (1468, 1412), 'windFoot': (382, 713), 'windFoot-': (1451, 713),
  'windTop': (559, 494), 'windTop-': (1272, 494), 'ventTip': (373, 1209), 'hoodLamp': (424, 946), 'hoodLamp-': (1452, 946), 'fendLamp': (210, 967), 'fendLamp-': (1645, 962), 'proj': (300, 946), 'proj-': (1556, 944)},
'side': {'hubF-': (246, 601), 'hubR-': (1186, 600), 'tailTip-': (1262, 407), 'winRear-': (1066, 362), 'divTop-': (925, 322), 'divLow-': (912, 395), 'doorLow-': (479, 630), 'winFront-': (530, 412), 'fVentTop-': (393, 485), 'hanF-': (841, 455), 'hanR-': (924, 454)},
'oblique': {'lampOut': (943, 483), 'lampIn': (1330, 613), 'badge': (1571, 604), 'mouthTop': (1432, 657), 'mouthTop-': (1696, 633), 'mouthLow': (1335, 859), 'ventTip': (1330, 706), 'windFoot': (564, 443), 'windTop': (477, 301), 'hubF': (820, 784), 'hubR': (71, 708),
  'winFront': (523, 449), 'divLow': (246, 457), 'divTop': (280, 357), 'doorLow': (524, 805), 'fVentTop': (579, 569), 'fVentLow': (551, 797), 'hanR': (200, 542), 'hanF': (246, 540), 'hoodLamp': (1201, 530), 'fendLamp': (1028, 562), 'proj': (1076, 547)},
'rearq': {'hubR': (966, 992), 'hubF': (1716, 902), 'badgeR': (213, 694), 'tailTip': (786, 609), 'tailInLow': (359, 722), 'winRear': (1017, 547), 'divTop': (1148, 505), 'divLow': (1215, 626), 'chmsl': (248, 576), 'chmsl-': (189, 597), 'plateTop-': (135, 843), 'plateTop': (209, 839), 'plateLow': (179, 952), 'plateLow-': (109, 943),
  'pipe': (292, 1043), 'hanR': (1262, 718), 'hanF': (1338, 728), 'cap': (800, 691), 'fVentLow': (1601, 972), 'fin': (822, 467), 'deckCor': (618, 594), 'redLow': (373, 709), 'badge86': (299, 735)},
'rearq2': {'hubR': (876, 1058), 'hubF': (1700, 659), 'badgeR': (139, 753), 'tailTip': (683, 768), 'tailInLow': (271, 881), 'winRear': (954, 570), 'divTop': (1110, 432), 'divLow': (1177, 582), 'rgTop': (942, 426), 'rgLow': (624, 636), 'rgTop-': (618, 353), 'rgLow-': (321, 505), 'cap': (701, 864), 'hanR': (1210, 697), 'hanF': (1286, 664),
  'fin': (768, 317), 'deckCor': (505, 770), 'redLow': (288, 868), 'badge86': (221, 866)},
'rear': {'tailInLow-': (1083, 1066), 'rgLow-': (798, 451), 'rgTop-': (898, 226), 'pipe-': (996, 1881), 'fin': (1435, 74), 'deckCor-': (692, 670), 'redLow-': (1050, 1018)},
'tail': {'tailTip': (1738, 522), 'tailInLow': (488, 885), 'badgeR': (261, 718), 'chmsl': (273, 451), 'deckCor': (1223, 499), 'fin': (1436, 184), 'redLow': (501, 847), 'badge86': (367, 881)},
'lamp': {'lampOut': (134, 108), 'lampIn': (1404, 697), 'ventTip': (1298, 1062), 'mouthLow': (1240, 1265), 'hoodLamp': (1035, 359), 'fendLamp': (359, 518), 'proj': (559, 380)},
}
SIZES = {'front': (1800, 1800), 'rear': (1638, 2048), 'side': (1445, 963), 'oblique': (1728, 1151), 'rearq': (1800, 1439), 'rearq2': (1800, 1439), 'lamp': (1800, 1439), 'tail': (1800, 1439)}
g = lambda x, y, z: ((x,), (y,), (z,))
KNOWN = {'hubF': (128.75, (80.,), 31.46), 'hubR': (-128.75, (80.,), 31.46), 'badge': ((205.,), 0., (65.,)), 'badgeR': ((-208.,), 0., (80.,)), 'plateTop': ((-212.,), 15.24, (62.,)), 'plateLow': ((-213.,), 15.24, (47.,)), 'fin': ((-85.,), 0., (130.,)),
 'lampOut': g(165, 78, 78), 'lampIn': g(195, 52, 62), 'mouthTop': g(205, 48, 55), 'mouthLow': g(203, 58, 28), 'ventTip': g(200, 65, 52), 'windFoot': g(62, 66, 90), 'windTop': g(5, 50, 122), 'hoodLamp': g(188, 58, 70), 'fendLamp': g(175, 82, 66), 'proj': g(178, 70, 68),
 'tailTip': g(-155, 78, 88), 'winRear': g(-95, 68, 104), 'divTop': g(-55, 60, 118), 'divLow': g(-52, 74, 93), 'doorLow': g(65, 84, 23), 'winFront': g(50, 70, 90), 'fVentTop': g(90, 85, 65), 'fVentLow': g(72, 86, 20), 'hanF': g(-33, 84, 75), 'hanR': g(-55, 84, 75),
 'tailInLow': g(-205, 45, 68), 'redLow': g(-205, 46, 71), 'chmsl': g(-207, 9, 95), 'pipe': g(-212, 55, 27), 'cap': g(-158, 83, 74), 'deckCor': g(-180, 62, 92), 'badge86': g(-207, 25, 70), 'rgTop': g(-60, 45, 123), 'rgLow': g(-140, 50, 101)}
GUESS = {'front': (520, 0, 110, 3.14, -.1, 0), 'side': (0, -560, 80, 1.57, 0, 0), 'rear': (-480, -60, 140, .1, -.2, 0), 'oblique': (450, 330, 100, -2.5, -.1, 0), 'rearq': (-480, 330, 90, -.6, -.05, 0), 'rearq2': (-450, 370, 230, -.7, -.35, 0), 'tail': (-420, 260, 95, -.7, -.05, 0), 'lamp': (330, 200, 130, -2.5, -.35, 0)}
FOCAL = 2000.
FREE = tuple(p for p in PICKS if p != 'lamp')
