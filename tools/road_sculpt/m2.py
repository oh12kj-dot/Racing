"""BMW M2 (G87): fitted volume (fit_m2.py) with every opening traced on the photographs."""
from kit import *; import body, fit_m2 as F_; from picks_m2 import CROP
B_ = F_.make(body.load('tools/road_sculpt/fit_m2.json')).nose(); BOX = F_.BOX; floor = F_.floor
PH = body.Photos('m2', {**CROP, 'px': (0, 0, 1), 'gq': (0, 0, 1), 'fa': (2680, 2940, .57895), 'fe': (2680, 2440, .57895), 'rd': (3650, 1500, 1), 's1': (200, 1500, 1.94737), 's2': (3500, 1500, 2.), 'ws': (2700, 2480, .63158), 'g13': (0, 0, .68421)})
R_ = 'rear_detail'; MF, MR = 3751., 3748.
# framed air ducts front and rear, plate shelf in the boot lid
recess(B_, PH, 'front', [(192, 872), (205, 838), (560, 868), (720, 890), (802, 962), (806, 1330), (782, 1362), (195, 1310)], 'fa', 'front', -1.8, 1.5)
recess(B_, PH, R_, [(1098, 1290), (1145, 1246), (1440, 1250), (1492, 1312), (1494, 1700), (1385, 1762), (1108, 1722)], 'rd', 'rear', -2., 1.6)
recess(B_, PH, R_, [(98, 899), (800, 903), (745, 1040), (700, 1130), (770, 1238), (98, 1246)], 'rd', 'rear', -2.6, 2.4, (0, 5))
field = B_
def build(cams, h=3.1):
    c = Car('m2', field, BOX, cams, h); o, sk = c.o, c.sk; P = PH; T = lambda ph, px, crop=None: c.trace(ph, P(ph, px, crop)); X = np.array([1., 0, 0])
    nose = lambda p: p[:, 0] > 140; tail = lambda p: p[:, 0] < -150; flank = lambda p: p[:, 1] > 50; up = lambda p: p[:, 2] > 88; mid = lambda q: (q.__setitem__((slice(None, None, len(q)-1), 1), -9), q)[1]; S = lambda px, k: T('side', px, k)[:, [0, 2]]
    F = lambda px, k='fa': T('front', px, k); R = lambda px, k='rd': T(R_, px, k); c.fold(9)
    # ---- glass
    q = F([(1850, 172), (1400, 178), (1100, 198), (960, 216), (882, 222), (790, 360), (690, 522), (600, 665), (522, 778)], 'fe'); q[0, 1] = -9; e = np.array([(60, 67), (67, 59), (76, 42), (81, 20), (82, -9)])
    c.region('wind', fillet(np.r_[q[:, :2], e], [0, 3, 3, 2, 1.2, 2, 3, 3, 0, 1, 3, 4, 4, 0]), 'top', lambda p: up(p) & (p[:, 0] > -20), band=2)
    q = R([(98, 122), (500, 128), (850, 146), (965, 168), (1010, 270), (1060, 420), (1088, 480), (1078, 503), (1000, 512), (700, 516), (98, 520)]); q[0, 1] = q[-1, 1] = -9; c.region('rglass', fillet(q[:, :2], [0, 4, 3, 1, 2, 3, 1, 1, 2, 3, 0]), 'top', lambda p: up(p) & (p[:, 0] < -50), band=2)
    lo = np.r_[S([(383, 853), (690, 830), (950, 815), (1400, 790)], 'ws'), S([(300, 718), (560, 713), (622, 710), (655, 695), (678, 665)], 's2')]; hi = np.r_[S([(670, 645), (640, 620), (560, 585), (450, 562), (350, 553), (250, 552), (100, 563), (0, 593)], 's2'), S([(1100, 425), (880, 545), (700, 645), (560, 742), (470, 808)], 'ws')]
    c.region('door', fillet(np.r_[lo, hi], [.3, 2, 3, 3, 3, 2, 1.5, 1.5, 1]+[1.5, 2]+[3]*11), 'side', lambda p: (p[:, 1] > 38) & up(p), band=2)
    glassframe(c, 2.6, 5.5, finish='gloss')
    q = S([(343, 560), (358, 560), (332, 720), (313, 720)], 's2'); q[:2, 1] += 2; q[2:, 1] -= 2; c.region('pillarB', q, 'side', lambda p: (p[:, 1] > 38) & up(p), over=('door',), refine=3)
    # ---- nose
    c.region('lamp', fillet(F([(338, 187), (480, 232), (640, 263), (730, 300), (815, 355), (838, 388), (835, 480), (815, 520), (780, 525), (560, 510), (300, 495), (220, 480), (180, 430), (170, 360), (185, 290), (230, 240), (290, 205)])[:, 1:], [.5, 3, 3, 2, 1.2, .8, 1, .8, .8, 3, 3, 2, 2, 2, 2, 2, 2]), 'front', nose, refine=2)
    KI = c.region('kid', fillet(F([(1033, 408), (1090, 385), (1400, 380), (1700, 388), (1752, 418), (1766, 470), (1768, 690), (1748, 722), (1500, 730), (1210, 724), (1150, 702), (1050, 625), (1012, 575), (1008, 490)])[:, 1:], [1, 1.2, 3, 1.5, 1, 1, .8, .8, 3, 1.5, 1.5, 2, 1.2, 2]), 'front', nose, refine=2)
    FO = c.region('fog', fillet(F([(208, 852), (640, 893), (690, 930), (708, 968), (708, 1240), (688, 1268), (262, 1250), (238, 1235), (232, 990), (210, 955)])[:, 1:], [.6, 1, 1.2, 1, .8, .8, .6, .6, .5, .5]), 'front', nose, refine=2)
    MO = c.region('mouth', fillet(mid(F([(1850, 934), (1240, 934), (975, 935), (905, 972), (889, 1005), (885, 1318), (1080, 1345), (1850, 1351)]))[:, 1:], [0, 3, 1.5, 1.2, 1.2, .5, 2, 0]), 'front', nose, refine=2)
    q = F([(1850, 1385), (1080, 1380), (880, 1366), (780, 1367), (400, 1352), (110, 1376), (75, 1360)])[:, 1:]; q[0, 0] = -9; c.region('under', np.r_[q, [(q[-1, 0]+4, q[-1, 1]), (105, 0), (-9, 0)]], 'front', lambda p: p[:, 0] > 165, refine=1)
    # ---- tail
    c.region('tail', fillet(np.r_[R([(985, 870), (1010, 848), (1140, 810), (1225, 794)]), T('g12', [(770, 467), (700, 500), (640, 535), (600, 575), (608, 620), (635, 650), (700, 667)], 'gq'), R([(1250, 1088), (1066, 1077), (960, 965), (957, 928)])][:, 1:], [1, 1, 3, 2, 2, 2, 2, 1.2, 1.2, 1, 2, 3, .6, 1.5, 1]), 'rear', tail, refine=2)
    c.region('rslot', fillet(R([(1373, 1308), (1410, 1267), (1440, 1267), (1482, 1310), (1488, 1702), (1382, 1746), (1373, 1735)])[:, 1:], [1, .8, .8, 1, .6, .4, .3]), 'rear', tail, refine=2)
    q = R([(98, 1627), (600, 1625), (986, 1622), (991, 1735), (1045, 1795), (1270, 1918), (1400, 1952), (1545, 1973), (1570, 1935)])[:, 1:]; q[0, 0] = -9; c.region('val', np.r_[fillet(q, [0, 0, .5, 2, 3, 3, 3, .8, .3])[1:-1], [(q[-1, 0]+4, q[-1, 1]), (105, 0), (-9, 0)]], 'rear', lambda p: p[:, 0] < -165, refine=2)
    c.region('exh', fillet(R([(446, 1746), (930, 1746), (936, 1965), (446, 1965)])[:, 1:], [.6, .6, .3, .3]), 'rear', tail, over=('val', ''), refine=2)
    # ---- flanks
    c.region('grip', fillet(S([(174, 800), (184, 786), (210, 782), (285, 783), (298, 795), (296, 806), (284, 816), (195, 821)], 's2'), [1, 1, 1, 1, 1, 1, 1, 1]), 'side', flank, refine=2)
    c.arches([(137.35, 34.2, 37.8), (-137.35, 34.6, 37.6)])
    # ---- shut lines
    low = lambda p: (p[:, 1] > 50) & (p[:, 2] < 103)
    c.gap(np.r_[S([(478, 784), (390, 850), (270, 930)], 'ws'), S([(1365, 812), (1354, 860), (1355, 930), (1365, 1030), (1380, 1105)], 's1')], 'side', low); c.gap(np.r_[S([(1215, 1122), (1380, 1105), (1690, 1093)], 's1'), S([(100, 1057), (300, 1050), (358, 1047)], 's2')], 'side', low)
    c.gap(S([(358, 1047), (375, 1028), (405, 957), (430, 955), (562, 948)], 's2'), 'side', low); c.gap(S([(323, 717), (346, 752), (353, 800), (350, 870), (335, 955), (300, 1050)], 's2'), 'side', low)
    c.gap(S([(845, 885), (880, 893), (906, 916)], 's1'), 'side', lambda p: p[:, 1] > 55); c.gap(S([(1003, 814), (900, 865), (845, 888)], 's2'), 'side', lambda p: p[:, 1] > 50)
    a = np.r_[T('side', [(770, 857), (860, 840), (1000, 825), (1120, 815), (1250, 803), (1310, 785)], 's1'), T('side', [(235, 795), (300, 782)], 'ws')]; c.gap(a[:, :2], 'top', lambda p: (p[:, 2] > 70) & (p[:, 0] > 45)); q = F([(1850, 213), (1300, 220), (900, 238), (640, 262)]); q[0, 1] = -9; c.gap(q[:, 1:], 'front', nose)
    q = R([(1141, 812), (1150, 740), (1163, 670), (1186, 600), (1170, 572), (1085, 506)]); c.gap(q[:, :2], 'top', lambda p: (p[:, 2] > 72) & (p[:, 0] < -100)); q = R([(98, 1290), (600, 1290), (860, 1278), (922, 1260), (960, 1213), (1066, 1077)]); q[0, 1] = -9; c.gap(q[:, 1:], 'rear', tail); q = R([(98, 895), (600, 897), (960, 899)]); q[0, 1] = -9; c.gap(q[:, 1:], 'rear', tail)
    a, b = F([(975, 113)], 'fe')[0], R([(888, 72)])[0]; c.gap(np.array([a[:2], (np.array(a[:2])+b[:2])/2+[0, .6], b[:2]]), 'top', lambda p: p[:, 2] > 118)
    c.plate = (-230., 0, R([(98, 1060)])[0, 2]); details(c, T, P, S, dict(KI=KI, FO=FO, MO=MO)); return c
def mbadge(c, photo, at, k, mid, rise=.15):
    """Three stripes and M2, laid out as on the boot lid; k = photo pixels per lid pixel."""
    p = lambda q: [(at[0]+(x-831)*k, at[1]+(y-840)*k) for x, y in q]
    decal(c, photo, p([(741, 861), (769, 820), (921, 820), (920, 861)]), mid, 'black', rise*.6)
    for q, f in (([(746, 858), (770, 823), (787, 823), (763, 858)], 'sky'), ([(763, 858), (787, 823), (804, 823), (780, 858)], 'blue'), ([(780, 858), (804, 823), (821, 823), (797, 858)], 'red')): decal(c, photo, p(q), mid, f, rise)
    script(c, photo, [p([(803, 856), (825, 826), (829, 850), (850, 826), (848, 856)]), p([(867, 826), (915, 826), (915, 840), (867, 842), (866, 855), (916, 855)])], mid, .2, 'steel', None, rise+.08, corners=True)
def details(c, T, P, S, g):
    o, sk = c.o, c.sk; X = np.array([1., 0, 0]); K = -X; F = lambda px, k='fa': T('front', px, k); R = lambda px, k='rd': T(R_, px, k)
    for n, v in (('wind', 'top'), ('rglass', 'top'), ('door', 'side')): window(c, n, v)
    pillar(c)
    c.skin('pillarB', 'black')
    # head lamp: hooked light guide, octagonal projector, louvres in the inner corner
    D = np.array([-.84, -.45, -.30]); D /= np.linalg.norm(D); c.pocket('lamp', D, 5.5, lip=.45, rim='gloss', floor='smoke'); c.skin('lamp', 'lens', -.12); L = lambda px, f, w, d, **k: c.lines('front', P('front', px, 'fa'), D, f, w, d, **k)
    L([(292, 290), (292, 340), (294, 400), (306, 448), (340, 470), (430, 474), (530, 474), (565, 462), (620, 425), (668, 392), (720, 388), (812, 391)], 'white', 1.6, 1., n=70, ridge=.4); L([(205, 440), (222, 370), (258, 292)], 'amber', 1.1, 1.8, n=16)
    q = F([(355, 300), (510, 312), (505, 430), (360, 425)])+D*2.; q -= np.outer((q-q.mean(0))@D, D); pill(c, q, D, 3., .28, 'steel', 'black', corner=.55); m = q.mean(0); c.proj = [(*(m+D*.6), 2.9)]; L([(640, 330), (655, 345)], 'steel', 1.6, 2.4, n=5)
    for t in np.linspace(.04, .96, 5): L([(700-120*t, 420+78*t), (825, 422+88*t)], 'mesh', .7, 2.2, n=10)
    # kidneys: bevelled frame, three pairs of bars; ducts with ribs, lower intake with struts, radar pods and lip
    c.pocket('kid', 'front', 9., lip=1.3, rim='paint', wall='black', floor='inlet')
    for (x0, y0), (x1, y1), r in (((1055, 440), (1722, 448), .42), ((1058, 468), (1722, 475), .2), ((1040, 524), (1726, 534), .42), ((1042, 558), (1726, 566), .2), ((1072, 614), (1726, 624), .42), ((1090, 647), (1724, 655), .2)): q = F([(x0, y0), ((x0+x1)/2, (y0+y1)/2), (x1, y1)])+K*1.6; q = spline(q, 26); o.tube('steel' if r > .3 else 'satin', q, r, 8); o.strip('black', [q, q+K*4], [np.tile([0, 0, 1.], (26, 1))]*2)
    for x in (1055, 1130): q = F([(x, 420), (x, 640)])+K*4.; o.ribbon('black', np.linspace(q[0], q[1], 8), X, 1.6)
    c.pocket('fog', 'front', 8., lip=.9, rim='paint', wall='black', floor='inlet')
    q = F([(236, 1056), (480, 1070), (640, 1088), (700, 1070)])+K*2.5; o.tube('gloss', spline(q, 24), .5, 8); FV = lambda x, y0, y1, d: o.ribbon('mesh', np.linspace(*(F([(x, y0), (x, y1)])+K*d), 6), X, .32, .1)
    for x in range(495, 640, 12): FV(x, 945, 1040, 5.)
    for x in range(310, 640, 12): FV(x, 1086, 1184, 5.)
    e = F([(242, 912)])[0]+K*1.2; t = np.linspace(0, 2*np.pi, 29); d = np.stack([0*t, np.cos(t), np.sin(t)], 1); o.strip('gloss', [e+K*4+d*1.9, e+d*1.9, e+X*.2+d*1.5, e+d*1.1, e+K*.2+d*.01], [d, d+X, X-d*.3, X-d, np.tile(X, (29, 1))]); o.ribbon('steel', e+X*.22+d*1.5, X, .2); q = F([(285, 935), (318, 882)])+K*1.5; o.ribbon('steel', np.linspace(q[0], q[1], 6), X, 1.2, .2)
    c.pocket('mouth', 'front', 9., lip=.9, rim='paint', wall='black', floor='inlet'); c.pocket('under', 'front', .5, lip=.3, rim='paint', wall='gap', floor=None); c.skin('under', 'black')
    q = F([(1850, 1338), (1300, 1338), (1080, 1334), (900, 1316)])+K*.6; q[0, 1] = 0; q = spline(q, 40); o.strip('gloss', [q+[0, 0, .9]+K*4, q+[0, 0, .7], q-[0, 0, .5], q-[0, 0, .9]+K*2], [np.tile([0, 0, 1.], (40, 1)), np.tile(X+[0, 0, .5], (40, 1)), np.tile(X, (40, 1)), np.tile([0, 0, -1.], (40, 1))])
    for px, r in (([(975, 1000), (978, 1130), (982, 1260)], .45), ([(1270, 1062), (1270, 1180), (1270, 1300)], .4), ([(1632, 998), (1634, 1095), (1715, 1285)], .45)): q = F(px)+K*2.4; o.tube('gloss', np.concatenate([np.linspace(q[0], q[1], 8)[:-1], np.linspace(q[1], q[2], 8)]), r, 8)
    for px in ([(1292, 1000), (1292, 1270), (1670, 1272), (1692, 1230)], [(1745, 1000), (1745, 1272), (1850, 1272)]): q = F(px)+K*5.; q[-1, 1] = 0 if px[-1][0] == 1850 else q[-1, 1]; o.tube('satin', np.concatenate([np.linspace(q[i], q[i+1], 8)[:-1] for i in range(len(q)-1)]+[q[-1:]]), .25, 6)
    for y in np.arange(1012, 1262, 22): q = F([(1300, y), (1840, y)])+K*6.; o.ribbon('mesh', np.linspace(q[0], q[1], 8), X, .35, .1)
    q = F([(1101, 949), (1268, 949), (1268, 1032), (1101, 1000)])+K*1.; q[:, 0] = q[:, 0].mean(); box(c, q, K, 6., 'paint'); m = F([(1182, 982)])[0]; m[0] = q[0, 0]+.05; o.ribbon('gap', m+d*1.0, X, .16)
    r = np.linspace(0, 2*np.pi, 33)[:-1]; seam(c, F(np.stack([1020+69*np.cos(r), 830+68*np.sin(r)], 1)), 1, w=.28); sensor(c, T('side', [(830, 980)], 'sc')[0])
    # tail lamp: red L-shaped guide, reversing window, amber column, chrome line
    D2 = np.array([.90, -.42, 0]); c.pocket('tail', D2, 4., lip=.45, rim='gloss', floor='smoke'); c.skin('tail', 'redlens', -.12); Q = lambda px, f, w, d, **k: c.lines(R_, P(R_, px, 'rd'), D2, f, w, d, **k)
    G = lambda px, f, w, d, **k: c.lines('g12', P('g12', px, 'gq'), D2, f, w, d, **k); A = [(1102, 562), (1010, 563), (920, 563), (888, 551), (865, 530), (838, 512), (812, 505), (778, 510), (745, 526), (718, 545), (700, 566), (692, 590), (687, 622)]
    G(A, 'tail', 2.5, 1., n=70, ridge=.3); G(A, 'stop', 1.1, .55, n=70, ridge=.3); G([(735, 637), (795, 636), (822, 622), (845, 606), (965, 603), (1080, 603)], 'white', 1., 2., n=40); G([(730, 652), (850, 650), (1040, 640)], 'steel', .5, 2., n=30); G([(870, 622), (960, 620), (1060, 618)], 'steel', .35, 1.8, n=20)
    q = T('g12', [(612, 556), (642, 536), (638, 612), (618, 616)], 'gq')+D2*.5; o.strip('red', [q[[0, 3]], q[[1, 2]]], [np.tile(-D2, (2, 1))]*2)
    # rear slots with reflector and sensor, apron with blades, four pipes in front of the cross silencer
    c.pocket('rslot', X, 1.6, lip=.35, rim='paint', wall='black', floor='gloss'); t = np.linspace(1300, 1577, 16); a, b = R(np.stack([1425+0*t, t], 1))+X*.6, R(np.stack([1456+0*t, t+10*(t < 1310)], 1))+X*.6; o.strip('red', [a, (a+b)/2-X*.15, b], [np.tile(K, (16, 1))]*3)
    e = R([(1448, 1642)])[0]+X*.6; o.strip('gloss', [e+X*1.+d*1.75, e+d*1.7, e+K*.2+d*1.3, e+d*.9, e+X*.1+d*.01], [d, d+K, np.tile(K, (len(d), 1)), K-d, np.tile(K, (len(d), 1))]); o.ribbon('steel', e+K*.22+d*1.3, K, .18)
    c.pocket('val', 'rear', .8, lip=.5, rim='paint', wall='gap', floor=None); c.skin('val', 'black'); c.pocket('exh', X, 14., lip=.5, rim='black', wall='satin', floor='inlet')
    for x in (590, 795): e = R([(x, 1886)])[0]; q = (-228.5, abs(e[1]), e[2]); pipe(o, q, 5.2, 18.); o.ribbon('black', np.array(q)+K*.04+d*4.55, K, .5)
    z = R([(590, 2000)])[0, 2]; y = np.linspace(0, 52, 20); C = np.stack([-206+0*y, y, z+1.5+0*y], 1); C[-4:, 0] += [1, 3, 6, 11]; o.tube('satin', C, 4.6, 18)
    for x in (433, 940):
        q = R([(x, 1632), (x, 1700), (x, 1900)]); y = q[0, 1]; p = np.array([q[0]+K*.2, q[0]+K*1.8-[0, 0, 1.], q[1]+K*1.6, q[2]+K*.3])*[1, 0, 1]
        for s in (1, -1): w = np.array([0, y+s*.75, 0]); o.strip('gloss', [p+w, p*[0, 0, 1]+w+[-214., 0, 0]], [np.tile([0, s, 0.], (4, 1))]*2)
        o.strip('gloss', [p+[0, y+.75, 0], p+[0, y-.75, 0]], [np.tile(K, (4, 1))]*2)
    q = R([(446, 1740), (700, 1738), (930, 1740)]); o.tube('satin', spline(q, 16)+K*.1, .3, 8)
    seam(c, R([(855, 1621), (880, 1560), (905, 1506), (922, 1498), (1000, 1498), (1005, 1506), (1005, 1620)]), 1, w=.25, closed=False); sensor(c, R([(680, 1470)])[0])
    q = R([(98, 543), (400, 548), (700, 567), (900, 595), (1145, 641)]); q[0, 1] = 0; q = spline(q, 60); n = sk.normal(q); o.ribbon('gap', q+n*.04, n, .28)
    # handles, mirrors, badges
    c.pocket('grip', 'side', 3., lip=.8, rim='paint', wall='paint', floor='paint'); a = S([(178, 795), (294, 793)], 's2'); handle(c, a[1, 0], a[0, 0], a[0, 1], out=1.3, h=1.35)
    p = T('g13', [(1705, 32)], 'g13')[0]; q = np.array([(0, 0), (3, .8), (9, 1.6), (14, 1.2), (17, -1.5), (17.2, -6), (15.5, -10.5), (11.5, -12.3), (7.5, -10), (3.5, -5)]); q = sk.cast(np.stack([p[0]+q[:, 0], np.full(10, 130.), p[2]+q[:, 1]], 1), DIR['side']); print('   flap', p.round(1)); seam(c, q, 1, w=.26)
    M = plane(c.cam['front'], P('front', [(85, 615), (110, 603), (230, 588), (340, 575), (395, 581), (488, 613), (494, 638), (470, 662), (428, 682), (412, 710), (412, 770), (380, 826), (200, 812), (125, 795), (105, 770), (80, 685)], 'fe'), 0, 34.); M[:, 1] = np.abs(M[:, 1]); f = sk.cast(np.array([[44., 130., 94.]]), DIR['side'])[0]; print('   mirror', M[:, 1:].min(0).round(1), M[:, 1:].max(0).round(1), 'foot', f.round(1)); mirror(c, M[:, 1:], 33., 16., f-[0, 1., 0], top='gloss', low='gloss', rake=.2)
    badge(c, (0, F([(1850, 262)])[0, 2]), 'front', 8.2, 1.); badge(c, (0, R([(98, 779)])[0, 2]), 'rear', 8.2, 1.)
    mbadge(c, R_, (3650+831, 1500+840), 1., MR); mbadge(c, 'front', (4123.5, 3203), .52, MF, -.9)
    fin(c, -78, -92, 3.6, 2.6, 'gloss'); wipers(c, [((75., 16.), (69., 44.), (72., -20.)), ((74., -32.), (71., -4.), (58., -56.))], None); liner(c, -110, 60, 92); close(c, floor)
