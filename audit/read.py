import csv,pathlib,sys
from collections import Counter
for f in sys.argv[1:]:
 p=pathlib.Path(f);print(p.name)
 allr=list(csv.DictReader(p.open()))
 for car in (1,24):
  s=[x for x in allr if int(x['slot'])==car]
  if not s:continue
  for x in s[::60][:15]:
   print(car,int(x['tick'])/60,*(x[i] for i in ['kmh','rpm','shaft_rpm','gear','throttle','brake','clutch','rslip','rforce','ravail','target','restriction','thsrc']))
