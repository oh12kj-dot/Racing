"""Quick look: z-buffered splat render of a sculpted body, or its overlay on a photo."""
import numpy as np, pickle
from PIL import Image, ImageDraw
from calib import Cam
COL = {'paint': (.62, .64, .67), 'black': (.05, .055, .06), 'gap': (.02, .02, .02), 'carbon': (.13, .135, .145), 'glass': (.18, .22, .26), 'lens': (.45, .5, .55), 'redlens': (.5, .08, .1), 'stop': (.95, .12, .1),
 'tail': (.85, .1, .1), 'steel': (.6, .62, .65), 'white': (.95, .97, 1.), 'mesh': (.2, .205, .215), 'silver': (.47, .48, .50), 'satin': (.11, .115, .12), 'amber': (.9, .5, .1), 'hide': (.2, .21, .23), 'red': (.75, .08, .1), 'inlet': (.03, .033, .036), 'smoke': (.10, .11, .12), 'gloss': (.045, .048, .055), 'sky': (.29, .59, .84), 'blue': (.07, .16, .44)}
def draw(parts, cam, W, H, bg=None, mirror=True, skip=('lens', 'redlens'), alpha=1., paint=None, zebra=0):
    """zebra: reflect a striped sky in the paint; a dent or a ripple shows as a kink in the stripes."""
    zb = np.full(W*H, 1e9); im = np.zeros((W*H, 3)); hit = np.zeros(W*H, bool)
    for name, (V, N, T) in parts.items():
        one = name.endswith('*'); name = name.rstrip('*')
        if name in skip: continue
        for s in ((1, -1) if mirror and not one else (1,)):
            A = V*[1, s, 1]; M = N*[1, s, 1]; uv, w = cam.project(A); P = uv[T]; ok = (w[T] > 20).all(1)
            e1, e2 = P[:, 1]-P[:, 0], P[:, 2]-P[:, 0]; ar = e1[:, 0]*e2[:, 1]-e1[:, 1]*e2[:, 0]; ok &= np.abs(ar) > 1e-3
            c = P.mean(1); ok &= (c[:, 0] > -40) & (c[:, 0] < W+40) & (c[:, 1] > -40) & (c[:, 1] < H+40)
            C = A[T].mean(1); g = M[T].mean(1); ok &= ((cam.C-C)*g).sum(1) > 0
            t = np.where(ok)[0]; 
            if not len(t): continue
            L = np.maximum(np.linalg.norm(e1[t], axis=1), np.maximum(np.linalg.norm(e2[t], axis=1), np.linalg.norm(e1[t]-e2[t], axis=1))); k = np.minimum(np.ceil(L*1.5).astype(int)+1, 140)
            for q in np.unique(k):
                tt = t[k == q]; a, b = np.meshgrid(np.arange(q+1), np.arange(q+1)); m = a+b <= q; a, b = a[m]/q, b[m]/q; B = np.stack([1-a-b, a, b], 1)
                st = max(20, int(6e6/len(a)))
                for z in range(0, len(tt), st):
                    z = tt[z:z+st]; X = np.einsum('ij,njk->nik', B, A[T[z]]).reshape(-1, 3); n = np.einsum('ij,njk->nik', B, M[T[z]]).reshape(-1, 3); n /= np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]
                    u, d = cam.project(X); px = np.round(u).astype(int); g = (px[:, 0] >= 0) & (px[:, 0] < W) & (px[:, 1] >= 0) & (px[:, 1] < H); X, n, d, px = X[g], n[g], d[g], px[g]; i = px[:, 1]*W+px[:, 0]
                    o = np.argsort(-d); i, d, X, n = i[o], d[o], X[o], n[o]; near = d < zb[i]-1e-6; i, d, X, n = i[near], d[near], X[near], n[near]
                    v = cam.C-X; v /= np.linalg.norm(v, axis=1)[:, None]; r = 2*(n*v).sum(1)[:, None]*n-v
                    col = np.array(paint if (paint and name == 'paint') else COL[name]); dif = .38+.62*np.clip(.55*n[:, 2]+.35*np.abs(n[:, 1])*.6+.3*n[:, 0]*np.sign(cam.C[0])+.25, 0, 1)
                    sky = 1/(1+np.exp(-(r[:, 2]-.12)*16)); box = np.exp(-((r[:, 2]-.75)/.10)**2)+.7*np.exp(-((r[:, 2]-.42)/.03)**2); fr = .06+.5*(1-np.clip((n*v).sum(1), 0, 1))**4
                    gloss = {'paint': 1., 'glass': 1.5, 'steel': 1.5, 'gap': 0., 'inlet': 0., 'black': .3, 'mesh': .5}.get(name, .6)
                    c = col*dif[:, None]+gloss*(fr*(.8*sky)+.30*box)[:, None]
                    if zebra and name == 'paint': c = np.repeat(.5+.5*np.tanh(4*np.sin(zebra*np.arctan2(r[:, 2], np.hypot(r[:, 0], r[:, 1]))))[:, None], 3, 1)
                    im[i] = c; zb[i] = d; hit[i] = True   # sorted far to near, so the nearest write wins
    base = np.asarray(bg.resize((W, H)).convert('RGB'), float).reshape(-1, 3)/255 if bg is not None else np.full((W*H, 3), .78)
    out = np.where(hit[:, None], im*alpha+base*(1-alpha), base); return Image.fromarray((np.clip(out, 0, 1).reshape(H, W, 3)*255).astype(np.uint8)), hit.reshape(H, W), zb.reshape(H, W)
def orbit(yaw, pitch, dist, f, target=(0, 0, 60)):
    y, p = np.radians(yaw), np.radians(pitch); C = np.array(target)+dist*np.array([np.cos(y)*np.cos(p), np.sin(y)*np.cos(p), np.sin(p)]); return [*C, y+np.pi, -p, 0, f]
def photo_cams(car):
    P, C = pickle.load(open(f'target/cal_{car}.pkl', 'rb')); return P, {k: Cam(q, s) for k, (q, s) in C.items()}
def scaled(cam, k): q = cam.q.copy(); q[6] *= k; return Cam(q, (cam.size[0]*k, cam.size[1]*k))
def views(parts, out, paint=None, W=900, H=520, zebra=0):
    B = Image.new('RGB', (W*2, H*3))
    for i, (y, p, d, f, t) in enumerate([(38, 10, 620, 900, (0, 0, 55)), (145, 13, 620, 900, (0, 0, 60)), (0, 6, 620, 1300, (0, 0, 62)), (180, 8, 620, 1300, (0, 0, 70)), (90, 3, 900, 1500, (0, 0, 62)), (40, 32, 560, 850, (0, 0, 60))]):
        B.paste(draw(parts, Cam(orbit(y, p, d, f, t), (W, H)), W, H, paint=paint, zebra=zebra)[0], (i % 2*W, i//2*H))
    B.save(out, quality=92)
def overlays(parts, car, out, k=1.0, which=None, paint=None):
    """Left: photo with the model's outline; right: model from the solved camera."""
    P, C = photo_cams(car); rows = []
    for n in which or C:
        c = scaled(C[n], k*min(1, 1920/C[n].size[0])); W, H = int(c.size[0]), int(c.size[1]); ph = Image.open(f'target/references2/{car}_{n}.jpg').convert('RGB').resize((W, H))
        r, hit, zb = draw(parts, c, W, H, bg=ph, paint=paint); m = np.asarray(ph).copy(); e = np.zeros_like(hit); z = np.where(hit, zb, 2000.)
        for a in (0, 1): d = np.abs(np.diff(z, axis=a)) > 9; e[tuple(slice(0, -1) if b == a else slice(None) for b in (0, 1))] |= d
        g = np.asarray(r.convert('L'), float); G = np.zeros_like(g); G[:, 1:] += np.abs(np.diff(g, axis=1)); G[1:] += np.abs(np.diff(g, axis=0)); m[(G > 60) & hit] = (255, 220, 0); m[e] = (255, 0, 60)
        rows.append((Image.fromarray(m), r))
    W = max(a.width for a, _ in rows); B = Image.new('RGB', (W*2, sum(a.height for a, _ in rows))); y = 0
    for a, b in rows: B.paste(a, (0, y)); B.paste(b, (W, y)); y += a.height
    B.save(out, quality=92)
def unproject(cam, px, axis, val):
    v = np.array([(px[0]-cam.size[0]/2)/cam.q[6], (px[1]-cam.size[1]/2)/cam.q[6], 1.])@cam.R; t = (val-cam.C[axis])/v[axis]; return cam.C+t*v
