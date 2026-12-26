"""1970 Dodge Charger R/T as built for the 2001 film: fitted volume (fit_charger70.py), openings traced on the photographs of a stock car, black grille and a blower through the bonnet."""
from kit import *; import blower, body, fit_charger70 as F_; from picks_charger70 import CROP, VIEWS
B_ = F_.make(body.load('tools/road_sculpt/fit_charger70.json')); BOX = F_.BOX; floor = F_.floor; ease = body.ease
PH = body.Photos('charger70', CROP); CAM = PH.cam
on = lambda k, px, axis, val: plane(CAM[VIEWS[k[0]]], PH(VIEWS[k[0]], px, k), axis, val)
def mid(q, a=0, b=-1): q = np.array(q, float); q[[a, b], 0] = -9; return q
# the flank is folded along one line from lamp to lamp, just above the wheel openings
_zk = curve([(-270, 77), (-150, 76.4), (-50, 74.4), (80, 73.2), (240, 69)]); B_.add('side', lambda x, z: .9*np.exp(-np.abs(z-_zk(x))/5)*ease((x+268)/30)*ease((236-x)/30))
# the fit rounds both bumpers into the skin: give them their own edges and depth back, read from the side photo
def _step(view, z, x):
    zz = np.arange(24., 100, .25); d = np.interp(zz, z, x)-B_.sheet[view](0*zz, zz); return lambda u, v: np.interp(v, zz, d, left=0, right=0)*(1-ease((np.abs(u)-84)/9))*ease((v-27)/5)*ease((95-v)/5)
B_.add('front', _step('front', (28, 32, 36, 40, 44, 47.4, 48.3, 50, 54, 60, 68, 74, 78, 80, 81, 84, 88, 92, 100), (223.9, 228, 231, 233, 234.4, 235.4, 246.8, 250, 251.8, 252.1, 252.1, 251.6, 250.2, 248, 245, 241, 236, 231, 222)))
B_.add('rear', _step('rear', (28, 36, 44, 50, 55.6, 56.5, 58, 60, 64, 68, 70, 71.2, 72, 76, 89, 90.2, 93, 100), (-236.5, -248, -262, -267.5, -270, -275, -277.4, -278, -278.3, -278, -277, -275, -271.4, -271.2, -271.6, -273, -273, -270)))
# dummy vent in the door: flush at its front edge, proud and open at the back
VE = [(55.8, 45.2), (55.8, 87.1), (76.6, 85.4), (78, 82), (78, 51.4), (75.8, 47.6)]; _v = poly_sd(VE)
def vent(x, z): X, Z = np.broadcast_arrays(x, z); return (3.*np.clip((78-X)/21, 0, 1)*ease(-_v(np.stack([X.ravel(), Z.ravel()], 1))/.9).reshape(X.shape))
B_.add('side', vent)
FA, RA = [(104.6, 20), (104.6, 26), (107.5, 34.9), (112.4, 46.3), (118.8, 56), (128.6, 62.5), (141.5, 65.4), (152.8, 65.7), (165.8, 64.2), (175.5, 60), (182, 52.7), (185.3, 42.9), (187.4, 31.2), (187.4, 20)], [(-191.5, 24), (-190.7, 39.4), (-185.8, 50), (-177.5, 60.6), (-169.3, 66.2), (-159.5, 68.6), (-146.4, 69.2), (-131.7, 68.2), (-123.6, 65.2), (-115.5, 58.4), (-110.7, 46.6), (-108.3, 35.2), (-105.5, 27), (-105.5, 20)]
def arch(c, name, poly, hub, r=37.):
    p = np.array(poly, float); q = np.r_[p[:1], spline(p[1:-1], 70), p[-1:]]; f = poly_sd(q); c.region(name, q, 'side', lambda P: P[:, 1] > 55, over=('', *c.lab), refine=1)
    c.pocket(name, 'side', 30., lip=.9, rim='steel', wall='black', floor=None, near=lambda P: (np.abs(f(P[:, [0, 2]])) < 1.) | (P[:, 1] < 58)); c.drop(name)
    a = np.radians(np.linspace(-14, 194, 60)); s = np.stack([np.cos(a), 0*a, np.sin(a)], 1); at = lambda y, k: np.array([hub[0], y, hub[1]])+s*k; c.o.strip('black', [at(80., r), at(40., r)], [-s, -s]); c.o.strip('black', [at(40., r), at(40., .1)], [np.tile([0, 1., 0], (60, 1))]*2)
def build(cams, h=3.1):
    c = Car('charger70', B_, BOX, cams, h); o, sk = c.o, c.sk; T = lambda k, px: c.trace(VIEWS[k[0]], PH(VIEWS[k[0]], px, k)); F = lambda px: T('f1', px)[:, 1:]; R = lambda px: T('r2', px)[:, 1:]; S = lambda k, px: T(k, px)[:, [0, 2]]
    nose = lambda p: p[:, 0] > 205; tail = lambda p: p[:, 0] < -225; flank = lambda p: p[:, 1] > 50
    sk.refine(lambda p: flank(p) & (np.abs(p[:, 2]-_zk(p[:, 0])) < 4)); sk.refine(lambda p: flank(p) & (p[:, 0] > 50) & (p[:, 0] < 82) & (p[:, 2] > 42) & (p[:, 2] < 90)); sk.refine(lambda p: flank(p) & (np.abs(_v(p[:, [0, 2]])) < 2.)); sk.refine(lambda p: (np.abs(p[:, 1]-55) < 7) & (p[:, 0] < -100) & (p[:, 2] > 101)); c.fold(9)
    # ---- glass
    x = np.arange(40., 110., .25); w = np.array([(x[int(np.abs(B_.sheet['gtop'](x, 0*x+max(y, 0))-B_.sheet['top'](x, 0*x+max(y, 0))).argmin())]-1.2, y) for y in np.linspace(-9, 60, 9)]); pil = T('f1', [(345, 565), (400, 450), (470, 310), (552, 150)])[:, :2]; hd = T('f1', [(560, 134), (700, 119), (900, 103), (1200, 93), (1450, 89)])[:, :2]
    print('   screen', w[[0, -1]].round(1).tolist(), pil.round(1).tolist(), hd.round(1).tolist()); hd = even(hd[::-1], 12)[::-1]; w = even(w[1:], 14); k = np.polyfit(pil[:, 0], pil[:, 1], 1); q = np.linspace(w[-1, 0]-3., hd[0, 0]+1.5, 8); q = np.stack([q, np.polyval(k, q)], 1); c.region('wind', fillet(np.r_[w[:-1], q, hd], [0]*13+[2]+[0]*6+[1.5, 1.5]+[0]*11), 'top', lambda p: (p[:, 2] > 92) & (p[:, 0] > 10), band=2)
    q = np.r_[S('s1', [(668, 341), (720, 302), (850, 239), (1000, 188), (1035, 184), (1200, 185), (1460, 186)]), S('s2', [(62, 190), (165, 288), (268, 384), (120, 384), (0, 386)]), S('s1', [(1200, 385), (1024, 380), (850, 361)])]; print('   side glass', q.round(1).tolist()); c.region('door', fillet(q, [2.5, 1, 1, 1, 1, 0, 1, 2.5, 0, 1, 0, 0, 0, 1, 1]), 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 90), band=2); glassframe(c, 1.5, 3., 'wind', 'steel')
    q = T('r2', [(50, 160), (500, 170), (690, 186), (765, 212), (815, 265), (868, 480), (864, 545), (842, 568), (50, 570)])[:, :2]; q[:, 1] = np.minimum(q[:, 1], 52.5); q[[0, -1], 1] = -9; print('   back window', q.round(1).tolist()); c.region('rglass', fillet(q, [0, 1, 2, 2, 2, 1, 1.5, 1, 0]), 'top', lambda p: (p[:, 0] < -80) & (p[:, 2] > 100), band=2)
    # ---- nose: one chrome loop round the grille, valance below
    c.region('bump', [(240.8, 96), (275, 96), (275, 47.7), (239.4, 47.7)], 'side', lambda p: p[:, 0] > 234, refine=1)
    G = F([(1467, 858), (700, 867), (300, 884), (150, 902), (102, 940), (86, 1010), (102, 1125), (160, 1196), (300, 1222), (1467, 1238)]); G = mid(G); print('   grille', G.round(1).tolist()); c.region('grl', fillet(G, [0, 0, 1, 2, 2, 2, 2, 2, 1, 0]), 'front', nose, over=('bump',), refine=1)
    V = np.array([(-9, 47.2), (56, 47.2), (54.6, 44.8), (50, 40.7), (41, 39.4), (18, 38.8), (-9, 38.8)]); c.region('slot', fillet(V, [0, 0, 1, 2, 2, 1, 0]), 'front', nose, over=('', 'bump'), refine=1)
    c.region('mark', fillet([(189.3, 51.4), (205.5, 51.7), (205.8, 46.6), (191.4, 46.2)], .6), 'side', flank, refine=2)
    # ---- tail: black panel inside one chrome ring, bumper wrapping round the corners
    c.region('rbump', np.array([(-290, 71.7), (-256.5, 71.7), (-255.5, 56.1), (-290, 56.1)]), 'side', lambda p: p[:, 0] < -250, refine=1)
    LR = mid(R([(50, 868), (500, 868), (1310, 880), (1368, 905), (1388, 960), (1375, 1062), (1340, 1080), (1290, 1083), (650, 1080), (590, 1064), (520, 1042), (50, 1040)])); print('   tail ring', LR.round(1).tolist()); LR = fillet(LR, [0, 0, 1, 1.5, 1.5, 1.5, 1.5, 1, 2, 1, 2, 0]); c.region('ring', LR, 'rear', tail, refine=2)
    LL = R([(262, 935), (320, 907), (900, 910), (1300, 916), (1330, 950), (1338, 1040), (1300, 1050), (650, 1050), (560, 1020), (270, 1018), (250, 980)]); c.region('tail', fillet(LL, [1.5, 2, 0, 1, 1, 1, 1, 2, 2, 1, 1]), 'rear', tail, over=('ring',), refine=1)
    q = T('l2', [(1345, 552), (1386, 551), (1381, 583), (1340, 582)])[:, [0, 2]]; c.region('markr', fillet(q, .5), 'side', flank, refine=2)
    # ---- hole for the blower
    c.region('hole', fillet([(111, -9), (111, 18), (186, 18), (186, -9)], [0, 3, 3, 0]), 'top', lambda p: p[:, 2] > 80, refine=1)
    arch(c, 'archF', FA, (148.6, 33.7)); arch(c, 'archR', RA, (-148.6, 33.7))
    # ---- shut lines
    low = lambda p: (p[:, 1] > 50) & (p[:, 2] < 103); c.gap(S('s2', [(408, 412), (424, 480), (428, 560), (420, 660), (400, 776)]), 'side', low); c.gap(np.r_[S('s2', [(400, 776), (0, 772)]), S('s1', [(1400, 770), (1005, 763), (997, 640), (997, 500), (1003, 425), (1022, 387)])], 'side', low); c.gap(S('s2', [(400, 776), (392, 828)]), 'side', low)
    c.gap([(241, 64.4), (200, 65.4), (150, 66.8), (110, 67.6), (94, 66), (89, 60), (90.5, 30), (92, -9)], 'top', lambda p: p[:, 2] > 76); c.gap(S('s2', [(1195, 795), (1195, 720), (1215, 710), (1398, 686)]), 'side', low)
    q = T('r2', [(1048, 632), (1168, 714)])[:, :2]; print('   lid', q.round(1).tolist()); c.gap(np.r_[[(-170, 60)], q, [(-271, 67.4)]], 'top', lambda p: (p[:, 2] > 88) & (p[:, 0] < -165)); c.gap(R([(1208, 722), (1200, 795), (900, 786), (50, 776)])*[1, 1]-[0, 0], 'rear', tail)
    mirror_at(c, 'front', (380, 300, .4), [(172+82*np.cos(a), 548+82*np.sin(a)) for a in np.linspace(0, 2*np.pi, 20, endpoint=False)], 24., 9., (22., 95.), top='steel', low='steel', arm=(1.6, .9), arm_at=.45, rake=.1)
    PL = R([(50, 1185), (325, 1180), (325, 1450), (50, 1450)]); c.plate = (float(sk.cast(np.array([[-300., 0, np.mean(PL[:, 1])]]), DIR['rear'])[0, 0])-1.2, 0, float(np.mean(PL[:, 1]))); details(c, T, F, R, dict(G=G, LR=LR, LL=LL)); return c
def details(c, T, F, R, g):
    o, sk = c.o, c.sk; X = np.array([1., 0, 0]); Z = np.array([0, 0, 1.]); t = np.linspace(0, 2*np.pi, 37)
    window(c, 'wind', 'top', rim='steel', lip=.8); window(c, 'door', 'side', rim='steel'); pillar(c, finish='black'); c.pocket('rglass', 'top', .6, lip=1., rim='steel', floor=None); c.skin('rglass', 'glass', -.4)
    for k, px in (('s1', [(1028, 205), (1050, 300), (1056, 380)]), ('s2', [(52, 200), (75, 290), (92, 380)])): q = T(k, px); n = sk.normal(q); o.tube('steel', spline(q+n*.05, 14), .55, 8)
    # chrome loop, black grille in two framed rows with upright bars, round lamps behind it unseen
    c.skin('bump', 'steel'); c.pocket('grl', 'front', 9., lip=.8, rim='steel', wall='satin', floor='black')
    x = 246.; bow = lambda y: np.interp(np.abs(y), [0, 30, 60, 72, 80, 86], [247.2, 246.8, 245.6, 244.2, 242.2, 240.])
    for top_, low_ in (((958, 926, 908), (1036, 1026, 1022)), ((1056, 1047, 1042), (1160, 1168, 1171))):   # photo heights of the frame at three places across the car
        up, dn = (curve([tuple(v) for v in on('f1', list(zip((182, 795, 1467), h_)), 0, x)[:, 1:]]) for h_ in (top_, low_))
        ye = float(on('f1', [(182, 1000)], 0, x)[0, 1]); y = np.linspace(-1, ye-2, 40); L = np.r_[np.c_[y, up(y)-.2], [(ye-.5, up(ye)-1.), (ye, up(ye)-2.4), (ye, dn(ye)+2.4), (ye-.5, dn(ye)+1.)], np.c_[y, dn(y)+.2][::-1]]; o.tube('satin', np.c_[bow(L[:, 0]), L], .5, 8)
        for y in np.arange(1., ye-1, 1.95): o.tube('satin', np.array([(bow(y)-1.2, y, float(up(y))), (bow(y)-1.2, y, float(dn(y)))]), .26, 5)
        z = (up(np.array([0., ye]))+dn(np.array([0., ye])))/2; o.tube('satin', np.array([(bow(v)-1.4, v, np.interp(v, [0, ye], z)) for v in np.linspace(-1, ye, 14)]), .22, 5)
    c.pocket('slot', 'front', 7., lip=.5, rim='paint', wall='black', floor='inlet')
    p = T('f1', [(375, 1465)])[0]; p[0] = np.nanmax(sk.cast(p*[0, 1, 1]+np.array([[290., a, b] for a in (-4.5, 0) for b in (-4.5, 4.5)]), DIR['front'])[:, 0])-.4; C = np.array([p[0], p[1], p[2]]); D = np.array([1., .12, 0]); D /= np.linalg.norm(D); d = np.stack([-.12*np.cos(t), np.cos(t), np.sin(t)], 1); r = lambda k, e: C+d*k+D*e; n = np.tile(D, (37, 1)); o.strip('steel', [r(6.1, -4), r(6.1, .9), r(5.4, 1.3), r(5., .6)], [d, d+D, n, -d+D]); o.strip('amber', [r(5., .6), r(3.6, 1.5), r(1.6, 1.9), r(.05, 1.9)], [d*.5+D, d*.35+D, n, n])
    for nme, f in (('mark', 'amber'), ('markr', 'red')): c.pocket(nme, 'side', .35, lip=.65, rim='steel', floor=None); c.skin(nme, f, -.2)
    # tail
    c.skin('rbump', 'steel'); c.pocket('ring', 'rear', 3.2, lip=.4, rim='black', wall='black', floor=None); c.skin('ring', 'satin', -3.); q = g['LR']; q = q[np.r_[True, np.linalg.norm(np.diff(q, axis=0), axis=1) > .01]]; l = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q, axis=0), axis=1))]; q = np.stack([np.interp(np.arange(0, l[-1], 1.2), l, q[:, k]) for k in (0, 1)], 1); q = q[q[:, 0] > -2]; q[:, 0] = np.maximum(q[:, 0], -.5); P = sk.cast(np.c_[np.full(len(q), -300.), np.abs(q[:, :1]), q[:, 1:]], DIR['rear']); k = ~np.isnan(P).any(1); P = P[k]; P[:, 0] = np.minimum(P[:, 0], -271.5+np.interp(P[:, 1], [68, 82], [0, 4])); P[:, 0] = __import__('scipy.ndimage').ndimage.gaussian_filter1d(P[:, 0], 1.5, mode='nearest'); o.tube('steel', P+[-.4, 0, 0], .9, 8)
    c.pocket('tail', np.array([1., 0, 0]), 5.4, lip=.3, rim='black', wall='black', floor='red'); c.skin('tail', 'redlens', -3.4)
    a = np.array([(300, 975), (620, 975), (700, 990), (1300, 990)]); c.lines('rear', PH('rear', a, 'r2'), X, 'stop', 1.4, 4.4, n=40, ridge=.3); c.lines('rear', PH('rear', a+[0, 34], 'r2'), X, 'tail', 2.6, 4.7, n=40)
    z = np.linspace(69.5, 47, 9); B = sk.cast(np.stack([np.full(9, -300.), np.full(9, 30.4), z], 1), DIR['rear']); B[:, 0] = np.minimum(B[:, 0], np.interp(z, [47, 57, 70], [-266, -278, -278])); o.tube('steel', np.r_[B[:1]+[3, 0, .6], B+[-1.2, 0, 0], B[-1:]+[6, 0, -.8]], 1.15, 10, up=(0, 1, 0))
    p = T('r2', [(675, 1452)])[0]; p[0] = sk.cast(p*[0, 1, 1]+np.array([[-300., a, b] for a in (-3.5, 0, 3.5) for b in (-3.5, 3.5)]), DIR['rear'])[:, 0].min(); r = lambda k, e: p+np.stack([0*t, np.cos(t), np.sin(t)], 1)*k-X*e; d = np.stack([0*t, np.cos(t), np.sin(t)], 1); o.strip('steel', [r(4.7, -3), r(4.7, .9), r(3.6, 1.1), r(3.2, .5)], [d, d-X, np.tile(-X, (37, 1)), -d-X]); o.strip('silver', [r(3.3, .2), r(2., -1.2), r(.05, -1.8)], [-d*.6-X, -d*.4-X, np.tile(-X, (37, 1))]); o.strip('lens', [r(3.2, .5), r(1.6, .9), r(.05, 1.)], [d*.3-X, d*.2-X, np.tile(-X, (37, 1))])
    w, hh = 5.2, 2.5;   # flat rectangular tail pipes under the valance
    K = np.array([(-w, -hh), (w, -hh), (w, hh), (-w, hh)]); e = lambda x, k: np.c_[np.full(4, x), 49.5+K[:, 0]*k, 39.4+K[:, 1]*k]; loft(o, 'steel', [e(-232, 1), e(-260, 1.)]); q = np.r_[e(-260.1, .86), e(-260.1, .86)[:1]]; o.strip('inlet', [q, np.tile(q[:4].mean(0), (5, 1))], [np.tile(-X, (5, 1))]*2)
    # flanks
    handle(c, -46., -27.5, 85.2, out=2.4, h=.9, finish='steel'); disc(c, (-44.1, 79.8), 'side', 1.2, 1, 'steel'); disc(c, (-44.1, 79.8), 'side', 1.2, -1, 'steel')
    disc(c, (-239., -68.), 'top', 5.4, 1, 'steel', rise=1.2)   # quick-fill cap on the left rear wing
    q = sk.cast(np.stack([np.full(9, 55.), np.full(9, 130.), np.linspace(47, 86, 9)], 1), DIR['side']); o.ribbon('inlet', q+[.45, 1.0, 0], (-1., 0, 0), 2.2, .0)
    # bonnet: hole, blower, two flat pins, wipers
    c.pocket('hole', 'top', 14., lip=.5, rim='black', wall='black', floor='black'); q = sk.cast(np.array([[140., 22., 200.]]), DIR['top'])[0]; print('   bonnet beside the blower', q.round(1)); blower.build(o, q[2])
    P, u, v, n = frame(sk, (228., 40.), 'top', 1); o.tube('steel', np.array([P-n*.3, P+n*1.4]), .45, 10); o.tube('steel', np.array([P+n*.02, P+n*.25]), 1.7, 20)
    for y0, y1, x0, x1 in ((-18, -60, 80, 73), (22, -14, 80, 80.5)): q = sk.cast(np.stack([np.linspace(x0, x1, 18)-3.5, np.linspace(y0, y1, 18), np.full(18, 170.)], 1), DIR['top']); o.tube('steel*', q+[0, 0, .6], .4, 6); a = sk.cast(np.array([[x0+5., y0, 170.]]), DIR['top'])[0]; o.tube('steel*', np.array([a, a+[-1, 0, 1.6], q[5]+[0, 0, 1.7], q[9]+[0, 0, 1.1]]), .6, 8)
    badge(c, (65.4, 68.2), 'side', 15.5, .42); badge(c, (-128.6, 108.6), 'side', 19., .19); badge(c, (0, float(T('r2', [(150, 975)])[0, 2])), 'rear', 30., .2)
    c.proj = [(238., 72., 64.5, 3.), (238., 58., 64.5, 3.)]   # head lamps behind the closed grille doors
    liner(c, -100, 60, 104); close(c, floor)
field = B_
