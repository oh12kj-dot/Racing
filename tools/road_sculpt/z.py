"""Nissan Z Performance: fitted volume (fit_z.py) with every opening traced on the photographs."""
from kit import *; import body, fit_z as F_; from picks_z import CROP
B_ = F_.make(body.load('tools/road_sculpt/fit_z.json')).nose(); BOX = F_.BOX; floor = F_.floor
PH = body.Photos('z', {**CROP, 'px': (0, 0, 1), 'fl': (2500, 1050, 1/3), 'ol': (1480, 757.6, .42667), 'gr': (980, 1330, .470588), 'tl': (2380, 860, .4), 'ex': (560, 1147, .470588), 'bd': (1640, 169.2, .48235), 'hn': (1200, 1220, .19345), 'mr': (750, 229.2, .26042)})
# upright blade at the front corner, and the lamp band set back under the tail
B_.add('side', lambda x, z: 1.3*ease((x-180)/1.4)*ease((190-x)/7)*ease((z-27)/9)*ease((58-z)/14))
B_.add('rear', lambda y, z: 1.2*ease((z-67.6)/.8)*ease((84.6-z)/.9)*ease((80-y)/2))
recess(B_, PH, 'front', [(1755, 1790), (1300, 1782), (1029, 1772), (1017, 1945), (1755, 1945)], 'px', 'front', -1.7, 1.1, (0, 4))   # the lip section sits behind the cheeks
field = B_
def build(cams, h=3.1):
    c = Car('z', field, BOX, cams, h); o, sk = c.o, c.sk; P = PH; T = lambda ph, px, crop=None: c.trace(ph, P(ph, px, crop)); X = np.array([1., 0, 0])
    nose = lambda p: p[:, 0] > 140; tail = lambda p: p[:, 0] < -140; flank = lambda p: p[:, 1] > 50; up = lambda p: p[:, 2] > 84
    mid = lambda q: (q.__setitem__((slice(None, None, len(q)-1), 1), -9), q)[1]; S = lambda px, k: T('side', px, k)[:, [0, 2]]
    c.fold(9)
    # ---- glass, black roof and the bright strip along it
    q = T('front', [(392, 280), (440, 214), (490, 143), (532, 86), (560, 74), (700, 67), (876, 64)]); q[-1, 1] = -9; e = np.array([(66, -9), (65.5, 20), (62, 40), (54, 56)])
    c.region('wind', fillet(np.r_[q[:, :2], e], [1.5, 0, 0, 1.5, 3, 1, 0, 0, 0, 0, 3]), 'top', lambda p: up(p) & (p[:, 0] > -20), band=2)
    q = mid(T('rear', [(907, 56), (1200, 59), (1288, 66), (1305, 74), (1325, 112), (1345, 166), (1341, 182), (1322, 186), (907, 184)])); c.region('rglass', fillet(q[:, :2], [0, 1, 2, 2, 0, 1, 1, 1, 0]), 'top', lambda p: up(p) & (p[:, 0] < -40), band=2)
    lo = S([(713, 239), (770, 286), (860, 313), (960, 329), (1080, 341), (1300, 344), (1590, 351)], 'sa'); fr = S([(2077, 1280), (2038, 1247)], 'px'); hi = S([(1990, 1212), (1900, 1163), (1800, 1105), (1740, 1078)], 'px'); hu = S([(1480, 126), (1350, 131), (1200, 144), (1045, 166), (955, 183), (800, 215)], 'sa')
    c.region('door', fillet(np.r_[lo, fr, hi, hu], [.6]+[3]*5+[1, .4, .4, 3, 3, 3, 3]+[3]*6), 'side', lambda p: (p[:, 1] > 38) & up(p), band=2)
    glassframe(c, 1.5)
    ps = S([(280, 341), (410, 328), (560, 284), (712, 239)], 'sa'); c.region('strip', np.r_[ps, hu[::-1], S([(1478, 118), (1350, 113), (1200, 122), (960, 163), (800, 195), (700, 216), (560, 256), (420, 298), (300, 332)], 'sa')], 'side', lambda p: (p[:, 1] > 30) & up(p), refine=2)
    c.region('roof', np.r_[S([(215, 349), (280, 341)], 'sa'), ps[1:], lo[1:], fr, S([(2090, 1249), (2200, 1254)], 'px'), [(80, 170), (-230, 170)]], 'side', lambda p: p[:, 2] > 88, refine=1)
    q = S([(1036, 160), (1052, 160), (1098, 342), (1080, 342)], 'sa'); q[:2, 1] += 3; q[2:, 1] -= 3; c.region('pillarB', q, 'side', lambda p: (p[:, 1] > 38) & up(p), over=('door',), refine=3)
    # ---- nose
    F = lambda px, k=None: T('front', px, k)
    c.region('lamp', fillet(T('oblique', [(530, 1115), (700, 1092), (900, 1075), (1080, 1072), (1250, 1078), (1350, 1090), (1405, 1105), (1380, 1145), (1290, 1245), (1200, 1320), (1100, 1390), (980, 1440), (850, 1480), (700, 1515), (550, 1530), (420, 1520), (280, 1480), (150, 1425), (80, 1395), (95, 1375), (360, 1205)], 'ol')[:, 1:], [.4, 2, 2, 2, 2, 1, .4, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, .3, .3, 2]), 'front', nose, refine=2)
    MO = c.region('mouth', fillet(mid(F([(1755, 1383), (1300, 1375), (1034, 1367), (1022, 1386), (1028, 1600), (1036, 1793), (1356, 1814), (1755, 1826)], 'px'))[:, 1:], [0, 2, 1.2, 1, 2, .8, 2, 0]), 'front', nose, refine=2)
    q = F([(876, 1036), (600, 1027), (374, 1019), (362, 1042), (240, 1039), (140, 1031), (92, 1004), (66, 986)]); q[0, 1] = -9; q[-1, 1] = 99; c.region('lip', cut_below(q[:, 1:]), 'front', lambda p: p[:, 0] > 165, refine=1)
    # ---- tail
    R = lambda px, k=None: T('rear', px, k)
    c.region('tail', fillet(R([(1303, 367), (1480, 373), (1552, 385), (1600, 381), (1645, 392), (1668, 418), (1680, 460), (1687, 507), (1500, 513), (1303, 516)])[:, 1:], [.3, 2, .6, 1.5, 2, 2, 2, .6, 2, .3]), 'rear', tail, refine=2)
    c.region('panel', fillet(mid(R([(907, 364), (1303, 367), (1303, 516), (907, 517)]))[:, 1:], [0, .2, .2, 0]), 'rear', tail, refine=2)
    VA = R([(907, 690), (1270, 690), (1400, 693), (1480, 703), (1545, 737), (1610, 800), (1665, 868), (1703, 930)])[:, 1:]; VA[0, 0] = -9; c.region('val', np.r_[[(-9, VA[0, 1])], VA[1:2], fillet(VA, [0, 2, 3, 4, 4, 4, 4, .3])[6:-6], [(VA[-1, 0]+2, 4), (-9, 4)]], 'rear', tail, refine=2)
    c.region('horn', fillet(T('rear', [(640, 1664), (724, 1705), (662, 1749), (590, 1738)], 'px')[:, 1:], [.3, .4, .5, .3]), 'rear', tail, over=('val',), refine=2)
    e = R([(1262, 1220)], 'ex')[0]; t = np.linspace(0, 2*np.pi, 40, endpoint=False); c.region('exh', np.stack([abs(e[1])+7.7*np.cos(t), e[2]+7.7*np.sin(t)], 1), 'rear', tail, over=('val', 'horn', ''), refine=2)
    # ---- flanks
    c.region('mark', fillet(S([(148, 504), (253, 506), (242, 518), (224, 527), (148, 527)], 'sa'), [.3, .3, .6, .8, .3]), 'side', lambda p: flank(p) & (p[:, 0] < -140), refine=2)
    c.region('grip', fillet(S([(1277.4, 1318), (1266, 1338), (1261, 1359), (1264, 1379), (1279.3, 1404), (1273.6, 1378), (1272.6, 1352)], 'px'), [0, 1, 1, 1, 0, 2, 2]), 'side', flank, refine=4, least=.4)
    q = np.r_[S([(868, 946), (960, 925), (1060, 902), (1130, 893), (1300, 899), (1655, 925)], 'sa'), S([(200, 2038), (400, 2054), (722, 2062)], 'sb')]; c.region('sill', np.r_[fillet(q, 4), [(q[-1, 0]+1, 4), (q[0, 0]-1, 4)]], 'side', lambda p: (p[:, 1] > 45) & (np.abs(p[:, 0]) < 100), refine=1)
    c.arches([(127.5, 34.3, 38.6), (-127.5, 33.8, 38.2)])
    # ---- shut lines
    low = lambda p: (p[:, 1] > 55) & (p[:, 2] < 97)
    c.gap(np.r_[S([(962, 325), (951, 372)], 'sa'), S([(1277.4, 1318), (1269, 1346)], 'px')], 'side', low); c.gap(np.r_[S([(1269, 1374), (1279.3, 1404)], 'px'), S([(960, 520), (1010, 630), (1070, 750), (1118, 830), (1150, 846), (1190, 850), (1400, 855)], 'sa'), S([(200, 1968), (462, 1973), (715, 1975)], 'sb')], 'side', low); c.gap(S([(415, 1465), (450, 1500), (480, 1540), (490, 1650), (485, 1770), (475, 1880), (462, 1973)], 'sb'), 'side', low)
    c.gap(S([(820, 748), (1066, 746)], 'sa'), 'side', low); c.gap(S([(1138, 1632), (1222, 1590)], 'sb'), 'side', lambda p: p[:, 1] > 50); c.gap(S([(128, 503), (350, 507), (405, 533)], 'sa'), 'side', lambda p: (p[:, 1] > 60) & (p[:, 0] < -120), over=('', 'mark')); c.gap(S([(330, 1463), (415, 1466), (545, 1467)], 'sb'), 'side', lambda p: (p[:, 1] > 50) & (p[:, 0] > 35))
    q = T('oblique', [(1322, 250), (1338, 278), (1220, 292), (1100, 315), (1000, 350), (900, 390), (838, 419)]); c.gap(q[1:, :2], 'top', lambda p: (p[:, 2] > 70) & (p[:, 0] > 45)); c.gap(q[:2, :2], 'top', lambda p: (p[:, 2] > 80) & (p[:, 0] > 35))
    q = mid(F([(876, 527), (700, 522), (500, 513), (307, 502)])); q[-1] = F([(303, 502)])[0]; c.gap(q[:, 1:], 'front', nose)
    q = R([(1400, 110), (1455, 170), (1500, 237), (1530, 298), (1547, 340), (1553, 384)]); c.gap(q[:, 1:], 'rear', lambda p: (p[:, 0] < -60) & (p[:, 2] < 118) & (p[:, 1] > 45), over=('', 'roof', 'strip'))
    q = mid(R([(907, 604), (1300, 603), (1500, 599), (1640, 590), (1682, 570), (1690, 510)])); q[-1] = R([(1690, 510)])[0]; c.gap(q[:, 1:], 'rear', tail)
    c.plate = (-216., 0, R([(907, 778)])[0, 2]); details(c, T, P, S, dict(MO=MO)); return c
def details(c, T, P, S, g):
    o, sk = c.o, c.sk; X = np.array([1., 0, 0]); F = lambda px, k=None: T('front', px, k); R = lambda px, k=None: T('rear', px, k)
    window(c, 'wind', 'top'); window(c, 'rglass', 'top'); window(c, 'door', 'side'); pillar(c); c.skin('pillarB', 'black'); c.skin('roof', 'gloss'); c.skin('strip', 'steel')
    # head lamp: two bright arcs, LED row, projector in its bowl, amber corner
    D = np.array([-.72, -.62, -.30]); D /= np.linalg.norm(D); c.pocket('lamp', D, 5., lip=.4, rim='black', floor='smoke'); c.skin('lamp', 'lens', -.12); L = lambda px, f, w, d, **k: c.lines('oblique', P('oblique', px, 'ol'), D, f, w, d, **k)
    L([(565, 1190), (700, 1158), (850, 1128), (1000, 1112), (1110, 1125), (1190, 1152)], 'white', 1.1, 1., n=40); L([(300, 1418), (420, 1455), (560, 1480), (690, 1480), (820, 1450), (950, 1395), (1040, 1345)], 'white', 1.9, 1., n=44)
    a = T('oblique', [(480, 1275), (742, 1275)], 'ol'); o.ribbon('satin', np.linspace(a[0], a[1], 12)+D*2.4, -D, 3.1, .3)
    for t in np.linspace(.04, .96, 6): q = a[0]+(a[1]-a[0])*t+D*2.; o.ribbon('white', np.array([q-[0, 0, .75], q, q+[0, 0, .75]]), -D, 1.5, .35)
    p = T('oblique', [(985, 1275)], 'ol')[0]; c.proj = [(*(p+D*2.), 3.2)]; t = np.linspace(0, 2*np.pi, 41); u = np.cross(D, (0, 0, 1.)); u /= np.linalg.norm(u); v = np.cross(u, D); o.ribbon('steel', p+D*1.9+3.9*(np.cos(t)[:, None]*u+np.sin(t)[:, None]*v), -D, .5, .25)
    L([(1078, 1315), (1130, 1255), (1190, 1205), (1250, 1172)], 'amber', 1.7, 1.2, n=20); L([(565, 1435), (680, 1448), (800, 1420)], 'mesh', .8, 1.6, n=24)
    # grille: six by four bright-edged tubes, tow covers, lower bar with its long loops and the radar panel
    c.pocket('mouth', 'front', 11., lip=1., rim='paint', wall='black', floor='inlet'); K = np.array([-1., 0, 0]); cols = ((128, 592, 0), (638, 1103, 12), (1147, 1620, 24)); rows = (108, 222, 332, 441)
    for a, b, s in cols:
        for y in rows: q = F([(a+4, y+s), (b-4, y+s+7), (b-4, y+s+110), (a+4, y+s+103)], 'gr'); q[:, 0] = q[:, 0].mean()+(q[:, 0]-q[:, 0].mean())-1.8; pill(c, q, K, 4.5, .3, corner=.92)
    for a, b in ((592, 638), (1103, 1147)):
        for y in (175, 290, 400, 512): q = F([(a, y+14*(a > 900)), (b, y+14*(a > 900))], 'gr')+K*3.; o.tube('steel', q, .16, 6)
    q = F([(613, 222)], 'gr')[0]+K*1.4; t = np.linspace(0, 2*np.pi, 25); o.tube('steel', q+np.stack([0*t, 1.05*np.cos(t), 1.05*np.sin(t)], 1), .22, 8)
    q = F([(1755, 1606), (1400, 1598), (1050, 1590)], 'px'); q[0, 1] = 0; q = spline(q, 24)+K*2.2; o.tube('steel', q+[0, 0, .2], .25, 8); o.strip('satin', [q, q+[0, 0, -2.2], q+K*5+[0, 0, -2.6]], [np.tile(-K, (24, 1)), np.tile(-K+[0, 0, -.6], (24, 1)), np.tile([0, 0, -1.], (24, 1))])
    q = F([(218, 712), (1340, 745), (1340, 880), (218, 835)], 'gr')+K*3.; pill(c, q, K, 1.2, .22, finish='satin', corner=1.)
    for x in (490, 850, 1215): q = F([(x, 640), (x+6, 985)], 'gr')+K*3.2; o.ribbon('black', np.linspace(q[0], q[1], 10), (0, 1., 0), 2.5); o.ribbon('satin', np.linspace(q[0], q[1], 10), -K, .3, .1)
    q = F([(1395, 665), (1690, 676), (1690, 1003), (1500, 1000), (1430, 940), (1408, 860)], 'gr'); m = q[0, 0]-2.2; q[:, 0] = m; q[1, 1] = q[2, 1] = 0; o.strip('satin', [q[[0, 5, 4, 3]], np.array([(m, 0, z) for z in q[[0, 5, 4, 3], 2]])], [np.tile(-K, (4, 1))]*2)
    c.pocket('lip', 'front', .6, lip=.35, rim='paint', wall='black', floor=None); c.skin('lip', 'satin')
    # tail: gloss band, two outlined bars and two solid pads each side
    D2 = np.array([.93, -.36, 0]); c.pocket('tail', D2, 3., lip=.35, rim='black', floor='smoke'); c.skin('tail', 'redlens', -.12); c.pocket('panel', X, 1., lip=.3, rim='black', wall='gap', floor=None); c.skin('panel', 'gloss', -.1)
    Q = lambda px, f, w, d, **k: c.lines('rear', P('rear', px, 'tl'), D2, f, w, d, **k)
    for y0, y1, x1 in ((262, 344, 1405), (410, 488, 1424)):
        r = (y1-y0)/2; ym = (y0+y1)/2; a = np.radians(np.linspace(90, 270, 9)); lp = [(712+r+r*np.cos(b), ym-r*np.sin(b)) for b in a]+[(x1-r+r*np.cos(b+np.pi), ym-r*np.sin(b+np.pi)) for b in a]; q = T('rear', lp+lp[:1], 'tl')+D2*1.; o.ribbon('tail', np.concatenate([np.linspace(q[i], q[i+1], 8)[:-1] if np.linalg.norm(q[i]-q[i+1]) > 6 else q[i:i+1] for i in range(len(q)-1)]+[q[-1:]]), -D2, 1.25, .35)
    for y in (296, 451): Q([(215, y), (420, y), (630, y+1)], 'stop', 2.7, 1.2, n=16, ridge=.5)
    Q([(740, 555), (1100, 551), (1440, 553)], 'amber', .9, 1.4, n=24); Q([(290, 560), (345, 560)], 'white', 2., 1.4, n=6); Q([(470, 558), (530, 558)], 'white', 2., 1.4, n=6)
    # valance: twin perforated pipes in arched housings, dark horns, trim line and lamp
    c.pocket('val', 'rear', .7, lip=.45, rim='paint', wall='gap', floor=None); c.skin('val', 'satin'); c.skin('horn', 'steel', .15)
    c.pocket('exh', X, 13., lip=.6, rim='satin', wall='black', floor='inlet'); e = R([(1262, 1220)], 'ex')[0]; C = np.array([e[0]-2.6, abs(e[1]), e[2]]); bezel(c, C, 5.7, holes=22); t = np.radians(np.linspace(-12, 192, 40)); q = sk.cast(np.stack([np.full(40, -270.), C[1]+8.4*np.cos(t), C[2]+8.4*np.sin(t)], 1), DIR['rear']); q = q[~np.isnan(q[:, 0])]; o.tube('gloss', q-X*.2, .5, 8)
    for px in ([(250, 1060), (420, 1108), (700, 1127), (985, 1133)], [(340, 1185), (600, 1190), (1010, 1207)]): q = R(px, 'ex'); o.tube('gloss', spline(q, 30)-X*.15, .3, 8)
    q = R([(907, 903), (1100, 903), (1220, 902)]); q[0, 1] = 0; o.tube('gloss', spline(q, 24)-X*.15, .35, 8); q = R([(715, 868), (1000, 838), (1290, 825), (1290, 925), (720, 908)], 'ex'); o.ribbon('gloss', spline(q[1:3], 16)-X*.1-[0, 0, 1.6], sk.normal(spline(q[1:3], 16)), 3., .15)
    c.pocket('mark', 'side', .6, lip=.25, rim='black', floor='red'); c.skin('mark', 'redlens', -.1); c.pocket('grip', np.array([.6, -.8, 0]), 3., lip=.12, rim='paint', wall='black', floor='black'); c.skin('sill', 'satin')
    seam(c, T('side', [(1277.4, 1317.7), (1300.6, 1319.6), (1316, 1330), (1331.5, 1349.6), (1344, 1372.8), (1339.3, 1386.4), (1327.7, 1397), (1308.3, 1402.8), (1280.3, 1405.7)], 'px'), closed=False, both=True, w=.3)
    seam(c, T('side', [(275, 395), (300, 378), (360, 358), (430, 355), (447, 368), (440, 400), (415, 435), (375, 460), (330, 470), (290, 455), (268, 425)], 'sa'))
    for sd in (1, -1): q = T('side', [(665, 290)], 'sa')[0]; disc(c, (q[0], q[2]), 'side', 2.7, sd); word(c, 'Z', (q[0], q[2]), 'side', 1.7, 2., 'white', .2, side=sd, slant=.45, wide=1.7, rise=.45)
    q = R([(1425, 1797-1.)], 'bd')[0]; word(c, 'Z', (q[1], q[2]), 'rear', 3.4, 4., 'steel', .42, slant=.55, wide=1.9, rise=.35)
    for ph, px in (('front', (140, 671)), ('rear', (1250, 665)), ('rear', (1637, 717))): sensor(c, T(ph, [px])[0])
    q = R([(1956, 1036)], 'px')[0]; n = sk.normal(q[None])[0]; t = np.linspace(0, 2*np.pi, 25); d = np.stack([0*t, np.cos(t), np.sin(t)], 1); o.strip('black*', [q-X*.1+d*1.5, q-X*.5+d*1.2, q-X*.2+d*.01], [d, -X+d*.3, np.tile(-X, (25, 1))])
    M = plane(c.cam['front'], P('front', [(820.3, 770.8), (859.4, 756.5), (906, 743.5), (955.7, 736), (967.5, 742), (976.6, 765.6), (980.5, 802), (981.8, 838.5), (976.6, 872.4), (930, 884), (880, 880), (854, 869.8), (828, 856.8), (816.4, 823), (813.8, 783.9)], 'px'), 0, 24.); M[:, 1] = np.abs(M[:, 1]); s = plane(c.cam['front'], P('front', [(975, 795), (816, 787)], 'px'), 0, 24.)[:, 2]
    f = sk.cast(np.array([[34., 130., 92.5]]), DIR['side'])[0]; print('   mirror', M[:, 1:].min(0).round(1), M[:, 1:].max(0).round(1), 'foot', f.round(1)); mirror(c, M[:, 1:], 20., 14., f-[0, 1., 0], top='gloss', low='gloss', rake=.28); y = np.linspace(M[:, 1].min()+2, M[:, 1].max()-.6, 14)
    badge(c, (0, F([(876, 574)])[0, 2]), 'front', 13.8, .52); badge(c, (0, R([(907, 440)])[0, 2]), 'rear', 14., .84)
    fin(c, -62, -80, 3.6, 2.2, 'gloss'); wipers(c, [((64., 10.), (59., 34.), (61., -20.)), ((62., -34.), (60., -4.), (50., -54.))], None); liner(c, -110, 60, 88); close(c, floor)
