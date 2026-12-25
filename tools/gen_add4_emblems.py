"""Emblems of the road cars added after the MC20 -> ue/Source/RaceSpectator/RoadEmblemDataAdd4.h
Run with: py -X utf8 tools/gen_add4_emblems.py
The silhouettes are cut out of the calibration photographs in target/references2 (never committed); plates,
shields and discs round them are drawn here. Same run-length layout as tools/gen_emblems.py."""
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage
S = 4
def silhouette(path, box, level):
    """Bright emblem on dark paint, as a boolean mask cropped to its outline."""
    im = Image.open(path).convert('L'); k = im.width/1920; a = np.asarray(im.crop([int(v*k) for v in box]), float)
    lab, n = ndimage.label(a > level); size = ndimage.sum(a > level, lab, range(1, n+1)); m = lab == 1+int(np.argmax(size)); m = ndimage.binary_closing(m, iterations=1)
    y, x = np.where(m); return Image.fromarray((m[y.min():y.max()+1, x.min():x.max()+1]*255).astype(np.uint8))
def paste(im, mask, cx, cy, h, col):
    m = mask.resize((max(1, round(mask.width*h/mask.height)), round(h)), Image.LANCZOS).point(lambda v: 255 if v > 110 else 0); im.paste(Image.new('RGBA', m.size, col+(255,)), (round(cx-m.width/2), round(cy-m.height/2)), m)
STEEL, BLACK, YELLOW, GREEN, WHITE, RED = (205, 210, 216), (10, 11, 14), (246, 205, 22), (0, 132, 74), (236, 238, 240), (205, 24, 32)
def ferrari():
    horse = silhouette('target/references2/src_rear.jpg', (986, 616, 1034, 676), 118); print('horse', horse.size)
    tail = Image.new('RGBA', (horse.width, horse.height)); paste(tail, horse, horse.width/2, horse.height/2, horse.height, STEEL)
    def new(w, h): im = Image.new('RGBA', (w*S, h*S)); return im, ImageDraw.Draw(im)
    nose, d = new(52, 60); d.rounded_rectangle((0, 0, 52*S-1, 60*S-1), 5*S, fill=BLACK+(255,)); d.rounded_rectangle((2*S, 2*S, 50*S, 58*S), 4*S, fill=STEEL+(255,)); paste(nose, horse, 26*S, 30*S, 44*S, (70, 74, 80))
    shield, d = new(96, 128); L = [(0, 0), (30, 3), (48, 0), (66, 3), (96, 0)]; R = [(95, 40), (90, 68), (80, 92), (66, 112), (48, 128)]; out = L+R+[(96-x, y) for x, y in R[::-1]]
    def poly(k, y0): return [((48+(x-48)*k)*S, (y0+(y-y0)*k)*S) for x, y in out]
    d.polygon(poly(1., 60), fill=BLACK+(255,)); d.polygon(poly(.955, 60), fill=YELLOW+(255,)); m = Image.new('L', shield.size); ImageDraw.Draw(m).polygon(poly(.955, 60), fill=255)
    bar = Image.new('RGBA', shield.size); b = ImageDraw.Draw(bar); [b.rectangle((x0*S, 0, x1*S, 11*S), fill=c+(255,)) for x0, x1, c in ((0, 34, GREEN), (34, 62, WHITE), (62, 96, RED))]; m = Image.fromarray(np.minimum(np.asarray(m), np.asarray(bar.getchannel('A')))); shield.paste(bar, (0, 0), m)
    paste(shield, horse, 49*S, 58*S, 82*S, BLACK)
    for p in ([(39, 101), (33, 101), (33, 105), (39, 106), (39, 111), (34, 111)], [(58, 101), (58, 112)], [(58, 101), (64, 101)], [(58, 106), (63, 106)]): d.line([(x*S, y*S) for x, y in p], fill=BLACK+(255,), width=2*S)
    cap, d = new(64, 64); d.ellipse((0, 0, 64*S-1, 64*S-1), fill=BLACK+(255,)); d.ellipse((2*S, 2*S, 62*S, 62*S), fill=YELLOW+(255,)); paste(cap, horse, 32*S, 32*S, 44*S, BLACK)
    return {'FerrariNose': (nose, 70, [BLACK, STEEL, (70, 74, 80)]), 'FerrariHorse': (tail, 130, [STEEL]), 'FerrariShield': (shield, 130, [BLACK, YELLOW, GREEN, WHITE, RED]), 'FerrariCap': (cap, 56, [BLACK, YELLOW])}
def crop(path, box, wide):
    im = Image.open(path).convert('RGB').crop(box); return im.resize((wide, round(im.height*wide/im.width)), Image.LANCZOS)
def cut(im, mask, tones):
    """Photograph -> flat colours inside the mask; tones = [(colour, mask)], later ones on top."""
    a = np.zeros((im.height, im.width, 4), np.uint8)
    for col, m in tones: a[mask & m] = col+(255,)
    y, x = np.where(mask); return Image.fromarray(a[y.min():y.max()+1, x.min():x.max()+1])
def big(m, least):
    lab, n = ndimage.label(m); size = ndimage.sum(m, lab, range(1, n+1)); return np.isin(lab, 1+np.where(size > least)[0])
MARK = [(0, 58), (10, 40), (28, 24), (56, 11), (118, 0), (110, 28), (92, 56), (66, 80), (76, 52), (80, 30), (74, 22), (56, 22), (30, 34)]
def others():
    def new(w, h): im = Image.new('RGBA', (w*S, h*S)); return im, ImageDraw.Draw(im)
    def disc(edge, fill, w=64): im, d = new(w, w); d.ellipse((0, 0, w*S-1, w*S-1), fill=edge+(255,)); d.ellipse((3*S, 3*S, (w-3)*S, (w-3)*S), fill=fill+(255,)); return im, d
    # McLaren: wordmark from the tail photograph, the same letters in white on the nose plate.
    im = crop('target/references2/src_lt765_rear.jpg', (1104, 810, 1302, 848), 1188); a = np.asarray(im, float); lum = a.mean(-1)
    m = big(ndimage.binary_opening((a.max(-1)-a.min(-1) < 105) & (a[..., 0] < 232) | (a.min(-1) > 175), iterations=1), 260); word = cut(im, m, [(BLACK, lum < 400), (STEEL, lum > 120)])
    nose, d = new(152, 22); d.rounded_rectangle((0, 0, 152*S-1, 22*S-1), 3*S, fill=STEEL+(255,)); d.rounded_rectangle((int(1.5*S), int(1.5*S), int(150.5*S), int(19.5*S)), 2*S, fill=BLACK+(255,)); paste(nose, word.getchannel('A').resize((122*S, 14*S), Image.LANCZOS), 76*S, 10.6*S, 14*S, WHITE)
    mac, d = disc(STEEL, BLACK); d.polygon([((x*.36+10.8)*S, (y*.36+18)*S) for x, y in MARK], fill=WHITE+(255,))
    # Lamborghini: the bull and the script are cut from photographs; shield and lettering are drawn.
    GOLD = (206, 160, 66); shield, d = new(100, 112); top = [(x, 5-4.*(1-((x-50)/47.)**2)) for x in range(3, 98, 4)]; right = [(98, 14), (99, 28), (96, 46), (90, 63), (80, 80), (67, 97), (50, 111)]; out = [(2, 14)]+[(x, y+6) for x, y in top]+right+[(100-x, y) for x, y in right[-2:0:-1]]
    def poly(k): return [((50+(x-50)*k)*S, (50+(y-50)*k)*S) for x, y in out]
    d.polygon(poly(1.), fill=GOLD+(255,)); d.polygon(poly(.91), fill=BLACK+(255,)); font = ImageFont.truetype('C:/Windows/Fonts/arialbd.ttf', round(9.6*S))
    for k, c in enumerate('LAMBORGHINI'): x = 50+(k-5)*7.3; d.text((x*S, (17.5+.0032*(x-50)**2)*S), c, font=font, fill=GOLD+(255,), anchor='mm')
    im = crop('target/references2/src_revuelto_front.jpg', (1584, 1036, 1632, 1070), 960); a = np.asarray(im, float); m = big(ndimage.binary_opening(a[..., 0] > 118, iterations=5), 9000); y, x = np.where(m); bull = Image.fromarray((m[y.min():y.max()+1, x.min():x.max()+1]*255).astype(np.uint8)); print('bull', bull.size)
    paste(shield, bull, 51*S, 52*S, 41*S, GOLD)
    im = crop('target/references2/src_revuelto_rear.jpg', (1472, 898, 1746, 940), 1370); a = np.asarray(im, float); m = big(a.mean(-1) > 74, 500); script = cut(im, m, [(STEEL, m)])
    lcap, d = disc((44, 47, 52), BLACK); t = shield.resize((40*S, 45*S), Image.NEAREST); lcap.paste(t, (12*S, 11*S), t)
    # Charger: R/T from the door scoop, the script from the sail panel.
    im = crop('target/car-references/charger70/img/02.jpg', (1215, 960, 1845, 1290), 1260); a = np.asarray(im, float); r, g, b = a[..., 0], a[..., 1], a[..., 2]
    m = ndimage.binary_fill_holes(big(ndimage.binary_opening((r < 178) | (b > 105), iterations=2), 4000)); red = (r-g > 45) & (r < 190) & ndimage.binary_erosion(m, iterations=14); rt = cut(im, m, [(BLACK, m), (STEEL, (b > 84) & ~red), ((150, 16, 28), red)])
    im = crop('target/car-references/charger70/img/17.jpg', (690, 930, 2390, 1260), 1700); a = np.asarray(im, float); m = big(ndimage.binary_opening(ndimage.gaussian_filter(a.mean(-1), 1.5) > 100, iterations=2), 2500); sail = cut(im, m, [(STEEL, m)])
    tail, d = new(300, 60); t = sail.resize((200*S, round(sail.height*200*S/sail.width)), Image.NEAREST); tail.paste(t, (0, 60*S-t.height), t); t = rt.resize((90*S, round(rt.height*90*S/rt.width)), Image.NEAREST); tail.paste(t, (208*S, 60*S-t.height-4*S), t)
    hub, d = disc(STEEL, BLACK)
    for k in range(3):
        c, s = np.cos(k*2*np.pi/3), np.sin(k*2*np.pi/3); d.polygon([((32+x*c-y*s)*S, (33+x*s+y*c)*S) for x, y in ((0, -21), (7.5, -4), (3, -6), (0, -10), (-3, -6), (-7.5, -4))], fill=STEEL+(255,))
    return {'McLarenNose': (nose, 36, [STEEL, BLACK, WHITE]), 'McLarenWord': (word, 37, [BLACK, STEEL]), 'McLarenCap': (mac, 56, [STEEL, BLACK, WHITE]),
            'LamboShield': (shield, 130, [GOLD, BLACK]), 'LamboScript': (script, 31, [STEEL]), 'LamboCap': (lcap, 72, [(44, 47, 52), GOLD, BLACK]),
            'ChargerRT': (rt, 90, [BLACK, STEEL, (150, 16, 28)]), 'ChargerScript': (sail, 39, [STEEL]), 'ChargerTail': (tail, 50, [STEEL, BLACK, (150, 16, 28)]), 'ChargerHub': (hub, 60, [STEEL, BLACK])}
out = ['// Generated by tools/gen_add4_emblems.py. Do not edit.', '#pragma once', '#include "RoadEmblemData.h"', 'namespace EmblemData', '{']; sheet = []
for name, (im, tall, cols) in {**ferrari(), **others()}.items():
    w, h = max(1, round(im.width*tall/im.height)), tall; a = np.asarray(im.resize((w, h), Image.NEAREST)).astype(float); mask = a[..., 3] > 128; c = np.abs(a[:, :, None, :3]-np.array(cols, float)[None, None]).sum(-1).argmin(-1); runs = []
    for y in range(h):
        x = 0
        while x < w:
            if not mask[y, x]: x += 1; continue
            x0 = x
            while x < w and mask[y, x] and c[y, x] == c[y, x0]: x += 1
            runs.append((y, x0, x-x0, c[y, x0]))
    out += ['    inline const FColor %sCols[]={%s};' % (name, ','.join('FColor(%d,%d,%d,%d)' % (*q, 114 if q == BLACK else 116) for q in cols)), '    inline const FRun %sRuns[]={' % name]+['        '+''.join('{%d,%d,%d,%d},' % r for r in runs[i:i+14]) for i in range(0, len(runs), 14)]
    out += ['    };', '    inline const FDef %s={%d,%d,%d,%d,%sCols,%sRuns};' % (name, w, h, len(cols), len(runs), name, name)]; print(name, w, h, len(runs)); p = np.full((h, w, 3), 90, np.uint8); p[mask] = np.array(cols, np.uint8)[c[mask]]; sheet.append(Image.fromarray(p).resize((w*3, h*3), 0))
open('ue/Source/RaceSpectator/RoadEmblemDataAdd4.h', 'w', newline='\n').write('\n'.join(out+['}', '']))
B = Image.new('RGB', (sum(s.width+10 for s in sheet), max(s.height for s in sheet))); x = 0
for s in sheet: B.paste(s, (x, 0)); x += s.width+10
B.save('target/f/emblems.png')
