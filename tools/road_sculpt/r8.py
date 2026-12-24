"""Audi R8 V10 performance: fitted volume (fit_r8.py) with every opening traced on the photographs."""
from kit import *; import body, fit_r8 as F_; from picks_r8 import CROP
B_ = F_.make(body.load('tools/road_sculpt/fit_r8.json')).nose(y0=70., y1=92.); BOX = F_.BOX; floor = F_.floor
PH = body.Photos('r8', {**CROP, 'px': (0, 0, 1)}); side = PH.cam['side']
sd = lambda px, crop='px', y=-92.: plane(side, PH('side', px, crop), 1, y)[:, [0, 2]]
# door: the shoulder runs back into the blade above a hollow, a second fold rises from the sill
def flank(x, z):
    run = ease((104-x)/16)*ease((x+46)/6); return run*(1.2*np.exp(-((z-76)/3.2)**2)-2.6*ease((76-z)/7)*ease((z-26-.13*(90-x))/9)+.9*np.exp(-((z-24.5-.145*(90-x))/2.6)**2))
B_.add('side', flank)
# grey exhaust housings standing off the bumper
_y, _z = lambda px: PH.cam['rear'], None
SUR = plane(PH.cam['rear'], PH('rear', [(1478, 1075), (1483, 1000), (1488, 900), (1490, 830), (1498, 800), (1520, 785), (1560, 780), (1700, 782), (1740, 785), (1775, 800), (1795, 835), (1830, 920), (1850, 960), (1880, 985), (1868, 1000), (1830, 1015), (1780, 1040), (1690, 1075)]), 0, -202.)[:, 1:]
raised(B_, 'rear', SUR, 4.5, 3.2, 0); B_.add('rear', lambda y, z: 5.*ease((58.5-y)/3)*ease((38.5-z)/1.2))
B_.add('rear', lambda y, z: 1.6*ease((z-49.6)/.8)*ease((67.6-.048*np.maximum(y-37, 0)-z)/.8)*ease((79-y)/2))   # grille band sits behind the bumper face
field = B_
def build(cams, h=3.1):
    c = Car('r8', field, BOX, cams, h); o, sk = c.o, c.sk; P = PH; T = lambda ph, px, crop=None: c.trace(ph, P(ph, px, crop)); X = np.array([1., 0, 0])
    nose = lambda p: p[:, 0] > 140; tail = lambda p: p[:, 0] < -140; flank_ = lambda p: p[:, 1] > 50; mid = lambda q: (q.__setitem__((slice(None, None, len(q)-1), 1), -9), q)[1]
    for _ in range(2): sk.refine(lambda p: (p[:, 0] < -165) & (p[:, 1] > 55) & (p[:, 2] < 55))
    c.fold(9)
    # ---- glass
    q = T('front', [(352, 335), (395, 245), (440, 170), (470, 122), (485, 108), (560, 98), (750, 80), (980, 74)]); q = np.r_[q[:3], even([(50.5, 0), (48.5, 24), (43.5, 42), (39.5, 51)], 14)[::-1]@np.eye(2, 3)]; e = np.array([(111.6, -9), (111.4, 20), (109.6, 40), (104.5, 55)])
    q[:3, :2] = [(100, 64), (82, 65), (62, 60)]; c.region('wind', fillet(np.r_[q[:, :2], e], [5., 0, 0, 2.5]+[0]*15+[3, 3]), 'top', lambda p: (p[:, 2] > 84) & (p[:, 0] > 0), band=2)
    q = T('side', [(1016, 1086), (1055, 1058), (1115, 1016), (1180, 978), (1255, 939), (1312, 917), (1372, 904), (1450, 898), (1560, 898), (1647, 903), (1745, 919), (1856, 943), (1822, 1052), (1700, 1057), (1500, 1064), (1200, 1077), (1100, 1083)], 'px')
    c.region('door', fillet(q[:, [0, 2]], [.4, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, .6, .5, 1, 1, 1, 1]), 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 80), over=('', 'wind'), band=2)
    glassframe(c, 1.5, 5.)
    q = T('side', [(1744, 905), (1753, 905), (1727, 1070), (1717, 1070)], 'px')[:, [0, 2]]; q[2:, 1] -= 3; c.region('pillarB', q, 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 80), over=('door',), refine=3)
    q = T('side', [(1838, 930), (1880, 925), (1850, 1065), (1802, 1065)], 'px')[:, [0, 2]]; c.region('pillarC', q, 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 80), over=('door',), refine=3)
    c.region('panel', fillet(T('side', [(486, 1187), (600, 1212), (740, 1247), (790, 1290), (814, 1318), (804, 1329), (600, 1337), (428, 1343)], 'sb')[:, [0, 2]], [.5, 5, 4, 4, 1.2, 1.5, 5, .5]), 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 80), refine=1)
    q = mid(T('rear', [(980, 80), (1407, 92), (1425, 150), (1440, 232), (1492, 270), (1496, 288), (980, 284)])); c.region('rframe', fillet(q[:, :2], [0, 1.5, 0, 2, 2, 1, 0]), 'top', lambda p: p[:, 2] > 84, band=2)
    q = mid(T('rear', [(980, 92), (1330, 101), (1346, 112), (1362, 200), (1372, 284), (980, 280)])); c.region('rglass', fillet(q[:, :2], [0, 1.5, 1.5, 0, 1.5, 0]), 'top', lambda p: p[:, 2] > 84, over=('rframe',), band=2)
    q = mid(T('rear', [(980, 300), (1468, 303), (1463, 322), (980, 325)])); GV = c.region('dvent', fillet(q[:, :2], [0, .8, .8, 0]), 'top', lambda p: (p[:, 2] > 78) & (p[:, 0] < -120), refine=1)
    # ---- nose
    F = lambda px: T('front', px)
    c.region('lamp', fillet(F([(147, 562), (250, 552), (400, 575), (521, 600), (520, 610), (470, 655), (428, 689), (330, 686), (138, 679), (143, 600)])[:, 1:], [1, 3, 3, .3, .3, 2, 1, 2, .8, 1]), 'front', nose, refine=2)
    NO = c.region('notch', fillet(F([(536, 603), (594, 613), (550, 640), (480, 688), (434, 701), (432, 693), (478, 655)])[:, 1:], [.3, .3, 1, 1, .4, .3, 1]), 'front', nose, refine=2)
    q = F([(600, 614), (835, 610), (826, 628), (700, 632), (652, 628)]); c.region('slot', fillet(q[:, 1:], [.3, .3, .5, .5, .5]), 'front', nose, refine=2); q = mid(F([(981, 609), (868, 610), (880, 628), (981, 628)])); c.region('slotC', fillet(q[:, 1:], [0, .3, .5, 0]), 'front', nose, refine=2)
    q = mid(F([(981, 638), (800, 640), (625, 646), (560, 662), (468, 731), (500, 830), (567, 967), (700, 970), (981, 973)])); MO = c.region('mouth', fillet(q[:, 1:], [0, 1, 2, 2, 1.2, 1, 1, 1, 0]), 'front', nose, refine=1)
    IN = c.region('intake', fillet(F([(143, 702), (260, 712), (335, 735), (368, 775), (400, 850), (436, 943), (440, 968), (215, 968), (190, 920), (152, 800), (128, 742)])[:, 1:], [.8, 2, 2, 3, 2, .8, .5, 1, 2, 2, 1]), 'front', nose, refine=1)
    V = c.region('outer', fillet(F([(116, 772), (127, 800), (168, 960), (160, 985), (98, 1000), (92, 900), (100, 800)])[:, 1:], [.6, 1, 1, 1, .6, 1, 1]), 'front', nose, refine=2)
    q = F([(981, 987), (560, 987), (230, 977), (185, 985), (100, 1017), (30, 1030)]); q[0, 1] = -9; q[-1, 1] = 99; c.region('lip', cut_below(q[:, 1:]), 'front', lambda p: p[:, 0] > 196, refine=1)
    q = sd([(150, 878), (170, 884), (245, 910), (425, 910), (520, 910), (520, 1100), (100, 1100)], 'sa'); c.region('lipS', q, 'side', lambda p: (p[:, 0] > 150) & (p[:, 0] <= 197) & (p[:, 1] > 40), refine=1)
    # ---- tail
    R = lambda px: T('rear', px)
    c.region('tail', fillet(R([(1337, 511), (1365, 470), (1385, 447), (1410, 436), (1600, 433), (1760, 446), (1797, 456), (1811, 550), (1600, 537), (1346, 537)])[:, 1:], [1, 3, 2, 2, 5, 3, 1, .8, 3, 1.5]), 'rear', tail, refine=2)
    q = mid(R([(980, 545), (1345, 545), (1560, 549), (1793, 562), (1796, 700), (1780, 712), (1400, 707), (980, 705)])); GR = c.region('grille', fillet(q[:, 1:], [0, 1, 1, 1, 1, 1, 1, 0]), 'rear', tail, refine=1)
    c.region('trim', fillet(R([(1802, 562), (1815, 566), (1818, 712), (1806, 722), (1790, 712), (1800, 700)])[:, 1:], .3), 'rear', tail, refine=2)
    S = fillet(R([(1478, 1068), (1483, 1000), (1488, 900), (1490, 830), (1498, 800), (1520, 785), (1560, 780), (1700, 782), (1740, 785), (1775, 800), (1795, 835), (1830, 920), (1850, 960), (1880, 985), (1868, 1000), (1830, 1015), (1780, 1040), (1690, 1062), (1560, 1067)])[:, 1:], 1.5); c.region('surr', S, 'rear', tail, refine=2)
    q = mid(R([(980, 828), (1500, 832), (1500, 893), (980, 891)])); ST = c.region('strip', fillet(q[:, 1:], [0, .8, .8, 0]), 'rear', tail, refine=1)
    q = R([(980, 893), (1500, 896), (1500, 1000), (1500, 1066)]); q[0, 1] = -9; c.region('diff', np.r_[q[:, 1:], [(q[-1, 1], 4), (-9, 4)]], 'rear', tail, refine=1)
    back = lambda p: (p[:, 0] < -150) & (p[:, 1] > 78); c.region('surrS', fillet(sd([(1790, 1690), (1745, 1640), (1690, 1715), (1610, 1830), (1560, 1862), (1440, 1890), (1440, 1910), (1560, 1900), (1700, 1845), (1790, 1800)], 'sb'), [0, 2, 0, 3, 3, 0, 0, 3, 2, 0]), 'side', back, refine=1); c.region('under', sd([(1800, 1795), (1700, 1840), (1560, 1893), (1420, 1906), (1420, 2100), (1800, 2100)], 'sb'), 'side', back, refine=1)
    rp = lambda p: [((u-430)/1.1327, (v-340)/1.1327) for u, v in p]
    c.region('groove', fillet(R(rp([(2146, 1548), (2130, 1440), (2130, 1300), (2140, 1266), (2170, 1250), (2400, 1250), (2430, 1265), (2468, 1390), (2482, 1450), (2478, 1530), (2300, 1548)]))[:, 1:], [0, 2, 1, 1.5, 1.5, 1.5, 1.5, 3, 1.5, 0, 0]), 'rear', tail, over=('surr',), refine=2)
    c.region('plateP', fillet(R(rp([(2176, 1548), (2163, 1440), (2163, 1320), (2170, 1292), (2196, 1280), (2370, 1283), (2400, 1300), (2440, 1390), (2460, 1450), (2452, 1536), (2300, 1548)]))[:, 1:], [0, 2, 1, 1.5, 1.5, 1.5, 1.5, 3, 1.5, 0, 0]), 'rear', tail, over=('groove',), refine=1)
    t = np.linspace(0, 2*np.pi, 40, endpoint=False); c.region('pipe', R([(1657+98*np.cos(a), 928+78*np.sin(a)) for a in t])[:, 1:], 'rear', tail, over=('surr', 'groove', 'plateP'), refine=2)
    # ---- flanks
    BL = c.region('blade', fillet(T('side', [(392, 1451), (600, 1455), (740, 1460), (780, 1470), (788, 1492), (765, 1560), (700, 1690), (650, 1758), (600, 1778), (450, 1800), (290, 1817)], 'sb')[:, [0, 2]], [.4, 3, 2, 2, 2, 3, 4, 4, 4, 4, .4]), 'side', flank_, refine=1)
    IS = c.region('scoop', T('side', [(390, 1462), (438, 1462), (346, 1800), (296, 1806)], 'sb')[:, [0, 2]], 'side', flank_, over=('blade',), refine=2)
    q = np.r_[sd([(960, 875), (1400, 860), (1790, 845)], 'sa'), sd([(400, 1851), (900, 1828), (900, 2100)], 'sb'), sd([(960, 1200)], 'sa')]; c.region('sill', q, 'side', lambda p: (p[:, 1] > 45) & (np.abs(p[:, 0]) < 112), refine=1)
    c.arches([(132.5, 33., 36.2), (-132.5, 34.4, 37.3)])
    # ---- shut lines
    low = lambda p: (p[:, 1] > 55) & (p[:, 2] < 92)
    c.gap(T('side', [(1078, 360), (1056, 385), (1049, 415), (1048, 539), (1055, 700), (1066, 800), (1075, 868)], 'sa')[:, [0, 2]], 'side', low); c.gap(T('side', [(850, 539), (950, 539), (1048, 539)], 'sa')[:, [0, 2]], 'side', low)
    c.gap(T('side', [(425, 1345), (392, 1451)], 'sb')[:, [0, 2]], 'side', low); c.gap(T('side', [(545, 1128), (500, 1140), (486, 1187)], 'sb')[1:, [0, 2]], 'side', lambda p: p[:, 2] > 90)
    c.gap(T('side', [(770, 1545), (838, 1541)], 'sb')[:, [0, 2]], 'side', low); c.gap(T('side', [(1360, 1517), (1480, 1510), (1576, 1498)], 'sb')[:, [0, 2]], 'side', lambda p: p[:, 1] > 50); c.gap(T('side', [(333, 528), (420, 540), (520, 554)], 'sa')[:, [0, 2]], 'side', lambda p: (p[:, 1] > 50) & (p[:, 0] > 150))
    q = T('front', [(330, 372), (375, 430), (440, 500), (500, 570), (600, 612)]); q = np.array([(96, 66), (104, 63), (130, 57), (165, 49), (195, 41), (216, 35)]); c.gap(q, 'top', lambda p: (p[:, 2] > 50) & (p[:, 0] > 90))
    q = R([(980, 372), (1300, 376), (1530, 388)]); q[0, 1] = -9; c.gap(q[:, 1:], 'rear', tail); c.gap(R([(1530, 388), (1530, 430)])[:, 1:], 'rear', tail)
    c.plate = (-204., 0, R([(980, 620)])[0, 2]); details(c, T, P, dict(S=S, MO=MO, IN=IN, V=V, GR=GR, ST=ST, GV=GV, IS=IS, NO=NO)); return c
def details(c, T, P, g):
    o, sk = c.o, c.sk; X = np.array([1., 0, 0]); F = lambda px: T('front', px); R = lambda px: T('rear', px)
    window(c, 'wind', 'top'); window(c, 'door', 'side'); c.skin('pillarB', 'black'); c.skin('pillarC', 'gloss', -.4); pillar(c)
    c.pocket('rframe', 'top', 2.2, lip=.6, rim='gloss', floor=None); c.skin('rframe', 'gloss', -1.9); c.skin('rglass', 'glass', -1.9)
    c.pocket('dvent', 'top', 3., lip=.3, rim='black', floor='inlet'); pattern(sk, o, g['GV'], 'top', hexflat((0, 60, g['GV'][:, 0].min(), g['GV'][:, 0].max()), 1.7, .7), .6, .35, 'satin', ridge=.15, margin=.2)
    for n in ('panel', 'blade'): c.pocket(n, 'side', .35, lip=.25, rim='gap', floor=None); c.skin(n, 'gloss')
    c.pocket('scoop', np.array([-.45, -.9, 0]), 8., lip=.8, rim='gloss', wall='black', floor='inlet'); q = T('side', [(390, 1470), (320, 1800)], 'sb')
    pattern(sk, o, g['IS'], 'side', hexflat((-60, -20, 28, 80), 1.9, .75), 1.8, .4, 'black', ridge=.2, margin=.1)
    # head lamp: angular guide along the top and outer edge, projector and LED columns
    D = np.array([-.86, -.42, -.28]); D /= np.linalg.norm(D); c.pocket('lamp', D, 5., lip=.35, rim='black', floor='smoke'); c.skin('lamp', 'lens', -.12)
    L = lambda px, f, w, d, **k: c.lines('front', P('front', px), D, f, w, d, **k)
    L([(166, 573), (260, 566), (390, 583), (506, 606)], 'white', 1.05, .9, n=36); L([(165, 572), (170, 610), (172, 638)], 'white', 1.3, .9, n=16); L([(150, 668), (300, 676), (420, 678), (468, 640)], 'steel', .5, 2.2, n=30)
    p = F([(228, 630)])[0]; c.proj = [(*(p+D*1.8), 3.2)]
    for k in range(6): q = F([(318+19*k, 612+3*k), (320+19*k, 660)]); o.ribbon('steel', np.linspace(q[0], q[1], 6)+D*2.6, -D, .9, .35)
    q = F([(278, 596), (284, 655)]); o.ribbon('white', np.linspace(q[0], q[1], 6)+D*1.8, -D, .8, .3)
    # front openings: flat honeycomb hung just behind the rolled edges
    c.pocket('mouth', 'front', 8., lip=1.1, rim='gloss', wall='black', floor='inlet'); a = g['MO']; pattern(sk, o, a, 'front', hexflat((0, 60, a[:, 1].min(), a[:, 1].max()), 3.55, .52), 2., .55, 'black', ridge=.6, margin=.35)
    for n, k, r in (('intake', 'IN', 2.7), ('outer', 'V', 2.2)): a = g[k]; c.pocket(n, 'front', 7., lip=.8, rim='paint', wall='black', floor='inlet'); pattern(sk, o, a, 'front', hexflat((a[:, 0].min(), a[:, 0].max(), a[:, 1].min(), a[:, 1].max()), r, .5), 2.4, .45, 'black', ridge=.5, margin=.3)
    c.pocket('notch', 'front', 4., lip=.3, rim='gloss', wall='black', floor='inlet'); a = g['NO']; pattern(sk, o, a, 'front', [np.array([(a[:, 0].min()-1, z+4), (a[:, 0].max()+1, z-2)]) for z in np.arange(a[:, 1].min()-3, a[:, 1].max()+3, 1.7)], .8, .4, 'black', ridge=.3, margin=.15)
    for n in ('slot', 'slotC'): c.pocket(n, 'front', 4., lip=.35, rim='paint', wall='black', floor='inlet')
    c.pocket('lip', 'front', .5, lip=.3, rim='gloss', wall='black', floor=None); c.skin('lip', 'satin'); c.skin('lipS', 'satin')
    for y in (g['MO'][:, 0].max()*.66,): q = F([(642, 782)])[0]; o.tube('black', np.array([q+[.3, 0, 0], q+[-1.5, 0, 0]]), 1.25, 16)
    # tail: lamp, honeycomb band, grey housings with the oval pipes, black valance
    D2 = np.array([.9, -.42, 0]); c.pocket('tail', D2, 3.5, lip=.35, rim='black', floor='smoke'); c.skin('tail', 'redlens', -.12); Q = lambda px, f, w, d, **k: c.lines('rear', P('rear', px), D2, f, w, d, **k)
    Q([(1362, 514), (1395, 478), (1430, 462), (1600, 460), (1700, 464), (1784, 472)], 'tail', .7, 1., n=44, ridge=.3); Q([(1372, 520), (1500, 519), (1640, 522), (1786, 532)], 'tail', .8, 1., n=40, ridge=.3)
    for a, b in ((1425, 1500), (1512, 1592), (1604, 1684), (1698, 1776)): Q([(a+10, 474), (b+10, 476)], 'stop', 1.2, 1.2, n=12); Q([(a-4, 507), (b-4, 510)], 'stop', 1.2, 1.2, n=12); Q([(b+9, 474), (b-3, 511)], 'stop', .9, 1.2, n=8)
    a = g['GR']; c.pocket('grille', 'rear', 7., lip=.5, rim='gloss', wall='black', floor='inlet'); pattern(sk, o, a, 'rear', hexflat((0, 84, a[:, 1].min(), a[:, 1].max()), 2.65, .62), .9, .55, 'black', ridge=.5, margin=.3); c.skin('trim', 'steel', .1)
    a = g['ST']; c.pocket('strip', 'rear', 5., lip=.4, rim='gloss', wall='black', floor='inlet'); pattern(sk, o, a, 'rear', hexflat((0, 60, a[:, 1].min(), a[:, 1].max()), 2.2, .5), .9, .45, 'black', ridge=.4, margin=.25)
    c.skin('diff', 'black'); c.pocket('surr', 'rear', .5, lip=.4, rim='silver', wall='gap', floor=None); c.skin('surr', 'silver'); c.pocket('groove', 'rear', .9, lip=.3, rim='silver', wall='satin', floor='satin'); c.skin('plateP', 'silver'); c.skin('surrS', 'silver'); c.skin('under', 'black'); e = R([(1494, 850), (1502, 806), (1524, 791), (1560, 787), (1700, 789), (1736, 792), (1768, 806), (1788, 840), (1823, 923), (1843, 963), (1868, 985)]); c.pocket('pipe', X, 13., lip=.9, rim='gloss', wall='black', floor='inlet')
    q = R([(1657+84*np.cos(t), 930+66*np.sin(t)) for t in np.linspace(0, 2*np.pi, 37)]); o.tube('black', q+X*3., .75, 8)
    for px in (1140, 1378): q = R([(px, 905), (px, 960), (px, 1055)]); y = q[0, 1]; o.strip('black', [q+[0, .5, 0], q+[-4.5, .25, -1.], q+[-4.5, -.25, -1.], q+[0, -.5, 0]], [np.tile(v, (3, 1)) for v in ((0, 1., 0), (-.5, .8, 0), (-.5, -.8, 0), (0, -1., 0))])
    c.skin('sill', 'satin'); wing(c, P)
    q = R([(1228, 762)])[0]; q2 = R([(1768, 770)])[0]
    for q in (q, q2): n = sk.normal(q[None])[0]; a = np.cross(n, (0, 0, 1.)); a /= np.linalg.norm(a); b = np.cross(a, n); t = np.linspace(0, 2*np.pi, 21); o.ribbon('gap', q+n*.04+1.05*(np.cos(t)[:, None]*a+np.sin(t)[:, None]*b), n, .14)
    q = T('side', [(180, 1481), (262, 1487)], 'sb'); o.tube('gloss', np.linspace(q[0], q[1], 12)+[0, .25, 0], .55, 8, flat=.6)
    for s in (1, -1): q = T('side', [(992, 455)], 'sa')[0]; word(c, 'V10', (q[0], q[2]), 'side', 1.9, 2.6, 'steel', .17, side=s, wide=1.2)
    badge(c, (0, F([(981, 560)])[0, 2]), 'front', 19., .3); badge(c, (0, R([(980, 463)])[0, 2]), 'rear', 19., .3)
    for v, px in (('rear', (690, 487)), ('front', (638, 712))): q = T(v, [px])[0] if v == 'front' else T(v, [(1270, 487)])[0]; s = 1 if v == 'front' else -1; word(c, 'R8', (s*q[1], q[2]), v, 2.1, 2.7, 'steel', .22, slant=.25, wide=1.2, rise=.2 if v == 'rear' else -.6)
    M = plane(c.cam['front'], P('front', [(33, 345), (36, 318), (60, 302), (100, 288), (150, 275), (185, 270), (201, 276), (208, 305), (212, 345), (209, 372), (195, 386), (165, 382), (100, 383), (50, 379), (36, 366)]), 0, 68.); M[:, 1] = np.abs(M[:, 1]); s = plane(c.cam['front'], P('front', [(212, 362), (36, 360)]), 0, 68.)[:, 2]
    f = sk.cast(np.array([[66., 130., 80.]]), DIR['side'])[0]; print('   mirror', M[:, 1:].min(0).round(1), M[:, 1:].max(0).round(1), 'foot', f.round(1)); mirror(c, M[:, 1:], 62., 15.5, f-[0, 1., 0], split=s, rake=.25)
    wipers(c, [((110., 22.), (105.5, 52.), (106.5, -10.)), ((109.5, -30.), (107., -6.), (96.5, -57.))], None); liner(c, -45, 100, 86); close(c, floor)
def wing(c, P):
    """Fixed carbon wing on two posts; the drooping ends reach forward onto the fender."""
    r, s = c.cam['rear'], c.cam['side']; top = [plane(r, P('rear', [(y, z)]), 0, -205.)[0] for y, z in ((980, 256), (1300, 262), (1500, 272), (1575, 285), (1640, 310), (1700, 338), (1752, 368))]
    te = [plane(s, P('side', [(1680, 1272)], 'sb'), 1, -20.)[0, 0]]*7; q = sd([(1535, 1284), (1427, 1330)], 'sb', -60.); le = [q[0, 0]]*3+[q[0, 0]+3, q[0, 0]+9, q[1, 0]-4, q[1, 0]]; back = [0, 0, 0, 2, 7, 13, 19]; S = []; a = wing_section(1., .09, .03)
    print('   wing', [np.round((x0, x1+b, p[1], p[2]), 1).tolist() for x0, x1, b, p in zip(le, te, back, top)])
    pts = [(abs(p[1]), p[2], l, t+b) for p, l, t, b in zip(top, le, te, back)]; pts[0] = (0., pts[0][1], *pts[0][2:]); pts = [(-pts[1][0], *pts[1][1:])]+pts; y, z, l, t = spline(np.array(pts), 60).T; k = y > -1.; y, z, l, t = (np.interp(np.linspace(0, 1, 26), np.linspace(0, 1, k.sum()), v[k]) for v in (y, z, l, t)); y[0] = -.5; sz = np.gradient(z, y)
    for k in range(26):
        L_ = max(l[k]-t[k], 2.5); u = a[:, 0]*L_; w = a[:, 1]*L_; n = np.array([-sz[k], 1.])/np.hypot(1, sz[k]); S.append(np.stack([l[k]-u, y[k]+w*n[0], z[k]+w*n[1]-.09*(L_-u)*.0], 1))
    loft(c.o, 'gloss', S); yp = abs(plane(r, P('rear', [(1488, 330)]), 0, -205.)[0, 1]); zt = np.interp(yp, y, z)
    b = c.sk.cast(np.array([[x, yp, 170.] for x in (le[0]-2, le[0]-12)]), DIR['top']); q = [np.array([(b[0, 0]+2-s_, yp+f*(.9*np.sin(np.pi*s_/12)+.15), zb) for f in (-1, 1) for s_ in ((0, 3, 6, 9, 12) if f < 0 else (12, 9, 6, 3, 0))]) for zb in (min(b[:, 2])-1.5, zt+.1)]; q[1][:, 0] -= 2.; loft(c.o, 'gloss', q)
