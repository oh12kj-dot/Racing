"""Porsche 718 Cayman GTS 4.0: fitted volume (fit_cayman.py) with every opening traced on the photographs."""
from kit import *; import body, fit_cayman as F_; from picks_cayman import CROP
B_ = F_.make(body.load('tools/road_sculpt/fit_cayman.json')).nose(); BOX = F_.BOX; floor = F_.floor
# plate niche in the rear bumper and the step that runs from it to the reflectors
_nw = curve([(44, 21.5), (47, 21), (60, 16.6), (64, 13)]); B_.add('rear', lambda y, z: 3.4*ease((_nw(z)-y)/3.2)*ease((z-43.5)/4)*ease((64.6-z)/3.))
B_.add('rear', lambda y, z: -1.1*ease((47.3-z)/1.6)*ease((z-39)/7)*ease((y-17)/4)*ease((78-y)/12))
field = B_
def build(cams, h=3.1):
    c = Car('cayman', field, BOX, cams, h); o, sk = c.o, c.sk; P = body.Photos('cayman', {**CROP, 'sd': (760, 400, 740/1960), 're': (980, 460, 780/1960), 'fr': (230, 480, 780/1500), 'ob': (80, 480, 920/1960)})
    T = lambda ph, px, crop=None: c.trace(ph, P(ph, px, crop)); X = np.array([1., 0, 0])
    nose = lambda p: p[:, 0] > 130; tail = lambda p: p[:, 0] < -130; flank = lambda p: p[:, 1] > 50
    for _ in range(2): sk.refine(lambda p: (p[:, 0] < -195) & (p[:, 1] < 24) & (p[:, 2] > 42) & (p[:, 2] < 67))
    c.fold(9)
    # ---- glass
    q = T('front', [(303, 434), (345, 370), (400, 285), (440, 225), (472, 185), (505, 160), (560, 141), (700, 128), (980, 121)]); q[-1, 1] = -9; q[0, :2] = (62., 71.5); e = np.array([(87.5, -9), (87., 14), (84.5, 32), (77., 52), (69., 64.)])
    c.region('wind', fillet(np.r_[q[:, :2], e], [1.5, 0, 0, 0, 4, 5, 4, 0, 0, 0, 3, 5, 5, 2]), 'top', lambda p: (p[:, 2] > 82) & (p[:, 0] > 0), band=2)
    q = T('side', [(98, 455), (200, 375), (330, 283), (460, 200), (600, 142), (740, 110), (900, 98), (1060, 105), (1220, 125), (1400, 160), (1560, 197), (1700, 233), (1745, 243), (1762, 262), (1720, 320), (1650, 360), (1540, 388), (1400, 408), (1250, 421), (900, 437), (450, 452)], 'sd'); c.region('door', fillet(q[:, [0, 2]], [.5]+[3]*10+[2, 1, 1, 2]+[3]*6), 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 80), band=2)
    glassframe(c, 2.2)
    q = T('side', [(1303, 145), (1340, 152), (1268, 425), (1235, 425)], 'sd')[:, [0, 2]]; q[:2, 1] += 5; q[2:, 1] -= 4; c.region('pillarB', q, 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 80), over=('door',), refine=3)
    q = T('rear', [(980, 149), (1200, 152), (1380, 170), (1458, 188), (1455, 260), (1446, 350), (1436, 392), (1405, 405), (980, 404)]); q[[0, -1], 1] = -9; print('   rear glass', q.round(0).tolist()); c.region('rglass', fillet(q[:, :2], [0, 6, 3, 3, 0, 4, 3, 3, 0]), 'top', lambda p: p[:, 2] > 84, band=2)
    # ---- nose
    lamp = lambda px: T('front', px, 'fr')
    c.region('lamp', smooth_loop(lamp([(235, 55), (320, 70), (400, 112), (470, 170), (540, 255), (590, 330), (617, 385), (608, 418), (565, 433), (480, 432), (380, 422), (280, 405), (200, 375), (150, 335), (128, 270), (130, 190), (150, 120), (185, 75)])[:, 1:], 90), 'front', nose, refine=2)
    c.region('drl', fillet(lamp([(158, 702), (190, 676), (300, 672), (450, 678), (585, 688), (610, 710), (626, 736), (560, 736), (400, 725), (220, 712)])[:, 1:], [.4, 1, 1, 1, 1.5, .8, .3, 1, 1, .6]), 'front', nose, refine=2)
    m = lamp([(1440, 822), (1100, 822), (960, 818), (860, 808), (828, 790), (610, 783), (400, 768), (220, 750), (135, 748), (105, 775), (80, 880), (78, 938), (120, 985), (250, 1012), (420, 1032), (610, 1042), (850, 1050), (1440, 1053)]); m[[0, -1], 1] = -9; c.region('mouth', fillet(m[:, 1:], [0, 1, 3, 3, 1, 1, 1, 1, 1.5, 1, 1, 1, 2, 1, 1, 1, 1, 0]), 'front', nose, refine=2)
    GO = c.region('gillO', fillet(lamp([(215, 757), (190, 800), (180, 925), (220, 938), (420, 952), (610, 957), (690, 955), (735, 925), (790, 850), (832, 800), (815, 788), (610, 784), (400, 770)])[:, 1:], 1.), 'front', nose, over=('mouth',), refine=1)
    GL = c.region('gillL', fillet(lamp([(102, 948), (300, 968), (500, 985), (690, 1000), (780, 1005), (735, 1044), (600, 1036), (420, 1027), (250, 1007), (125, 980)])[:, 1:], .6), 'front', nose, over=('mouth',), refine=1)
    q = lamp([(1440, 872), (1100, 872), (1000, 875), (940, 905), (870, 975), (808, 1046), (1100, 1049), (1440, 1051)]); q[[0, -1], 1] = -9; GC = c.region('gillC', fillet(q[:, 1:], [0, 2, 3, 3, 1, .5, 0, 0]), 'front', nose, over=('mouth',), refine=1)
    q = lamp([(1440, 1117), (900, 1112), (600, 1102), (400, 1093), (200, 1083), (155, 1088), (138, 1120), (122, 1165)]); q[0, 1] = -9; c.region('lip', cut_below(fillet(q[:, 1:], [0, 1, 1, 1, 2, 1.5, 1, 0])[6:-6]), 'front', nose, refine=1)
    # ---- tail
    R = lambda px: T('rear', px, 're')
    c.region('tail', fillet(R([(1143, 205), (1255, 145), (1400, 95), (1560, 53), (1640, 43), (1700, 57), (1770, 110), (1820, 180), (1850, 260), (1867, 325), (1845, 348), (1700, 345), (1450, 335), (1270, 328), (1215, 305), (1165, 250)])[:, 1:], [.8, .5, 2, 2, 2, 2, 2, 2, 2, 1, 1, 2, 2, 2, 2, 1]), 'rear', tail, refine=2)
    q = R([(0, 126), (600, 130), (1000, 142), (1150, 165), (1255, 150), (1145, 205), (1165, 250), (900, 246), (0, 238)]); q[[0, -1], 1] = -9; c.region('strip', fillet(q[:, 1:], [0, 1, 1, .4, .2, .2, .2, 1, 0]), 'rear', tail, refine=2)
    c.region('refl', fillet(R([(1410, 918), (1700, 920), (1810, 927), (1860, 955), (1884, 1002), (1700, 1000), (1510, 995), (1470, 985)])[:, 1:], [.3, 1, 1, 1, .4, 1, 1, 1]), 'rear', tail, refine=2)
    q = R([(0, 1070), (900, 1070), (1180, 1073), (1300, 1090), (1400, 1140), (1480, 1230), (1530, 1330), (1548, 1420), (1540, 1450)]); q[0, 1] = -9; c.region('lower', cut_below(fillet(q[:, 1:], [0, 1, 3, 4, 4, 4, 3, 1, 0])[6:-6]), 'rear', tail, refine=1)
    q = R([(567, 1475), (575, 1390), (605, 1310), (660, 1250), (730, 1220), (800, 1218), (870, 1245), (925, 1300), (960, 1380), (968, 1460)]); y0, y1 = q[0, 1], q[-1, 1]; c.region('hole', fillet(np.r_[[(y0, 4)], q[:, 1:], [(y1, 4)]], [0]+[2]*10+[0]), 'rear', tail, over=('lower',), refine=2)
    # ---- flanks
    c.region('vent', fillet(T('side', [(1410, 645), (1500, 645), (1535, 662), (1543, 700), (1520, 760), (1460, 880), (1400, 965), (1320, 1030), (1230, 1058), (1200, 1050), (1195, 1025), (1230, 930), (1300, 800), (1355, 690)], 'sd')[:, [0, 2]], [2, 2, 2, 2, 3, 3, 3, 3, 1.5, 1, 1.5, 3, 3, 3]), 'side', flank, refine=2)
    c.region('ventIn', fillet(T('side', [(1408, 655), (1485, 655), (1502, 680), (1450, 810), (1360, 950), (1310, 985), (1283, 975), (1290, 940), (1330, 850), (1300, 800), (1360, 690)], 'sd')[:, [0, 2]], 1.5), 'side', flank, over=('vent',), refine=1)
    c.region('mark', fillet(T('side', [(262, 313), (337, 311), (312, 331), (292, 329)])[:, [0, 2]], [.3, .3, .6, .6]), 'side', flank, refine=2)
    c.arches([(122.8, 33.3, 36.4), (-123.9, 34.3, 37.9)])
    # ---- shut lines
    low = lambda p: (p[:, 1] > 55) & (p[:, 2] < 90)
    d = np.r_[T('side', [(750, 207), (722, 225), (704, 256), (692, 300), (686, 350), (689, 410), (698, 470)])[:, [0, 2]]]; c.gap(d, 'side', low)
    d = np.r_[T('side', [(634, 472), (698, 470)])[:, [0, 2]], T('side', [(400, 1106), (700, 1100), (850, 1092), (960, 1078), (1050, 1050), (1130, 990), (1200, 890), (1260, 780), (1310, 680), (1340, 600), (1349, 545), (1342, 500), (1320, 458), (1272, 426)], 'sd')[:, [0, 2]]]; c.gap(d, 'side', low)
    q = T('front', [(303, 440), (350, 480), (400, 540), (440, 595), (480, 655), (510, 690), (545, 713), (600, 726), (700, 736), (840, 740), (985, 741)]); q[-1, 1] = -9; c.gap(q[:, :2], 'top', lambda p: (p[:, 2] > 50) & (p[:, 0] > 60))
    q = T('rear', [(1410, 133), (1490, 185), (1500, 260), (1496, 350), (1487, 440), (1483, 514)]); c.gap(q[1:, :2], 'top', lambda p: p[:, 2] > 75)
    c.gap(T('rearq2', [(735, 385), (780, 395), (838, 412)])[:, [0, 2]], 'side', lambda p: (p[:, 1] > 60) & (p[:, 0] < -120)); c.gap(T('side', [(1345, 598), (1500, 597), (1720, 597), (1800, 610), (1925, 648)], 'sd')[:, [0, 2]], 'side', flank)
    c.gap(T('oblique', [(905, 648), (880, 644), (852, 630)])[:, [0, 2]], 'side', lambda p: (p[:, 1] > 60) & (p[:, 0] > 140))
    c.plate = (-216., 0, 52.6); details(c, T, P, dict(GO=GO, GL=GL, GC=GC)); return c
def details(c, T, P, g):
    o, sk = c.o, c.sk; X = np.array([1., 0, 0]); lamp = lambda px: T('front', px, 'fr'); R = lambda px: T('rear', px, 're')
    for n, v in (('wind', 'top'), ('rglass', 'top'), ('door', 'side')): window(c, n, v)
    pillar(c)
    c.skin('pillarB', 'black')
    # head lamp: dark bowl, projector in its ring, four daytime points, LED block, ribbed lower edge
    D = np.array([-.80, -.42, -.42]); D /= np.linalg.norm(D); c.pocket('lamp', D, 4.6, lip=.35, rim='black', floor='smoke'); c.skin('lamp', 'lens', -.12)
    p = lamp([(293, 222)])[0]; c.proj = [(*(p+D*1.6), 3.5)]; t = np.linspace(0, 2*np.pi, 41); u = np.cross(D, (0, 0, 1.)); u /= np.linalg.norm(u); v = np.cross(u, D)
    o.ribbon('steel', p+D*1.3+4.3*(np.cos(t)[:, None]*u+np.sin(t)[:, None]*v), -D, .55, .25)
    for a in (45, 135, 225, 315): a = np.radians(a); q = p+D*1.1+6.*(np.cos(a)*u+np.sin(a)*v); s = np.linspace(-.85, .85, 6)[:, None]; o.ribbon('white', q+s*(-np.sin(a)*u+np.cos(a)*v), -D, 1.35, .25)
    for k in range(4): q = lamp([(400+27*k, 232+5*k), (404+27*k, 288+5*k)]); o.ribbon('steel', np.linspace(q[0], q[1], 6)+D*2.2, -D, 1.1, .5)
    L = lambda px, f, w, d, **k: c.lines('front', P('front', px, 'fr'), D, f, w, d, **k)
    L([(150, 255), (165, 310), (215, 352), (300, 382), (400, 397), (500, 402), (560, 400)], 'satin', 2.6, 2.4, n=40); L([(180, 325), (240, 358), (330, 380), (430, 390)], 'mesh', .5, 1.9, n=30); L([(395, 318), (520, 338)], 'steel', .7, 2.2)
    c.pocket('drl', X*-1, 1.6, lip=.3, rim='black', floor='smoke'); c.skin('drl', 'lens', -.1); L([(300, 696), (420, 705), (520, 712), (595, 717)], 'white', 1.0, .7, n=24)
    c.pocket('mouth', 'front', .5, lip=.35, rim='paint', wall='black', floor=None); c.skin('mouth', 'satin', -.25)
    for n in ('gillO', 'gillL', 'gillC'): c.pocket(n, 'front', 7., lip=.6, rim='satin', wall='black', floor='inlet')
    z = lambda P_: [np.array([(P_[:, 0].min()-1, a), (P_[:, 0].max()+1, a)]) for a in np.arange(P_[:, 1].min(), P_[:, 1].max(), 1.15)]
    for n in ('GO', 'GC', 'GL'): pattern(sk, o, g[n], 'front', z(g[n]), 4., .42, 'mesh', ridge=.2, margin=.3)
    c.skin('lip', 'satin')
    # tail lamps: four brake points and the light bar, joined by the gloss strip with the maker's name
    D2 = np.array([.86, -.5, 0]); c.pocket('tail', D2, 3., lip=.35, rim='black', floor='smoke'); c.skin('tail', 'redlens', -.12)
    Q = lambda px, f, w, d, **k: c.lines('rear', P('rear', px, 're'), D2, f, w, d, **k)
    Q([(1330, 218), (1500, 224), (1650, 232), (1790, 246)], 'tail', 1.5, 1., n=30, ridge=.4); Q([(1340, 238), (1500, 242), (1640, 246)], 'steel', .5, 1.5)
    for a, b in ((1468, 1545), (1618, 1690)): Q([(a, 146), (b, 148)], 'stop', 1.4, 1.); Q([(a-8, 281), (b+15, 283)], 'stop', 1.6, 1.)
    c.pocket('strip', 'rear', 1.4, lip=.25, rim='black', wall='gap', floor=None); c.skin('strip', 'gloss', -.4); z0 = R([(100, 180)])[0, 2]; word(c, 'PORSCHE', (0, z0), 'rear', 3.5, 6.1, 'steel', .28, wide=1.45, rise=-.1)
    word(c, '718', (-14.2, R([(100, 332)])[0, 2]), 'rear', 2.3, 2.2, 'black', .2, slant=.3); word(c, 'CAYMAN', (0, R([(100, 332)])[0, 2]), 'rear', 2.1, 2.5, 'black', .18, slant=.3); word(c, 'GTS', (15., R([(100, 332)])[0, 2]), 'rear', 2.3, 2.7, 'black', .2, slant=.3, wide=1.1)
    c.pocket('refl', 'rear', .8, lip=.3, rim='black', floor='red'); c.skin('refl', 'redlens', -.1)
    c.pocket('lower', 'rear', .4, lip=.3, rim='black', wall='gap', floor=None); c.skin('lower', 'satin'); c.pocket('hole', 'rear', 14., lip=.8, rim='satin', wall='black', floor='inlet'); e = c.cam and body.photo_cams('cayman')[0]['exh']; pipe(o, (-211., e[1], e[2]), 5.3); pipe(o, (-209.5, e[1], e[2]), 4.2)
    for y in (14., 49.5): b = sk.cast(np.stack([np.full(12, -270.), np.full(12, y), np.linspace(18, 32, 12)], 1), DIR['rear']); b = b[~np.isnan(b[:, 0])]; (o.tube('satin', b-X*.3, .75, 8, flat=1.) if len(b) > 2 else None)
    q = R([(0, 1155), (900, 1155), (1100, 1160), (1200, 1190), (1270, 1270), (1310, 1420)]); q[0, 1] = 0; o.tube('satin', spline(q, 50)-X*.25, .55, 8)
    # side intake with its cross blade
    c.pocket('vent', 'side', .6, lip=.5, rim='paint', wall='black', floor=None); c.skin('vent', 'satin', -.45); c.pocket('ventIn', np.array([.25, -.95, 0]), 8., lip=1., rim='satin', wall='black', floor='inlet'); q = T('side', [(1318, 795), (1450, 797)], 'sd'); s = np.linspace(q[0], q[1], 8); s[:, 1] -= 1.; o.ribbon('satin', s, (0, .3, 1.), 2.6, .2); o.ribbon('steel', s+[0, 1.2, .1], (0, 1., 0), .3)
    c.pocket('mark', 'side', 1., lip=.2, rim='black', floor='steel'); c.skin('mark', 'lens', -.1)
    q = T('side', [(1010, 625), (1285, 615)], 'sd'); handle(c, min(q[:, 0]), max(q[:, 0]), q[:, 2].mean()+.4, dz=-1.4, out=2.4, h=1.7)
    q = T('rearq2', [(1612, 377)])[0]; flap(c, (q[0], q[1]), 8.6, 'top')
    for sd in (1, -1): a, b = T('side', [(742, 448), (801, 448)] if sd < 0 else [(791, 448), (730, 448)]); word(c, 'GTS', (a[0], a[2]), 'side', 2.9, 4.9, 'black', .24, side=sd, slant=.55, wide=1.45); word(c, '4.0', (b[0], b[2]), 'side', 3., 2.7, 'black', .24, side=sd, slant=.55, wide=1.15)
    # sensors
    for ph, px in (('front', (655, 887)), ('front', (190, 863)), ('rear', (1339, 772)), ('rear', (1748, 786))): q = T(ph, [px])[0]; n = sk.normal(q[None])[0]; a = np.cross(n, (0, 0, 1.)); a /= np.linalg.norm(a); b = np.cross(a, n); t = np.linspace(0, 2*np.pi, 21); o.ribbon('gap', q+n*.04+1.05*(np.cos(t)[:, None]*a+np.sin(t)[:, None]*b), n, .14)
    M = plane(c.cam['front'], P('front', [(72, 395), (92, 362), (135, 340), (190, 331), (222, 334), (235, 362), (240, 405), (243, 435), (205, 446), (160, 448), (115, 432), (85, 415)]), 0, 48.); f = sk.cast(np.array([[55., 130., 87.5]]), DIR['side'])[0]
    M[:, 1] = np.abs(M[:, 1]); print('   mirror', M[:, 1:].min(0).round(1), M[:, 1:].max(0).round(1), 'foot', f.round(1)); s = plane(c.cam['front'], P('front', [(238, 416), (78, 408)]), 0, 48.)[:, 2]; mirror(c, M[:, 1:], 44., 13., f-[0, 1., 0], split=s, rake=.3)
    badge(c, (0, T('front', [(989, 687)])[0, 2]), 'front', 4.6, 1.28)
    wipers(c, [((86.5, 20.), (78.5, 49.), (83.5, -16.)), ((85.5, -36.), (84., -2.), (71., -57.))], None); liner(c, -150, 108, 80); close(c, floor)
