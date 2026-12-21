from pathlib import Path
import csv,statistics,collections,sys
for p in sorted(Path("audit").glob("*-*.csv")):
 if "flat" in p.name or "delta-" in p.name: continue
 try:
  with p.open() as fp:data=list(csv.DictReader(fp))
  if not data or int(data[-1]["tick"])<1380:continue
  o=[]
  for i in [1,24]:
   rows=[x for x in data if int(x["slot"])==i];last=0
   hits=[]
   for v in [0.1,20,50,100]:
    val=None
    for ix,row in enumerate(rows):
     b=float(row["kmh"])
     if b>=v:
      prev=float(rows[ix-1]["kmh"]) if ix else 0.
      val=(int(row["tick"])-(b-v)/(b-prev))/60 if b!=prev else int(row["tick"])/60
      break
    hits.append(round(val,3) if val else None)
   o.append(hits)
  print(p.name, *o)
 except (ValueError,KeyError):pass