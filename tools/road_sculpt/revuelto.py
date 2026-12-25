"""Lamborghini Revuelto: fitted volume (fit_revuelto.py) with every opening traced on the photographs."""
from kit import *; import body, fit_revuelto as F_; from picks_revuelto import CROP, VIEWS
def fair(L, sx=16.):
    """Roof and screens keep the drawn cross-section; the photographs may only move it as a whole and change its crown, slowly along the car."""
    G0, G = F_.gtop, L['gtop']; y = np.array([a[0][1] for a, _ in G0], float); x = np.array([q[0] for q in G0[0][1]], float); D = np.array([[g[1]-h[1] for g, h in zip(b, b0)] for (_, b), (_, b0) in zip(G, G0)]); k = y < 62; A = np.stack([1+0*y, (y/60)**2], 1); C = np.linalg.lstsq(A[k], np.clip(D[k], -5, 5), rcond=None)[0]
    W = np.exp(-.5*((x[:, None]-x[None])/sx)**2); W /= W.sum(1)[:, None]; E = A@(C@W.T); print('   roof correction kept %.1f..%.1f, dropped rms %.2f' % (E.min(), E.max(), np.sqrt(np.mean((D-E)[k]**2)))); X = np.arange(-240., 265, 5.)
    # the screen is one sheet of glass: a low-order curve, without the ripple of closely spaced stations
    q = np.arange(46., 186, 2); cl = lambda v: np.array([float(F_._c(a)) for a in np.atleast_1d(v)]); poly = np.polyfit((q-115)/70, cl(q), 4); scr = lambda u: float(cl(u)[0]+(np.polyval(poly, (u-115)/70)-cl(u)[0])*np.clip((u-46)/14, 0, 1)*np.clip((186-u)/10, 0, 1)); print('   screen line moved', round(max(abs(scr(a)-cl(a)[0]) for a in q), 2)); fr = [np.polyfit((q-115)/70, np.interp(q, x, r), 3) for r in E]; E = np.array([[e+(np.polyval(f, (u-115)/70)-e)*np.clip((u-46)/14, 0, 1)*np.clip((186-u)/10, 0, 1) for u, e in zip(X, np.interp(X, x, r))] for f, r in zip(fr, E)]); x = X
    L['gtop'] = [([(0, v)], [(float(u), float(scr(u)-(1.5+.8*np.clip((-50-u)/20, 0, 1))*(v/60)**2+F_._r(u)*np.exp(-((v-32)/10)**2)+np.interp(u, x, r))) for u in X]) for v, r in zip(y, E)]; return L
B_ = F_.make(fair(body.load('tools/road_sculpt/fit_revuelto.json'))); BOX = F_.BOX; floor = F_.floor; ease = body.ease
PH = body.Photos('revuelto', CROP); CAM = PH.cam
on = lambda k, px, axis, val: plane(CAM[VIEWS[k[0]]], PH(VIEWS[k[0]], px, k), axis, val)
def mid(q, a=0, b=-1, y=-9): q = np.array(q, float); q[[a, b], 0] = y; return q
# door: two flat faces run into a groove that deepens towards the intake; the haunch stands proud behind it
_zc = curve([(-60, 72), (-14, 68), (60, 60.6), (108, 55)]); _zg = curve([(-60, 31), (-30, 29.5), (0, 29), (30, 28), (69, 26), (100, 24)]); _zl = curve([(-60, 26), (0, 23), (69, 19.6), (100, 18)])
_xe = curve([(35, -51), (48.5, -38), (68.5, -14)]); _xh = curve([(41, -64), (55.3, -50), (70, -35)])
def tuck(x, z):
    v = np.where(z > _zg(x), (_zc(x)-z)/(_zc(x)-_zg(x)), (z-_zl(x))/(_zg(x)-_zl(x))); v = np.log1p(np.exp(np.clip(v, -4, 1)*14))/14; 
    return -16.5*np.clip((94-x)/138, 0, 1.03)**1.35*np.clip(v, 0, 1)*ease((x-_xh(z))/(_xe(z)-_xh(z)))
B_.add('side', tuck)
WI = on('s1', [(838, 425), (866, 421), (950, 520), (1053, 620), (1040, 647), (860, 658)], 1, -99.)[:, [0, 2]]; raised(B_, 'side', np.r_[WI[:5], [(WI[4, 0], 8), (118, 8), (118, WI[0, 1])]], 2.6, 3.4, 0); print('   winglet', WI.round(1).tolist())
crease(B_, 'top', [(150, 26), (174, 32), (200, 40), (228, 49)], 1.1, 1.2, 14., 12.)
def screen():
    """The side sheet cuts the outer halves of the windscreen and its closely spaced stations ripple there: replace the whole pane by one low-order surface fitted to it."""
    rim = np.array([(177.6, -9), (177.2, 15), (175.2, 39), (169.4, 53), (160., 63.6), (150, 72.), (138, 79.6), (128.5, 81.8), (114, 78.1), (96.8, 73), (72.4, 66.7), (52.4, 63.2), (53.6, -9)]); sd = poly_sd(rim); g = np.array([(x, y) for x in np.arange(54., 177, 3) for y in np.arange(0., 82, 3)]); g = g[(sd(g) < -.6)]; lo, hi = np.full(len(g), 66.), np.full(len(g), 122.)
    for _ in range(18): m = (lo+hi)/2; f = B_(g[:, 0], g[:, 1], m) > 0; hi = np.where(f, m, hi); lo = np.where(f, lo, m)
    basis = lambda x, y: np.stack([((x-115)/62)**i*(y/70)**j for j in (0, 2, 4) for i in range(5 if j < 4 else 3)], -1); wt = np.ones(len(g)); z = (lo+hi)/2
    for _ in range(4): c = np.linalg.lstsq(basis(*g.T)*wt[:, None], z*wt, rcond=None)[0]; r = basis(*g.T)@c-z; wt = 1/np.maximum(1, np.abs(r)/.5)
    print('   screen surface: rms %.2f max %.2f' % (np.sqrt(np.mean(r**2)), np.abs(r).max()))
    def fn(x, y, z, b):
        x, y, z, b = np.broadcast_arrays(np.asarray(x, float), np.abs(np.asarray(y, float)), np.asarray(z, float), b); k = (x > 53) & (x < 178) & (y < 82) & (z > 64) & (z < 122); out = np.array(b, float); q = np.stack([x[k], y[k]], -1); w = ease((-sd(q)-.3)/7); P = basis(q[:, 0], q[:, 1])@c; out[k] = out[k]*(1-w)+(z[k]-P)*.93*w; return out
    B_.extra.append(fn)
screen()
def outside(segs, *polys):
    f = [poly_sd(p) for p in polys]; return [s for s in segs if all(g(np.asarray(s).mean(0)[None])[0] > .4 for g in f)]
def build(cams, h=3.1):
    c = Car('revuelto', field, BOX, cams, h); o, sk = c.o, c.sk; T = lambda k, px: c.trace(VIEWS[k[0]], PH(VIEWS[k[0]], px, k)); X = np.array([1., 0, 0])
    nose = lambda p: p[:, 0] > 150; tail = lambda p: p[:, 0] < -150; flank = lambda p: p[:, 1] > 50; F = lambda px: T('f1', px)[:, 1:]; R = lambda px: T('r2', px)[:, 1:]; S = lambda k, px: T(k, px)[:, [0, 2]]
    door = lambda p: (p[:, 0] > -66) & (p[:, 0] < 95) & (p[:, 1] > 60) & (np.abs(p[:, 2]-_zg(p[:, 0])) < 5); sk.refine(door); sk.refine(lambda p: (p[:, 0] > -68) & (p[:, 0] < -8) & (p[:, 1] > 60) & (p[:, 2] > 26) & (p[:, 2] < 76)); wl = poly_sd(np.r_[WI[:5], [(WI[4, 0], 8), (118, 8), (118, WI[0, 1])]]); [sk.refine(lambda p: (p[:, 1] > 60) & (p[:, 0] > 50) & (p[:, 0] < 104) & (np.abs(wl(p[:, [0, 2]])) < d)) for d in (5, 4, 3.6)]; sk.refine(lambda p: (p[:, 0] < -205) & (p[:, 2] > 60) & (p[:, 2] < 92)); c.fold(9)
    # ---- glass
    w = spline(np.array([(177.6, -9., 0), (177.6, 0, 0), (177.2, 15, 0), (175.2, 39, 0), (169.4, 53, 0), (160., 63.6, 0), (150, 72., 0), (138, 79.6, 0)]), 22)[:, :2]; pil = T('x2', [(280, 957), (205, 880), (120, 787), (0, 655)])[:, :2]; print('   screen side', pil.round(1).tolist()); k = np.polyfit(np.r_[pil[:, 0], 52.4], np.r_[pil[:, 1], 63.2], 2); q = np.linspace(126, 52.4, 9); q = np.stack([q, np.polyval(k, q)], 1); y = np.linspace(q[-1, 1], -9, 12); hd = np.stack([52.4+1.2*(1-(y/63.)**2), y], 1)
    c.region('wind', fillet(np.r_[w, q[:-1], hd], [0]*21+[1.5]+[0]*8+[1.2]+[0]*11), 'top', lambda p: (p[:, 2] > 70) & (p[:, 0] > 20), band=2)
    q = np.r_[S('s1', [(772, 252), (900, 198), (1000, 162), (1100, 133), (1200, 108), (1300, 91), (1400, 83), (1500, 80)]), S('s2', [(150, 90), (276, 97), (383, 153), (300, 171), (150, 196), (0, 238)]), S('s1', [(1300, 266), (1100, 288), (1000, 292), (880, 285)])]; print('   side glass', q.round(1).tolist()); c.region('door', fillet(q, [.6]+[3]*8+[.6, .4]+[3]*7), 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 72), band=2); glassframe(c, 1.1, 4., 'door', 'gloss')
    # ---- front: one dark mask under the bonnet edge
    HE = [(1467, 1032), (1100, 1017), (900, 1004), (862, 992), (760, 952), (600, 867), (400, 747), (163, 620)]; q = F(HE+[(192, 935), (132, 1187), (165, 1220), (262, 1358), (400, 1362), (650, 1365), (700, 1345), (870, 1200), (960, 1204), (880, 1285), (750, 1400), (700, 1433)]); q[0, 0] = -9; print('   mask', q.round(1).tolist()); q = np.r_[q, [(q[-1, 0]-2, 3), (-9, 3)]]
    FA = c.region('face', fillet(q, [0, 3, 1, 1, 0, 0, 0, .3, .4, .4, .5, 1, 0, 1.5, 1.5, .5, .3, 0, 1.5, .5, 0, 0]), 'front', nose, refine=2)
    c.region('head', fillet(F([(192, 648), (400, 768), (600, 885), (735, 960), (722, 990), (390, 938), (245, 918)]), [.4, 0, 0, .5, .5, 1, 1]), 'front', nose, over=('face',), refine=2)
    GR = c.region('grl', fillet(F([(262, 1030), (430, 1030), (640, 1056), (650, 1130), (690, 1235), (560, 1340), (278, 1345), (240, 1290), (212, 1170)]), [1, 1, 1, 2, 2, 2, 1, 1, 2]), 'front', nose, over=('face',), refine=1)
    q = F([(1467, 1100), (1040, 1092), (985, 1195), (880, 1310), (830, 1352), (1467, 1356)]); q[[0, -1], 0] = -9; MO = c.region('mouth', fillet(q, [0, 1, 1, 1, 1, 0]), 'front', nose, over=('face',), refine=1)
    c.region('mark', fillet(S('s1', [(272, 470), (290, 461), (402, 457), (404, 478), (288, 482)]), .3), 'side', flank, refine=2)
    # ---- flanks
    c.region('scoop', fillet(S('s2', [(108, 322), (250, 278), (370, 240), (488, 207), (538, 214), (440, 236), (330, 268), (250, 298), (233, 314), (320, 400), (405, 485), (392, 508), (340, 529), (275, 520), (240, 498), (172, 412)]), [.5, 0, 0, .6, .4, 0, 0, 1, .8, 0, .6, 1, 3, 3, 2, 0]), 'side', flank, refine=1)
    q = np.r_[S('s1', [(850, 660), (1100, 658)]), S('s2', [(100, 637), (338, 635), (382, 605), (480, 592), (622, 582), (650, 640)])]; q = np.r_[q, [(q[-1, 0], 3), (q[0, 0], 3)]]; print('   sill', q.round(1).tolist()); c.region('sill', fillet(q, [0, 0, 0, 0, 1, 1, 0, 0, 0, 0]), 'side', lambda p: (p[:, 1] > 50) & (np.abs(p[:, 0]) < 112), refine=1)
    c.region('markr', fillet(S('s2', [(978, 295), (1002, 292), (1061, 348), (1056, 362), (1034, 356)]), .4), 'side', flank, refine=2)
    # ---- engine bay and the ducts in the valleys
    T1 = lambda px: T('t1', px)[:, :2]; q = T1([(697, 607), (862, 603), (972, 580), (962, 800), (950, 960), (932, 1050), (864, 1178), (700, 1164)]); q[[0, -1], 1] = -9; print('   engine bay', q.round(1).tolist()); EN = c.region('eng', fillet(q, [0, 1, .6, 0, 1, 1, .6, 0]), 'top', lambda p: (p[:, 0] < -45) & (p[:, 2] > 80), refine=1)
    q = T1([(1090, 815), (1128, 968), (1032, 1000)]); print('   valley duct', q.round(1).tolist()); c.region('vdu', fillet(q, .5), 'top', lambda p: (p[:, 0] < -70) & (p[:, 2] > 76), refine=2)
    # ---- tail
    q = R([(0, 396), (38, 393), (95, 372), (190, 313), (400, 313), (582, 391), (1050, 391), (1238, 326), (1284, 382), (1303, 520), (1230, 573), (1085, 489), (620, 488), (482, 571), (430, 577), (0, 579)]); q[[0, -1], 0] = -9; TB = c.region('tband', fillet(q, [0, 1, 1, 2, 2, 1.5, 1.5, .5, 1.5, 1.5, .5, 1.5, 1.5, 1.5, 1, 0]), 'rear', lambda p: (p[:, 0] < -150) & (p[:, 2] < np.maximum(B_.sheet['top'](p[:, 0], p[:, 1]), B_.sheet['gtop'](p[:, 0], p[:, 1])*(p[:, 1] < 40))-.35), refine=2)
    c.region('tail', fillet(R([(612, 404), (1053, 404), (1234, 340), (1274, 388), (1290, 516), (1228, 562), (1088, 478), (616, 478)]), [.5, 1, .5, 1, 1, .5, 1, .5]), 'rear', tail, over=('tband',), refine=1); PI = R([(125, 440), (196, 380), (430, 380), (510, 440), (430, 508), (196, 508)]); c.region('pipe', fillet(PI, .8), 'rear', tail, over=('tband',), refine=1)
    c.region('louv', fillet(R([(652, 566), (690, 520), (1060, 518), (1200, 561), (1050, 566)]), [.5, 1, 1, .5, .5]), 'rear', tail, refine=1)
    q = R([(0, 660), (38, 660), (290, 661), (480, 711), (640, 777), (1040, 806), (1300, 816), (1378, 862), (1418, 905)]); q[0, 0] = -9; print('   diffuser', q.round(1).tolist()); q = np.r_[q, [(106, q[-1, 1]-1), (106, 3), (-9, 3)]]; DI = c.region('diff', fillet(q, [0, 0, 2, 2, 2, 1, 1, .5, 0, 0, 0, 0]), 'rear', lambda p: (p[:, 0] < -166) & (p[:, 2] < np.where(p[:, 0] < -200, 70, 62)), refine=1)
    q = R([(0, 1000), (440, 1000), (440, 805), (482, 812), (675, 932), (672, 1062), (0, 1066)]); q[[0, -1], 0] = -9; GR2 = c.region('grid', fillet(q, [0, .3, .3, .5, .5, .5, 0]), 'rear', tail, over=('diff',), refine=1)
    c.region('refl', fillet(R([(706, 918), (1000, 917), (1000, 940), (706, 945)]), .2), 'rear', tail, over=('diff',), refine=2); c.region('low', np.r_[mid(R([(0, 1085), (640, 1085), (700, 1105), (980, 1120), (1230, 1060), (1330, 1060)]), 0, 0), [(106, 24), (106, 3), (-9, 3)]], 'rear', lambda p: p[:, 0] < -160, over=('diff', ''), refine=1)
    c.arches([(138.95, 34.3, 36.9), (-138.95, 36.9, 38.9)], rear=-14.)
    # ---- shut lines
    low = lambda p: (p[:, 1] > 50) & (p[:, 2] < 100); up = lambda p: (p[:, 2] > 60)
    c.gap(S('s1', [(912, 292), (880, 325), (840, 365), (806, 400)]), 'side', low); c.gap(S('s2', [(198, 199), (240, 238), (260, 268)]), 'side', low); c.gap(S('s2', [(205, 432), (170, 500), (140, 556), (110, 612), (85, 640)]), 'side', low, over=('',))
    c.gap(S('s2', [(538, 216), (640, 268), (730, 320)]), 'side', low); c.gap(S('s2', [(930, 270), (1040, 240), (1145, 218)]), 'side', lambda p: (p[:, 1] > 50) & (p[:, 0] < -120))
    c.gap(T('x2', [(370, 970), (385, 1010), (430, 1088), (530, 1160), (622, 1228)])[:, :2], 'top', lambda p: (p[:, 2] > 60) & (p[:, 0] > 110)); q = T1([(697, 521), (825, 520), (995, 484), (1037, 530)]); q[0, 1] = -9; c.gap(q, 'top', lambda p: (p[:, 2] > 96) & (p[:, 0] < -10)); q = T1([(697, 1290), (970, 1290), (1172, 1236)]); q[0, 1] = -9; c.gap(q, 'top', lambda p: (p[:, 2] > 78) & (p[:, 0] < -150))
    mirror_at(c, 'front', (220, 160, .506667), [(32, 370), (62, 342), (145, 312), (280, 306), (392, 306), (428, 332), (446, 366), (412, 440), (400, 452), (260, 440), (150, 437), (62, 398)], 78., 14., (86., 74.), split=[(410, 446), (62, 396)], top='paint', low='gloss', arm=(6., 2.2), arm_at=.2, rake=.08)
    PL = R([(0, 832), (430, 832), (430, 980), (0, 980)]); c.plate = (float(sk.cast(np.array([[-280., 0, np.mean(PL[:, 1])]]), DIR['rear'])[0, 0])-.8, 0, float(np.mean(PL[:, 1]))); details(c, T, F, R, dict(FA=FA, GR=GR, MO=MO, EN=EN, PI=PI, DI=DI, GR2=GR2)); return c
def details(c, T, F, R, g):
    o, sk = c.o, c.sk; X = np.array([1., 0, 0]); Z = np.array([0, 0, 1.])
    window(c, 'wind', 'top', rim='gloss'); window(c, 'door', 'side'); pillar(c)
    # mask, lamp and the Y of light
    D = np.array([-.86, -.36, -.36]); D /= np.linalg.norm(D); c.pocket('face', 'front', 1., lip=.35, rim='gloss', wall='black', floor=None); c.skin('face', 'gloss', -.9); c.pocket('head', D, 5., lip=.3, rim='gloss', wall='black', floor='smoke'); c.skin('head', 'lens', -1.)
    L = lambda px, f, w, d, **k: c.lines('front', PH('front', px, 'f1'), D, f, w, d, **k)
    for a, b, w0, w1 in (((196, 676), (236, 925), 1.1, 2.3), ((246, 939), (716, 1003), 2.1, .9), ((234, 947), (156, 1186), 2.2, .8)):
        P = np.linspace(T('f1', [a])[0], T('f1', [b])[0], 16); q = np.linspace(np.array(a, float), np.array(b, float), 16); P = T('f1', q); n = sk.normal(P); w = np.linspace(w0, w1, 16)[:, None]; t = np.gradient(P, axis=0); s = np.cross(t, n); s /= np.linalg.norm(s, axis=1)[:, None]
        for k, f, e in ((1.7, 'silver', -.55), (1., 'white', -.2)): o.strip(f, [P-s*w*k/2+n*(e-.3), P-s*w*k/2+n*e, P+s*w*k/2+n*e, P+s*w*k/2+n*(e-.3)], [-s, n-s*.3, n+s*.3, s])
    P = T('f1', [(362, 748)])[0]; u = np.cross(D, Z); u /= np.linalg.norm(u); v = np.cross(u, D); h = np.radians(np.arange(0, 361, 60)); H = np.outer(np.cos(h), u)*.95+np.outer(np.sin(h), v)*.8
    o.strip('silver', [P+D*2.2+H*3.1, P+D*3.+H*2.6, P+D*4.6+H*2.3], [-D+H*.4, -H, -H]); o.strip('white', [P+D*3.4+H*2.5, np.tile(P+D*3.4, (7, 1))], [np.tile(-D, (7, 1))]*2); c.proj = [(*(P+D*3.), 3.)]
    L([(440, 806), (560, 872), (690, 938)], 'satin', 3.2, 3.4); L([(262, 860), (420, 890), (700, 965)], 'black', 2.4, 2.6)
    a = g['GR']; c.pocket('grl', np.array([-1., 0, 0]), 11., lip=.5, rim='satin', wall='satin', floor='inlet'); c.pocket('mouth', 'front', 8., lip=.4, rim='gloss', wall='black', floor='inlet')
    p = T('f1', [(822, 1137)])[0]; o.tube('black', np.array([p+X*.4, p-X*3]), 2.4, 22); o.tube('lens', np.array([p+X*.5, p-X*.5]), 1.7, 20)
    y = np.linspace(0, 43, 26)
    for z, k in ((15.2, 1.4), (12.6, 3.2)): P = sk.cast(np.stack([np.full(26, 290.), y, np.full(26, z)], 1), DIR['front']); P[np.isnan(P[:, 0])] = P[~np.isnan(P[:, 0])][-1]; loft(o, 'gloss', [np.array([p+[-4, 0, .4], p+[k, 0, .3], p+[k+.3, 0, 0], p+[k, 0, -.3], p+[-4, 0, -.5]]) for p in P])
    for px in ((980, 1062),): sensor(c, T('f1', [px])[0], 1.05)
    c.pocket('mark', 'side', .4, lip=.2, rim='gloss', floor=None); c.skin('mark', 'smoke', -.15); c.pocket('markr', 'side', .4, lip=.2, rim='gloss', floor=None); c.skin('markr', 'smoke', -.15)
    # flank intake: the haunch overhangs a deep dark channel
    c.pocket('scoop', np.array([-.62, -.78, 0]), 9., lip=.35, rim='gloss', wall='gloss', floor='inlet'); q = T('s2', [(120, 330), (225, 318)]); o.ribbon('gloss', spline(q, 8)-[0, 3., 0], (.5, .86, 0), 2.2, .2)
    c.skin('sill', 'satin'); q = sk.cast(np.stack([np.linspace(-99, 100, 60), np.full(60, 130.), np.full(60, 15.2)], 1), DIR['side']); q = q[~np.isnan(q).any(1)]; loft(o, 'gloss', [np.array([p+[0, -2., .5], p+[0, 1.2, .1], p+[0, 1.2, -.5], p+[0, -2., -.9]]) for p in q])
    for s in (1, -1): word(c, 'REVUELTO', (-89., 20.2), 'side', 1.7, 2.1, finish='steel', r=.13, side=s, slant=.3)
    # engine bay: V12 cover in the middle, louvred carbon shelves on both sides
    a = g['EN']; c.pocket('eng', 'top', 11., lip=.5, rim='gloss', wall='black', floor='black'); top = lambda x: float(B_.sheet['gtop'](np.array([x]), np.array([0.]))[0]); xs = np.array([-70, -72, -80, -100, -114, -122, -124.]); W = np.array([13, 15, 17.5, 18, 17, 11, 9.]); S = []
    for x, wd in zip(xs, W): z = top(x)-3.4-(2. if x in (-70., -124.) else 0); S.append(np.array([(x, -wd, z-7), (x, -wd, z-1.6), (x, -wd*.86, z-.2), (x, -wd*.3, z), (x, -wd*.22, z-1.2), (x, wd*.22, z-1.2), (x, wd*.3, z), (x, wd*.86, z-.2), (x, wd, z-1.6), (x, wd, z-7)]))
    loft(o, 'satin*', S)
    for s in (1, -1):
        for k in (0, 1, 2):
            for x0, x1 in ((-74, -82), (-107, -118)): p = np.array([[x, s*(7+k*1.5), top(x)-3.] for x in np.linspace(x0, x1, 5)]); o.tube('steel*', p, .22, 6)
    for x0, x1 in ((-128, -134), (-138, -144), (-148, -154), (-158, -164)): z = top((x0+x1)/2)-4.; loft(o, 'gloss*', [np.array([(x0, y, z+.8), (x1, y, z-1.6), (x1, y, z-2.4), (x0, y, z)]) for y in (-11, 11)])
    e = curve([(x+2, max(q[1] for q in a if x <= q[0] < x+4)) for x in range(-184, -58, 4) if any(x <= q[0] < x+4 for q in a)])   # outer edge of the bay along the car
    for x in (-66, -80, -94, -110, -127):
        y1 = float(e(x-4))-1.5; y0 = y1-14; z = top(x)-2.4; loft(o, 'gloss', [np.array([(x+5, y, z+.6), (x-4, y+(1.5 if y > (y0+y1)/2 else 0), z-2.8), (x-4.4, y, z-3.6), (x+4.6, y, z-.2)]) for y in np.linspace(y0, y1, 5)])
    x = np.linspace(-62, -160, 24); o.tube('gloss', np.stack([x, np.array([float(e(v)) for v in x])*0+np.interp(x, [-160, -125, -62], [17, 22, 24]), np.array([top(v) for v in x])-3.4], 1), 1.5, 10)
    c.pocket('vdu', np.array([.8, 0, -.6]), 7., lip=.3, rim='gap', wall='black', floor='inlet')
    # tail: dark band, two six-sided exhausts, red Y
    c.pocket('tband', 'rear', 2.2, lip=.4, rim='gloss', wall='black', floor=None); c.skin('tband', 'gloss', -1.8); D2 = np.array([.97, -.24, 0]); c.pocket('tail', 'rear', 4., lip=.25, rim='gloss', wall='black', floor='black'); c.skin('tail', 'redlens', -2.)
    Q = lambda px, f, w, d, **k: c.lines('rear', PH('rear', px, 'r2'), D2, f, w, d, **k)
    Q([(630, 441), (860, 441), (1072, 441)], 'stop', 1.5, 2.4, n=20, ridge=.35)
    for a, b in (((1066, 441), (1238, 382)), ((1066, 446), (1252, 520))):   # the arms of the Y follow the skin round the corner
        P = T('r2', np.linspace(a, b, 16)); n = sk.normal(P); t = np.gradient(P, axis=0); t = np.cross(t, n); t /= np.linalg.norm(t, axis=1)[:, None]; n = n*np.interp(np.arange(16), [0, 5], [.9, .7])[:, None]; o.strip('stop', [P-t*.75-n*2.4, P-t*.75-n*1.7, P+t*.75-n*1.7, P+t*.75-n*2.4], [-t, n-t*.3, n+t*.3, t])
    Q([(672, 466), (1030, 466)], 'red', .8, 2.8, n=16)
    C = g['PI'].mean(0); q = g['PI']; cx = float(sk.cast(np.array([[-280., C[0], C[1]]]), DIR['rear'])[0, 0]); K = fillet(q, 1.2, 4); K = np.r_[K, K[:1]]; ring = lambda s, x: np.c_[np.full(len(K), x), C+(K-C)*s]; n = np.c_[np.zeros(len(K)), K-C]; n /= np.linalg.norm(n, axis=1)[:, None]
    c.pocket('pipe', X, 3., lip=.2, rim='black', wall='black', floor='black'); o.strip('satin', [ring(1.0, cx+5), ring(1.0, cx-1.), ring(.985, cx-1.6)], [n, n, n-X]); o.strip('steel', [ring(.985, cx-1.6), ring(.93, cx-1.7), ring(.90, cx-1.2)], [-X+n*.2, -X-n*.3, -n-X*.4]); o.strip('black', [ring(.90, cx-1.2), ring(.86, cx+9)], [-n, -n]); o.strip('inlet', [ring(.86, cx+9), ring(.01, cx+9)], [np.tile(-X, (len(K), 1))]*2)
    c.pocket('louv', np.array([1., 0, .2]), 5., lip=.6, rim='paint', wall='black', floor='inlet')
    c.skin('diff', 'satin'); a = g['GR2']; c.pocket('grid', 'rear', 4., lip=.3, rim='satin', wall='black', floor='inlet'); pattern(sk, o, a, 'rear', hexflat((0, a[:, 0].max(), a[:, 1].min(), a[:, 1].max()), 1.5, .6), 1., .34, 'satin', ridge=.15, margin=.1); c.pocket('refl', X, .5, lip=.15, rim='black', floor='red'); c.pocket('low', X, 6., lip=.4, rim='satin', wall='black', floor='inlet')
    for tp, bt, x0 in (((690, 845), (677, 1238), 5.), ((1008, 835), (988, 1198), 5.)):   # upright blades of the diffuser
        q = on('r2', [tp, bt], 0, -231.); (y0, z0), (y1, z1) = q[0, 1:], q[1, 1:]; zz = np.linspace(z0, z1, 7); P = sk.cast(np.stack([np.full(7, -280.), np.interp(zz, [z1, z0], [y1, y0]), np.maximum(zz, 27)], 1), DIR['rear']); xs = np.minimum.accumulate(P[:, 0][::-1])[::-1]; back = np.array([1., 4.5, 5.5, 5., 3.5, 1.5, -2.])
        loft(o, 'satin', [np.array([(x+16, yy-.35, z), (x-b, yy-.35, z), (x-b-.4, yy, z), (x-b, yy+.35, z), (x+16, yy+.35, z)]) for x, yy, z, b in zip(P[:, 0], P[:, 1], zz, back)])
    for a_, b_ in (((676, 688), (696, 798)), ((992, 688), (1004, 800))): P = T('r2', [a_, b_]); loft(o, 'satin', [np.array([P[0]+[2, s, 0], P[0]+[-.6, s, 0], P[1]+[-6., s, .4], P[1]+[4, s, 0]]) for s in (-.3, .3)])
    for px in ((560, 850), (1240, 850)): sensor(c, T('r2', [px])[0], 1.05)
    y = np.linspace(0, 29, 14); P = sk.cast(np.stack([np.full(14, -280.), y, np.full(14, float(R([(100, 1078)])[0, 1]))], 1), DIR['rear']); o.ribbon('steel', P+[-.4, 0, 0], np.tile(-X, (14, 1)), .4, .2)
    fl = T('s2', [(280, 225), (300, 200), (392, 172), (412, 185), (395, 208), (316, 243), (300, 240)]); seam(c, fl, side=1, w=.28)
    p = T('f2', [(48, 932)])[0]; badge(c, (0, sk.cast(np.array([[290., 0, p[2]]]), DIR['front'])[0, 2]), 'front', 6.9, 1.12); p = T('px', [(961, 549.6)]) if 'p' in VIEWS else None; z = float(c.trace('rear', PH('rear', [(961, 549.6)], 'px'))[0, 2]); badge(c, (0, z), 'rear', 21.8, .17)
    for y0, y1, x0, x1 in ((-14, 46, 170, 158), (-52, 4, 158, 171)): q = sk.cast(np.stack([np.linspace(x0, x1, 18), np.linspace(y0, y1, 18), np.full(18, 170.)], 1), DIR['top']); o.tube('black*', q+[0, 0, .6], .42, 6); a = sk.cast(np.array([[x0+5., y0, 170.]]), DIR['top'])[0]; o.tube('black*', np.array([a, a+[-1, 2, 1.4], q[5]+[0, 0, 1.6], q[9]+[0, 0, 1.]]), .6, 8)
    liner(c, -58, 125, 82); close(c, floor)
field = B_
