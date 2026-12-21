from pathlib import Path
import numpy as np,json
from math import *
import sys
from scipy.optimize import least_squares
D=Path(__file__).resolve().parent;W=D/'static-analysis'
sys.path.insert(0,str(W/'tools'))
import audit_db11_door as panel
g=panel.g
wheelmarks=[[[253,545],[196,545],[292,543],[239,477],[248,612]],[[837,602],[758,603],[903,600],[830,515],[842,691]]]
tyres=[[258,629],[846,716]]
src=(Path.home()/'racing-sol-road-metrology/whole-r8/solve_whole_exterior.py').read_text()
src=src[:src.index("(D/'exterior_camera_working.json').write_text")]
src=src.replace('from side_measurements import CAMERAS,P','')
src=src.replace("w=Path.home()/'racing-sol-road-global-r8'/'assets/vehicles'","w=W/'assets/vehicles'")
CAMERAS={'db3':('db11',1320,880,-1,-430,wheelmarks,tyres)}
src=src.replace("for sc in (.89,1.32):","for sc in (.89,1.32):")
exec(src)
info=A['db3']
g.DOC['db3']=info
original=g.project
g.project=lambda key,p: tuple(v*1042./1320. for v in original(key,p)) if key=='db3' else original(key,p)
# g.project scales to 1320 from the solution's native frame => no image-size change.
target={'aft':[(691,417),(684,435),(677,456),(669,478),(660,506),(652,528),(646,548)],'fore':[(383,422),(375,435),(370,452),(371,473),(374,496),(377,513),(381,528)],'handle':[(628,455)]}
for k,t in target.items():print(k,len(t),round(panel.rms('db3',t,panel.points(k,False)),2),round(panel.rms('db3',t,panel.points(k,True)),2))
g.DOC.pop('db3')
info.update({'independent_measured_points':target,'rim_pick_px':wheelmarks,'tire_contact_px':tyres})
(D/'db3_camera.json').write_text(json.dumps(info,indent=2),encoding='utf8')
