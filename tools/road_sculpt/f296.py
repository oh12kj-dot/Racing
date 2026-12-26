"""Ferrari 296 GTB: fitted volume (fit_f296.py) with every opening traced on the photographs."""
from kit import *; import body, copy, fit_f296 as F_; from picks_f296 import CROP
B_ = F_.make(body.load('tools/road_sculpt/fit_f296.json')); BOX = F_.BOX; floor = F_.floor; ease = body.ease
PH = body.Photos('f296', CROP); CAM = PH.cam
VW = {'a1': 'front', 'a2': 'front', 'a3': 'rear', 'a4': 'rear', 'a5': 'side', 'a6': 'side', 'a7': 'oblique', 'a8': 'oblique', 'a9': 'side', 'a10': 'rearq'}
on = lambda crop, px, axis, val: plane(CAM[VW.get(crop, crop)], PH(VW.get(crop, crop), px, crop), axis, val)
# shoulder hollow of the door, deepening into the intake that the rear wing covers from behind
lip = on('a6', [(100, 440), (115, 420), (165, 372), (210, 320), (258, 257), (290, 225)], 1, -88.)[:, [0, 2]]; print('   intake lip', lip.round(1).tolist())
_s = copy.copy(B_.sheet['side'])
def hollow(x, z):
    xl = np.interp(z, lip[:, 1], lip[:, 0]); want = 93.-.98*np.maximum(z-71.5, 0)-10.*np.exp(-np.maximum(x-xl, 0)/13.)*ease((z-72)/4); cur = _s(x, z)
    return np.minimum(0, want-cur)*ease((x-xl)/2.2)*ease((52-x)/60)*ease((z-71)/3)*ease((103-z)/8)
B_.add('side', hollow)
# tail: the mesh band lies in a trough above the sweeping edge of the bumper
edge = on('a3', [(37, 520), (350, 515), (600, 500), (900, 470), (1100, 445), (1200, 425), (1265, 395), (1320, 350), (1352, 300)], 0, -203.)[:, 1:]; edge[0, 0] = 0; print('   tail edge', edge.round(1).tolist())
_e = curve([tuple(q) for q in edge])
B_.add('rear', lambda y, z: 4.6*ease((z-_e(np.minimum(np.abs(y), edge[-1, 0])))/1.5)*ease((_e(np.minimum(np.abs(y), edge[-1, 0]))+21-z)/19)*ease((edge[-1, 0]-np.abs(y))/9))
_tr = np.r_[[(-9, edge[0, 1])], edge, [(edge[-1, 0], 74), (-9, 74)]]; B_.__dict__.setdefault('steps', []).append((poly_sd(_tr), 'rear', 1.5))
# painted lower lip under the mouth
LI = on('a1', [(100, 648), (200, 655), (310, 727), (600, 768), (900, 824), (1130, 852), (1463, 859)], 0, 236.)[:, 1:]; LI[:3] = on('a1', [(100, 648), (200, 655), (310, 727)], 0, 206.)[:, 1:]; LI = LI[np.argsort(LI[:, 0])]; LI[0, 0] = -9; print('   lip', LI.round(1).tolist())
_l = curve([tuple(q) for q in LI]); B_.add('front', lambda y, z: ease((92-np.abs(y))/8)*np.where(z > _l(np.abs(y)), 1.9*np.exp(-((z-_l(np.abs(y)))/2.2)**2), 1.9-2.6*ease((_l(np.abs(y))-z)/5.)))
# number plate recess and the two carriers of the diffuser
PL = on('a3', [(37, 585), (460, 590), (512, 605), (400, 735), (37, 740)], 0, -209.)[:, 1:]; PL[[0, -1], 0] = -9; raised(B_, 'rear', PL, -2.6, 2.2, 0)
HO = on('a3', [(300, 1110), (380, 1010), (470, 900), (520, 810), (570, 735), (625, 690), (700, 668), (900, 662), (1100, 660), (1180, 672), (1228, 735), (1262, 830), (1290, 940), (1322, 988), (1300, 1000), (1180, 985), (1000, 1050), (900, 1110)], 0, -204.)[:, 1:]; raised(B_, 'rear', HO, 2.6, 2.6, 0)
ZF = curve([(-150, 84.), (-121, 92.), (-103, 97), (-91, 100.6), (-79, 104.6), (-69, 108.4), (-55, 111.)]); YE = curve([(-160, 63), (-130, 62), (-115, 59), (-100, 56), (-85, 51.4), (-72, 45), (-60, 43)], 3); DK = curve([(-215, 85.4), (-203, 86), (-180, 87.6), (-130, 90.4), (-85, 92), (-60, 92.4)], 4)
def cavity(x, y, z, b):
    """Upright rear screen between the flying buttresses, open above the engine cover."""
    f = np.maximum(ZF(x)-z, 0); c = np.maximum(np.maximum((np.abs(y)-YE(x)+.34*f)*.95, (x+70.5+.33*np.maximum(108-z, 0)+.0016*y*y)*.95), DK(x)-.0004*y*y-z); return -smin(-b, c, 1.6)
B_.extra.append(cavity); field = B_
def outside(segs, *polys):
    f = [poly_sd(p) for p in polys]; return [s for s in segs if all(g(np.asarray(s).mean(0)[None])[0] > .4 for g in f)]
def build(cams, h=3.1):
    c = Car('f296', field, BOX, cams, h); o, sk = c.o, c.sk; T = lambda k, px: c.trace(VW.get(k, k), PH(VW.get(k, k), px, k)); X = np.array([1., 0, 0])
    nose = lambda p: p[:, 0] > 140; tail = lambda p: p[:, 0] < -150; flank = lambda p: p[:, 1] > 50; low = lambda p: (p[:, 1] > 50) & (p[:, 2] < 94)
    mid = lambda q: (q.__setitem__((slice(None, None, len(q)-1), 1), -9), q)[1]
    sk.refine(lambda p: (p[:, 0] < -40) & (p[:, 0] > -78) & (p[:, 1] > 60) & (p[:, 2] > 68)); sk.refine(lambda p: (p[:, 0] < -62) & (p[:, 0] > -140) & (p[:, 1] < 66) & (p[:, 2] > 88)); sk.refine(lambda p: (p[:, 0] < -190) & (p[:, 2] > 48) & (p[:, 2] < 90)); c.fold(9)
    # ---- glass
    q = T('a7', [(1482, 467), (1420, 385), (1340, 284), (1260, 180), (1197, 101)]); t = T('a2', [(500, 147), (700, 138), (1040, 125), (1450, 122)]); print('   screen', q.round(1).tolist(), t.round(1).tolist()); w = cowl(B_, (0, 25, 45, 60, 71)); w = even(w, 12)[1:]; print('   cowl', w[[0, -1]].round(1).tolist(), q[0].round(1))
    k = q[:, 0] < w[-1, 0]-3; q = q[k]; hd = even(np.r_[t[::-1][:3], q[-1:]], 12); sd = np.stack([np.linspace(q[0, 0], q[-1, 0], 8), np.polyval(np.polyfit(q[:, 0], q[:, 1], 2), np.linspace(q[0, 0], q[-1, 0], 8))], 1)
    c.region('wind', fillet(np.r_[w, sd, hd[::-1]], [0]*10+[3]+[0]*7+[2.5, 0]+[0]*11), 'top', lambda p: (p[:, 2] > 78) & (p[:, 0] > 0), band=2)
    q = T('a9', [(160, 370), (300, 300), (430, 235), (600, 158), (740, 99), (790, 86), (1000, 93), (1200, 116), (1330, 133), (1412, 151), (1375, 212), (1332, 270), (1285, 283), (1180, 317), (1080, 349), (950, 376), (800, 386), (420, 387), (190, 384)]); print('   side glass', q.round(1).tolist())
    c.region('door', fillet(q[:, [0, 2]], [.6, 0, 0, 0, 3, 3, 4, 4, 3, .8, 3, 1.5, 3, 4, 4, 4, 4, 2, .6]), 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 77), band=2); glassframe(c, 1.1, 5., 'door', 'gloss')
    q = T('a9', [(1322, 128), (1430, 150), (1345, 285), (1272, 292)])[:, [0, 2]]; q[2:, 1] -= 1.5; q[:2, 1] += 1; c.region('quarter', q, 'side', lambda p: (p[:, 1] > 38) & (p[:, 2] > 78), over=('door',), refine=2)
    back = lambda p: (p[:, 0] < -66) & (p[:, 0] > -92) & (p[:, 2] > 91.6)
    c.region('rframe', fillet(np.array([(-9, 108.4), (34, 108.2), (43.2, 106.6), (41.5, 100), (39.2, 93.2), (-9, 93.2)]), [0, 3, 2, 3, .5, 0]), 'rear', back, band=2, refine=1); c.region('rglass', fillet(np.array([(-9, 107.2), (32, 107.), (37.4, 105.6), (37.4, 100), (35.8, 94.4), (-9, 94.4)]), [0, 3, 2, 3, 1, 0]), 'rear', back, over=('rframe',), band=2, refine=1)
    q = T('a4', [(37, 102), (290, 113), (268, 135), (37, 138)])[:, 1:]; q[[0, -1], 0] = -9; print('   stop', q.round(1).tolist()); c.region('high', np.array([(-9, 110.6), (17.2, 110.4), (15.8, 108.6), (-9, 108.7)]), 'rear', lambda p: (p[:, 0] < -55) & (p[:, 0] > -90) & (p[:, 2] > 106), over=('', 'rframe', 'rglass'), refine=2)
    # ---- nose
    F = lambda px: T('a1', px)[:, 1:]
    c.region('lamp', fillet(F([(82, 62), (150, 85), (310, 125), (330, 165), (396, 328), (340, 318), (200, 280), (105, 243), (80, 205), (73, 120)]), [2, 3, .4, 1, .4, 2, 3, 3, 3, 3]), 'front', nose, refine=2)
    c.region('blade', fillet(F([(314, 127), (345, 131), (520, 176), (570, 203), (610, 247), (480, 226), (380, 196), (336, 166)]), [.2, 1, 2, 2, .2, 2, 1, .4]), 'front', nose, over=('', 'lamp'), refine=2)
    c.region('duct', fillet(F([(337, 168), (380, 197), (480, 227), (608, 249), (612, 300), (592, 345), (572, 365), (410, 345), (397, 328)]), [.3, 1, 2, .3, 1, 1, 1, 1, .3]), 'front', nose, over=('', 'lamp', 'blade'), refine=2)
    q = F([(1463, 640), (1040, 640), (930, 562), (780, 522), (450, 490), (290, 470), (250, 512), (203, 590), (195, 640), (240, 690), (310, 720), (500, 750), (720, 774), (850, 762), (1030, 741), (1463, 745)]); q[[0, -1], 0] = -9; MO = c.region('mouth', fillet(q, [0, 1, 2, 2, 2, .8, 1, 2, 1, 2, 2, 2, 2, 2, 1, 0]), 'front', nose, refine=1)
    IN = c.region('corner', fillet(F([(100, 532), (140, 482), (182, 459), (262, 466), (228, 512), (178, 590), (170, 640), (108, 638)]), [1, 2, 1, .4, 1, 1, .5, .5]), 'front', lambda p: p[:, 0] > 160, refine=1)
    q = F([(1463, 752), (1040, 747), (1085, 780), (1135, 850), (1165, 857), (1463, 859)]); q[[0, -1], 0] = -9; LO = c.region('low', fillet(q, [0, .5, 1, 1, 1, 0]), 'front', nose, refine=1)
    # ---- tail
    R = lambda px, k='a3': T(k, px)[:, 1:]
    q = R([(37, 38), (400, 49), (800, 64), (1060, 79), (1220, 90), (1284, 118), (1290, 150), (1276, 186), (1240, 203), (1135, 203), (1105, 190), (1082, 160), (1064, 160), (1046, 195), (1010, 203), (915, 198), (874, 168), (842, 126), (700, 122), (37, 108)]); q[[0, -1], 0] = -9; c.region('band', fillet(q, [0, 3, 3, 3, 2, 1.5, 1.5, 1.5, 1.5, 1, 1, .5, .5, 1, 1, 1.5, 1.5, .8, 2, 0]), 'rear', tail, refine=2)
    c.region('tail', fillet(R([(822, 84), (1060, 99), (1232, 108), (1276, 128), (1281, 150), (1268, 179), (1238, 196), (1140, 196), (1112, 184), (1087, 153), (1060, 153), (1042, 188), (1008, 196), (920, 191), (882, 164), (850, 125)]), [.3, 3, 1.5, 1, 1, 1.2, 1.2, 1, 1, .4, .4, 1, 1, 1.2, 1.2, .8]), 'rear', tail, over=('band',), refine=1)
    q = R([(37, 326), (330, 328), (405, 347), (462, 379), (1150, 381), (1162, 396), (1100, 432), (900, 464), (600, 492), (350, 506), (37, 511)]); q[[0, -1], 0] = -9; ME = c.region('mesh', fillet(q, [0, 2, 2, 1, .6, .6, 3, 3, 3, 3, 0]), 'rear', tail, refine=1)
    HS = fillet(np.r_[R([(37, 345), (330, 348), (357, 366), (345, 412), (312, 458), (284, 478), (37, 480)])], [0, 1, 1, 1.5, 1.5, 1, 0]); HS[np.abs(HS[:, 0]) < .8, 0] = -9; c.region('house', HS, 'rear', tail, over=('mesh', ''), refine=1)
    PI = fillet(R([(43, 362), (130, 364), (160, 384), (156, 430), (128, 464), (43, 466)]), [.3, 1.2, 1., 1.2, 1.2, .3]); c.region('pipe', PI, 'rear', tail, over=('house',), refine=1)
    q = R([(37, 765), (250, 770), (430, 768), (485, 735), (525, 690), (600, 628), (690, 600), (850, 592), (1130, 600), (1192, 628), (1232, 690), (1268, 800), (1300, 908), (1345, 918)]); q[0, 0] = -9; q = np.r_[q, [(103, q[-1, 1]), (103, 3), (-9, 3)]]; UN = c.region('under', fillet(q, [0, 2, 3, 2, 2, 3, 3, 3, 3, 3, 3, 3, 1, 0, 0, 0, 0]), 'rear', lambda p: p[:, 0] < -160, refine=1)
    HR = c.region('horn', fillet(R([(300, 1112), (380, 1010), (470, 900), (520, 810), (570, 735), (625, 690), (700, 668), (900, 662), (1100, 660), (1180, 672), (1228, 735), (1262, 830), (1290, 940), (1322, 988), (1300, 1000), (1180, 985), (1000, 1050), (900, 1112)]), [0, 2, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 2, .5, .5, 2, 2, 0]), 'rear', lambda p: p[:, 0] < -160, over=('under',), refine=1)
    q = R([(37, 842), (400, 843), (497, 845), (300, 1112)]); q[0, 0] = -9; CE = c.region('centre', np.r_[q, [(q[-1, 0], 3), (-9, 3)]], 'rear', lambda p: p[:, 0] < -160, over=('under',), refine=1)
    c.region('hslot', fillet(R([(562, 840), (625, 815), (900, 800), (1160, 795), (1232, 824), (1210, 828)]), [.2, 2, 2, 2, .2, .2]), 'rear', tail, over=('horn',), refine=1)
    c.region('refl', fillet(R([(706, 745), (1110, 735), (1094, 757), (735, 770)]), .4), 'rear', tail, over=('horn',), refine=2)
    # ---- flanks
    q = np.r_[T('a9', [(40, 984), (300, 976), (850, 962), (1130, 948)]), T('a6', [(0, 822), (150, 825), (250, 840), (350, 868), (475, 893)])][:, [0, 2]]; print('   sill', q.round(1).tolist()); c.region('sill', np.r_[q, [(q[-1, 0]-6, q[-1, 1]), (q[-1, 0]-6, 3), (q[0, 0]+6, 3), (q[0, 0]+6, q[0, 1])]], 'side', lambda p: (p[:, 1] > 50) & (np.abs(p[:, 0]) < 112), refine=1)
    sc = T('a7', [(268, 392), (290, 363), (348, 347), (374, 362), (402, 430), (430, 512), (432, 545), (380, 563), (342, 568), (304, 535), (275, 455)]); print('   scoop', sc.round(1).tolist()); d = np.array([(-.80, -.60, 0)]); c.scoop = sc
    c.handle_ = fillet(T('a9', [(1088, 543), (1112, 525), (1182, 516), (1202, 530), (1192, 540)])[:, [0, 2]], .5); c.region('handle', c.handle_, 'side', flank, refine=2, band=2)
    q = R([(1345, 916), (1322, 960), (1323, 990), (1300, 1002), (1180, 987)]); print('   corner', q.round(1).tolist()); q = np.r_[[(103, q[0, 1])], q, [(q[-1, 0], 2), (103, 2)]]; CU = c.region('cut', q, 'rear', lambda p: (p[:, 0] < -160), over=('', 'under', 'horn', 'sill'), refine=1); c.pocket('cut', 'rear', 3., lip=.3, rim='black', wall='black', floor=None); c.drop('cut'); c.cutout = CU
    c.arches([(130., 34.1, 36.9), (-130., 36.2, 38.6)], rear=-20.)
    # ---- shut lines
    S = lambda k, px: T(k, px)[:, [0, 2]]; up = lambda p: (p[:, 2] > 50) & (p[:, 0] > 85)
    c.gap(S('a9', [(200, 387), (125, 411), (98, 445), (84, 490), (78, 570), (80, 650), (92, 740), (120, 880), (150, 972)]), 'side', low)
    c.gap(S('a9', [(1330, 274), (1365, 310), (1384, 350), (1393, 400), (1392, 480), (1380, 550), (1350, 650), (1290, 800), (1230, 880), (1165, 948)]), 'side', low)
    c.gap(S('a6', [(965, 437), (1065, 422), (1350, 393)]), 'side', lambda p: (p[:, 1] > 50) & (p[:, 0] < -120)); c.gap(S('a5', [(580, 145), (740, 145), (822, 163)]), 'side', lambda p: (p[:, 1] > 50) & (p[:, 0] > 130) & (p[:, 2] < 80))
    q = T('a1', [(1463, 293), (1050, 288), (900, 283), (750, 266), (612, 249)])[:, :2]; q[0, 1] = -9; c.gap(q, 'top', up); q = T('front', [(603, 639), (606, 652), (614, 672), (626, 704), (639, 736)])[:, :2]; print('   bonnet side', q.round(1).tolist()); c.gap(q, 'top', up)
    c.gap(S('a6', [(98, 130), (145, 76), (166, 64)]), 'side', lambda p: (p[:, 1] > 30) & (p[:, 2] > 104))
    q = T('rearq', [(1070, 735), (1064, 745)]); c.gap(np.array([(-160, 53), (-186, 58), (-198, 62)]), 'top', lambda p: (p[:, 2] > 76) & (p[:, 0] < -100)); c.gap(np.array([(-160, -9), (-160, 30), (-160, 53)]), 'top', lambda p: (p[:, 2] > 76) & (p[:, 0] < -100))
    m = on('a9', [(195, 335), (415, 300), (415, 390)], 1, -106.); print('   mirror side view', m.round(1).tolist())
    mirror_at(c, 'front', (480, 570, .093333), [(62, 480), (70, 370), (110, 310), (210, 240), (350, 190), (550, 165), (750, 165), (860, 183), (930, 225), (1040, 320), (1120, 420), (1135, 480), (1090, 590), (900, 640), (700, 700), (500, 720), (300, 690), (160, 670), (95, 580)], float(m[1, 0])+2.5, 15.5, (50., 70.), split=[(1000, 440), (80, 408)], top='paint', low='gloss', arm=(5.2, 2.), arm_at=.12, rake=.1)
    c.plate = (float(sk.cast(np.array([[-270., 0, np.mean(PL[:, 1])]]), DIR['rear'])[0, 0]), 0, float(np.mean(PL[:, 1]))); details(c, T, F, R, dict(MO=MO, IN=IN, LO=LO, ME=ME, UN=UN, HS=HS, HR=HR, CE=CE, CU=c.cutout)); return c
def details(c, T, F, R, g):
    o, sk = c.o, c.sk; X = np.array([1., 0, 0])
    window(c, 'wind', 'top'); window(c, 'door', 'side'); c.skin('quarter', 'gap'); pillar(c); c.skin('rframe', 'gloss'); c.pocket('rglass', 'rear', .5, lip=.3, rim='gloss', floor=None); c.skin('rglass', 'glass', -.5); c.pocket('high', 'rear', .5, lip=.15, rim='black', floor='stop')
    # head lamps: two stacked modules, daytime blade above the brake duct
    D = np.array([-.80, -.42, -.42]); D /= np.linalg.norm(D); c.pocket('lamp', D, 4.5, lip=.35, rim='gloss', wall='black', floor='smoke'); c.skin('lamp', 'lens', -.12); c.skin('blade', 'white', -.1)
    L = lambda px, f, w, d, **k: c.lines('front', PH('front', px, 'a1'), D, f, w, d, **k)
    L([(95, 95), (180, 118), (300, 146)], 'white', .55, 1.6); L([(100, 190), (190, 230), (355, 300)], 'silver', .6, 1.6)
    for a, b in (((120, 118), (175, 135)), ((185, 138), (240, 154)), ((250, 157), (302, 172))): L([a, b], 'silver', 2.6, 3., n=8)
    for a, b in (((125, 175), (190, 200)), ((200, 204), (265, 232)), ((275, 236), (335, 262))): L([a, b], 'silver', 2.2, 3., n=8)
    P = T('a1', [(225, 175)])[0]; c.proj = [(*(P+D*2.), 3.)]
    c.pocket('duct', np.array([-.93, 0, -.36]), 13., lip=.5, rim='gloss', wall='black', floor='inlet')
    c.pocket('mouth', 'front', 5., lip=.7, rim='paint', wall='black', floor='inlet'); a = g['MO']; pattern(sk, o, a, 'front', hexflat((0, 84, a[:, 1].min(), a[:, 1].max()), 1.9, .62), 2.2, .3, 'black', ridge=.2, margin=.2)
    c.pocket('corner', np.array([-.9, -.2, 0]), 7., lip=.6, rim='paint', wall='black', floor='inlet'); c.pocket('low', 'front', 8., lip=.5, rim='gloss', wall='black', floor='inlet')
    for px, r in (((258, 548), 1.2), ((710, 553), 1.9), ((830, 578), 2.)):
        p = T('a1', [px])[0]; o.tube('black', np.array([p-X*.6, p-X*4.8]), r, 20); o.tube('gloss', np.array([p-X*.3, p-X*2.]), r*.62, 16)
    p = sk.cast(np.array([[270., 0, 21.6]]), DIR['front'])[0]; o.tube('gloss*', np.array([p+X*.7, p-X*2]), 1.1, 16)
    # splitter blade under the painted lip, with its upright end plates
    y = np.concatenate([np.linspace(0, 76, 32), np.linspace(78, 92, 10)]); z = np.interp(y, [0, 60, 92], [15.6, 15.4, 16.4]); P = sk.cast(np.stack([np.full(42, 270.), y, z], 1), DIR['front']); n = sk.normal(P); n[:, 2] = 0; n /= np.linalg.norm(n, axis=1)[:, None]; w = np.interp(y, [0, 55, 84, 92], [2.4, 4.4, 6., 1.6])[:, None]
    loft(o, 'gloss', [np.stack([p-m*3+[0, 0, .3], p+m*k+[0, 0, .25], p+m*k-[0, 0, .35], p-m*3-[0, 0, .7]]) for p, m, k in zip(P, n, w)])
    q = sk.cast(np.array([[172., 130., v] for v in (17, 24, 31, 37.)]), DIR['side']); loft(o, 'gloss', [np.array([p+[1.6*k, -2., 0], p+[1.2*k, e, 0], p+[-.6*k, e, 0], p+[-1.4*k, -2., 0]]) for p, k, e in zip(q, (1.4, 1.2, .9, .4), (2.2, 1.8, 1.2, .3))])
    # tail lamps in the full-width dark band, spoiler edge above
    c.pocket('band', 'rear', 1.4, lip=.4, rim='gloss', wall='black', floor=None); c.skin('band', 'gloss', -1.); D2 = np.array([.97, -.24, 0]); c.pocket('tail', 'rear', 3.2, lip=.3, rim='black', floor='smoke'); c.skin('tail', 'redlens', -.7)
    Q = lambda px, f, w, d, **k: c.lines('rear', PH('rear', px, 'a3'), D2, f, w, d, **k); Q([(832, 98), (1060, 112), (1235, 118), (1272, 136)], 'stop', 1.15, 1.4, n=40, ridge=.3); Q([(845, 114), (1050, 125), (1250, 135)], 'tail', .5, 1.4, n=40)
    P = T('a3', [(60, 82), (400, 92), (800, 104)]); P[0, 1] = 0; P = spline(P, 30); o.ribbon('satin', P+[-.3, 0, 0], np.tile(-X, (30, 1)), .9, .3)
    y = np.linspace(0, 84, 44); P = sk.cast(np.stack([np.full(44, -270.), y, np.interp(y, [0, 60, 78, 84], [84.4, 84.2, 83., 80.])], 1), DIR['rear']); P[np.isnan(P)] = 0; e = np.interp(y, [0, 60, 78, 84], [3.2, 3., 1.6, .2]); H = np.interp(y, [0, 60, 80, 84], [86., 85.4, 83.2, 80.2]); loft(o, 'satin', [np.array([(p[0]+7., v, t-.6), (p[0]+1., v, t+.25), (p[0]-k, v, t+.5), (p[0]-k-.3, v, t-.1), (p[0]-k*.4, v, t-1.3), (p[0]+2., v, t-2.6)]) for p, v, k, t in zip(P, y, e, H)])
    # mesh trough, perforated panel, central exhaust
    a = g['ME']; c.pocket('mesh', 'rear', 3., lip=.4, rim='gloss', wall='black', floor='inlet'); pattern(sk, o, a, 'rear', outside(hexflat((0, 84, a[:, 1].min(), a[:, 1].max()), 1.35, .62), g['HS']), .8, .26, 'black', ridge=.2, margin=.15)
    U = R([(450, 368), (470, 335), (540, 303), (700, 287), (1100, 265), (1195, 262), (1216, 280), (1205, 312), (1155, 372)]); sd = poly_sd(U); zz = np.arange(U[:, 1].min(), U[:, 1].max(), 1.35)
    for r, z in enumerate(zz):
        for y in np.arange(U[:, 0].min()+(1.05 if r % 2 else 0), U[:, 0].max(), 2.1):
            if sd(np.array([[y, z]]))[0] > -.7: continue
            p = sk.cast(np.array([[-270., y, z]]), DIR['rear'])
            if np.isnan(p).any(): continue
            n = sk.normal(p)[0]; k = np.interp(z, [zz[0], zz[-1]], [.62, .3]); t = np.linspace(0, 2*np.pi, 7); u = np.cross([0, 0, 1.], n); u /= np.linalg.norm(u); v = np.cross(n, u); q = p[0]+n*.05; o.strip('gap', [q+(np.cos(t)[:, None]*u+np.sin(t)[:, None]*v)*k, np.tile(q, (7, 1))], [np.tile(n, (7, 1))]*2)
    c.pocket('house', X, 7., lip=.7, rim='satin', wall='satin', floor='satin'); c.pocket('pipe', X, 16., lip=.22, rim='steel', wall='black', floor='inlet')
    # lower tail: mesh arch, carriers with reflectors, diffuser with strakes
    a = g['UN']; c.pocket('under', 'rear', 2.2, lip=.4, rim='gap', wall='black', floor='inlet'); a = a[a[:, 1] > 5]; lim = a.copy(); pattern(sk, o, g['UN'], 'rear', outside(hexflat((0, 98, 26, a[:, 1].max()), 1.25, .62), g['HR'], g['CE'], g['CU']), .6, .26, 'black', ridge=.2, margin=.15); c.skin('horn', 'satin'); c.skin('centre', 'satin')
    c.pocket('hslot', X, 5., lip=.4, rim='satin', wall='black', floor='inlet'); c.pocket('refl', X, .6, lip=.15, rim='black', floor='red')
    for px in ((658, 727), (1163, 715)): sensor(c, T('a3', [px])[0], 1.05)
    p = T('a3', [(37, 905)])[0]; o.tube('gloss*', np.array([p*[1, 0, 1]-X*.9, p*[1, 0, 1]+X*2]), 1.3, 16)
    for (x0, z0), (x1, z1) in (((770, 862), (690, 1105)), ((1048, 855), (940, 1125))):
        q = T('a3', [(x0, z0), ((x0*2+x1)//3, (z0*2+z1)//3), ((x0+2*x1)//3, (z0+2*z1)//3), (x1, z1)]); q[:, 0] = np.interp(np.arange(4), [0, 3], [q[0, 0], q[0, 0]+3]); f = np.array([.3, 2.4, 4., 5.4]); loft(o, 'satin', [np.array([p+[6, .4, 0], p+[-k, .12, 0], p+[-k, -.12, 0], p+[6, -.4, 0]]) for p, k in zip(q, f)])
    # intake in the leading edge of the rear wing
    sc = c.scoop; C = sc.mean(0); D3 = np.array([-.86, -.5, -.08]); D3 /= np.linalg.norm(D3); u = np.cross(D3, [0, 0, 1.]); u /= np.linalg.norm(u); v = np.cross(u, D3); q = smooth_loop(np.stack([(sc-C)@u, (sc-C)@v], 1), 60)
    lab = c.lab.setdefault('scoop', len(c.lab)+1); f = poly_sd(q); sk.region(lambda P: f(np.stack([(P-C)@u, (P-C)@v], 1)), lambda P: (P[:, 0] < -30) & (P[:, 0] > -95) & (P[:, 1] > 55) & (P[:, 2] > 64), lab, (0,), 2, 2.5); c.pocket('scoop', D3, 7.5, lip=.7, rim='paint', wall='black', floor='inlet')
    e = q*.93
    for s in hexflat((q[:, 0].min(), q[:, 0].max(), q[:, 1].min(), q[:, 1].max()), 1.5, .75):
        t = np.linspace(0, 1, 4)[:, None]; m = s[0]+(s[1]-s[0])*t
        if (f(m) >= -.9).any(): continue
        P = C+m[:, :1]*u+m[:, 1:]*v+D3*5.6; H = sk.cast(np.stack([P[:, 0], np.full(4, 130.), P[:, 2]], 1), DIR['side'])
        if (H[:, 1] > P[:, 1]+1.5).all(): o.ribbon('black', P, -D3, .3, .2)  # only where the skin covers it
    c.pocket('handle', 'side', .3, lip=.15, rim='gap', floor=None); c.skin('handle', 'paint'); c.skin('sill', 'satin')
    fl = T('a6', [(295, 188), (310, 162), (345, 152), (385, 160), (415, 180), (422, 200), (405, 228), (365, 238), (325, 228), (302, 208)]); seam(c, fl, both=True, w=.28)
    badge(c, (0, sk.cast(np.array([[270., 0, 53.]]), DIR['front'])[0, 2]), 'front', 3.6, 1.15); badge(c, (0, 73.8), 'rear', 5., 1.45); badge(c, (96.9, 73.2), 'side', 9., 1.34)
    q = sk.cast(np.stack([np.linspace(116, 100, 18), np.linspace(-6, 52, 18), np.full(18, 170.)], 1), DIR['top']); o.tube('black*', q+[0, 0, .6], .45, 6); a = sk.cast(np.array([[119., -2., 170.]]), DIR['top'])[0]; o.tube('black*', np.array([a, a+[-1, 2, 1.6], q[5]+[0, 0, 1.7], q[9]+[0, 0, 1.1]]), .7, 8)
    liner(c, -62, 104, 80); close(c, floor)
