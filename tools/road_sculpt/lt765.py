"""McLaren 765LT: fitted volume (fit_lt765.py) with every opening traced on the photographs."""
from kit import *; import body, fit_lt765 as F_; from picks_lt765 import CROP, VIEWS
B_ = F_.make(body.load('tools/road_sculpt/fit_lt765.json')); BOX = F_.BOX; floor = F_.floor; ease = body.ease
PH = body.Photos('lt765', CROP); CAM = PH.cam
on = lambda k, px, axis, val: plane(CAM[VIEWS[k[0]]], PH(VIEWS[k[0]], px, k), axis, val)
# door: the skin falls away above the sharp edge that sweeps down from the front arch
E_ = on('s2', [(596, 402), (530, 401), (480, 430), (420, 475), (350, 508), (250, 545), (150, 556), (40, 553)], 1, 92.)[::-1][:, [0, 2]]; print('   door edge', E_.round(1).tolist())
_e = curve([tuple(q) for q in E_]); _h = curve([(E_[0, 0], 0), (24, 1.2), (45, 3.4), (66, 5.2), (84, 5.), (97, 2.4), (106, .4)])
B_.add('side', lambda x, z: -_h(x)*np.where(z > _e(x), np.exp(-((z-_e(x))/np.interp(x, [20, 60, 100], [16, 13, 9]))**2), np.exp(-((z-_e(x))/2.6)**2))*ease((x-E_[0, 0])/10))
def parts(P):
    """Glasshouse and lower body as separate fields: their meeting line is the edge between the black cell and the paint."""
    x, y, z = P[:, 0], np.abs(P[:, 1]), P[:, 2]; S = B_.sheet
    t = (z-S['top'](x, y))*S['top'].scale(x, y); w = (y-S['side'](x, z))*S['side'].scale(x, z); b = np.maximum(t, w)
    g = np.maximum((z-S['gtop'](x, y))*S['gtop'].scale(x, y), (y-S['gside'](x, z))*S['gside'].scale(x, z)); return b, g
# trough of the tail: lamp and exhaust panel lie behind the painted bumper edge
R3 = lambda px, v=-203.: on('r3', px, 0, v)[:, 1:]
def mid(q, a=0, b=-1): q = np.array(q, float); q[[a, b], 0 if abs(q[a, 0]) < 60 and q.shape[1] == 2 else 1] = -9; return q
PANEL = [(86, 938), (270, 934), (600, 928), (612, 985), (690, 1002), (752, 965), (742, 932), (900, 920), (1050, 914), (1180, 920), (1268, 950), (1258, 985), (1208, 1040), (1192, 1042), (1185, 1100), (1140, 1150), (1080, 1190), (970, 1235), (880, 1255), (780, 1240), (690, 1228), (600, 1226), (520, 1232), (470, 1250), (86, 1250)]
raised(B_, 'rear', mid(R3([(86, 985), (600, 985), (1200, 1045), (1185, 1100), (1080, 1190), (970, 1235), (880, 1255), (780, 1240), (600, 1226), (470, 1250), (86, 1250)])), -3., 3., 0)
field = B_
def outside(segs, *polys):
    f = [poly_sd(p) for p in polys]; return [s for s in segs if all(g(np.asarray(s).mean(0)[None])[0] > .4 for g in f)]
def build(cams, h=3.1):
    c = Car('lt765', field, BOX, cams, h); o, sk = c.o, c.sk; T = lambda k, px: c.trace(VIEWS[k[0]], PH(VIEWS[k[0]], px, k))
    nose = lambda p: p[:, 0] > 140; tail = lambda p: p[:, 0] < -150; flank = lambda p: p[:, 1] > 50
    F = lambda px, k='f3': T(k, px)[:, 1:]; R = lambda px: T('r3', px)[:, 1:]; S = lambda k, px: T(k, px)[:, [0, 2]]
    sk.refine(lambda p: (p[:, 0] < -185) & (p[:, 2] > 40) & (p[:, 2] < 92)); sk.refine(lambda p: (p[:, 0] > 200) & (p[:, 2] > 22) & (p[:, 2] < 48)); door = lambda p: (p[:, 0] > 18) & (p[:, 0] < 108) & (p[:, 1] > 70) & (np.abs(p[:, 2]-_e(p[:, 0])) < 6); sk.refine(door); sk.refine(lambda p: door(p) & (np.abs(p[:, 2]-_e(p[:, 0])) < 3)); sk.refine(lambda p: door(p) & (np.abs(p[:, 2]-_e(p[:, 0])+.6) < 2)); c.fold(9)
    # ---- black cell, screens and side glass
    d = lambda P: (lambda b, g: g-b)(*parts(P)); k = c.lab.setdefault('cab', len(c.lab)+1); sk.region(d, lambda P: (P[:, 2] > 66) & (P[:, 0] > -166) & (P[:, 0] < 140), k, (0,), 2, 3.)
    pil = T('f3', [(790, 228), (850, 325), (925, 455), (985, 560)]); hd = T('f3', [(116, 146), (300, 152), (500, 166), (680, 194), (790, 228)]); hd = even(hd, 14); x = np.arange(60., 150., .25); w = even([(x[int(np.abs(B_.sheet['gtop'](x, 0*x+y)-B_.sheet['top'](x, 0*x+y)).argmin())]-1.6, y) for y in (0., 25, 45, 58, 66)], 14); print('   screen', hd[[0, -1]].round(1).tolist(), pil.round(1).tolist(), w[[0, -1]].round(1).tolist())
    q = pil[:, :2]; q = q[q[:, 0] < w[-1, 0]-2]; c.region('wind', fillet(np.r_[w-[1., 0], q[::-1][:-1], hd[::-1]], [0]*13+[3]+[0]*(len(q)-1)+[2.5]+[0]*13), 'top', lambda p: (p[:, 2] > 72) & (p[:, 0] > 5), over=('cab',), band=2)
    q = np.r_[S('s1', [(1262, 112), (1400, 101)]), S('s2', [(0, 100), (70, 106), (160, 131), (240, 165), (320, 206), (400, 248), (455, 276), (300, 276), (150, 266), (0, 250)]), S('s1', [(1400, 242), (1268, 226)])]; print('   door glass', q.round(1).tolist()); c.region('door', fillet(q, [2, 3, 3, 3, 3, 3, 3, 3, .5, 3, 3, 3, 3, 1]), 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 72), over=('cab', ''), band=2); glassframe(c, 1.1, 0., 'door', 'gloss')
    q = S('s1', [(690, 180), (850, 157), (1000, 135), (1120, 122), (1236, 114), (1248, 216), (1100, 197), (980, 186)]); c.region('quarter', fillet(q, [.5, 3, 3, 3, 1.5, 1, 3, 3]), 'side', lambda p: (p[:, 1] > 30) & (p[:, 2] > 72), over=('cab',), band=2)
    q = T('r3', [(86, 141), (300, 152), (440, 166), (535, 180), (490, 360), (436, 555), (300, 582), (165, 592), (86, 593)])[:, :2]; q[[0, -1], 1] = -9; print('   rear screen', q.round(1).tolist()); c.region('rglass', fillet(q, [0, 3, 3, 2, 5, 3, 3, 3, 0]), 'top', lambda p: (p[:, 0] < -12) & (p[:, 2] > 80), over=('cab',), band=2)
    q = T('r3', [(86, 728), (190, 724), (280, 722), (400, 738), (424, 748), (395, 780), (372, 798), (86, 800)])[:, :2]; q[[0, -1], 1] = -9; print('   deck mesh', q.round(1).tolist()); DK = c.region('deck', fillet(q, [0, 2, 2, 2, 1, 1, 1, 0]), 'top', lambda p: (p[:, 0] < -90) & (p[:, 2] > 70), over=('cab', ''), band=2)
    for i, (a, b) in enumerate(((650, 659), (674, 684), (700, 711))): q = T('r3', [(86, a), (150, a), (184, a+3), (178, b), (86, b)])[:, :2]; q[[0, -1], 1] = -9; c.region('slot%d' % i, q, 'top', lambda p: (p[:, 0] < -80) & (p[:, 2] > 70), over=('cab',), refine=2, band=1.5)
    # ---- haunch: carbon strip and blister
    top_ = lambda p: (p[:, 0] < -30) & (p[:, 2] > 70)
    c.region('strip', fillet(T('r3', [(872, 497), (830, 505), (700, 590), (570, 710), (440, 780), (428, 801), (478, 801), (520, 765), (620, 690), (760, 590), (840, 522)])[:, :2], [1, 2, 3, 3, 2, .3, .3, 2, 3, 3, 2]), 'top', top_, over=('', 'cab'), refine=2, band=2)
    c.region('blister', fillet(T('r3', [(822, 797), (850, 745), (920, 690), (1010, 630), (1055, 612), (1073, 640), (1060, 700), (1040, 765), (1025, 780), (960, 786)])[:, :2], [.4, 3, 3, 3, 2, 2, 3, 2, 1, 3]), 'top', top_, refine=2, band=2)
    # ---- nose
    LA = c.region('lamp', fillet(F([(793, 1196), (880, 1095), (1000, 990), (1100, 935), (1200, 902), (1245, 898), (1284, 920), (1302, 1000), (1295, 1100), (1260, 1190), (1200, 1245), (1120, 1266), (1000, 1262), (880, 1235)]), [1, 3, 3, 3, 3, 2, 2, 3, 3, 3, 3, 3, 3, 3]), 'front', nose, refine=2)
    c.region('duct', fillet(T('f3', [(612, 950), (628, 905), (682, 835), (735, 768), (790, 742), (838, 750), (838, 795), (780, 858), (715, 905), (655, 940)])[:, :2], [.4, 2, 3, 3, 1.5, 1, 1.5, 3, 3, 2]), 'top', lambda p: (p[:, 0] > 130) & (p[:, 2] > 50), refine=2, band=2)
    c.region('louv', fillet(T('f3', [(1205, 699), (1270, 706), (1318, 735), (1330, 768), (1285, 757), (1200, 738), (1194, 722)])[:, :2], [1, 2, 2, .4, 2, 1, 1]), 'top', lambda p: (p[:, 0] > 120) & (p[:, 2] > 55), refine=2, band=2)
    q = F([(116, 1396), (500, 1391), (640, 1389), (843, 1384), (950, 1396), (1080, 1430), (1160, 1465), (1240, 1510), (1282, 1562)]); q[0, 0] = -9; q = np.r_[q, [(q[-1, 0]+1, 3), (-9, 3)]]; MO = c.region('mouth', fillet(q, [0, 2, 2, 3, 3, 3, 3, 3, 1, 0, 0]), 'front', lambda p: p[:, 0] > 170, refine=1)
    FA = c.region('fang', fillet(F([(626, 1440), (642, 1411), (700, 1425), (790, 1446), (880, 1500), (960, 1543), (1050, 1560), (1130, 1545), (1150, 1482), (1210, 1500), (1262, 1540), (1296, 1566), (1240, 1592), (1100, 1628), (980, 1652), (860, 1656), (800, 1640), (715, 1548)]), [2, 1, 3, 3, 3, 3, 3, 2, .4, 2, 2, .4, 2, 3, 3, 3, 2, 3]), 'front', lambda p: p[:, 0] > 160, over=('mouth', ''), refine=1)
    q = F([(116, 1508), (470, 1506), (540, 1500), (505, 1535), (505, 1590), (470, 1615), (116, 1630)]); q[[0, -1], 0] = -9; CH = c.region('chin', fillet(q, [0, 1, .3, 1, 1.5, 1.5, 0]), 'front', nose, over=('mouth',), refine=1)
    # ---- flanks
    c.region('vent', fillet(S('s4', [(700, 368), (722, 368), (800, 402), (832, 428), (862, 470), (915, 560), (955, 618), (950, 645), (905, 657), (740, 657), (700, 500)]), [.3, 1, 2, 2, 3, 3, 2, 2, 1, .3, 2]), 'side', lambda p: (p[:, 1] > 45) & (p[:, 0] > 100), refine=1)
    c.region('foot', fillet(np.r_[S('s4', [(730, 722), (890, 725), (960, 741), (1000, 772), (1040, 818), (1062, 838)]), [(206, 3), (150, 3)]], [0, 3, 3, 3, 2, 0, 0, 0]), 'side', lambda p: (p[:, 1] > 45) & (p[:, 0] > 100), over=('', 'mouth', 'fang'), refine=1)
    q = np.r_[S('s1', [(770, 661), (890, 660), (945, 634), (1000, 612), (1070, 597), (1150, 594), (1229, 600), (1196, 636), (1200, 650), (1260, 657), (1387, 668)]), S('s2', [(0, 665), (305, 667), (345, 648), (385, 620), (425, 613), (545, 611)])]; q = np.r_[q, [(q[-1, 0]+2, 3), (q[0, 0]-2, 3)]]; print('   sill', q.round(1).tolist()); c.region('sill', fillet(q, [0, 2, 3, 3, 3, 3, .3, 1, 1, 3, 3, 3, 1, 2, 2, 2, 0, 0, 0]), 'side', lambda p: (p[:, 1] > 50) & (np.abs(p[:, 0]) < 112), refine=1)
    # ---- tail
    q = mid(R(PANEL)); c.region('panel', fillet(q, [0, 1, 1, 1, 1.5, 1.5, 1, 3, 3, 3, 1, 1, 1, .5, 2, 2, 2, 3, 3, 3, 3, 2, 2, 1, 0]), 'rear', lambda p: (p[:, 0] < -150) & (p[:, 2] < B_.sheet['top'](p[:, 0], p[:, 1])-1.6), refine=2)
    LP = c.region('tail', fillet(R([(603, 1042), (700, 1010), (900, 963), (1050, 928), (1180, 932), (1262, 957), (1252, 985), (1206, 1038), (1150, 1030), (1050, 1022), (900, 1045), (780, 1070), (657, 1080)]), [.4, 3, 3, 3, 3, .6, .6, .6, 2, 3, 3, 3, .5]), 'rear', tail, over=('panel',), refine=1)
    HS = R([(86, 983), (300, 983), (345, 996), (380, 1030), (392, 1075), (380, 1125), (345, 1160), (300, 1169), (86, 1169)]); HS[[0, -1], 0] = -9; c.region('house', fillet(HS, [0, 2, 2, 2, 2, 2, 2, 2, 0]), 'rear', tail, over=('panel',), refine=1)
    q = R([(86, 1347), (470, 1347), (700, 1350), (790, 1392), (900, 1482), (952, 1549), (900, 1557), (690, 1581), (480, 1593), (86, 1594)]); q[[0, -1], 0] = -9; UN = c.region('under', fillet(q, [0, 2, 2, 3, 3, .5, 1, 3, 2, 0]), 'rear', tail, refine=1)
    HG = c.region('hgr', fillet(R([(528, 1352), (690, 1353), (780, 1396), (888, 1492), (640, 1520), (600, 1470)]), [.5, 2, 3, .5, 1, 2]), 'rear', tail, over=('under',), refine=1); c.region('refl', fillet(R([(638, 1532), (925, 1512), (930, 1530), (880, 1543), (640, 1560), (630, 1548)]), .3), 'rear', tail, over=('under',), refine=2)
    q = R([(86, 1597), (480, 1597), (690, 1585), (952, 1552), (968, 1552), (1060, 1650), (1120, 1702), (1200, 1714), (1330, 1702), (1392, 1692)]); q[0, 0] = -9; q = np.r_[q, [(103, q[-1, 1]), (103, 3), (-9, 3)]]; c.region('open', fillet(q, [0, 2, 2, .3, .5, 3, 2, 2, 2, 0, 0, 0, 0]), 'rear', lambda p: p[:, 0] < -160, refine=1)
    c.region('rcor', fillet(R([(1420, 1360), (1350, 1385), (1230, 1450), (1120, 1512), (1092, 1555), (1112, 1620), (1160, 1664), (1250, 1670), (1385, 1650), (1440, 1640)]), [0, 2, 3, 3, 2, 3, 3, 3, 1, 0]), 'rear', lambda p: (p[:, 0] < -150) & (p[:, 1] > 60), refine=1)
    FI = c.region('fin', fillet(S('s3', [(740, 452), (560, 440), (420, 430), (365, 470), (330, 540), (320, 680), (328, 830), (340, 900), (370, 985), (495, 1033), (560, 1033), (560, 800), (700, 560)]), [0, 3, 2, 2, 3, 3, 3, 3, 1.5, 0, 0, 0, 0]), 'side', lambda p: (p[:, 1] > 60) & (p[:, 0] < -130), over=('', 'rcor', 'open'), refine=1)
    c.arches([(133.5, 32.9, 36.), (-133.5, 34.9, 37.6)], rear=-20.)
    # ---- shut lines
    low = lambda p: (p[:, 1] > 50) & (p[:, 2] < 94)
    c.gap(S('s1', [(1223, 226), (1209, 262), (1205, 295), (1215, 360), (1250, 460), (1290, 530), (1327, 597), (1387, 669)]), 'side', low); c.gap(S('s1', [(800, 469), (1000, 515), (1327, 597)]), 'side', low); c.gap(S('s4', [(203, 125), (160, 180), (130, 235), (108, 290), (93, 321)]), 'side', low)
    c.gap(S('s3', [(765, 412), (650, 364), (520, 312), (600, 264), (665, 214), (692, 180), (698, 156), (680, 146)]), 'side', lambda p: (p[:, 1] > 50) & (p[:, 0] < -120))
    c.gap(T('f3', [(116, 1177), (300, 1175), (380, 1168), (470, 1155), (560, 1118), (640, 1068), (732, 997), (850, 900), (940, 820), (1010, 755), (1033, 720), (1022, 690), (992, 658)])[:, :2]*[1, 1]-[[0, 9]]+[[0, 9]], 'top', lambda p: (p[:, 2] > 42) & (p[:, 0] > 85))
    c.gap(T('f3', [(735, 996), (850, 960), (1000, 895), (1150, 840), (1230, 820), (1300, 815)])[:, :2], 'top', lambda p: (p[:, 2] > 50) & (p[:, 0] > 120))
    c.gap(S('s1', [(1230, 55), (1240, 90), (1252, 150), (1262, 224)]), 'side', lambda p: (p[:, 1] > 25) & (p[:, 2] > 80), over=('cab',))
    m = on('s2', [(330, 215), (441, 240), (450, 318)], 1, 104.); print('   mirror side view', m.round(1).tolist())
    mirror_at(c, 'front', (900, 60, 1/1.875), [(1195, 440), (1200, 408), (1225, 396), (1290, 400), (1350, 420), (1393, 452), (1417, 498), (1414, 520), (1380, 532), (1270, 543), (1235, 533), (1210, 490)], float(m[1, 0])-13, 15., (86., 74.), split=[(1210, 536), (1415, 508)], top='satin', low='paint', arm=(4., 1.6), arm_at=.3, rake=.12)
    PL = R([(86, 1388), (485, 1388), (485, 1552), (86, 1552)]); c.plate = (float(sk.cast(np.array([[-270., 0, np.mean(PL[:, 1])]]), DIR['rear'])[0, 0])-.6, 0, float(np.mean(PL[:, 1]))); details(c, T, F, R, dict(MO=MO, FA=FA, CH=CH, LP=LP, HS=HS, HG=HG, UN=UN, DK=DK, FI=FI)); return c
def details(c, T, F, R, g):
    o, sk = c.o, c.sk; X = np.array([1., 0, 0])
    window(c, 'wind', 'top'); window(c, 'door', 'side'); window(c, 'quarter', 'side'); pillar(c); c.pocket('rglass', 'top', .4, lip=.3, rim='gloss', floor=None); c.skin('rglass', 'glass', -.3); c.skin('cab', 'gloss')
    a = g['DK']; c.pocket('deck', 'top', 6., lip=.4, rim='gloss', wall='black', floor='inlet'); pattern(sk, o, a, 'top', hexflat((a[:, 0].min(), a[:, 0].max(), 0, a[:, 1].max()), 1.7, .62), 1.2, .55, 'satin', ridge=.15, margin=.2)
    for i in range(3): c.pocket('slot%d' % i, 'top', 2., lip=.2, rim='gloss', floor='inlet')
    c.pocket('strip', 'top', .8, lip=.35, rim='paint', wall='gap', floor=None); c.skin('strip', 'satin', -.7); c.pocket('blister', 'top', .8, lip=.35, rim='paint', wall='gap', floor=None); c.skin('blister', 'satin', -.6)
    # head lamp: projector shelf above, light blade below, louvred floor
    D = np.array([-.84, -.38, -.38]); D /= np.linalg.norm(D); c.pocket('lamp', D, 6., lip=.4, rim='gloss', wall='black', floor='smoke'); c.skin('lamp', 'lens', -.12)
    L = lambda px, f, w, d, **k: c.lines('front', PH('front', px, 'f3'), D, f, w, d, **k)
    L([(958, 1160), (1120, 1118), (1282, 1068)], 'white', 1.5, 1.6, ridge=.35); L([(930, 1168), (1120, 1128), (1288, 1080)], 'steel', 2.3, 2.2)
    L([(905, 1160), (1000, 1075), (1130, 1040), (1290, 1010)], 'gloss', 2.6, 2.6); L([(960, 1062), (1080, 1020), (1200, 1000), (1286, 985)], 'satin', 3., 3.)
    for x0, y0, r in ((1165, 945, 2.4), (1120, 965, 1.7), (1085, 985, 1.4)): p = T('f3', [(x0, y0)])[0]; o.tube('steel', np.array([p+D*2., p+D*5.]), r, 20); o.tube('white', np.array([p+D*1.9, p+D*2.4]), r*.72, 18)
    for x0 in range(900, 1200, 34): L([(x0+36, 1236-(x0-900)*.02), (x0+22, 1196-(x0-900)*.06)], 'black', .5, 3.2, n=6)
    P = T('f3', [(1165, 945)])[0]; c.proj = [(*(P+D*2.), 3.)]
    c.pocket('duct', np.array([-.55, 0, -.835]), 5., lip=.6, rim='paint', wall='black', floor='inlet'); c.pocket('louv', np.array([-.3, 0, -.95]), 4., lip=.4, rim='paint', wall='black', floor='inlet')
    for t in (.2, .42, .64, .86):
        A = T('f3', [(1205+75*t*1.45, 702+t*30), (1202+80*t*1.35, 736+t*22)]); o.ribbon('satin', np.linspace(A[0], A[1], 8)-[0, 0, .5], (-.5, 0, .86), 1.7, .15)
    # mouth: dark intakes, carbon vanes that carry the splitter, centre plate with the camera
    c.pocket('mouth', 'front', 13., lip=.5, rim='gloss', wall='black', floor='inlet'); c.pocket('fang', 'front', 2., lip=.35, rim='gloss', wall='satin', floor=None); c.skin('fang', 'satin'); c.pocket('chin', 'front', 5., lip=.5, rim='satin', wall='satin', floor='satin')
    p = T('f3', [(117, 1520)])[0]*[1, 0, 1]; o.tube('gloss*', np.array([p-X*2.5, p-X*7]), 2., 20); o.tube('black*', np.array([p-X*2.3, p-X*4]), 1.2, 18)
    y = np.concatenate([np.linspace(0, 76, 34), np.linspace(78, 91, 10)]); P = sk.cast(np.stack([np.full(44, 270.), y, np.interp(y, [0, 60, 91], [14.6, 14.2, 13.8])], 1), DIR['front']); n = sk.normal(P); n[:, 2] = 0; n /= np.linalg.norm(n, axis=1)[:, None]; w = np.interp(y, [0, 40, 56, 80, 91], [5.6, 5., 6.4, 4.6, 2.4])[:, None]; up = np.interp(y, [0, 44, 60, 91], [0, 0, .5, 1.])[:, None]
    loft(o, 'satin', [np.stack([p-m*5+[0, 0, 1.6], p+m*k*.6+[0, 0, .5+u], p+m*k+[0, 0, .2+u], p+m*k-[0, 0, .5-u], p-m*5-[0, 0, 2.2]]) for p, m, k, u in zip(P, n, w[:, 0], up[:, 0])])
    q = sk.cast(np.array([[188., 130., v] for v in (12, 17, 22, 26.)]), DIR['side']); loft(o, 'satin', [np.array([p+[13*k, -3., 0], p+[9*k, 1.6*k+.2, 0], p+[-14, 1.6*k+.2, 0], p+[-15, -1., 0]]) for p, k in zip(q, (1., .9, .7, .4))])
    for px in ((605, 1248), (1157, 1327)): sensor(c, T('f3', [px])[0], 1.05)
    # flanks
    c.pocket('vent', np.array([-.35, -.94, 0]), 7., lip=.5, rim='gloss', wall='black', floor='inlet'); q = c.trace('side', PH('side', [(712, 372), (770, 395), (826, 426)], 's4')); o.ribbon('satin', spline(q, 12)-[0, 1., 0], (0, 1., .1), 5., .2)
    for a, b in (((770, 470), (800, 650)), ((800, 460), (850, 652)), ((835, 470), (900, 650))): q = c.trace('side', PH('side', [a, b], 's4')); o.ribbon('satin', spline(q, 10)-[0, 2.6, 0], (.4, .9, 0), 1.2, .1)
    c.skin('foot', 'satin'); c.pocket('sill', 'side', .8, lip=.3, rim='satin', wall='satin', floor=None); c.skin('sill', 'satin')
    q = sk.cast(np.stack([np.linspace(-96, 97, 60), np.full(60, 130.), np.interp(np.linspace(-96, 97, 60), [-96, 97], [15.8, 14.8])], 1), DIR['side']); k = ~np.isnan(q).any(1); q = q[k]; loft(o, 'gloss', [np.array([p+[0, -2., .5], p+[0, 1.4, .1], p+[0, 1.4, -.5], p+[0, -2., -.9]]) for p in q])
    for s in (1, -1): word(c, '765', (83.-s*3.8, 22.4), 'side', 2.6, 2.9, finish='steel', r=.2, side=s, slant=.35); word(c, 'LT', (83.+s*3.6, 22.4), 'side', 2.6, 2.9, finish='amber', r=.2, side=s, slant=.35)
    # tail panel: honeycomb, light blades, four tail pipes
    a = R(PANEL); a[[0, -1], 0] = -9; c.pocket('panel', 'rear', 5., lip=.45, rim='gloss', wall='black', floor='inlet'); pattern(sk, o, a, 'rear', outside(hexflat((0, 84, a[:, 1].min(), a[:, 1].max()), 1.75, .62), g['HS'], g['LP']), .9, .62, 'satin', ridge=.12, margin=.1)
    D2 = np.array([.95, -.3, 0]); c.pocket('tail', 'rear', 3., lip=.3, rim='gloss', wall='black', floor='smoke'); c.skin('tail', 'redlens', -.4)
    Q = lambda px, f, w, d, **k: c.lines('rear', PH('rear', px, 'r3'), D2, f, w, d, **k); Q([(660, 1047), (800, 1018), (900, 998), (1050, 966), (1150, 962), (1235, 984)], 'stop', 1.2, 1.2, n=44, ridge=.35); Q([(1000, 1002), (1100, 994), (1200, 1006)], 'tail', .7, 1.4, n=20); Q([(640, 1058), (900, 1016), (1100, 988), (1215, 1000)], 'red', 1.6, 2., n=40)
    c.pocket('house', X, 8., lip=.7, rim='steel', wall='satin', floor='inlet'); C = [T('r3', [px])[0] for px in ((300, 1079), (158, 1080))]
    t = np.linspace(0, 2*np.pi, 37)
    for p in C: pipe(o, p-X*.6, 4., finish='satin'); o.tube('steel', p-X*.75+np.stack([0*t, 3.8*np.cos(t), 3.8*np.sin(t)], 1), .26, 8)
    c.skin('under', 'satin'); c.pocket('hgr', 'rear', 4., lip=.3, rim='satin', wall='black', floor='inlet'); a = g['HG']; pattern(sk, o, a, 'rear', hexflat((a[:, 0].min(), a[:, 0].max(), a[:, 1].min(), a[:, 1].max()), 1.5, .62), .6, .6, 'satin', ridge=.12, margin=.1); c.pocket('refl', X, .6, lip=.15, rim='black', floor='red')
    c.pocket('open', X, 9., lip=.5, rim='paint', wall='black', floor='inlet'); c.pocket('rcor', X, 9., lip=.6, rim='paint', wall='black', floor='inlet'); c.pocket('fin', 'side', 1.2, lip=.4, rim='satin', wall='satin', floor=None); c.skin('fin', 'satin')
    sensor(c, T('r3', [(1077, 1346)])[0], 1.05); p = T('r3', [(86, 1340)])[0]*[1, 0, 1]; o.tube('gloss*', np.array([p-X*1.2, p+X*2]), 1.4, 16)
    # diffuser tray and strakes hang below the open tail
    E = on('r3', [(86, 1738), (500, 1738), (900, 1738), (980, 1746), (1050, 1782), (1115, 1846)], 0, -208.); E[0, 1] = 0; print('   tray', E.round(1).tolist()); E = np.stack([np.interp(np.linspace(0, E[-1, 1], 40), E[:, 1], E[:, k]) for k in range(3)], 1); E[:, 0] = -208+np.interp(E[:, 1], [0, 50, 75], [0, 2, 9])
    loft(o, 'satin', [np.array([(-168, p[1]*.98, min(p[2], 17)-1.6), (-190, p[1], p[2]-4.4), (p[0], p[1], p[2]), (p[0]-.6, p[1], p[2]-.5), (p[0]+.4, p[1], p[2]-1.4), (-190, p[1], p[2]-6.), (-168, p[1]*.98, min(p[2], 17)-3.)]) for p in E])
    for a, b in (((225, 1750), (212, 1918)), ((487, 1762), (465, 1920)), ((762, 1762), (737, 1918))):
        q = on('r3', [a, b], 0, -207.); (y0, z0), (y1, z1) = q[0, 1:], q[1, 1:]; z1 = max(z1, 7.); H = [np.array([(-206., z0), (-207.5, (z0+z1)/2), (-204., z1), (-192., z1+.5), (-176., 12.), (-186., z0-3)])]*2; loft(o, 'satin', [np.array([(x, np.interp(z, [z1, z0], [y1, y0])+s, z) for x, z in H[0]]) for s in (-.3, .3)])
    fl = T('o2', [(1212, 232), (1235, 226), (1262, 238), (1280, 262), (1284, 285), (1268, 298), (1240, 290), (1218, 262)]); seam(c, fl, side=-1, w=.28)
    p = T('f3', [(116, 1127)])[0]; badge(c, (0, sk.cast(np.array([[270., 0, p[2]]]), DIR['front'])[0, 2]), 'front', 13.3, .17); p = T('r3', [(86, 1303)])[0]; badge(c, (0, p[2]), 'rear', 22.5, .19)
    q = sk.cast(np.stack([np.linspace(126, 108, 18), np.linspace(-12, 48, 18), np.full(18, 170.)], 1), DIR['top']); o.tube('black*', q+[0, 0, .6], .45, 6); a = sk.cast(np.array([[128., -8., 170.]]), DIR['top'])[0]; o.tube('black*', np.array([a, a+[-1, 2, 1.6], q[5]+[0, 0, 1.7], q[9]+[0, 0, 1.1]]), .7, 8)
    G = sk.V[sk.T].mean(1); k = (sk.L == c.lab['cab']) & (G[:, 0] > -60) & (G[:, 0] < 106) & (G[:, 2] > 80); n = sk.normal(sk.V); o.add('hide', sk.V-n*1.7, -n, sk.T[k]); close(c, floor)
