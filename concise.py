import pathlib,collections,statistics,math
groups=collections.defaultdict(list)
for p in pathlib.Path("snapshot").glob("*.log"):
 ls=p.read_text().splitlines()
 group=p.stem.rsplit("-",1)[0]
 blocks=collections.defaultdict(list); stops={}; trans={}; m=0
 for l in ls:
  k=l.split(" ")[0]
  if k not in ["GT3STOP","TRANSIT","BLOCK","MINHOLD"]:continue
  d=dict(t.split("=",1) for t in l.split()[1:] if "=" in t)
  if k=="GT3STOP":stops[d["car"]]=d
  if k=="TRANSIT":trans[d["car"]]=d
  if k=="BLOCK":blocks[d["car"],d["tick"]].append(d)
  if k=="MINHOLD":m+=1
 groups[group].append((len(stops),trans,stops,blocks,m))
for group,races in groups.items():
 print(group)
 bs=[b for _,_,_,bs,m in races for b in bs.values()]
 print("gate",len(bs),"sole40",sum(all(float(x["ds"])<-40 for x in b) for b in bs),"never_cross_upstream",sum(all(x["phase"]=="Called" and float(x["target"]) < -10 for x in b) for b in bs),"reserveonly",sum(all(x["reserveonly"]=="true" for x in b) for b in bs),"min",sum(m for n,t,s,b,m in races))
 for key in ("service","wait","total","actual_stop","zone_time"):
  vals=sorted(float(x[key])/60 for _,t,s,_,_ in races for x in (t if key in ("actual_stop","zone_time") else s).values())
  if vals: print(key, len(vals),round(statistics.median(vals),3),round(vals[math.ceil(.95*len(vals))-1],3),round(vals[-1],3),sum(v<1 for v in vals))
