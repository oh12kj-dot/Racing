import json, sys
import numpy as np
from pathlib import Path
def audit(frame_path):
 f=json.loads(Path(frame_path).read_text())
 frames=np.array(f["frames"]); length=f["length"]
 def lerp(at, col):return np.interp(at%length,frames[:,0],frames[:,col])
 def spot(at,t):return np.array([lerp(at,1)+lerp(at,4)*t,lerp(at,3)+lerp(at,6)*t])
 for s in [420,1030,3318,3350,3472,3638]:
  l=np.array([lerp(s,4),lerp(s,6)]); fw=np.array([-l[1],l[0]])
  print(s,end=" ")
  for phase,t,aim in (("left",9,6),("center",0,0),("right",-9,-6)):
   target=spot(s+20,aim)-spot(s,t)
   exact=np.degrees(np.arctan2(target@l,target@fw)); approx=np.degrees(np.arctan2(aim-t,20))
   print(f"{phase}:{approx:.1f}deg -> {exact:.1f}deg",end=" ")
  print()
audit(sys.argv[1])
