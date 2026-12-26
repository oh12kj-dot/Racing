import sys, time, importlib; sys.path.insert(0, 'tools/road_sculpt')
import render as R
car = sys.argv[1]; t = time.time(); m = importlib.import_module(car); c = m.build(R.photo_cams(car)[1]); p = c.o.merged()
print('build s', round(time.time()-t, 1), 'half tris', {k: len(v[2]) for k, v in p.items()}, 'total', sum(len(v[2]) for v in p.values()))
import pickle; pickle.dump(p, open('target/sc_%s.pkl' % car, 'wb'))
R.views(p, 'target/v_%s.jpg' % car); R.views(p, 'target/zb_%s.jpg' % car, zebra=22); R.overlays(p, car, 'target/o_%s.jpg' % car); print(round(time.time()-t, 1))
