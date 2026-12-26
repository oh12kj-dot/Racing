import sys, time, importlib; sys.path.insert(0, 'tools/road_sculpt')
import sculpt as S, render as R
car = sys.argv[1]; t = time.time(); m = importlib.import_module(car); sk = S.Skin(m.field, m.BOX, 2.4); o = S.Out(); S.emit_label(sk, o, 0, 'paint')
print(sk.V.shape, sk.T.shape, round(time.time()-t, 1)); p = o.merged(); lo = sk.V.min(0); hi = sk.V.max(0); print('box', lo.round(1), hi.round(1))
R.views(p, 'target/v_%s.jpg' % car); R.overlays(p, car, 'target/o_%s.jpg' % car); print(round(time.time()-t, 1))
