"""Overlay of a fitted but undetailed body: py try_fit.py cayman"""
import sys, importlib; sys.path.insert(0, 'tools/road_sculpt')
import body, render as R; from sculpt import Car
n = sys.argv[1]; m = importlib.import_module('fit_'+n); b = m.make(body.load('tools/road_sculpt/fit_%s.json' % n)); c = Car(n, b, m.BOX, R.photo_cams(n)[1], 4.); c.skin(None, 'paint'); p = c.o.merged(); R.views(p, 'target/v_%s.jpg' % n); R.views(p, 'target/zb_%s.jpg' % n, zebra=22); R.overlays(p, n, 'target/o_%s.jpg' % n, k=.6)
