from pathlib import Path
from collections import Counter
def read(p):
 return dict(line.split("=",1) for line in p.read_text(encoding="utf-8-sig").splitlines() if "=" in line)
last=0
for p in sorted(Path("native-f1").glob("crew.txt.b*-t*")):
 d=read(p)
 clip=int(d.get("withdrawal_body_clips",0))
 if clip>last:
  print(p.name,clip-last,"total",clip,"min",d.get("min_withdrawal_body_clearance_cm"),"selected:",d.get("selected_cue"),d.get("selected_pit_phase"),d.get("selected_crew_route"),"stage",d.get("last_service_age"))
 last=clip
