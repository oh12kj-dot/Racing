import sys, importlib, pickle
sys.path.insert(0, 'tools/road_sculpt'); import calib
m = importlib.import_module('picks_'+sys.argv[1])
P, C = calib.solve(m.PICKS, m.KNOWN, m.SIZES, m.GUESS, getattr(m, 'FOCAL', 740.), free_focal=getattr(m, 'FREE', ()), span=getattr(m, 'SPAN', ()))
pickle.dump((P, {k: (c.q, c.size) for k, c in C.items()}), open(f'target/cal_{sys.argv[1]}.pkl', 'wb'))
