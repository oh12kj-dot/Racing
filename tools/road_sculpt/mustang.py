"""Ford Mustang GT Performance Pack: fitted volume (fit_mustang.py) with every opening traced on the photographs."""
from kit import *; import body, fit_mustang as F_; from picks_mustang import CROP
B_ = F_.make(body.load('tools/road_sculpt/fit_mustang.json')).nose(); BOX = F_.BOX; floor = F_.floor
PH = body.Photos('mustang', {**CROP, 'px': (0, 0, 1), 'fr': (100, 180, .27368), 're': (580, 170, .27368), 'fl': (170, 560, .23684), 'rl': (580, 540, .27368), 'sf': (60, 260, .29474), 'sr': (580, 260, .29474), 'ss': (20, 480, .61053), 'ro': (60, 260, .36842), 'lm': (0, -781.2, .71471), 'ob': (40, 250, .39309), 'rt': (580, 60, .29366), 'ft': (260, -139.7, .29366)})
MR = 606.
# recess round the number plate, sunk louvre field and raised centre of the bonnet
recess(B_, PH, 'rear', [(95, 1212), (660, 1213), (702, 1225), (915, 1440), (745, 1530), (95, 1534)], 're', 'rear', -2.6, 2.6, (0, 5))
field = B_
def build(cams, h=3.1):
    c = Car('mustang', field, BOX, cams, h); o, sk = c.o, c.sk; P = PH; T = lambda ph, px, crop=None: c.trace(ph, P(ph, px, crop)); X = np.array([1., 0, 0])
    nose = lambda p: p[:, 0] > 150; tail = lambda p: p[:, 0] < -150; flank = lambda p: p[:, 1] > 50; up = lambda p: p[:, 2] > 88; mid = lambda q: (q.__setitem__((slice(None, None, len(q)-1), 1), -9), q)[1]; S = lambda px, k: T('side', px, k)[:, [0, 2]]
    F = lambda px, k='fr': T('front', px, k); R = lambda px, k='re': T('rear', px, k); RO = lambda px: T('rear_oblique', px, 'ro'); LM = lambda px: T('lamp', px, 'lm'); c.fold(9); [c.sk.even(lambda p: (p[:, 0] < -195) & ((np.abs(p[:, 1]) < 46) & (p[:, 2] > 48) & (p[:, 2] < 71) | (p[:, 2] > 92) & (p[:, 2] < 105)), 1.5, .3) for _ in range(3)]
    # ---- glass, and the slot of the third brake lamp in the header
    q = F([(1150, 947), (850, 950), (620, 958), (480, 968), (420, 985), (350, 1022), (300, 1070), (240, 1160), (170, 1300), (112, 1445)], 'ft'); q[0, 1] = -9; e = np.array([(58, 69), (67, 62), (76, 48), (82, 28), (84, -9)])
    c.region('wind', fillet(np.r_[q[:, :2], e], [0, 3, 3, 2, 1, 2, 2, 3, 3, 0, 1, 3, 4, 4, 0]), 'top', lambda p: up(p) & (p[:, 0] > -20), band=2)
    q = R([(90, 235), (600, 237), (850, 250), (950, 270), (1060, 305), (1090, 420), (1122, 600), (1136, 752), (1060, 770), (900, 788), (90, 786)], 'rt'); q[-1, 1] = -9; hd = even(q[:5]); c.region('rglass', fillet(np.r_[hd, q[5:, :2]], [0]*len(hd)+[2, 3, .8, 2, 2, 0]), 'top', lambda p: up(p) & (p[:, 0] < -50), band=2); c.hd = hd[hd[:, 1] >= 0]
    lo = np.r_[S([(1318, 586), (1900, 584)], 'sf'), S([(300, 580), (600, 575), (780, 553), (990, 512), (1056, 455)], 'sr')]; hi = np.r_[S([(1045, 438), (900, 403), (700, 360), (540, 334), (400, 319), (270, 315), (130, 324), (0, 350)], 'sr'), S([(1650, 408), (1500, 488)], 'sf')]
    c.region('door', fillet(np.r_[lo, hi], [.3, 0, 0, 3, 4, 3, .8, .6]+[3]*9), 'side', lambda p: (p[:, 1] > 38) & up(p), band=2)
    glassframe(c, 2.4, 4.6)
    q = S([(612, 372), (628, 372), (572, 575), (548, 575)], 'sr'); q[:2, 1] += 2; q[2:, 1] -= 2; q[[1, 2], 0] -= 1.5; q[[0, 3], 0] += 1.5; c.region('pillarB', q, 'side', lambda p: (p[:, 1] > 38) & up(p), over=('door',), refine=3)
    y = np.linspace(-9, 23, 18); hx = np.interp(np.abs(y), hd[hd[:, 1] >= 0][:, 1], hd[hd[:, 1] >= 0][:, 0]); c.region('chmsl', np.r_[np.stack([hx+.7, y], 1), np.stack([hx+.8+1.7*np.clip((23.5-np.abs(y))/9, 0, 1)**.5, y], 1)[::-1]], 'top', lambda p: p[:, 2] > 112, refine=3, band=1.5)
    q = T('rear_oblique', [(560, 310), (574, 312), (586, 316)], 'px')[:, :2]; c.gap(np.r_[[(q[0, 0], q[0, 1]-2)], q], 'top', lambda p: p[:, 2] > 105)
    # ---- nose
    c.region('lamp', fillet(LM([(778, 1628), (872, 1611), (1060, 1604), (1250, 1576), (1362, 1546), (1325, 1600), (1262, 1662), (1150, 1680), (1000, 1689), (852, 1693)])[:, 1:], [.3, .8, 3, 2, .3, 3, 2, 3, 3, .8]), 'front', nose, refine=2)
    c.region('mouth', fillet(mid(F([(1827, 1111), (1240, 1109), (955, 1104), (870, 1255), (802, 1400), (797, 1432), (830, 1482), (930, 1583), (1000, 1610), (1240, 1622), (1827, 1621)]))[:, 1:], [0, 3, .4, 2, 1, .6, 1.5, 2, 2, 3, 0]), 'front', nose, refine=2)
    LO = c.region('low', fillet(mid(F([(1826, 370), (1400, 362), (952, 334), (900, 410), (830, 506), (1000, 547), (1300, 555), (1826, 572)], 'fl'))[:, 1:], [0, 3, .4, 2, .6, 2, 3, 0]), 'front', nose, refine=2)
    FO = c.region('fog', fillet(F([(385, 1318), (440, 1300), (505, 1335), (560, 1390), (640, 1500), (730, 1590), (900, 1660), (800, 1690), (700, 1775), (640, 1770), (440, 1740), (400, 1700), (368, 1620), (378, 1400)])[:, 1:], [.8, .8, 2, 3, 3, 2, .3, .5, 1, 2, 1, 1, 2, 4]), 'front', nose, refine=2)
    q = F([(1826, 641), (800, 624), (700, 602), (400, 560), (150, 522), (105, 470), (78, 300), (62, 135)], 'fl')[:, 1:]; q[0, 0] = -9; c.region('lip', np.r_[q, [(q[-1, 0]+4, q[-1, 1]), (105, 0), (-9, 0)]], 'front', lambda p: p[:, 0] > 160, refine=1)
    SC = c.region('scoop', fillet(mid(F([(1827, 626), (1330, 636), (1307, 652), (1318, 690), (1345, 735), (1385, 757), (1827, 760)]))[:, :2], [0, 1, .8, 2, 1, 1, 0]), 'top', lambda p: (p[:, 2] > 72) & (p[:, 0] > 120), refine=2)
    # ---- tail
    q = R([(1035, 675), (1300, 676), (1530, 680), (1580, 700), (1640, 760), (1650, 815), (1640, 905), (1600, 945), (1500, 966), (1250, 980), (1040, 991), (998, 790)])[:, 1:]; q[3:8, 0] += (2, 6, 6, 6, 4)   # the outer end is drawn from the side: see limit
    c.region('tail', fillet(q, [.4, 3, 2, 2, 2, 1.2, 1.5, 1.2, 2, 3, .4, .3]), 'rear', lambda p: p[:, 0] < -190, refine=2, limit=lambda p: p[:, 0]-np.interp(p[:, 2], [76, 80, 84, 88, 90, 94], [-213, -210.5, -208, -205.5, -205.5, -208]))
    q = R([(95, 183), (660, 183), (745, 172), (830, 132), (920, 92), (1300, 82), (1550, 77), (1612, 88), (1655, 132), (1678, 220), (1690, 350), (1703, 478), (1775, 503), (1790, 460), (1807, 345)], 'rl')[:, 1:]; q[0, 0] = -9; c.region('val', np.r_[fillet(q, [0, 2, 3, 2, 1, 3, 3, 2, 2, 3, 3, .5, .8, 1, 0]), [(q[-1, 0]+3, 4), (-9, 4)]], 'rear', tail, refine=2)
    c.region('exh', fillet(R([(1038, 655), (1040, 520), (1070, 462), (1130, 428), (1420, 415), (1465, 440), (1488, 500), (1492, 655)], 'rl')[:, 1:], [.3, 1.5, 1.5, 1.5, 1.5, 1.5, 1.5, .3]), 'rear', tail, over=('val', ''), refine=2)
    # ---- flanks
    c.region('mark', fillet(S([(173, 122), (184, 122), (172, 176), (160, 180)], 'ss'), .3), 'side', flank, refine=2); c.region('markR', fillet(S([(1649, 104), (1661, 104), (1676, 160), (1665, 157)], 'ss'), .3), 'side', flank, refine=2)
    q = S([(527, 256), (570, 240), (620, 232), (900, 233), (1130, 230), (1323, 228)], 'ss'); c.region('sill', np.r_[fillet(q, 3), [(q[-1, 0]-1, 4), (q[0, 0]+1, 4)]], 'side', lambda p: (p[:, 1] > 45) & (np.abs(p[:, 0]) < 108), refine=1)
    c.arches([(135.95, 34.3, 37.4), (-135.95, 35.1, 38.3)])
    # ---- shut lines
    low = lambda p: (p[:, 1] > 50) & (p[:, 2] < 101)
    c.gap(np.r_[S([(1320, 590), (1270, 610), (1240, 650), (1218, 720), (1210, 800), (1213, 900), (1225, 1050)], 'sf'), S([(655, 170), (668, 222)], 'ss')], 'side', low); c.gap(S([(668, 222), (700, 224), (900, 219), (1090, 212), (1130, 204), (1160, 165), (1190, 100), (1215, 30)], 'ss'), 'side', low); c.gap(S([(1215, 30.3), (1222, 0)], 'ss'), 'side', low); c.gap(S([(646, 720), (640, 670), (600, 578)], 'sr'), 'side', low)
    c.gap(S([(1172, 154), (1330, 147)], 'ss'), 'side', flank); c.gap(S([(527, 218), (668, 209)], 'ss'), 'side', flank); c.gap(S([(1462, 890), (1810, 690)], 'sr'), 'side', lambda p: p[:, 1] > 50); c.gap(LM([(1362, 1545), (1405, 1548), (1465, 1566)])[:, [0, 2]], 'side', lambda p: p[:, 1] > 60)
    q = F([(1826, 971), (1200, 984), (880, 992), (760, 1022), (690, 1030)]); q[0, 1] = -9; c.gap(q[:, 1:], 'front', nose); c.gap(F([(510, 975), (490, 860), (482, 700), (495, 600), (540, 530), (600, 455), (645, 395)])[:, :2], 'top', lambda p: (p[:, 2] > 70) & (p[:, 0] > 60))
    c.gap(R([(1424, 565), (1424, 640), (1420, 674)])[:, 1:], 'rear', tail); q = R([(95, 786), (600, 789), (998, 790)]); q[0, 1] = -9; c.gap(q[:, 1:], 'rear', tail); q = R([(95, 1070), (690, 1065), (800, 1045), (1037, 988)]); q[0, 1] = -9; c.gap(q[:, 1:], 'rear', tail)
    c.plate = (-238., 0, R([(95, 1375)])[0, 2]); details(c, T, P, S, dict(LO=LO, FO=FO, SC=SC)); return c
def quads(c, rows, finish, D, depth):
    """Lamp element from rows of (left, right) skin points, hung behind the lens."""
    A = np.array(rows, float)+np.asarray(D)*depth; n = -np.asarray(D, float); a = [spline(A[:, k], 14) if len(A) > 2 else np.linspace(A[0, k], A[1, k], 8) for k in range(A.shape[1])]; c.o.strip(finish, a, [np.tile(n, (len(a[0]), 1))]*len(a))
def details(c, T, P, S, g):
    o, sk = c.o, c.sk; X = np.array([1., 0, 0]); F = lambda px, k='fr': T('front', px, k); R = lambda px, k='re': T('rear', px, k); LM = lambda px: T('lamp', px, 'lm')
    for n, v in (('wind', 'top'), ('rglass', 'top'), ('door', 'side')): window(c, n, v)
    pillar(c)
    c.skin('pillarB', 'black'); c.pocket('chmsl', 'top', .5, lip=.15, rim='black', floor='black'); c.skin('chmsl', 'gloss', -.1); y = np.linspace(-15, 15, 24); b = sk.cast(np.stack([np.interp(np.abs(y), c.hd[:, 1], c.hd[:, 0])+1.5, y, 0*y+170], 1), DIR['top']); o.ribbon('stop', b+[0, 0, .02], sk.normal(b*[1, 1, 1]), .55, .05)
    # head lamp: three bars of light above three square projector modules
    D = np.array([-.80, -.52, -.28]); D /= np.linalg.norm(D); c.pocket('lamp', D, 5., lip=.35, rim='black', floor='smoke'); c.skin('lamp', 'lens', -.12)
    for a in ([(880, 1628), (910, 1626), (942, 1624)], [(960, 1623), (1015, 1621), (1072, 1616)], [(1090, 1614), (1170, 1604), (1245, 1592)]): c.lines('lamp', P('lamp', a, 'lm'), D, 'white', 1.7, .5, n=16)
    c.proj = []
    for (x, y), w in (((895, 1652), 42), ((1035, 1648), 42), ((1160, 1633), 42)):
        q = LM([(x-w, y-22), (x+w, y-26), (x+w-8, y+18), (x-w+12, y+24)])+D*2.2; q -= np.outer((q-q.mean(0))@D, D); pill(c, q, D, 2.4, .2, 'steel', 'black', corner=.45); c.proj.append((*(q.mean(0)+D*.5), 1.9)); b = q*.86+q.mean(0)*.14; o.ribbon('white', spline(np.array([b[0], b[3], b[2], b[1]]), 20)+D*.2, -D, .35, .1)
    c.lines('lamp', P('lamp', [(1275, 1585), (1305, 1578), (1300, 1600), (1258, 1645)], 'lm'), D, 'amber', 1.4, 1.6, n=16)
    # grille: hexagon net, bright-edged corner ducts, satin lower panel, radar cover
    c.pocket('mouth', 'front', 9., lip=1., rim='paint', wall='black', floor='inlet'); K = -X
    a = F([(1262, 1124), (1826, 1120), (1826, 1450), (1175, 1450)]); pattern(sk, o, a[:, 1:]*[1, 1]*np.array([[1, 1], [0, 1], [0, 1], [1, 1]])-np.array([[0, 0], [9, 0], [9, 0], [0, 0]]), 'front', hexflat((0, a[:, 1].max(), a[:, 2].min(), a[:, 2].max()), 3.1, .52), 2.6, .5, 'mesh', .1, .35)
    q0 = F([(985, 1122), (835, 1395), (872, 1438), (1062, 1490), (1142, 1480), (1252, 1125)])+K*1.; q1 = F([(1012, 1134), (876, 1368), (905, 1398), (1080, 1448), (1118, 1448), (1216, 1137)])+K*1.; i = list(range(6))+[0]; m = q0.mean(0); d = q0-m; d /= np.linalg.norm(d, axis=1)[:, None]
    for a, b in zip(range(6), i[1:]): o.strip('satin', [q0[[a, b]], q1[[a, b]]], [np.tile(X, (2, 1))]*2); e = np.cross(q1[b]-q1[a], X); e /= np.linalg.norm(e); e *= -np.sign(e@(q1[a]-m)); o.strip('black', [q1[[a, b]], q1[[a, b]]+K*6], [np.tile(e, (2, 1))]*2); o.strip('gloss', [q0[[a, b]], q0[[a, b]]+K*5], [np.tile(-e, (2, 1))]*2)
    pattern(sk, o, q1[:, 1:], 'front', hexflat((q1[:, 1].min(), q1[:, 1].max(), q1[:, 2].min(), q1[:, 2].max()), 3.1, .52), 3.4, .5, 'mesh', .1, .35)
    q = F([(1172, 1470), (1500, 1478), (1826, 1482)])+K*1.2; q[-1, 1] = 0; o.tube('satin', spline(q, 20), .55, 8)
    a = F([(1826, 1496), (1500, 1494), (1170, 1488), (1060, 1498), (900, 1452), (835, 1418)])+K*.9; b = F([(1826, 1619), (1500, 1620), (1240, 1619), (1010, 1606), (935, 1580), (838, 1486)])+K*.5; a[0, 1] = b[0, 1] = 0; a, b = spline(a, 40), spline(b, 40); n = np.tile(X*.98-[0, 0, -.15], (40, 1)); o.strip('satin', [a+K*2, a, b], [np.tile([0, 0, 1.], (40, 1)), n, n])
    LO, FO = g['LO'], g['FO']; c.pocket('low', 'front', 8., lip=.8, rim='paint', wall='black', floor='inlet'); pattern(sk, o, LO, 'front', hexflat((0, LO[:, 0].max(), LO[:, 1].min(), LO[:, 1].max()), 3.1, .52), 2., .5, 'mesh', .2, .35)
    q = F([(1660, 366), (1826, 370), (1826, 570), (1660, 564)], 'fl')+K*1.2; q[1:3, 1] = 0; o.strip('satin', [q[[0, 1]], q[[3, 2]]], [np.tile(X, (2, 1))]*2); o.strip('satin', [q[[0, 3]], q[[0, 3]]+K*5], [np.tile([0, 1., 0], (2, 1))]*2)
    c.pocket('fog', 'front', 7., lip=.8, rim='paint', wall='black', floor='inlet'); q = F([(560, 1455), (470, 1410), (440, 1425), (415, 1480), (400, 1600), (415, 1690), (450, 1735)])+K*1.; q = spline(q, 40); o.strip('satin', [q+[0, .9, 0], q-[0, 1.2, 0], q+K*4-[0, 2., 0]], [np.tile(X, (40, 1)), np.tile(X-[0, .5, 0], (40, 1)), np.tile([0, -1., 0], (40, 1))]); FM = F([(430, 1510), (600, 1565), (720, 1600), (850, 1650), (780, 1690), (695, 1765), (640, 1765), (450, 1735)])[:, 1:]; pattern(sk, o, FM, 'front', hexflat((FM[:, 0].min(), FM[:, 0].max(), FM[:, 1].min(), FM[:, 1].max()), 2.2, .62), 2.6, .5, 'mesh', .1, .4)
    c.pocket('lip', 'front', .5, lip=.35, rim='paint', wall='gap', floor=None); c.skin('lip', 'black'); q = F([(1826, 690), (900, 680), (740, 670), (600, 665), (400, 632), (200, 598), (130, 555), (90, 480)], 'fl'); q[0, 1] = 0; q = spline(q, 60); o.tube('satin', q, .45, 8)
    # bonnet outlet: four blades and a centre strut in a sunk frame
    SC = g['SC']; c.pocket('scoop', 'top', 3.5, lip=.6, rim='gloss', wall='black', floor='inlet')
    for y0, y1 in ((648, 655), (672, 682), (698, 708), (726, 738)):
        a = F([(1320+(y0-640)*.3, y0), (1826, y0-8)]); b = F([(1328+(y1-640)*.3, y1), (1826, y1-8)]); a[1, 1] = b[1, 1] = 0; a, b = (np.linspace(v[0], v[1], 16) for v in (a, b)); a += [0, 0, -.5]; b += [0, 0, -1.6]; n = np.tile([.35, 0, .94], (16, 1)); o.strip('black', [a, b], [n, n])
    a = F([(1826, 632), (1826, 745)]); a[:, 1] = 0; s = np.linspace(a[0], a[1], 8)-[0, 0, .25]; o.tube('gloss', s, .55, 8)
    # tail: three folded bars, each split into running and brake light
    D2 = np.array([.94, -.34, 0]); c.pocket('tail', D2, 3., lip=.35, rim='gloss', floor='smoke'); c.skin('tail', 'redlens', -.1)
    for r in (((1070, 1174, 697), (1086, 1181, 786), (1119, 1222, 968)), ((1250, 1350, 696), (1264, 1358, 784), (1298, 1392, 960)), ((1414, 1514, 695), (1432, 1530, 782), (1466, 1560, 945))):
        Z = [R([(a, y), (a+(b-a)*.3, y), (a+(b-a)*.7, y), (b, y)]) for a, b, y in r]
        for part in (0, 1):
            z = Z[part:part+2]; dp = (1.5, .5) if part else (.5, 1.5); z = [z[0]+D2*(dp[0]-.9), z[1]+D2*(dp[1]-.9)]
            for k, f in ((0, 'tail'), (1, 'stop'), (2, 'tail')): quads(c, [q[k:k+2] for q in z], f, D2, 1.)
    for r in (((1196, 1236, 800), (1230, 1284, 950)), ((1372, 1412, 800), (1404, 1452, 940))): quads(c, [R([(a, y), (b, y)]) for a, b, y in r], 'steel', D2, 1.6)
    # rear valance: housings, twin round pipes each side, reflectors, reversing lamp, sensors
    c.pocket('val', 'rear', .8, lip=.5, rim='paint', wall='gap', floor=None); c.skin('val', 'black')
    for px, r in (([(95, 238), (735, 233), (800, 214), (880, 180)], .3), ([(95, 327), (790, 325), (850, 300), (950, 258), (1060, 217), (1300, 208), (1560, 205), (1610, 235), (1650, 380), (1672, 560)], .35), ([(95, 378), (770, 378), (815, 398), (870, 480), (970, 622), (1015, 634)], .4), ([(1500, 330), (1545, 335), (1575, 365), (1592, 465)], .25)): q = R(px, 'rl'); q[0, 1] = 0 if px[0][0] == 95 else q[0, 1]; q = spline(q, 60); o.tube('satin', q+sk.normal(q)*.02, r, 8)
    a, b = R([(1015, 341), (1200, 337), (1480, 329), (1535, 338), (1568, 360)], 'rl'), R([(1050, 374), (1200, 370), (1480, 364), (1535, 361), (1568, 361)], 'rl'); a, b = spline(a, 24), spline(b, 24); n = sk.normal(a); o.strip('red', [a+n*.1, (a+b)/2+n*.2, b+n*.1], [n]*3)
    c.pocket('exh', X, 12., lip=.7, rim='satin', wall='black', floor='inlet')
    for px in ((1170, 560), (1368, 555)): e = R([px], 'rl')[0]; pipe(o, (-233.5, abs(e[1]), e[2]), 4.45, 18.)
    a, b = R([(95, 498), (460, 497)], 'rl'), R([(95, 545), (392, 542)], 'rl'); a[0, 1] = b[0, 1] = 0; a, b = np.linspace(a[0], a[1], 14), np.linspace(b[0], b[1], 14); n = sk.normal(a); o.strip('white', [a+n*.1, b+n*.1], [n]*2); q = np.r_[a, b[::-1]]; o.tube('black', q+np.r_[n, n]*.1, .25, 6)
    sensor(c, R([(672, 278)], 'rl')[0]); sensor(c, F([(600, 480)], 'fl')[0]*0+F([(930, 1540)])[0])
    c.pocket('mark', 'side', .5, lip=.2, rim='black', floor='amber'); c.skin('mark', 'lens', -.08); c.pocket('markR', 'side', .5, lip=.2, rim='black', floor='red'); c.skin('markR', 'redlens', -.08); c.skin('sill', 'black')
    # door handle with its cupped recess, fuel door, 5.0 and GT badges
    a = S([(352, 725), (586, 725)], 'sr'); handle(c, a[1, 0], a[0, 0], a[0, 1], out=2.6, h=1.9)
    t = np.linspace(0, 2*np.pi, 25)[:-1]; seam(c, T('side', np.stack([1558+70*np.cos(t), 687+71*np.sin(t)], 1), 'sr'), -1)
    q = T('side', [(1075, 801)], 'sf')[0]
    for sd in (1, -1): word(c, '5.0', (q[0], q[2]), 'side', 3.1, 4.6, 'gloss', .42, side=sd, wide=1.35, rise=.25)
    q = R([(102, 872)])[0]; word(c, 'GT', (0, q[2]), 'rear', 4.2, 10.5, 'gloss', .5, wide=2.2, rise=.3)
    wing(c, P)
    M = plane(c.cam['front'], P('front', [(365, 222), (385, 205), (470, 200), (565, 198), (585, 230), (592, 310), (575, 345), (440, 350), (370, 330), (347, 305), (348, 260)], 'fr'), 0, 32.); M[:, 1] = np.abs(M[:, 1]); f = sk.cast(np.array([[47., 130., 95.]]), DIR['side'])[0]; print('   mirror', M[:, 1:].min(0).round(1), M[:, 1:].max(0).round(1), 'foot', f.round(1)); mirror(c, M[:, 1:], 31., 17., f-[0, 1., 0], top='gloss', low='gloss', rake=.25)
    badge(c, (0, F([(1826, 1250)])[0, 2]), 'front', 21., .393); b = c.badges[-1]; o.tube('black', np.array([b[0]+K*4.5, b[0]+K*1.3]), 1.6, 12); c.badges[-1] = (b[0]+K*1.2, *b[1:])
    fin(c, -62, -80, 4.2, 2.6, 'gloss'); wipers(c, [((80., 16.), (71., 50.), (79.5, -20.)), ((79.5, -34.), (79., -4.), (66., -57.))], None); liner(c, -110, 60, 92); close(c, floor)
def wing(c, P):
    """Gloss-black spoiler: flat blade on two centre struts, its ends sweeping forward and down to the quarters."""
    # y, z, leading and trailing edge: heights off the rear photo, the ends and the chord off the side view
    V = spline(np.array([(0, 109.8, -197, -238), (36, 109.6, -197, -237), (60, 109.3, -199, -233), (65.5, 108.4, -201, -230), (69.5, 105.9, -202.5, -227), (74, 101.3, -203, -222), (76.2, 98.9, -203, -219.)]), 34); a = wing_section(1., .07, .04); sl = np.gradient(V[:, 1], V[:, 0]); S = []
    for (yy, zz, l, t), s in zip(V, sl): L = l-t; n = np.array([-s, 1.])/np.hypot(1, s); S.append(np.stack([l-a[:, 0]*L, yy+a[:, 1]*L*n[0], zz-.6+a[:, 1]*L*n[1]], 1))
    loft(c.o, 'gloss', S); e = S[0][0]
    for yp in (13.5,):
        b = c.sk.cast(np.array([[x, yp, 104.] for x in (-206, -219)]), DIR['top']); zt = np.interp(yp, V[:, 0], V[:, 1])-1.2; q = []
        for zb, dy, dx in ((np.nanmin(b[:, 2])-1.5, 0, 0), (zt, 4., -1.)): q.append(np.array([(x+dx, yp+dy+w, zb) for x, w in ((-206, -1.6), (-206, 1.6), (-219, 1.6), (-219, -1.6))]))
        loft(c.o, 'gloss', q)
    # the ends run into the deck
    q = S[-1]; b = c.sk.cast(np.c_[q[:, 0], np.full(len(q), 72.), np.full(len(q), 130.)], DIR['top']); k = np.where(np.isnan(b[:, 2]), q[:, 2]-4, np.maximum(b[:, 2]-.8, q[:, 2]-6)); loft(c.o, 'gloss', [q, np.stack([q[:, 0]*.985-2.8, q[:, 1]+1.2, np.minimum(k, q[:, 2]-.3)], 1)])
